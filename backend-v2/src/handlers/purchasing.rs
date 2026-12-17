use crate::{
    db::begin_tenant_tx,
    error::AppError,
    handlers::inventory::apply_inventory_delta,
    middleware_auth::{AuthUserContext, TenantContext},
    response::ApiResponse,
    AppState,
};
use axum::{
    extract::{Path, State},
    http::HeaderMap,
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
pub struct UpsertSupplierRequest {
    pub code: Option<String>,
    pub name: String,
    pub contact_name: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub payment_terms_days: Option<i32>,
    pub notes: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePurchaseOrderRequest {
    pub supplier_id: Uuid,
    pub destination_location_id: Uuid,
    pub expected_at: Option<DateTime<Utc>>,
    pub notes: Option<String>,
    pub items: Vec<PoItemInput>,
}

#[derive(Debug, Deserialize)]
pub struct PoItemInput {
    pub inventory_item_id: Uuid,
    pub ordered_quantity: Decimal,
    pub unit_cost_minor: i64,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePurchaseReceiptRequest {
    pub purchase_order_id: Uuid,
    pub destination_location_id: Option<Uuid>,
    pub notes: Option<String>,
    pub items: Vec<ReceiptItemInput>,
}

#[derive(Debug, Deserialize)]
pub struct ReceiptItemInput {
    pub purchase_order_item_id: Uuid,
    pub inventory_item_id: Uuid,
    pub quantity: Decimal,
    pub unit_cost_minor: i64,
    pub notes: Option<String>,
}

pub async fn list_suppliers(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("purchasing.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT id, code, name, contact_name, phone, email, address, payment_terms_days, notes, status
        FROM suppliers
        WHERE tenant_id = $1 AND deleted_at IS NULL
        ORDER BY name ASC
        "#,
    )
    .bind(ctx.tenant_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "code": r.try_get::<String, _>("code").ok(),
                "name": r.try_get::<String, _>("name").ok(),
                "contact_name": r.try_get::<Option<String>, _>("contact_name").ok().flatten(),
                "phone": r.try_get::<Option<String>, _>("phone").ok().flatten(),
                "email": r.try_get::<Option<String>, _>("email").ok().flatten(),
                "address": r.try_get::<Option<String>, _>("address").ok().flatten(),
                "payment_terms_days": r.try_get::<Option<i32>, _>("payment_terms_days").ok().flatten(),
                "notes": r.try_get::<Option<String>, _>("notes").ok().flatten(),
                "status": r.try_get::<String, _>("status").ok(),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn create_supplier(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<UpsertSupplierRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("purchasing.supplier.manage")?;

    let id = Uuid::now_v7();
    let code = payload
        .code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("SUP-{}", &id.to_string()[..6].to_uppercase()));
    let status = payload.status.as_deref().unwrap_or("active");

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        r#"
        INSERT INTO suppliers (
            id, tenant_id, code, name, contact_name, phone, email, address, payment_terms_days, notes, status, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(&code)
    .bind(payload.name.trim())
    .bind(&payload.contact_name)
    .bind(&payload.phone)
    .bind(&payload.email)
    .bind(&payload.address)
    .bind(payload.payment_terms_days)
    .bind(&payload.notes)
    .bind(status)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::created(
        json!({ "id": id, "code": code, "name": payload.name.trim(), "status": status }),
        Some("Supplier created."),
    ))
}

pub async fn show_supplier(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(supplier_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("purchasing.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let r = sqlx::query(
        "SELECT id, code, name, contact_name, phone, email, address, payment_terms_days, notes, status FROM suppliers WHERE tenant_id = $1 AND id = $2 AND deleted_at IS NULL LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(supplier_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Supplier not found.", "SUPPLIER_NOT_FOUND"))?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "code": r.try_get::<String, _>("code")?,
            "name": r.try_get::<String, _>("name")?,
            "contact_name": r.try_get::<Option<String>, _>("contact_name")?,
            "phone": r.try_get::<Option<String>, _>("phone")?,
            "email": r.try_get::<Option<String>, _>("email")?,
            "address": r.try_get::<Option<String>, _>("address")?,
            "payment_terms_days": r.try_get::<Option<i32>, _>("payment_terms_days")?,
            "notes": r.try_get::<Option<String>, _>("notes")?,
            "status": r.try_get::<String, _>("status")?,
        }),
        None,
    ))
}

