use crate::{
    db::{begin_tenant_tx, write_audit_log},
    error::AppError,
    middleware_auth::{AuthUserContext, TenantContext},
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
use sqlx::Row;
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
    pub per_page: Option<i64>,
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
        return Err(AppError::validation_field("name", "Location name is required."));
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
    let search_pattern = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT i.id, i.tenant_id, i.product_variant_id, i.sku, i.name,
               i.item_type, i.base_unit, i.status, i.allow_negative_stock,
               COALESCE((SELECT SUM(il.on_hand)::FLOAT8 FROM inventory_item_locations il WHERE il.tenant_id = i.tenant_id AND il.inventory_item_id = i.id), 0) AS total_on_hand,
               COALESCE((SELECT SUM(il.reserved)::FLOAT8 FROM inventory_item_locations il WHERE il.tenant_id = i.tenant_id AND il.inventory_item_id = i.id), 0) AS total_reserved
        FROM inventory_items i
        WHERE i.tenant_id = $1
          AND ($2::text IS NULL OR LOWER(i.name) LIKE $2::text OR LOWER(COALESCE(i.sku, '')) LIKE $2::text)
        ORDER BY i.name ASC
        LIMIT $3
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(&search_pattern)
    .bind(limit)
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
            "status": row.try_get::<String, _>("status")?,
            "allow_negative_stock": row.try_get::<bool, _>("allow_negative_stock")?,
            "total_on_hand": total_on_hand,
            "total_reserved": total_reserved,
            "total_available": total_on_hand - total_reserved,
            "location_balance": loc_balance,
        }));
    }
    tx.commit().await?;

    Ok(ApiResponse::success_with_meta(
        items,
        json!({ "current_page": 1, "last_page": 1, "per_page": limit }),
        None,
        StatusCode::OK,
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
        SELECT oi.inventory_item_id, oi.physical_quantity, oi.reason, oi.notes, ii.base_unit
        FROM stock_opname_items oi
        INNER JOIN inventory_items ii ON ii.id = oi.inventory_item_id AND ii.tenant_id = oi.tenant_id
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
        let unit: String = row.try_get("base_unit")?;
        let reason: Option<String> = row.try_get("reason")?;
        let notes: Option<String> = row.try_get("notes")?;

        let existing_bal = sqlx::query(
            r#"
            SELECT id, on_hand
            FROM inventory_item_locations
            WHERE tenant_id = $1 AND inventory_item_id = $2 AND location_id = $3
            FOR UPDATE
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(item_id)
        .bind(location_id)
        .fetch_optional(&mut *tx)
        .await?;

        let before_on_hand = if let Some(ref b) = existing_bal {
            b.try_get::<Decimal, _>("on_hand")?
        } else {
            Decimal::ZERO
        };

        if let Some(ref b) = existing_bal {
            let bal_id: Uuid = b.try_get("id")?;
            sqlx::query(
                "UPDATE inventory_item_locations SET on_hand = $1, updated_at = NOW() WHERE id = $2",
            )
            .bind(physical_qty)
            .bind(bal_id)
            .execute(&mut *tx)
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
            .bind(ctx.tenant_id)
            .bind(item_id)
            .bind(location_id)
            .bind(physical_qty)
            .execute(&mut *tx)
            .await?;
        }

        let delta = physical_qty - before_on_hand;
        if delta != Decimal::ZERO {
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
                VALUES ($1, $2, $3, $4, $5, 'stock_opname', $6, $7, $8, $9, 'stock_opname', $10, $11, $12, NOW(), $13, NOW())
                "#,
            )
            .bind(mov_id)
            .bind(ctx.tenant_id)
            .bind(&mov_number)
            .bind(item_id)
            .bind(location_id)
            .bind(delta)
            .bind(&unit)
            .bind(before_on_hand)
            .bind(physical_qty)
            .bind(opname_id)
            .bind(reason.as_deref().unwrap_or("Stock opname approval"))
            .bind(notes)
            .bind(auth.user_id)
            .execute(&mut *tx)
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
