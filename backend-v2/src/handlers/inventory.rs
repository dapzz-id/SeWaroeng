use crate::{
    db::{begin_tenant_tx, write_audit_log},
    error::AppError,
    middleware_auth::{AuthUserContext, TenantContext},
    queue::enqueue_job_tx,
    response::ApiResponse,
    AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::Response,
    Json,
};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreateLocationRequest {
    pub name: String,
    pub code: Option<String>,
    #[serde(rename = "type")]
    pub location_type: Option<String>,
    pub outlet_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct InventoryItemsQuery {
    pub location_id: Option<Uuid>,
    pub search: Option<String>,
    pub low_stock: Option<bool>,
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateInventoryItemRequest {
    pub product_variant_id: Option<Uuid>,
    pub sku: Option<String>,
    pub name: String,
    pub item_type: Option<String>,
    pub base_unit: Option<String>,
    pub bulk_unit: Option<String>,
    pub retail_conversion: Option<Decimal>,
    pub allow_negative_stock: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateThresholdRequest {
    pub location_id: Uuid,
    pub reorder_level: Decimal,
}

#[derive(Debug, Deserialize)]
pub struct AvailabilityQuery {
    pub location_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct StockAdjustmentRequest {
    pub inventory_item_id: Uuid,
    pub location_id: Uuid,
    #[serde(alias = "quantity_delta")]
    pub quantity: Decimal,
    pub movement_type: Option<String>,
    pub unit_cost_minor: Option<i64>,
    pub reason: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct OpnameListQuery {
    pub location_id: Option<Uuid>,
    pub status: Option<String>,
    pub per_page: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateOpnameRequest {
    pub location_id: Uuid,
    pub notes: Option<String>,
    pub items: Vec<CreateOpnameItemInput>,
}

#[derive(Debug, Deserialize)]
pub struct CreateOpnameItemInput {
    pub inventory_item_id: Uuid,
    pub physical_quantity: Decimal,
    pub reason: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTransferRequest {
    pub source_location_id: Uuid,
    pub destination_location_id: Uuid,
    pub notes: Option<String>,
    pub items: Vec<TransferItemInput>,
}

#[derive(Debug, Deserialize)]
pub struct TransferItemInput {
    pub inventory_item_id: Uuid,
    pub quantity: Decimal,
}

pub fn validate_available_stock_delta(
    on_hand: Decimal,
    reserved: Decimal,
    delta: Decimal,
    allow_negative: bool,
) -> Result<Decimal, AppError> {
    let available = on_hand - reserved;
    let after_on_hand = on_hand + delta;
    if delta < Decimal::ZERO && !allow_negative && (available + delta) < Decimal::ZERO {
        return Err(AppError::conflict(
            format!(
                "Stok tidak mencukupi. Tersedia: {available}, Diminta: {}",
                -delta
            ),
            "INSUFFICIENT_STOCK",
        ));
    }
    Ok(after_on_hand)
}

/// Applies an immutable inventory movement + updates `inventory_item_locations`
/// using row-level `FOR UPDATE` locks to prevent concurrent overselling.
pub async fn apply_inventory_delta(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: Uuid,
    item_id: Uuid,
    location_id: Uuid,
    delta: Decimal,
    movement_type: &str,
    reference_type: Option<&str>,
    reference_id: Option<Uuid>,
    reason: Option<&str>,
    note: Option<&str>,
    user_id: Option<Uuid>,
) -> Result<(Uuid, Decimal, Decimal), AppError> {
    // Lock parent item first so first-time location creation cannot race across transactions
    let item_row = sqlx::query(
        "SELECT base_unit, allow_negative_stock FROM inventory_items WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(item_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| AppError::not_found("Inventory item not found.", "INVENTORY_ITEM_NOT_FOUND"))?;

    let unit: String = item_row.try_get("base_unit")?;
    let allow_neg: bool = item_row.try_get("allow_negative_stock")?;

    let existing = sqlx::query(
        r#"
        SELECT id, on_hand, reserved, reorder_level
        FROM inventory_item_locations
        WHERE tenant_id = $1 AND inventory_item_id = $2 AND location_id = $3
        FOR UPDATE
        "#,
    )
    .bind(tenant_id)
    .bind(item_id)
    .bind(location_id)
    .fetch_optional(&mut **tx)
    .await?;

    let before_on_hand = existing
        .as_ref()
        .and_then(|r| r.try_get::<Decimal, _>("on_hand").ok())
        .unwrap_or(Decimal::ZERO);
    let before_reserved = existing
        .as_ref()
        .and_then(|r| r.try_get::<Decimal, _>("reserved").ok())
        .unwrap_or(Decimal::ZERO);
    let reorder_level = existing
        .as_ref()
        .and_then(|r| r.try_get::<Decimal, _>("reorder_level").ok())
        .unwrap_or(Decimal::ZERO);
    let after_on_hand =
        validate_available_stock_delta(before_on_hand, before_reserved, delta, allow_neg)?;

    if let Some(ref row) = existing {
        let bal_id: Uuid = row.try_get("id")?;
        sqlx::query(
            "UPDATE inventory_item_locations SET on_hand = $1, updated_at = NOW() WHERE id = $2",
        )
        .bind(after_on_hand)
        .bind(bal_id)
        .execute(&mut **tx)
        .await?;
    } else {
        sqlx::query(
            r#"
            INSERT INTO inventory_item_locations (
                id, tenant_id, inventory_item_id, location_id, on_hand, reserved, reorder_level, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, 0, 0, NOW(), NOW())
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(tenant_id)
        .bind(item_id)
        .bind(location_id)
        .bind(after_on_hand)
        .execute(&mut **tx)
        .await?;
    }

    let mov_id = Uuid::now_v7();
    let mov_number = format!(
        "INV-{}-{}",
        Utc::now().format("%Y%m%d"),
        &mov_id.to_string()[..6].to_uppercase()
    );

    sqlx::query(
        r#"
        INSERT INTO inventory_movements (
            id, tenant_id, movement_number, inventory_item_id, location_id,
            movement_type, quantity_delta, unit, before_on_hand, after_on_hand,
            reference_type, reference_id, reason, note, occurred_at, created_by, created_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, NOW(), $15, NOW())
        "#,
    )
    .bind(mov_id)
    .bind(tenant_id)
    .bind(&mov_number)
    .bind(item_id)
    .bind(location_id)
    .bind(movement_type)
    .bind(delta)
    .bind(&unit)
    .bind(before_on_hand)
    .bind(after_on_hand)
    .bind(reference_type)
    .bind(reference_id)
    .bind(reason.map(|r| r.chars().take(100).collect::<String>()))
    .bind(note)
    .bind(user_id)
    .execute(&mut **tx)
    .await?;

    if delta < Decimal::ZERO
        && ((reorder_level > Decimal::ZERO && (after_on_hand - before_reserved) <= reorder_level)
            || (!allow_neg && (after_on_hand - before_reserved) <= Decimal::ZERO))
    {
        let _ = enqueue_job_tx(
            tx,
            "stock",
            "stock.post_deduction",
            Some(tenant_id),
            json!({
                "inventory_item_id": item_id,
                "location_id": location_id,
                "movement_id": mov_id,
                "after_on_hand": after_on_hand.to_string(),
            }),
        )
        .await;
    }

    Ok((mov_id, before_on_hand, after_on_hand))
}

pub async fn list_locations(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT l.id, l.tenant_id, l.outlet_id, o.name AS outlet_name,
               l.name, l.code, l.type, l.is_active, l.created_at
        FROM inventory_locations l
        LEFT JOIN outlets o ON o.id = l.outlet_id AND o.tenant_id = l.tenant_id
        WHERE l.tenant_id = $1
        ORDER BY l.created_at ASC
        "#,
    )
    .bind(ctx.tenant_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let created: Option<DateTime<Utc>> = r.try_get("created_at").ok().flatten();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "tenant_id": r.try_get::<Uuid, _>("tenant_id").ok(),
                "outlet_id": r.try_get::<Option<Uuid>, _>("outlet_id").ok().flatten(),
                "outlet_name": r.try_get::<Option<String>, _>("outlet_name").ok().flatten(),
                "name": r.try_get::<String, _>("name").ok(),
                "code": r.try_get::<String, _>("code").ok(),
                "type": r.try_get::<String, _>("type").ok(),
                "is_active": r.try_get::<bool, _>("is_active").ok(),
                "created_at": created.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn show_location(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(location_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let r = sqlx::query(
        "SELECT id, tenant_id, outlet_id, name, code, type, is_active FROM inventory_locations WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(location_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Location not found.", "LOCATION_NOT_FOUND"))?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "tenant_id": r.try_get::<Uuid, _>("tenant_id")?,
            "outlet_id": r.try_get::<Option<Uuid>, _>("outlet_id")?,
            "name": r.try_get::<String, _>("name")?,
            "code": r.try_get::<String, _>("code")?,
            "type": r.try_get::<String, _>("type")?,
            "is_active": r.try_get::<bool, _>("is_active")?,
        }),
        None,
    ))
}

pub async fn create_location(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreateLocationRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.location.manage")?;

    let name = payload.name.trim();
    if name.is_empty() {
        return Err(AppError::validation_field(
            "name",
            "Location name is required.",
        ));
    }

    let id = Uuid::now_v7();
    let code = payload
        .code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("LOC-{}", &id.to_string()[..6].to_uppercase()));
    let loc_type = payload.location_type.as_deref().unwrap_or("outlet");

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        r#"
        INSERT INTO inventory_locations (id, tenant_id, outlet_id, name, code, type, is_active, created_at, updated_at)
        VALUES ($1, $2, $3, $4, $5, $6, true, NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(payload.outlet_id)
    .bind(name)
    .bind(&code)
    .bind(loc_type)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::success(
        json!({
            "id": id,
            "tenant_id": ctx.tenant_id,
            "outlet_id": payload.outlet_id,
            "name": name,
            "code": code,
            "type": loc_type,
            "is_active": true,
        }),
        Some("Inventory location created."),
        StatusCode::CREATED,
    ))
}

pub async fn list_items(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<InventoryItemsQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.view")?;

    let limit = query.per_page.unwrap_or(50).clamp(1, 200);
    let page = query.page.unwrap_or(1).max(1);
    let offset = (page - 1) * limit;
    let search_pattern = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let total: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)
        FROM inventory_items i
        WHERE i.tenant_id = $1
          AND ($2::text IS NULL OR LOWER(i.name) LIKE $2::text OR LOWER(COALESCE(i.sku, '')) LIKE $2::text)
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(&search_pattern)
    .fetch_one(&mut *tx)
    .await?;

    let rows = sqlx::query(
        r#"
        SELECT i.id, i.tenant_id, i.product_variant_id, i.sku, i.name,
               i.item_type, i.base_unit, i.bulk_unit, COALESCE(i.retail_conversion, 1)::FLOAT8 AS retail_conversion,
               i.status, i.allow_negative_stock,
               COALESCE((SELECT SUM(il.on_hand)::FLOAT8 FROM inventory_item_locations il WHERE il.tenant_id = i.tenant_id AND il.inventory_item_id = i.id), 0) AS total_on_hand,
               COALESCE((SELECT SUM(il.reserved)::FLOAT8 FROM inventory_item_locations il WHERE il.tenant_id = i.tenant_id AND il.inventory_item_id = i.id), 0) AS total_reserved
        FROM inventory_items i
        WHERE i.tenant_id = $1
          AND ($2::text IS NULL OR LOWER(i.name) LIKE $2::text OR LOWER(COALESCE(i.sku, '')) LIKE $2::text)
        ORDER BY i.name ASC
        LIMIT $3 OFFSET $4
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(&search_pattern)
    .bind(limit)
    .bind(offset)
    .fetch_all(&mut *tx)
    .await?;

    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        let item_id: Uuid = row.try_get("id")?;
        let total_on_hand: f64 = row.try_get("total_on_hand")?;
        let total_reserved: f64 = row.try_get("total_reserved")?;

        let loc_balance = if let Some(loc_id) = query.location_id {
            let lb = sqlx::query(
                r#"
                SELECT il.location_id, l.name AS location_name, l.code AS location_code, l.type AS location_type,
                       il.on_hand::FLOAT8 AS on_hand, il.reserved::FLOAT8 AS reserved, il.reorder_level::FLOAT8 AS reorder_level
                FROM inventory_item_locations il
                INNER JOIN inventory_locations l ON l.id = il.location_id AND l.tenant_id = il.tenant_id
                WHERE il.tenant_id = $1 AND il.inventory_item_id = $2 AND il.location_id = $3
                LIMIT 1
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(item_id)
            .bind(loc_id)
            .fetch_optional(&mut *tx)
            .await?;

            lb.map(|l| {
                let on_hand: f64 = l.try_get("on_hand").unwrap_or(0.0);
                let reserved: f64 = l.try_get("reserved").unwrap_or(0.0);
                let reorder: f64 = l.try_get("reorder_level").unwrap_or(0.0);
                let available = on_hand - reserved;
                json!({
                    "location_id": l.try_get::<Uuid, _>("location_id").ok(),
                    "location_name": l.try_get::<Option<String>, _>("location_name").ok().flatten(),
                    "location_code": l.try_get::<Option<String>, _>("location_code").ok().flatten(),
                    "location_type": l.try_get::<Option<String>, _>("location_type").ok().flatten(),
                    "on_hand": on_hand,
                    "reserved": reserved,
                    "available": available,
                    "reorder_level": reorder,
                    "is_low_stock": available <= reorder,
                })
            })
        } else {
            None
        };

        items.push(json!({
            "id": item_id,
            "tenant_id": ctx.tenant_id,
            "product_variant_id": row.try_get::<Option<Uuid>, _>("product_variant_id")?,
            "sku": row.try_get::<Option<String>, _>("sku")?,
            "name": row.try_get::<String, _>("name")?,
            "item_type": row.try_get::<String, _>("item_type")?,
            "base_unit": row.try_get::<String, _>("base_unit")?,
            "bulk_unit": row.try_get::<Option<String>, _>("bulk_unit").ok().flatten(),
            "retail_conversion": row.try_get::<f64, _>("retail_conversion").unwrap_or(1.0).max(1.0),
            "status": row.try_get::<String, _>("status")?,
            "allow_negative_stock": row.try_get::<bool, _>("allow_negative_stock")?,
            "total_on_hand": total_on_hand,
            "total_reserved": total_reserved,
            "total_available": total_on_hand - total_reserved,
            "location_balance": loc_balance,
        }));
    }
    tx.commit().await?;

    let last_page = ((total + limit - 1) / limit).max(1);
    Ok(ApiResponse::ok(
        json!({
            "items": items,
            "pagination": {
                "total": total,
                "per_page": limit,
                "current_page": page,
                "last_page": last_page,
            },
        }),
        None,
    ))
}

pub async fn create_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreateInventoryItemRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.adjust")?;

    let name = payload.name.trim();
    if name.is_empty() {
        return Err(AppError::validation_field("name", "Item name is required."));
    }

    let id = Uuid::now_v7();
    let item_type = payload.item_type.as_deref().unwrap_or("sellable");
    let base_unit = payload.base_unit.as_deref().unwrap_or("piece");
    let bulk_unit = payload
        .bulk_unit
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let retail_conversion = payload
        .retail_conversion
        .filter(|d| *d > Decimal::ZERO)
        .unwrap_or(Decimal::ONE);
    let allow_neg = payload.allow_negative_stock.unwrap_or(false);

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        r#"
        INSERT INTO inventory_items (
            id, tenant_id, product_variant_id, sku, name, item_type, production_mode,
            base_unit, bulk_unit, retail_conversion, status, allow_negative_stock, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, 'stocked', $7, $8, $9, 'active', $10, NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(payload.product_variant_id)
    .bind(&payload.sku)
    .bind(name)
    .bind(item_type)
    .bind(base_unit)
    .bind(&bulk_unit)
    .bind(retail_conversion)
    .bind(allow_neg)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::created(
        json!({
            "id": id,
            "tenant_id": ctx.tenant_id,
            "sku": payload.sku,
            "name": name,
            "item_type": item_type,
            "base_unit": base_unit,
            "bulk_unit": bulk_unit,
            "retail_conversion": retail_conversion.to_string().parse::<f64>().unwrap_or(1.0),
            "status": "active",
            "allow_negative_stock": allow_neg,
        }),
        Some("Inventory item created."),
    ))
}

pub async fn show_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(item_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let row = sqlx::query(
        "SELECT id, tenant_id, product_variant_id, sku, name, item_type, base_unit, bulk_unit, COALESCE(retail_conversion, 1)::FLOAT8 AS retail_conversion, status, allow_negative_stock FROM inventory_items WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(item_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Inventory item not found.", "INVENTORY_ITEM_NOT_FOUND"))?;

    let balances = sqlx::query(
        r#"
        SELECT il.location_id, l.name AS location_name, l.code AS location_code, l.type AS location_type,
               il.on_hand::FLOAT8 AS on_hand, il.reserved::FLOAT8 AS reserved, il.reorder_level::FLOAT8 AS reorder_level
        FROM inventory_item_locations il
        INNER JOIN inventory_locations l ON l.id = il.location_id AND l.tenant_id = il.tenant_id
        WHERE il.tenant_id = $1 AND il.inventory_item_id = $2
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(item_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let loc_list: Vec<Value> = balances
        .into_iter()
        .map(|l| {
            let on_hand: f64 = l.try_get("on_hand").unwrap_or(0.0);
            let reserved: f64 = l.try_get("reserved").unwrap_or(0.0);
            let reorder: f64 = l.try_get("reorder_level").unwrap_or(0.0);
            let avail = on_hand - reserved;
            json!({
                "location_id": l.try_get::<Uuid, _>("location_id").ok(),
                "location_name": l.try_get::<Option<String>, _>("location_name").ok().flatten(),
                "location_code": l.try_get::<Option<String>, _>("location_code").ok().flatten(),
                "location_type": l.try_get::<Option<String>, _>("location_type").ok().flatten(),
                "on_hand": on_hand,
                "reserved": reserved,
                "available": avail,
                "reorder_level": reorder,
                "is_low_stock": avail <= reorder,
            })
        })
        .collect();

    Ok(ApiResponse::ok(
        json!({
            "id": row.try_get::<Uuid, _>("id")?,
            "tenant_id": row.try_get::<Uuid, _>("tenant_id")?,
            "product_variant_id": row.try_get::<Option<Uuid>, _>("product_variant_id")?,
            "sku": row.try_get::<Option<String>, _>("sku")?,
            "name": row.try_get::<String, _>("name")?,
            "item_type": row.try_get::<String, _>("item_type")?,
            "base_unit": row.try_get::<String, _>("base_unit")?,
            "bulk_unit": row.try_get::<Option<String>, _>("bulk_unit").ok().flatten(),
            "retail_conversion": row.try_get::<f64, _>("retail_conversion").unwrap_or(1.0).max(1.0),
            "status": row.try_get::<String, _>("status")?,
            "allow_negative_stock": row.try_get::<bool, _>("allow_negative_stock")?,
            "location_balances": loc_list,
        }),
        None,
    ))
}

pub async fn item_movements(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(item_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT m.id, m.movement_number, m.location_id, l.name AS location_name,
               m.movement_type, m.quantity_delta::FLOAT8 AS quantity_delta, m.unit,
               m.before_on_hand::FLOAT8 AS before_on_hand, m.after_on_hand::FLOAT8 AS after_on_hand,
               m.reason, m.note, m.occurred_at
        FROM inventory_movements m
        LEFT JOIN inventory_locations l ON l.id = m.location_id AND l.tenant_id = m.tenant_id
        WHERE m.tenant_id = $1 AND m.inventory_item_id = $2
        ORDER BY m.occurred_at DESC
        LIMIT 100
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(item_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let occurred: Option<DateTime<Utc>> = r.try_get("occurred_at").ok().flatten();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "movement_number": r.try_get::<String, _>("movement_number").ok(),
                "location_id": r.try_get::<Uuid, _>("location_id").ok(),
                "location_name": r.try_get::<Option<String>, _>("location_name").ok().flatten(),
                "movement_type": r.try_get::<String, _>("movement_type").ok(),
                "quantity_delta": r.try_get::<f64, _>("quantity_delta").unwrap_or(0.0),
                "unit": r.try_get::<String, _>("unit").ok(),
                "before_on_hand": r.try_get::<f64, _>("before_on_hand").unwrap_or(0.0),
                "after_on_hand": r.try_get::<f64, _>("after_on_hand").unwrap_or(0.0),
                "reason": r.try_get::<Option<String>, _>("reason").ok().flatten(),
                "note": r.try_get::<Option<String>, _>("note").ok().flatten(),
                "occurred_at": occurred.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    let total = list.len();
    Ok(ApiResponse::ok(
        json!({
            "items": list,
            "pagination": {
                "total": total,
                "per_page": 100,
                "current_page": 1,
                "last_page": 1,
            },
        }),
        None,
    ))
}

pub async fn update_threshold(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(item_id): Path<Uuid>,
    Json(payload): Json<UpdateThresholdRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.threshold.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        r#"
        INSERT INTO inventory_item_locations (id, tenant_id, inventory_item_id, location_id, on_hand, reserved, reorder_level, created_at, updated_at)
        VALUES ($1, $2, $3, $4, 0, 0, $5, NOW(), NOW())
        ON CONFLICT (tenant_id, inventory_item_id, location_id)
        DO UPDATE SET reorder_level = EXCLUDED.reorder_level, updated_at = NOW()
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(ctx.tenant_id)
    .bind(item_id)
    .bind(payload.location_id)
    .bind(payload.reorder_level)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "inventory_item_id": item_id, "location_id": payload.location_id, "reorder_level": payload.reorder_level }),
        Some("Reorder threshold updated."),
    ))
}

pub async fn availability(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<AvailabilityQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT il.inventory_item_id, ii.name AS item_name, ii.base_unit,
               il.location_id, il.on_hand::FLOAT8 AS on_hand, il.reserved::FLOAT8 AS reserved,
               (il.on_hand - il.reserved)::FLOAT8 AS available, il.reorder_level::FLOAT8 AS reorder_level
        FROM inventory_item_locations il
        INNER JOIN inventory_items ii ON ii.id = il.inventory_item_id AND ii.tenant_id = il.tenant_id
        WHERE il.tenant_id = $1
          AND ($2::uuid IS NULL OR il.location_id = $2::uuid)
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(query.location_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "inventory_item_id": r.try_get::<Uuid, _>("inventory_item_id").ok(),
                "item_name": r.try_get::<String, _>("item_name").ok(),
                "base_unit": r.try_get::<String, _>("base_unit").ok(),
                "location_id": r.try_get::<Uuid, _>("location_id").ok(),
                "on_hand": r.try_get::<f64, _>("on_hand").unwrap_or(0.0),
                "reserved": r.try_get::<f64, _>("reserved").unwrap_or(0.0),
                "available": r.try_get::<f64, _>("available").unwrap_or(0.0),
                "reorder_level": r.try_get::<f64, _>("reorder_level").unwrap_or(0.0),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn store_opening_balance(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<StockAdjustmentRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.adjust")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let (mov_id, before_qty, after_qty) = apply_inventory_delta(
        &mut tx,
        ctx.tenant_id,
        payload.inventory_item_id,
        payload.location_id,
        payload.quantity,
        "opening_balance",
        None,
        None,
        payload.reason.as_deref().or(Some("Opening balance")),
        payload.note.as_deref(),
        Some(auth.user_id),
    )
    .await?;

    if let Some(cost) = payload.unit_cost_minor {
        sqlx::query(
            r#"
            INSERT INTO inventory_cost_states (id, tenant_id, inventory_item_id, location_id, average_cost_minor, last_movement_id, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, NOW())
            ON CONFLICT (tenant_id, inventory_item_id, location_id)
            DO UPDATE SET average_cost_minor = EXCLUDED.average_cost_minor, last_movement_id = EXCLUDED.last_movement_id, updated_at = NOW()
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(ctx.tenant_id)
        .bind(payload.inventory_item_id)
        .bind(payload.location_id)
        .bind(cost.max(0))
        .bind(mov_id)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(ApiResponse::created(
        json!({
            "movement_id": mov_id,
            "before_on_hand": before_qty,
            "after_on_hand": after_qty,
        }),
        Some("Opening balance recorded."),
    ))
}

pub async fn store_adjustment(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<StockAdjustmentRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.adjust")?;

    let m_type = payload
        .movement_type
        .as_deref()
        .unwrap_or(if payload.quantity >= Decimal::ZERO {
            "adjustment_in"
        } else {
            "adjustment_out"
        });

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let (mov_id, before_qty, after_qty) = apply_inventory_delta(
        &mut tx,
        ctx.tenant_id,
        payload.inventory_item_id,
        payload.location_id,
        payload.quantity,
        m_type,
        None,
        None,
        payload.reason.as_deref().or(Some("Manual adjustment")),
        payload.note.as_deref(),
        Some(auth.user_id),
    )
    .await?;

    tx.commit().await?;
    Ok(ApiResponse::created(
        json!({
            "movement_id": mov_id,
            "before_on_hand": before_qty,
            "after_on_hand": after_qty,
        }),
        Some("Stock adjustment recorded."),
    ))
}

pub async fn list_opnames(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<OpnameListQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.opname.review")?;

    let per_page = query.per_page.unwrap_or(15).clamp(1, 100);
    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;

    let rows = sqlx::query(
        r#"
        SELECT s.id, s.opname_number, s.location_id, l.name AS location_name,
               s.status, u1.name AS counted_by_name, u2.name AS approved_by_name,
               s.approved_at, s.created_at
        FROM stock_opnames s
        LEFT JOIN inventory_locations l ON l.id = s.location_id AND l.tenant_id = s.tenant_id
        LEFT JOIN users u1 ON u1.id = s.counted_by
        LEFT JOIN users u2 ON u2.id = s.approved_by
        WHERE s.tenant_id = $1
          AND ($2::uuid IS NULL OR s.location_id = $2::uuid)
          AND ($3::text IS NULL OR s.status = $3::text)
        ORDER BY s.created_at DESC
        LIMIT $4
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(query.location_id)
    .bind(query.status.as_deref())
    .bind(per_page)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let approved_at: Option<DateTime<Utc>> = r.try_get("approved_at").ok().flatten();
            let created_at: Option<DateTime<Utc>> = r.try_get("created_at").ok().flatten();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "opname_number": r.try_get::<String, _>("opname_number").ok(),
                "location_id": r.try_get::<Uuid, _>("location_id").ok(),
                "location_name": r.try_get::<Option<String>, _>("location_name").ok().flatten(),
                "status": r.try_get::<String, _>("status").ok(),
                "counted_by": r.try_get::<Option<String>, _>("counted_by_name").ok().flatten(),
                "approved_by": r.try_get::<Option<String>, _>("approved_by_name").ok().flatten(),
                "approved_at": approved_at.map(|d| d.to_rfc3339()),
                "created_at": created_at.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(
        json!({
            "items": items,
            "pagination": {
                "total": items.len(),
                "per_page": per_page,
                "current_page": 1,
                "last_page": 1,
            },
        }),
        None,
    ))
}

pub async fn show_opname(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(opname_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.opname.review")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;

    let header = sqlx::query(
        r#"
        SELECT s.id, s.opname_number, s.location_id, l.name AS location_name,
               s.status, s.notes, u1.name AS counted_by_name, u2.name AS approved_by_name,
               s.approved_at, s.created_at
        FROM stock_opnames s
        LEFT JOIN inventory_locations l ON l.id = s.location_id AND l.tenant_id = s.tenant_id
        LEFT JOIN users u1 ON u1.id = s.counted_by
        LEFT JOIN users u2 ON u2.id = s.approved_by
        WHERE s.tenant_id = $1 AND s.id = $2
        LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(opname_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Stock opname not found.", "OPNAME_NOT_FOUND"))?;

    let item_rows = sqlx::query(
        r#"
        SELECT oi.id, oi.inventory_item_id, ii.name AS item_name, ii.sku, ii.base_unit,
               oi.system_quantity::FLOAT8 AS system_quantity,
               oi.physical_quantity::FLOAT8 AS physical_quantity,
               oi.difference::FLOAT8 AS difference,
               oi.reason, oi.notes
        FROM stock_opname_items oi
        LEFT JOIN inventory_items ii ON ii.id = oi.inventory_item_id AND ii.tenant_id = oi.tenant_id
        WHERE oi.tenant_id = $1 AND oi.opname_id = $2
        ORDER BY ii.name ASC
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(opname_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let approved_at: Option<DateTime<Utc>> = header.try_get("approved_at").ok().flatten();
    let created_at: Option<DateTime<Utc>> = header.try_get("created_at").ok().flatten();

    let items: Vec<Value> = item_rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "inventory_item_id": r.try_get::<Uuid, _>("inventory_item_id").ok(),
                "item_name": r.try_get::<Option<String>, _>("item_name").ok().flatten(),
                "sku": r.try_get::<Option<String>, _>("sku").ok().flatten(),
                "unit": r.try_get::<Option<String>, _>("base_unit").ok().flatten(),
                "system_quantity": r.try_get::<f64, _>("system_quantity").unwrap_or(0.0),
                "physical_quantity": r.try_get::<f64, _>("physical_quantity").unwrap_or(0.0),
                "difference": r.try_get::<f64, _>("difference").unwrap_or(0.0),
                "reason": r.try_get::<Option<String>, _>("reason").ok().flatten(),
                "notes": r.try_get::<Option<String>, _>("notes").ok().flatten(),
            })
        })
        .collect();

    Ok(ApiResponse::ok(
        json!({
            "id": header.try_get::<Uuid, _>("id")?,
            "opname_number": header.try_get::<String, _>("opname_number")?,
            "location_id": header.try_get::<Uuid, _>("location_id")?,
            "location_name": header.try_get::<Option<String>, _>("location_name")?,
            "status": header.try_get::<String, _>("status")?,
            "notes": header.try_get::<Option<String>, _>("notes")?,
            "counted_by": header.try_get::<Option<String>, _>("counted_by_name")?,
            "approved_by": header.try_get::<Option<String>, _>("approved_by_name")?,
            "approved_at": approved_at.map(|d| d.to_rfc3339()),
            "created_at": created_at.map(|d| d.to_rfc3339()),
            "items": items,
        }),
        None,
    ))
}

pub async fn create_opname(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreateOpnameRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.opname.create")?;

    if payload.items.is_empty() {
        return Err(AppError::validation_field(
            "items",
            "At least one item must be included in the stock opname.",
        ));
    }

    for item in &payload.items {
        if item.physical_quantity < Decimal::ZERO {
            return Err(AppError::validation_field(
                "items",
                "physical_quantity must be >= 0.",
            ));
        }
    }

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;

    let loc_exists: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM inventory_locations WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(payload.location_id)
    .fetch_optional(&mut *tx)
    .await?;

    if loc_exists.is_none() {
        return Err(AppError::not_found(
            "Inventory location not found.",
            "LOCATION_NOT_FOUND",
        ));
    }

    let opname_id = Uuid::now_v7();
    let opname_number = format!(
        "OPN-{}-{}",
        Utc::now().format("%Y%m%d"),
        &opname_id.to_string()[..6].to_uppercase()
    );

    sqlx::query(
        r#"
        INSERT INTO stock_opnames (
            id, tenant_id, opname_number, location_id, status, notes, counted_by, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, 'draft', $5, $6, NOW(), NOW())
        "#,
    )
    .bind(opname_id)
    .bind(ctx.tenant_id)
    .bind(&opname_number)
    .bind(payload.location_id)
    .bind(&payload.notes)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;

    for item in &payload.items {
        let sys_qty: Decimal = sqlx::query_scalar(
            r#"
            SELECT COALESCE(on_hand, 0)
            FROM inventory_item_locations
            WHERE tenant_id = $1 AND inventory_item_id = $2 AND location_id = $3
            LIMIT 1
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(item.inventory_item_id)
        .bind(payload.location_id)
        .fetch_optional(&mut *tx)
        .await?
        .unwrap_or(Decimal::ZERO);

        let diff = item.physical_quantity - sys_qty;
        let reason_truncated = item
            .reason
            .as_deref()
            .map(|r| r.chars().take(100).collect::<String>());

        sqlx::query(
            r#"
            INSERT INTO stock_opname_items (
                id, tenant_id, opname_id, inventory_item_id,
                system_quantity, physical_quantity, difference, reason, notes, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW(), NOW())
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(ctx.tenant_id)
        .bind(opname_id)
        .bind(item.inventory_item_id)
        .bind(sys_qty)
        .bind(item.physical_quantity)
        .bind(diff)
        .bind(reason_truncated)
        .bind(&item.notes)
        .execute(&mut *tx)
        .await?;
    }

    write_audit_log(
        &mut tx,
        Some(ctx.tenant_id),
        Some(auth.user_id),
        "stock_opname_created",
        "stock_opname",
        Some(opname_id),
        None,
        Some(json!({ "opname_number": opname_number, "items_count": payload.items.len() })),
        auth.request_id.as_deref(),
        auth.client_ip.as_deref(),
        auth.user_agent.as_deref(),
    )
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::created(
        json!({
            "id": opname_id,
            "opname_number": opname_number,
            "location_id": payload.location_id,
            "status": "draft",
            "items_count": payload.items.len(),
        }),
        Some("Stock opname session created."),
    ))
}

pub async fn approve_opname(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(opname_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.opname.approve")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;

    let opname_row = sqlx::query(
        r#"
        SELECT id, opname_number, location_id, status
        FROM stock_opnames
        WHERE tenant_id = $1 AND id = $2
        FOR UPDATE
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(opname_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Stock opname not found.", "OPNAME_NOT_FOUND"))?;

    let status: String = opname_row.try_get("status")?;
    if status == "approved" {
        return Err(AppError::bad_request(
            "This stock opname has already been approved.",
            "OPNAME_ALREADY_APPROVED",
        ));
    }

    let opname_number: String = opname_row.try_get("opname_number")?;
    let location_id: Uuid = opname_row.try_get("location_id")?;

    let items = sqlx::query(
        r#"
        SELECT oi.inventory_item_id, oi.physical_quantity, oi.reason, oi.notes
        FROM stock_opname_items oi
        WHERE oi.tenant_id = $1 AND oi.opname_id = $2
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(opname_id)
    .fetch_all(&mut *tx)
    .await?;

    for row in items {
        let item_id: Uuid = row.try_get("inventory_item_id")?;
        let physical_qty: Decimal = row.try_get("physical_quantity")?;
        let reason: Option<String> = row.try_get("reason")?;
        let notes: Option<String> = row.try_get("notes")?;

        let current_on_hand: Decimal = sqlx::query_scalar(
            "SELECT COALESCE(on_hand, 0) FROM inventory_item_locations WHERE tenant_id = $1 AND inventory_item_id = $2 AND location_id = $3 LIMIT 1",
        )
        .bind(ctx.tenant_id)
        .bind(item_id)
        .bind(location_id)
        .fetch_optional(&mut *tx)
        .await?
        .unwrap_or(Decimal::ZERO);

        let delta = physical_qty - current_on_hand;
        if delta != Decimal::ZERO {
            apply_inventory_delta(
                &mut tx,
                ctx.tenant_id,
                item_id,
                location_id,
                delta,
                "stock_opname",
                Some("stock_opname"),
                Some(opname_id),
                reason.as_deref().or(Some("Stock opname approval")),
                notes.as_deref(),
                Some(auth.user_id),
            )
            .await?;
        }
    }

    let approved_at = Utc::now();
    sqlx::query(
        r#"
        UPDATE stock_opnames
        SET status = 'approved', approved_by = $1, approved_at = $2, updated_at = NOW()
        WHERE id = $3
        "#,
    )
    .bind(auth.user_id)
    .bind(approved_at)
    .bind(opname_id)
    .execute(&mut *tx)
    .await?;

    write_audit_log(
        &mut tx,
        Some(ctx.tenant_id),
        Some(auth.user_id),
        "stock_opname_approved",
        "stock_opname",
        Some(opname_id),
        Some(json!({ "status": status })),
        Some(json!({ "status": "approved", "approved_by": auth.user_id, "approved_at": approved_at.to_rfc3339() })),
        auth.request_id.as_deref(),
        auth.client_ip.as_deref(),
        auth.user_agent.as_deref(),
    )
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": opname_id,
            "opname_number": opname_number,
            "status": "approved",
            "approved_by": auth.user_id,
            "approved_at": approved_at.to_rfc3339(),
        }),
        Some("Stock opname approved and stock levels reconciled."),
    ))
}

pub async fn list_transfers(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT t.id, t.transfer_number, t.source_location_id, l1.name AS source_name,
               t.destination_location_id, l2.name AS dest_name, t.status, t.notes, t.created_at
        FROM stock_transfers t
        LEFT JOIN inventory_locations l1 ON l1.id = t.source_location_id AND l1.tenant_id = t.tenant_id
        LEFT JOIN inventory_locations l2 ON l2.id = t.destination_location_id AND l2.tenant_id = t.tenant_id
        WHERE t.tenant_id = $1
        ORDER BY t.created_at DESC
        LIMIT 50
        "#,
    )
    .bind(ctx.tenant_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let created: Option<DateTime<Utc>> = r.try_get("created_at").ok().flatten();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "transfer_number": r.try_get::<String, _>("transfer_number").ok(),
                "source_location_id": r.try_get::<Uuid, _>("source_location_id").ok(),
                "source_location_name": r.try_get::<Option<String>, _>("source_name").ok().flatten(),
                "destination_location_id": r.try_get::<Uuid, _>("destination_location_id").ok(),
                "destination_location_name": r.try_get::<Option<String>, _>("dest_name").ok().flatten(),
                "status": r.try_get::<String, _>("status").ok(),
                "notes": r.try_get::<Option<String>, _>("notes").ok().flatten(),
                "created_at": created.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn create_transfer(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreateTransferRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.transfer.create")?;

    if payload.source_location_id == payload.destination_location_id {
        return Err(AppError::validation_field(
            "destination_location_id",
            "Source and destination locations must differ.",
        ));
    }
    if payload.items.is_empty() {
        return Err(AppError::validation_field(
            "items",
            "At least one item is required.",
        ));
    }

    let id = Uuid::now_v7();
    let num = format!(
        "TRF-{}-{}",
        Utc::now().format("%Y%m%d"),
        &id.to_string()[..6].to_uppercase()
    );

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        r#"
        INSERT INTO stock_transfers (
            id, tenant_id, transfer_number, source_location_id, destination_location_id,
            status, notes, requested_by, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, 'draft', $6, $7, NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(&num)
    .bind(payload.source_location_id)
    .bind(payload.destination_location_id)
    .bind(&payload.notes)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;

    for item in &payload.items {
        sqlx::query(
            r#"
            INSERT INTO stock_transfer_items (id, tenant_id, transfer_id, inventory_item_id, quantity, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, NOW(), NOW())
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(ctx.tenant_id)
        .bind(id)
        .bind(item.inventory_item_id)
        .bind(item.quantity)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    Ok(ApiResponse::created(
        json!({ "id": id, "transfer_number": num, "status": "draft" }),
        Some("Stock transfer created."),
    ))
}

pub async fn show_transfer(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(transfer_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let t = sqlx::query(
        "SELECT id, transfer_number, source_location_id, destination_location_id, status, notes, created_at FROM stock_transfers WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(transfer_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Stock transfer not found.", "TRANSFER_NOT_FOUND"))?;

    let item_rows = sqlx::query(
        r#"
        SELECT ti.id, ti.inventory_item_id, ii.name AS item_name, ii.base_unit, ti.quantity::FLOAT8 AS quantity
        FROM stock_transfer_items ti
        INNER JOIN inventory_items ii ON ii.id = ti.inventory_item_id AND ii.tenant_id = ti.tenant_id
        WHERE ti.tenant_id = $1 AND ti.transfer_id = $2
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(transfer_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let items: Vec<Value> = item_rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "inventory_item_id": r.try_get::<Uuid, _>("inventory_item_id").ok(),
                "item_name": r.try_get::<String, _>("item_name").ok(),
                "unit": r.try_get::<String, _>("base_unit").ok(),
                "quantity": r.try_get::<f64, _>("quantity").unwrap_or(0.0),
            })
        })
        .collect();

    Ok(ApiResponse::ok(
        json!({
            "id": t.try_get::<Uuid, _>("id")?,
            "transfer_number": t.try_get::<String, _>("transfer_number")?,
            "source_location_id": t.try_get::<Uuid, _>("source_location_id")?,
            "destination_location_id": t.try_get::<Uuid, _>("destination_location_id")?,
            "status": t.try_get::<String, _>("status")?,
            "notes": t.try_get::<Option<String>, _>("notes")?,
            "items": items,
        }),
        None,
    ))
}

pub async fn dispatch_transfer(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(transfer_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.transfer.approve")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let t = sqlx::query(
        "SELECT source_location_id, status FROM stock_transfers WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(ctx.tenant_id)
    .bind(transfer_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Transfer not found.", "TRANSFER_NOT_FOUND"))?;

    let status: String = t.try_get("status")?;
    if status != "draft" && status != "pending" {
        return Err(AppError::bad_request(
            "Transfer already dispatched.",
            "INVALID_STATUS",
        ));
    }
    let source_id: Uuid = t.try_get("source_location_id")?;

    let items = sqlx::query(
        "SELECT inventory_item_id, quantity FROM stock_transfer_items WHERE tenant_id = $1 AND transfer_id = $2",
    )
    .bind(ctx.tenant_id)
    .bind(transfer_id)
    .fetch_all(&mut *tx)
    .await?;

    for row in items {
        let item_id: Uuid = row.try_get("inventory_item_id")?;
        let qty: Decimal = row.try_get("quantity")?;
        apply_inventory_delta(
            &mut tx,
            ctx.tenant_id,
            item_id,
            source_id,
            -qty,
            "transfer_out",
            Some("stock_transfer"),
            Some(transfer_id),
            Some("Transfer dispatch"),
            None,
            Some(auth.user_id),
        )
        .await?;
    }

    sqlx::query(
        "UPDATE stock_transfers SET status = 'in_transit', approved_by = $1, dispatched_at = NOW(), updated_at = NOW() WHERE id = $2",
    )
    .bind(auth.user_id)
    .bind(transfer_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "id": transfer_id, "status": "in_transit" }),
        Some("Stock transfer dispatched."),
    ))
}

pub async fn receive_transfer(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(transfer_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("inventory.transfer.receive")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let t = sqlx::query(
        "SELECT destination_location_id, status FROM stock_transfers WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(ctx.tenant_id)
    .bind(transfer_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Transfer not found.", "TRANSFER_NOT_FOUND"))?;

    let status: String = t.try_get("status")?;
    if status != "in_transit" {
        return Err(AppError::bad_request(
            "Transfer must be in_transit before receiving.",
            "INVALID_STATUS",
        ));
    }
    let dest_id: Uuid = t.try_get("destination_location_id")?;

    let items = sqlx::query(
        "SELECT inventory_item_id, quantity FROM stock_transfer_items WHERE tenant_id = $1 AND transfer_id = $2",
    )
    .bind(ctx.tenant_id)
    .bind(transfer_id)
    .fetch_all(&mut *tx)
    .await?;

    for row in items {
        let item_id: Uuid = row.try_get("inventory_item_id")?;
        let qty: Decimal = row.try_get("quantity")?;
        apply_inventory_delta(
            &mut tx,
            ctx.tenant_id,
            item_id,
            dest_id,
            qty,
            "transfer_in",
            Some("stock_transfer"),
            Some(transfer_id),
            Some("Transfer receipt"),
            None,
            Some(auth.user_id),
        )
        .await?;
    }

    sqlx::query(
        "UPDATE stock_transfers SET status = 'received', received_by = $1, received_at = NOW(), updated_at = NOW() WHERE id = $2",
    )
    .bind(auth.user_id)
    .bind(transfer_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "id": transfer_id, "status": "received" }),
        Some("Stock transfer received."),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_available_stock_delta_prevents_overselling_last_unit() {
        // Remaining = 1, Requesting -1 -> allowed, leaves 0
        let ok = validate_available_stock_delta(
            Decimal::from(1),
            Decimal::ZERO,
            Decimal::from(-1),
            false,
        );
        assert_eq!(ok.expect("1 unit left"), Decimal::ZERO);

        // Concurrent 2nd request sees on_hand=0 after FOR UPDATE -> 409 conflict
        let err =
            validate_available_stock_delta(Decimal::ZERO, Decimal::ZERO, Decimal::from(-1), false)
                .expect_err("must reject 2nd buyer when stock is 0");
        assert!(matches!(
            err,
            AppError::Conflict {
                code: "INSUFFICIENT_STOCK",
                ..
            }
        ));

        // Reserved qty reduces sellable availability (on_hand 2, reserved 2 -> cannot take 1)
        let reserved_err = validate_available_stock_delta(
            Decimal::from(2),
            Decimal::from(2),
            Decimal::from(-1),
            false,
        )
        .expect_err("must respect reserved qty");
        assert!(matches!(
            reserved_err,
            AppError::Conflict {
                code: "INSUFFICIENT_STOCK",
                ..
            }
        ));
    }
}