pub async fn update_supplier(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(supplier_id): Path<Uuid>,
    Json(payload): Json<UpsertSupplierRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("purchasing.supplier.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        r#"
        UPDATE suppliers SET
            name = $1,
            contact_name = COALESCE($2, contact_name),
            phone = COALESCE($3, phone),
            email = COALESCE($4, email),
            address = COALESCE($5, address),
            payment_terms_days = COALESCE($6, payment_terms_days),
            notes = COALESCE($7, notes),
            status = COALESCE($8, status),
            updated_at = NOW()
        WHERE tenant_id = $9 AND id = $10 AND deleted_at IS NULL
        "#,
    )
    .bind(payload.name.trim())
    .bind(&payload.contact_name)
    .bind(&payload.phone)
    .bind(&payload.email)
    .bind(&payload.address)
    .bind(payload.payment_terms_days)
    .bind(&payload.notes)
    .bind(payload.status.as_deref())
    .bind(ctx.tenant_id)
    .bind(supplier_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    show_supplier(State(state), headers, auth, Path(supplier_id)).await
}

pub async fn smart_reorder(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("purchasing.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT il.inventory_item_id, ii.name AS item_name, ii.sku, ii.base_unit,
               il.location_id, l.name AS location_name,
               il.on_hand::FLOAT8 AS on_hand, il.reserved::FLOAT8 AS reserved,
               (il.on_hand - il.reserved)::FLOAT8 AS available,
               il.reorder_level::FLOAT8 AS reorder_level
        FROM inventory_item_locations il
        INNER JOIN inventory_items ii ON ii.id = il.inventory_item_id AND ii.tenant_id = il.tenant_id
        INNER JOIN inventory_locations l ON l.id = il.location_id AND l.tenant_id = il.tenant_id
        WHERE il.tenant_id = $1 AND il.reorder_level > 0 AND (il.on_hand - il.reserved) <= il.reorder_level
        ORDER BY (il.on_hand - il.reserved) ASC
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
            let available: f64 = r.try_get("available").unwrap_or(0.0);
            let reorder: f64 = r.try_get("reorder_level").unwrap_or(0.0);
            let suggested = ((reorder * 2.0) - available).max(1.0);
            json!({
                "inventory_item_id": r.try_get::<Uuid, _>("inventory_item_id").ok(),
                "item_name": r.try_get::<String, _>("item_name").ok(),
                "sku": r.try_get::<Option<String>, _>("sku").ok().flatten(),
                "base_unit": r.try_get::<String, _>("base_unit").ok(),
                "location_id": r.try_get::<Uuid, _>("location_id").ok(),
                "location_name": r.try_get::<String, _>("location_name").ok(),
                "available": available,
                "reorder_level": reorder,
                "suggested_quantity": suggested,
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn list_orders(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("purchasing.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT po.id, po.reference_number, po.supplier_id, s.name AS supplier_name,
               po.destination_location_id, l.name AS location_name, po.status, po.ordered_at, po.expected_at,
               COALESCE((SELECT SUM((poi.ordered_quantity * poi.unit_cost_minor))::BIGINT FROM purchase_order_items poi WHERE poi.tenant_id = po.tenant_id AND poi.purchase_order_id = po.id), 0) AS total_amount_minor
        FROM purchase_orders po
        LEFT JOIN suppliers s ON s.id = po.supplier_id AND s.tenant_id = po.tenant_id
        LEFT JOIN inventory_locations l ON l.id = po.destination_location_id AND l.tenant_id = po.tenant_id
        WHERE po.tenant_id = $1
        ORDER BY po.ordered_at DESC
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
            let ordered: Option<DateTime<Utc>> = r.try_get("ordered_at").ok().flatten();
            let expected: Option<DateTime<Utc>> = r.try_get("expected_at").ok().flatten();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "reference_number": r.try_get::<String, _>("reference_number").ok(),
                "supplier_id": r.try_get::<Uuid, _>("supplier_id").ok(),
                "supplier_name": r.try_get::<Option<String>, _>("supplier_name").ok().flatten(),
                "destination_location_id": r.try_get::<Uuid, _>("destination_location_id").ok(),
                "destination_location_name": r.try_get::<Option<String>, _>("location_name").ok().flatten(),
                "status": r.try_get::<String, _>("status").ok(),
                "total_amount_minor": r.try_get::<i64, _>("total_amount_minor").unwrap_or(0),
                "ordered_at": ordered.map(|d| d.to_rfc3339()),
                "expected_at": expected.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn create_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreatePurchaseOrderRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("purchasing.create")?;

    if payload.items.is_empty() {
        return Err(AppError::validation_field(
            "items",
            "At least one item is required.",
        ));
    }

    let id = Uuid::now_v7();
    let ref_num = format!(
        "PO-{}-{}",
        Utc::now().format("%Y%m%d"),
        &id.to_string()[..6].to_uppercase()
    );

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        r#"
        INSERT INTO purchase_orders (
            id, tenant_id, supplier_id, destination_location_id, reference_number, status,
            ordered_at, expected_at, notes, created_by, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, 'draft', NOW(), $6, $7, $8, NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(payload.supplier_id)
    .bind(payload.destination_location_id)
    .bind(&ref_num)
    .bind(payload.expected_at)
    .bind(&payload.notes)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;

    for item in &payload.items {
        sqlx::query(
            r#"
            INSERT INTO purchase_order_items (
                id, tenant_id, purchase_order_id, inventory_item_id, ordered_quantity, unit_cost_minor, received_quantity, notes, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, 0, $7, NOW(), NOW())
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(ctx.tenant_id)
        .bind(id)
        .bind(item.inventory_item_id)
        .bind(item.ordered_quantity)
        .bind(item.unit_cost_minor.max(0))
        .bind(&item.notes)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    Ok(ApiResponse::created(
        json!({ "id": id, "reference_number": ref_num, "status": "draft" }),
        Some("Purchase order created."),
    ))
}

pub async fn show_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(order_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("purchasing.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let po = sqlx::query(
        r#"
        SELECT po.id, po.reference_number, po.supplier_id, s.name AS supplier_name,
               po.destination_location_id, l.name AS location_name, po.status, po.ordered_at, po.notes
        FROM purchase_orders po
        LEFT JOIN suppliers s ON s.id = po.supplier_id AND s.tenant_id = po.tenant_id
        LEFT JOIN inventory_locations l ON l.id = po.destination_location_id AND l.tenant_id = po.tenant_id
        WHERE po.tenant_id = $1 AND po.id = $2
        LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(order_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Purchase order not found.", "PO_NOT_FOUND"))?;

    let item_rows = sqlx::query(
        r#"
        SELECT poi.id, poi.inventory_item_id, ii.name AS item_name, ii.base_unit,
               poi.ordered_quantity::FLOAT8 AS ordered_quantity,
               poi.received_quantity::FLOAT8 AS received_quantity,
               poi.unit_cost_minor
        FROM purchase_order_items poi
        INNER JOIN inventory_items ii ON ii.id = poi.inventory_item_id AND ii.tenant_id = poi.tenant_id
        WHERE poi.tenant_id = $1 AND poi.purchase_order_id = $2
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(order_id)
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
                "ordered_quantity": r.try_get::<f64, _>("ordered_quantity").unwrap_or(0.0),
                "received_quantity": r.try_get::<f64, _>("received_quantity").unwrap_or(0.0),
                "unit_cost_minor": r.try_get::<i64, _>("unit_cost_minor").unwrap_or(0),
            })
        })
        .collect();

    Ok(ApiResponse::ok(
        json!({
            "id": po.try_get::<Uuid, _>("id")?,
            "reference_number": po.try_get::<String, _>("reference_number")?,
            "supplier_id": po.try_get::<Uuid, _>("supplier_id")?,
            "supplier_name": po.try_get::<Option<String>, _>("supplier_name")?,
            "destination_location_id": po.try_get::<Uuid, _>("destination_location_id")?,
            "destination_location_name": po.try_get::<Option<String>, _>("location_name")?,
            "status": po.try_get::<String, _>("status")?,
            "notes": po.try_get::<Option<String>, _>("notes")?,
            "items": items,
        }),
        None,
    ))
}

async fn transition_order_status(
    state: AppState,
    headers: HeaderMap,
    auth: AuthUserContext,
    order_id: Uuid,
    perm: &str,
    new_status: &str,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission(perm)?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        r#"
        UPDATE purchase_orders
        SET status = $1,
            approved_by = CASE WHEN $1 = 'approved' THEN $2 ELSE approved_by END,
            approved_at = CASE WHEN $1 = 'approved' THEN NOW() ELSE approved_at END,
            updated_at = NOW()
        WHERE tenant_id = $3 AND id = $4
        "#,
    )
    .bind(new_status)
    .bind(auth.user_id)
    .bind(ctx.tenant_id)
    .bind(order_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "id": order_id, "status": new_status }),
        Some(&format!("Purchase order {new_status}.")),
    ))
}

pub async fn submit_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(order_id): Path<Uuid>,
) -> Result<Response, AppError> {
    transition_order_status(
        state,
        headers,
        auth,
        order_id,
        "purchasing.submit",
        "submitted",
    )
    .await
}

pub async fn approve_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(order_id): Path<Uuid>,
) -> Result<Response, AppError> {
    transition_order_status(
        state,
        headers,
        auth,
        order_id,
        "purchasing.approve",
        "approved",
    )
    .await
}

pub async fn cancel_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(order_id): Path<Uuid>,
) -> Result<Response, AppError> {
    transition_order_status(
        state,
        headers,
        auth,
        order_id,
        "purchasing.cancel",
        "cancelled",
    )
    .await
}

pub async fn list_receipts(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("purchasing.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        "SELECT id, purchase_order_id, destination_location_id, reference_number, status, received_at, notes FROM purchase_receipts WHERE tenant_id = $1 ORDER BY received_at DESC LIMIT 50",
    )
    .bind(ctx.tenant_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let received: Option<DateTime<Utc>> = r.try_get("received_at").ok().flatten();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "purchase_order_id": r.try_get::<Uuid, _>("purchase_order_id").ok(),
                "destination_location_id": r.try_get::<Uuid, _>("destination_location_id").ok(),
                "reference_number": r.try_get::<String, _>("reference_number").ok(),
                "status": r.try_get::<String, _>("status").ok(),
                "received_at": received.map(|d| d.to_rfc3339()),
                "notes": r.try_get::<Option<String>, _>("notes").ok().flatten(),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn create_receipt(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreatePurchaseReceiptRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("purchasing.receive")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let po_dest: Uuid = sqlx::query_scalar(
        "SELECT destination_location_id FROM purchase_orders WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(payload.purchase_order_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Purchase order not found.", "PO_NOT_FOUND"))?;

    let dest_loc = payload.destination_location_id.unwrap_or(po_dest);
    let receipt_id = Uuid::now_v7();
    let ref_num = format!(
        "GRN-{}-{}",
        Utc::now().format("%Y%m%d"),
        &receipt_id.to_string()[..6].to_uppercase()
    );

    sqlx::query(
        r#"
        INSERT INTO purchase_receipts (
            id, tenant_id, purchase_order_id, destination_location_id, reference_number, status, received_at, received_by, notes, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, 'draft', NOW(), $6, $7, NOW(), NOW())
        "#,
    )
    .bind(receipt_id)
    .bind(ctx.tenant_id)
    .bind(payload.purchase_order_id)
    .bind(dest_loc)
    .bind(&ref_num)
    .bind(auth.user_id)
    .bind(&payload.notes)
    .execute(&mut *tx)
    .await?;

    for item in &payload.items {
        sqlx::query(
            r#"
            INSERT INTO purchase_receipt_items (
                id, tenant_id, purchase_receipt_id, purchase_order_item_id, inventory_item_id, quantity, unit_cost_minor, notes, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW(), NOW())
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(ctx.tenant_id)
        .bind(receipt_id)
        .bind(item.purchase_order_item_id)
        .bind(item.inventory_item_id)
        .bind(item.quantity)
        .bind(item.unit_cost_minor.max(0))
        .bind(&item.notes)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    Ok(ApiResponse::created(
        json!({ "id": receipt_id, "reference_number": ref_num, "status": "draft" }),
        Some("Purchase receipt created."),
    ))
}

pub async fn show_receipt(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(receipt_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("purchasing.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let r = sqlx::query(
        "SELECT id, purchase_order_id, destination_location_id, reference_number, status, received_at, notes FROM purchase_receipts WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(receipt_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Receipt not found.", "RECEIPT_NOT_FOUND"))?;

    let item_rows = sqlx::query(
        r#"
        SELECT pri.id, pri.inventory_item_id, ii.name AS item_name, pri.quantity::FLOAT8 AS quantity, pri.unit_cost_minor
        FROM purchase_receipt_items pri
        INNER JOIN inventory_items ii ON ii.id = pri.inventory_item_id AND ii.tenant_id = pri.tenant_id
        WHERE pri.tenant_id = $1 AND pri.purchase_receipt_id = $2
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(receipt_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let items: Vec<Value> = item_rows
        .into_iter()
        .map(|ir| {
            json!({
                "id": ir.try_get::<Uuid, _>("id").ok(),
                "inventory_item_id": ir.try_get::<Uuid, _>("inventory_item_id").ok(),
                "item_name": ir.try_get::<String, _>("item_name").ok(),
                "quantity": ir.try_get::<f64, _>("quantity").unwrap_or(0.0),
                "unit_cost_minor": ir.try_get::<i64, _>("unit_cost_minor").unwrap_or(0),
            })
        })
        .collect();

    Ok(ApiResponse::ok(
        json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "purchase_order_id": r.try_get::<Uuid, _>("purchase_order_id")?,
            "destination_location_id": r.try_get::<Uuid, _>("destination_location_id")?,
            "reference_number": r.try_get::<String, _>("reference_number")?,
            "status": r.try_get::<String, _>("status")?,
            "notes": r.try_get::<Option<String>, _>("notes")?,
            "items": items,
        }),
        None,
    ))
}

pub async fn post_receipt(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(receipt_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("purchasing.receive")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let r = sqlx::query(
        "SELECT purchase_order_id, destination_location_id, reference_number, status FROM purchase_receipts WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(ctx.tenant_id)
    .bind(receipt_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Receipt not found.", "RECEIPT_NOT_FOUND"))?;

    let status: String = r.try_get("status")?;
    if status != "draft" {
        return Err(AppError::bad_request(
            "Receipt already processed.",
            "INVALID_STATUS",
        ));
    }
    let po_id: Uuid = r.try_get("purchase_order_id")?;
    let dest_loc: Uuid = r.try_get("destination_location_id")?;
    let ref_num: String = r.try_get("reference_number")?;

    let items = sqlx::query(
        "SELECT purchase_order_item_id, inventory_item_id, quantity, unit_cost_minor FROM purchase_receipt_items WHERE tenant_id = $1 AND purchase_receipt_id = $2",
    )
    .bind(ctx.tenant_id)
    .bind(receipt_id)
    .fetch_all(&mut *tx)
    .await?;

    for row in items {
        let po_item_id: Uuid = row.try_get("purchase_order_item_id")?;
        let item_id: Uuid = row.try_get("inventory_item_id")?;
        let qty: Decimal = row.try_get("quantity")?;
        let cost: i64 = row.try_get("unit_cost_minor")?;

        let (mov_id, _, _) = apply_inventory_delta(
            &mut tx,
            ctx.tenant_id,
            item_id,
            dest_loc,
            qty,
            "adjustment_in",
            Some("purchase_receipt"),
            Some(receipt_id),
            Some("Goods receipt posted"),
            Some(&ref_num),
            Some(auth.user_id),
        )
        .await?;

        sqlx::query(
            "UPDATE purchase_order_items SET received_quantity = received_quantity + $1, updated_at = NOW() WHERE tenant_id = $2 AND id = $3",
        )
        .bind(qty)
        .bind(ctx.tenant_id)
        .bind(po_item_id)
        .execute(&mut *tx)
        .await?;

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
        .bind(item_id)
        .bind(dest_loc)
        .bind(cost)
        .bind(mov_id)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query("UPDATE purchase_receipts SET status = 'posted', updated_at = NOW() WHERE id = $1")
        .bind(receipt_id)
        .execute(&mut *tx)
        .await?;

    let unfulfilled: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM purchase_order_items WHERE tenant_id = $1 AND purchase_order_id = $2 AND received_quantity < ordered_quantity",
    )
    .bind(ctx.tenant_id)
    .bind(po_id)
    .fetch_one(&mut *tx)
    .await?;

    let po_status = if unfulfilled == 0 {
        "received"
    } else {
        "partially_received"
    };
    sqlx::query("UPDATE purchase_orders SET status = $1, updated_at = NOW() WHERE id = $2")
        .bind(po_status)
        .bind(po_id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(ApiResponse::ok(
        json!({ "id": receipt_id, "status": "posted", "purchase_order_status": po_status }),
        Some("Purchase receipt posted and inventory updated."),
    ))
}

pub async fn cancel_receipt(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(receipt_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("purchasing.cancel")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query("UPDATE purchase_receipts SET status = 'cancelled', updated_at = NOW() WHERE tenant_id = $1 AND id = $2 AND status = 'draft'")
        .bind(ctx.tenant_id)
        .bind(receipt_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "id": receipt_id, "status": "cancelled" }),
        Some("Receipt cancelled."),
    ))
}
