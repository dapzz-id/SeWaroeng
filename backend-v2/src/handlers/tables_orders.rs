use crate::{
    db::{begin_platform_tx, begin_tenant_tx, ensure_default_accounts, write_audit_log},
    error::AppError,
    handlers::{
        inventory::apply_inventory_delta,
        payments::{
            ensure_sale_receipt_and_journal_if_paid, evaluate_qris_order_verification,
            PaidSaleJournalContext, QrisVerificationOrderInput, QRIS_REVIEW_MESSAGE,
        },
        platform::{convert_qris_via_node_or_fallback, render_qr_png_via_service},
    },
    middleware_auth::{AuthUserContext, TenantContext},
    queue::enqueue_job_tx,
    response::ApiResponse,
    security::{generate_opaque_secret, sha256_hex},
    AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct TableListQuery {
    pub outlet_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct SaveFloorPlanRequest {
    pub outlet_id: Option<Uuid>,
    pub floor_plan: Option<Value>,
    pub tables: Option<Vec<Value>>,
    pub layout: Option<Value>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTableRequest {
    pub outlet_id: Uuid,
    pub code: Option<String>,
    pub name: String,
    pub capacity: Option<i32>,
    pub is_active: Option<bool>,
    pub metadata: Option<Value>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateTableRequest {
    pub code: Option<String>,
    pub name: Option<String>,
    pub capacity: Option<i32>,
    pub status: Option<String>,
    pub is_active: Option<bool>,
    pub metadata: Option<Value>,
}

#[derive(Debug, Deserialize)]
pub struct CheckInTableRequest {
    pub guest_count: Option<i32>,
    pub booking_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct CreateBookingRequest {
    pub outlet_id: Uuid,
    pub table_id: Option<Uuid>,
    pub customer_id: Option<Uuid>,
    pub customer_name: Option<String>,
    pub customer_contact: Option<String>,
    pub party_size: Option<i32>,
    pub starts_at: DateTime<Utc>,
    pub ends_at: Option<DateTime<Utc>>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateBookingRequest {
    pub table_id: Option<Uuid>,
    pub party_size: Option<i32>,
    pub starts_at: Option<DateTime<Utc>>,
    pub ends_at: Option<DateTime<Utc>>,
    pub status: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct BookingListQuery {
    pub outlet_id: Option<Uuid>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct OrderListQuery {
    pub outlet_id: Option<Uuid>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateOrderStatusRequest {
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct ConvertOrderToSaleRequest {
    pub outlet_id: Option<Uuid>,
    pub order_id: Option<Uuid>,
    pub order_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTableSessionRequest {
    pub outlet_id: Uuid,
    pub table_id: Uuid,
    pub booking_id: Option<Uuid>,
    pub guest_count: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct PublicSubmitOrderRequest {
    pub customer_name: Option<String>,
    pub customer_contact: Option<String>,
    pub customer_notes: Option<String>,
    pub idempotency_key: Option<String>,
    pub payment_method: Option<String>,
    pub items: Vec<PublicOrderItemInput>,
}

#[derive(Debug, Deserialize)]
pub struct CompletePickupRequest {
    pub cash_received_minor: Option<i64>,
    pub notes: Option<String>,
}

pub fn normalize_pickup_code(raw: &str) -> String {
    let trimmed = raw.trim().to_uppercase();
    trimmed
        .strip_prefix("SWG-PICKUP:")
        .unwrap_or(&trimmed)
        .trim()
        .to_string()
}

pub fn validate_customer_payment_method(raw: Option<&str>) -> Result<&'static str, AppError> {
    match raw.map(str::trim).unwrap_or("cod").to_lowercase().as_str() {
        "" | "cod" => Ok("cod"),
        "qris" => Ok("qris"),
        _ => Err(AppError::validation_field(
            "payment_method",
            "Metode pembayaran pelanggan hanya mendukung QRIS atau COD.",
        )),
    }
}

#[derive(Debug, Deserialize)]
pub struct PublicOrderItemInput {
    pub product_variant_id: Uuid,
    pub quantity: i32,
    pub notes: Option<String>,
    pub selected_modifiers: Option<Value>,
}

fn escape_html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

async fn resolve_public_table_by_token(
    state: &AppState,
    raw_token: &str,
) -> Result<(Uuid, Uuid, Uuid, String, String, String, String), AppError> {
    let token_hash = sha256_hex(raw_token);
    let mut tx = begin_platform_tx(&state.pool).await?;
    let row = sqlx::query(
        r#"
        SELECT t.id, t.tenant_id, t.outlet_id, t.code, t.name, t.status,
               t.is_active AS table_active,
               o.is_active AS outlet_active,
               tn.is_active AS tenant_active,
               tn.status AS tenant_status,
               o.name AS outlet_name, tn.name AS tenant_name
        FROM tables t
        INNER JOIN outlets o ON o.id = t.outlet_id AND o.tenant_id = t.tenant_id
        INNER JOIN tenants tn ON tn.id = t.tenant_id
        WHERE t.qr_token_hash = $1
        LIMIT 1
        "#,
    )
    .bind(&token_hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found("QR table link is invalid or expired.", "QR_TOKEN_INVALID")
    })?;
    tx.commit().await?;

    let table_active: bool = row.try_get("table_active")?;
    let outlet_active: bool = row.try_get("outlet_active")?;
    let tenant_active: bool = row.try_get("tenant_active")?;
    let tenant_status: String = row.try_get("tenant_status")?;
    if !table_active || !outlet_active || !tenant_active || tenant_status != "active" {
        return Err(AppError::not_found(
            "QR table link is invalid or expired.",
            "QR_TOKEN_INVALID",
        ));
    }

    Ok((
        row.try_get("id")?,
        row.try_get("tenant_id")?,
        row.try_get("outlet_id")?,
        row.try_get("code")?,
        row.try_get("name")?,
        row.try_get("outlet_name")?,
        row.try_get("tenant_name")?,
    ))
}

async fn open_table_session_inner(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: Uuid,
    outlet_id: Uuid,
    table_id: Uuid,
    booking_id: Option<Uuid>,
    guest_count: i32,
    opened_by: Option<Uuid>,
) -> Result<(Uuid, String), AppError> {
    if let Some(existing) = sqlx::query(
        "SELECT id, session_code FROM table_sessions WHERE tenant_id = $1 AND table_id = $2 AND status = 'active' LIMIT 1",
    )
    .bind(tenant_id)
    .bind(table_id)
    .fetch_optional(&mut **tx)
    .await?
    {
        return Ok((
            existing.try_get("id")?,
            existing.try_get("session_code")?,
        ));
    }

    let session_id = Uuid::now_v7();
    let code = format!("SES-{}", &session_id.to_string()[..8].to_uppercase());
    sqlx::query(
        r#"
        INSERT INTO table_sessions (
            id, tenant_id, outlet_id, table_id, booking_id, session_code,
            status, guest_count, opened_by_user_id, started_at, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, 'active', $7, $8, NOW(), NOW(), NOW())
        "#,
    )
    .bind(session_id)
    .bind(tenant_id)
    .bind(outlet_id)
    .bind(table_id)
    .bind(booking_id)
    .bind(&code)
    .bind(guest_count.max(1))
    .bind(opened_by)
    .execute(&mut **tx)
    .await?;

    sqlx::query("UPDATE tables SET status = 'occupied', updated_at = NOW() WHERE tenant_id = $1 AND id = $2")
        .bind(tenant_id)
        .bind(table_id)
        .execute(&mut **tx)
        .await?;

    Ok((session_id, code))
}

pub async fn get_floor_plan(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<TableListQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("table.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let resolved_outlet_id: Option<Uuid> = match query.outlet_id {
        Some(oid) => Some(oid),
        None => {
            sqlx::query_scalar("SELECT id FROM outlets WHERE tenant_id = $1 AND status = 'active' ORDER BY created_at ASC LIMIT 1")
                .bind(ctx.tenant_id)
                .fetch_optional(&mut *tx)
                .await?
        }
    };

    let mut floor_plan = json!({
        "canvas_width": 960,
        "canvas_height": 640,
        "elements": []
    });

    if let Some(oid) = resolved_outlet_id {
        if let Some(Some(settings_val)) = sqlx::query_scalar::<_, Option<Value>>(
            "SELECT settings FROM outlets WHERE tenant_id = $1 AND id = $2 LIMIT 1",
        )
        .bind(ctx.tenant_id)
        .bind(oid)
        .fetch_optional(&mut *tx)
        .await?
        {
            if let Some(fp) = settings_val.get("floor_plan") {
                if fp.is_object() {
                    floor_plan = fp.clone();
                }
            }
        }
    }

    let rows = sqlx::query(
        r#"
        SELECT id, tenant_id, outlet_id, code, name, capacity, status, is_active, metadata
        FROM tables
        WHERE tenant_id = $1
          AND ($2::uuid IS NULL OR outlet_id = $2::uuid)
        ORDER BY code ASC
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(resolved_outlet_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let tables: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let meta = r
                .try_get::<Option<Value>, _>("metadata")
                .ok()
                .flatten()
                .unwrap_or_else(|| json!({}));
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "tenant_id": r.try_get::<Uuid, _>("tenant_id").ok(),
                "outlet_id": r.try_get::<Uuid, _>("outlet_id").ok(),
                "code": r.try_get::<String, _>("code").ok(),
                "name": r.try_get::<String, _>("name").ok(),
                "capacity": r.try_get::<i32, _>("capacity").unwrap_or(2),
                "status": r.try_get::<String, _>("status").ok(),
                "is_active": r.try_get::<bool, _>("is_active").unwrap_or(true),
                "metadata": meta,
            })
        })
        .collect();

    Ok(ApiResponse::ok(
        json!({
            "floor_plan": floor_plan,
            "tables": tables,
        }),
        None,
    ))
}

pub async fn save_floor_plan(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<SaveFloorPlanRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("table.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let outlet_id: Option<Uuid> = match payload.outlet_id {
        Some(oid) => Some(oid),
        None => {
            sqlx::query_scalar("SELECT id FROM outlets WHERE tenant_id = $1 AND status = 'active' ORDER BY created_at ASC LIMIT 1")
                .bind(ctx.tenant_id)
                .fetch_optional(&mut *tx)
                .await?
        }
    };

    if let (Some(oid), Some(ref fp)) = (outlet_id, &payload.floor_plan) {
        sqlx::query(
            r#"
            UPDATE outlets
            SET settings = COALESCE(settings, '{}'::jsonb) || jsonb_build_object('floor_plan', $3::jsonb),
                updated_at = NOW()
            WHERE tenant_id = $1 AND id = $2
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(oid)
        .bind(fp)
        .execute(&mut *tx)
        .await?;
    }

    let entries: Vec<Value> = if let Some(ref tables_vec) = payload.tables {
        tables_vec.clone()
    } else if let Some(arr) = payload.layout.as_ref().and_then(|v| v.as_array()) {
        arr.clone()
    } else {
        vec![]
    };

    for entry in entries {
        if let Some(table_id_str) = entry.get("id").and_then(Value::as_str) {
            if let Ok(table_id) = Uuid::parse_str(table_id_str) {
                let patch_meta = json!({
                    "x": entry.get("x").cloned().unwrap_or(json!(50)),
                    "y": entry.get("y").cloned().unwrap_or(json!(50)),
                    "width": entry.get("width").cloned().unwrap_or(json!(90)),
                    "height": entry.get("height").cloned().unwrap_or(json!(90)),
                    "shape": entry.get("shape").cloned().unwrap_or(json!("rect")),
                    "zone": entry.get("zone").cloned().unwrap_or(json!("indoor")),
                });
                let new_name = entry.get("name").and_then(Value::as_str);
                let new_cap = entry
                    .get("capacity")
                    .and_then(Value::as_i64)
                    .map(|v| v as i32);

                sqlx::query(
                    r#"
                    UPDATE tables
                    SET name = COALESCE($3, name),
                        capacity = COALESCE($4, capacity),
                        metadata = COALESCE(metadata, '{}'::jsonb) || $5::jsonb,
                        updated_at = NOW()
                    WHERE tenant_id = $1 AND id = $2
                      AND ($6::uuid IS NULL OR outlet_id = $6::uuid)
                    "#,
                )
                .bind(ctx.tenant_id)
                .bind(table_id)
                .bind(new_name)
                .bind(new_cap)
                .bind(&patch_meta)
                .bind(outlet_id)
                .execute(&mut *tx)
                .await?;
            }
        }
    }
    tx.commit().await?;

    get_floor_plan(
        State(state),
        headers,
        auth,
        Query(TableListQuery { outlet_id }),
    )
    .await
}

pub async fn list_tables(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<TableListQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("table.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT t.id, t.tenant_id, t.outlet_id, t.code, t.name, t.capacity, t.status,
               t.is_active, t.qr_token_hash IS NOT NULL AS has_qr_token,
               t.qr_token_generated_at, t.metadata
        FROM tables t
        WHERE t.tenant_id = $1
          AND ($2::uuid IS NULL OR t.outlet_id = $2::uuid)
        ORDER BY t.code ASC
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(query.outlet_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let gen_at: Option<DateTime<Utc>> = r.try_get("qr_token_generated_at").ok().flatten();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "tenant_id": r.try_get::<Uuid, _>("tenant_id").ok(),
                "outlet_id": r.try_get::<Uuid, _>("outlet_id").ok(),
                "code": r.try_get::<String, _>("code").ok(),
                "name": r.try_get::<String, _>("name").ok(),
                "capacity": r.try_get::<i32, _>("capacity").unwrap_or(2),
                "status": r.try_get::<String, _>("status").ok(),
                "is_active": r.try_get::<bool, _>("is_active").unwrap_or(true),
                "has_qr_token": r.try_get::<bool, _>("has_qr_token").unwrap_or(false),
                "qr_token_generated_at": gen_at.map(|d| d.to_rfc3339()),
                "metadata": r.try_get::<Option<Value>, _>("metadata").ok().flatten(),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn create_table(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreateTableRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("table.manage")?;

    if !ctx.can_access_outlet(payload.outlet_id) {
        return Err(AppError::forbidden(
            "Unauthorized access to outlet.",
            "OUTLET_ACCESS_DENIED",
        ));
    }
    let name = payload.name.trim();
    if name.is_empty() {
        return Err(AppError::validation_field(
            "name",
            "Table name is required.",
        ));
    }

    let id = Uuid::now_v7();
    let code = payload
        .code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("TBL-{}", &id.to_string()[..5].to_uppercase()));
    let capacity = payload.capacity.unwrap_or(4).max(1);
    let is_active = payload.is_active.unwrap_or(true);
    let raw_qr = generate_opaque_secret(32);
    let qr_hash = sha256_hex(&raw_qr);

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        r#"
        INSERT INTO tables (
            id, tenant_id, outlet_id, code, name, capacity, status,
            qr_token_hash, qr_token_generated_at, is_active, metadata, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, 'available', $7, NOW(), $8, $9, NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(payload.outlet_id)
    .bind(&code)
    .bind(name)
    .bind(capacity)
    .bind(&qr_hash)
    .bind(is_active)
    .bind(&payload.metadata)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::success(
        json!({
            "id": id,
            "tenant_id": ctx.tenant_id,
            "outlet_id": payload.outlet_id,
            "code": code,
            "name": name,
            "capacity": capacity,
            "status": "available",
            "is_active": is_active,
            "qr_token": raw_qr,
            "qr_order_url": format!("/order/{}", raw_qr),
        }),
        Some("Table created."),
        StatusCode::CREATED,
    ))
}

pub async fn show_table(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(table_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("table.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let r = sqlx::query(
        r#"
        SELECT id, tenant_id, outlet_id, code, name, capacity, status, is_active,
               qr_token_hash IS NOT NULL AS has_qr_token, qr_token_generated_at, metadata
        FROM tables
        WHERE tenant_id = $1 AND id = $2
        LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(table_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Table not found.", "TABLE_NOT_FOUND"))?;
    tx.commit().await?;

    let gen_at: Option<DateTime<Utc>> = r.try_get("qr_token_generated_at").ok().flatten();
    Ok(ApiResponse::ok(
        json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "tenant_id": r.try_get::<Uuid, _>("tenant_id")?,
            "outlet_id": r.try_get::<Uuid, _>("outlet_id")?,
            "code": r.try_get::<String, _>("code")?,
            "name": r.try_get::<String, _>("name")?,
            "capacity": r.try_get::<i32, _>("capacity")?,
            "status": r.try_get::<String, _>("status")?,
            "is_active": r.try_get::<bool, _>("is_active")?,
            "has_qr_token": r.try_get::<bool, _>("has_qr_token")?,
            "qr_token_generated_at": gen_at.map(|d| d.to_rfc3339()),
            "metadata": r.try_get::<Option<Value>, _>("metadata")?,
        }),
        None,
    ))
}

pub async fn update_table(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(table_id): Path<Uuid>,
    Json(payload): Json<UpdateTableRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("table.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let existing = sqlx::query(
        "SELECT code, name, capacity, status, is_active, metadata FROM tables WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(table_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Table not found.", "TABLE_NOT_FOUND"))?;

    let code = payload
        .code
        .unwrap_or_else(|| existing.try_get::<String, _>("code").unwrap_or_default());
    let name = payload
        .name
        .unwrap_or_else(|| existing.try_get::<String, _>("name").unwrap_or_default());
    let capacity = payload
        .capacity
        .unwrap_or_else(|| existing.try_get::<i32, _>("capacity").unwrap_or(4));
    let status = payload.status.unwrap_or_else(|| {
        existing
            .try_get::<String, _>("status")
            .unwrap_or_else(|_| "available".into())
    });
    let is_active = payload
        .is_active
        .unwrap_or_else(|| existing.try_get::<bool, _>("is_active").unwrap_or(true));
    let metadata = payload.metadata.or_else(|| {
        existing
            .try_get::<Option<Value>, _>("metadata")
            .ok()
            .flatten()
    });

    sqlx::query(
        "UPDATE tables SET code = $3, name = $4, capacity = $5, status = $6, is_active = $7, metadata = $8, updated_at = NOW() WHERE tenant_id = $1 AND id = $2",
    )
    .bind(ctx.tenant_id)
    .bind(table_id)
    .bind(&code)
    .bind(&name)
    .bind(capacity)
    .bind(&status)
    .bind(is_active)
    .bind(&metadata)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": table_id,
            "code": code,
            "name": name,
            "capacity": capacity,
            "status": status,
            "is_active": is_active,
        }),
        Some("Table updated."),
    ))
}

pub async fn rotate_qr(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(table_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("table.manage")?;

    let raw_qr = generate_opaque_secret(32);
    let qr_hash = sha256_hex(&raw_qr);

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let updated = sqlx::query(
        "UPDATE tables SET qr_token_hash = $3, qr_token_generated_at = NOW(), updated_at = NOW() WHERE tenant_id = $1 AND id = $2",
    )
    .bind(ctx.tenant_id)
    .bind(table_id)
    .bind(&qr_hash)
    .execute(&mut *tx)
    .await?;

    if updated.rows_affected() == 0 {
        return Err(AppError::not_found("Table not found.", "TABLE_NOT_FOUND"));
    }
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "table_id": table_id,
            "qr_token": raw_qr,
            "qr_order_url": format!("/order/{}", raw_qr),
        }),
        Some("Table QR token rotated."),
    ))
}

pub async fn revoke_qr(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(table_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("table.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let updated = sqlx::query(
        "UPDATE tables SET qr_token_hash = NULL, updated_at = NOW() WHERE tenant_id = $1 AND id = $2",
    )
    .bind(ctx.tenant_id)
    .bind(table_id)
    .execute(&mut *tx)
    .await?;

    if updated.rows_affected() == 0 {
        return Err(AppError::not_found("Table not found.", "TABLE_NOT_FOUND"));
    }
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "table_id": table_id, "revoked": true }),
        Some("Table QR token revoked."),
    ))
}

pub async fn check_in_table(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(table_id): Path<Uuid>,
    payload: Option<Json<CheckInTableRequest>>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("table.manage")?;

    let body = payload.map(|p| p.0);
    let guests = body.as_ref().and_then(|b| b.guest_count).unwrap_or(2);
    let booking_id = body.as_ref().and_then(|b| b.booking_id);

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let outlet_id: Uuid =
        sqlx::query_scalar("SELECT outlet_id FROM tables WHERE tenant_id = $1 AND id = $2 LIMIT 1")
            .bind(ctx.tenant_id)
            .bind(table_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| AppError::not_found("Table not found.", "TABLE_NOT_FOUND"))?;

    let (session_id, session_code) = open_table_session_inner(
        &mut tx,
        ctx.tenant_id,
        outlet_id,
        table_id,
        booking_id,
        guests,
        Some(auth.user_id),
    )
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "table_id": table_id,
            "session_id": session_id,
            "session_code": session_code,
            "status": "occupied",
        }),
        Some("Table checked in."),
    ))
}

pub async fn release_table(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(table_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("table.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        "UPDATE table_sessions SET status = 'closed', ended_at = NOW(), updated_at = NOW() WHERE tenant_id = $1 AND table_id = $2 AND status = 'active'",
    )
    .bind(ctx.tenant_id)
    .bind(table_id)
    .execute(&mut *tx)
    .await?;

    let updated = sqlx::query(
        "UPDATE tables SET status = 'available', updated_at = NOW() WHERE tenant_id = $1 AND id = $2",
    )
    .bind(ctx.tenant_id)
    .bind(table_id)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::not_found("Table not found.", "TABLE_NOT_FOUND"));
    }
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "table_id": table_id, "status": "available" }),
        Some("Table released."),
    ))
}

// ==========================================
// BOOKINGS
// ==========================================

pub async fn list_bookings(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<BookingListQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("booking.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT b.id, b.outlet_id, b.table_id, t.name AS table_name, b.customer_id,
               b.booking_code, b.customer_name_snapshot, b.customer_contact_snapshot,
               b.party_size, b.starts_at, b.ends_at, b.status, b.notes
        FROM bookings b
        LEFT JOIN tables t ON t.id = b.table_id
        WHERE b.tenant_id = $1
          AND ($2::uuid IS NULL OR b.outlet_id = $2::uuid)
          AND ($3::text IS NULL OR b.status = $3::text)
        ORDER BY b.starts_at DESC
        LIMIT 100
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(query.outlet_id)
    .bind(query.status.as_deref())
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let starts: Option<DateTime<Utc>> = r.try_get("starts_at").ok();
            let ends: Option<DateTime<Utc>> = r.try_get("ends_at").ok().flatten();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "outlet_id": r.try_get::<Uuid, _>("outlet_id").ok(),
                "table_id": r.try_get::<Option<Uuid>, _>("table_id").ok().flatten(),
                "table_name": r.try_get::<Option<String>, _>("table_name").ok().flatten(),
                "customer_id": r.try_get::<Option<Uuid>, _>("customer_id").ok().flatten(),
                "booking_code": r.try_get::<String, _>("booking_code").ok(),
                "customer_name": r.try_get::<String, _>("customer_name_snapshot").ok(),
                "customer_contact": r.try_get::<Option<String>, _>("customer_contact_snapshot").ok().flatten(),
                "party_size": r.try_get::<i32, _>("party_size").unwrap_or(2),
                "starts_at": starts.map(|d| d.to_rfc3339()),
                "ends_at": ends.map(|d| d.to_rfc3339()),
                "status": r.try_get::<String, _>("status").ok(),
                "notes": r.try_get::<Option<String>, _>("notes").ok().flatten(),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub fn time_ranges_overlap(
    a_start: DateTime<Utc>,
    a_end: DateTime<Utc>,
    b_start: DateTime<Utc>,
    b_end: DateTime<Utc>,
) -> bool {
    a_start < b_end && a_end > b_start
}

pub async fn create_booking(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreateBookingRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("booking.manage")?;

    let id = Uuid::now_v7();
    let code = format!("BKG-{}", &id.to_string()[..8].to_uppercase());
    let customer_name = payload
        .customer_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Tamu Reservasi")
        .to_string();
    let party_size = payload.party_size.unwrap_or(2).max(1);
    let ends_at = payload
        .ends_at
        .unwrap_or_else(|| payload.starts_at + chrono::Duration::hours(2));
    if ends_at <= payload.starts_at {
        return Err(AppError::validation_field(
            "ends_at",
            "Waktu selesai reservasi harus lebih lambat dari waktu mulai.",
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;

    // Serialize concurrent bookings on the same table row to eliminate double-booking races
    if let Some(table_id) = payload.table_id {
        let _locked_table = sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM tables WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
        )
        .bind(ctx.tenant_id)
        .bind(table_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::not_found("Meja tidak ditemukan.", "TABLE_NOT_FOUND"))?;

        let has_overlap: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS(
                SELECT 1 FROM bookings
                WHERE tenant_id = $1 AND table_id = $2
                  AND status IN ('pending', 'confirmed', 'seated')
                  AND starts_at < $4 AND ends_at > $3
            )
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(table_id)
        .bind(payload.starts_at)
        .bind(ends_at)
        .fetch_one(&mut *tx)
        .await?;

        if has_overlap {
            return Err(AppError::conflict(
                "Meja sudah dipesan pada rentang waktu tersebut. Pilih meja atau jam lain.",
                "TABLE_ALREADY_BOOKED",
            ));
        }
    }

    sqlx::query(
        r#"
        INSERT INTO bookings (
            id, tenant_id, outlet_id, table_id, customer_id, booking_code,
            customer_name_snapshot, customer_contact_snapshot, party_size,
            starts_at, ends_at, status, notes, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 'confirmed', $12, NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(payload.outlet_id)
    .bind(payload.table_id)
    .bind(payload.customer_id)
    .bind(&code)
    .bind(&customer_name)
    .bind(payload.customer_contact.as_deref())
    .bind(party_size)
    .bind(payload.starts_at)
    .bind(ends_at)
    .bind(payload.notes.as_deref())
    .execute(&mut *tx)
    .await?;

    let _ = enqueue_job_tx(
        &mut tx,
        "booking",
        "booking.created",
        Some(ctx.tenant_id),
        json!({
            "booking_id": id,
            "booking_code": code,
            "outlet_id": payload.outlet_id,
            "table_id": payload.table_id,
            "customer_name": customer_name,
            "customer_contact": payload.customer_contact,
            "party_size": party_size,
        }),
    )
    .await;

    tx.commit().await?;

    Ok(ApiResponse::success(
        json!({
            "id": id,
            "booking_code": code,
            "outlet_id": payload.outlet_id,
            "table_id": payload.table_id,
            "customer_name": customer_name,
            "party_size": party_size,
            "starts_at": payload.starts_at.to_rfc3339(),
            "ends_at": ends_at.to_rfc3339(),
            "status": "confirmed",
        }),
        Some("Booking created."),
        StatusCode::CREATED,
    ))
}

pub async fn show_booking(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(booking_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("booking.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let r = sqlx::query(
        r#"
        SELECT id, outlet_id, table_id, customer_id, booking_code,
               customer_name_snapshot, customer_contact_snapshot, party_size,
               starts_at, ends_at, status, notes
        FROM bookings
        WHERE tenant_id = $1 AND id = $2
        LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(booking_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Booking not found.", "BOOKING_NOT_FOUND"))?;
    tx.commit().await?;

    let starts: DateTime<Utc> = r.try_get("starts_at")?;
    let ends: Option<DateTime<Utc>> = r.try_get("ends_at")?;
    Ok(ApiResponse::ok(
        json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "outlet_id": r.try_get::<Uuid, _>("outlet_id")?,
            "table_id": r.try_get::<Option<Uuid>, _>("table_id")?,
            "customer_id": r.try_get::<Option<Uuid>, _>("customer_id")?,
            "booking_code": r.try_get::<String, _>("booking_code")?,
            "customer_name": r.try_get::<String, _>("customer_name_snapshot")?,
            "customer_contact": r.try_get::<Option<String>, _>("customer_contact_snapshot")?,
            "party_size": r.try_get::<i32, _>("party_size")?,
            "starts_at": starts.to_rfc3339(),
            "ends_at": ends.map(|d| d.to_rfc3339()),
            "status": r.try_get::<String, _>("status")?,
            "notes": r.try_get::<Option<String>, _>("notes")?,
        }),
        None,
    ))
}

pub async fn update_booking(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(booking_id): Path<Uuid>,
    Json(payload): Json<UpdateBookingRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("booking.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let existing = sqlx::query(
        "SELECT table_id, party_size, starts_at, ends_at, status, notes FROM bookings WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(booking_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Booking not found.", "BOOKING_NOT_FOUND"))?;

    let table_id = payload.table_id.or_else(|| {
        existing
            .try_get::<Option<Uuid>, _>("table_id")
            .ok()
            .flatten()
    });
    let party_size = payload
        .party_size
        .unwrap_or_else(|| existing.try_get::<i32, _>("party_size").unwrap_or(2));
    let starts_at = payload.starts_at.unwrap_or_else(|| {
        existing
            .try_get::<DateTime<Utc>, _>("starts_at")
            .unwrap_or_else(|_| Utc::now())
    });
    let ends_at = payload.ends_at.or_else(|| {
        existing
            .try_get::<Option<DateTime<Utc>>, _>("ends_at")
            .ok()
            .flatten()
    });
    let status = payload.status.unwrap_or_else(|| {
        existing
            .try_get::<String, _>("status")
            .unwrap_or_else(|_| "confirmed".into())
    });
    let notes = payload.notes.or_else(|| {
        existing
            .try_get::<Option<String>, _>("notes")
            .ok()
            .flatten()
    });

    sqlx::query(
        "UPDATE bookings SET table_id = $3, party_size = $4, starts_at = $5, ends_at = $6, status = $7, notes = $8, updated_at = NOW() WHERE tenant_id = $1 AND id = $2",
    )
    .bind(ctx.tenant_id)
    .bind(booking_id)
    .bind(table_id)
    .bind(party_size)
    .bind(starts_at)
    .bind(ends_at)
    .bind(&status)
    .bind(&notes)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "id": booking_id, "status": status, "table_id": table_id }),
        Some("Booking updated."),
    ))
}

pub async fn check_in_booking(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(booking_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("booking.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let b = sqlx::query(
        "SELECT outlet_id, table_id, party_size FROM bookings WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(ctx.tenant_id)
    .bind(booking_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Booking not found.", "BOOKING_NOT_FOUND"))?;

    sqlx::query("UPDATE bookings SET status = 'checked_in', updated_at = NOW() WHERE tenant_id = $1 AND id = $2")
        .bind(ctx.tenant_id)
        .bind(booking_id)
        .execute(&mut *tx)
        .await?;

    let mut session_id = None;
    if let Some(tid) = b.try_get::<Option<Uuid>, _>("table_id")? {
        let outlet_id: Uuid = b.try_get("outlet_id")?;
        let party_size: i32 = b.try_get("party_size")?;
        let (sid, _) = open_table_session_inner(
            &mut tx,
            ctx.tenant_id,
            outlet_id,
            tid,
            Some(booking_id),
            party_size,
            Some(auth.user_id),
        )
        .await?;
        session_id = Some(sid);
    }
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "booking_id": booking_id, "status": "checked_in", "session_id": session_id }),
        Some("Booking checked in."),
    ))
}

pub async fn cancel_booking(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(booking_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("booking.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let updated = sqlx::query(
        "UPDATE bookings SET status = 'cancelled', updated_at = NOW() WHERE tenant_id = $1 AND id = $2",
    )
    .bind(ctx.tenant_id)
    .bind(booking_id)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::not_found(
            "Booking not found.",
            "BOOKING_NOT_FOUND",
        ));
    }
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "booking_id": booking_id, "status": "cancelled" }),
        Some("Booking cancelled."),
    ))
}

// ==========================================
// ORDERS & TABLE SESSIONS
// ==========================================

pub async fn list_orders(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<OrderListQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("order.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT o.id, o.outlet_id, o.table_id, t.name AS table_name, o.sale_id,
               o.order_number, o.customer_name_snapshot, o.customer_notes, o.status,
               o.subtotal_minor, o.discount_minor, o.tax_minor, o.total_minor,
               o.source, o.payment_method, o.payment_status, o.pickup_code,
               o.created_at::timestamptz AS created_at
        FROM orders o
        LEFT JOIN tables t ON t.id = o.table_id
        WHERE o.tenant_id = $1
          AND ($2::uuid IS NULL OR o.outlet_id = $2::uuid)
          AND ($3::text IS NULL OR o.status = $3::text)
        ORDER BY o.created_at DESC
        LIMIT 100
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(query.outlet_id)
    .bind(query.status.as_deref())
    .fetch_all(&mut *tx)
    .await?;

    let mut list = Vec::with_capacity(rows.len());
    for r in rows {
        let oid: Uuid = r.try_get("id")?;
        let outlet_id: Uuid = r.try_get("outlet_id")?;
        if !ctx.can_access_outlet(outlet_id) {
            continue;
        }
        let sale_id: Option<Uuid> = r.try_get("sale_id").ok().flatten();
        let tid: Option<Uuid> = r.try_get("table_id")?;
        let tname: Option<String> = r.try_get("table_name")?;
        let order_status: String = r.try_get("status")?;
        let total_minor: i64 = r.try_get("total_minor").unwrap_or(0);
        let pay_method: String = r
            .try_get::<String, _>("payment_method")
            .unwrap_or_else(|_| "cod".to_string());
        let raw_pay_status: String = r
            .try_get::<String, _>("payment_status")
            .unwrap_or_else(|_| "unpaid".to_string());
        let raw_pickup_code: Option<String> = r.try_get("pickup_code").ok().flatten();
        let created: Option<DateTime<Utc>> = r.try_get("created_at").ok();

        let verif = evaluate_qris_order_verification(
            &mut tx,
            &QrisVerificationOrderInput {
                tenant_id: ctx.tenant_id,
                outlet_id,
                sale_id,
                order_status: &order_status,
                payment_method: &pay_method,
                raw_payment_status: &raw_pay_status,
                order_total_minor: total_minor,
            },
        )
        .await?;
        let is_qris = pay_method.trim().eq_ignore_ascii_case("qris");
        let is_verified = if is_qris {
            verif.is_verified()
        } else {
            raw_pay_status == "paid"
        };
        let safe_pay_status = verif.safe_display_payment_status(&raw_pay_status);
        let safe_pickup_code = if verif.expose_pickup_credentials() {
            raw_pickup_code
        } else {
            None
        };

        let item_rows = sqlx::query(
            r#"
            SELECT id, product_variant_id, product_name_snapshot, variant_name_snapshot,
                   quantity, unit_price_minor, subtotal_minor, notes, selected_modifiers
            FROM order_items
            WHERE tenant_id = $1 AND order_id = $2
            ORDER BY created_at ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(oid)
        .fetch_all(&mut *tx)
        .await?;

        let items: Vec<Value> = item_rows
            .into_iter()
            .map(|ir| {
                let sel_mods = ir
                    .try_get::<Option<Value>, _>("selected_modifiers")
                    .ok()
                    .flatten();
                let modifiers = sel_mods.clone().unwrap_or_else(|| json!([]));
                let qty_val: f64 = ir
                    .try_get::<Decimal, _>("quantity")
                    .ok()
                    .and_then(|d| d.to_string().parse::<f64>().ok())
                    .unwrap_or(1.0);
                json!({
                    "id": ir.try_get::<Uuid, _>("id").ok(),
                    "product_variant_id": ir.try_get::<Uuid, _>("product_variant_id").ok(),
                    "product_name": ir.try_get::<String, _>("product_name_snapshot").ok(),
                    "variant_name": ir.try_get::<String, _>("variant_name_snapshot").ok(),
                    "quantity": qty_val,
                    "unit_price_minor": ir.try_get::<i64, _>("unit_price_minor").unwrap_or(0),
                    "subtotal_minor": ir.try_get::<i64, _>("subtotal_minor").unwrap_or(0),
                    "notes": ir.try_get::<Option<String>, _>("notes").ok().flatten(),
                    "modifiers": modifiers,
                    "selected_modifiers": sel_mods,
                })
            })
            .collect();

        let table_obj = match (tid, tname.as_ref()) {
            (Some(id), Some(name)) => json!({ "id": id, "name": name }),
            _ => Value::Null,
        };

        list.push(json!({
            "id": oid,
            "tenant_id": ctx.tenant_id,
            "outlet_id": outlet_id,
            "table_id": tid,
            "table_name": tname,
            "table": table_obj,
            "sale_id": sale_id,
            "order_number": r.try_get::<String, _>("order_number").ok(),
            "customer_name": r.try_get::<Option<String>, _>("customer_name_snapshot").ok().flatten(),
            "customer_notes": r.try_get::<Option<String>, _>("customer_notes").ok().flatten(),
            "status": order_status,
            "subtotal_minor": r.try_get::<i64, _>("subtotal_minor").unwrap_or(0),
            "discount_minor": r.try_get::<i64, _>("discount_minor").unwrap_or(0),
            "tax_minor": r.try_get::<i64, _>("tax_minor").unwrap_or(0),
            "total_minor": total_minor,
            "source": r.try_get::<String, _>("source").ok(),
            "payment_method": pay_method,
            "payment_status": safe_pay_status,
            "verified": is_verified,
            "verification_status": verif.status.as_code(),
            "verification_message": verif.verification_message(),
            "pickup_code": safe_pickup_code,
            "items": items,
            "created_at": created.map(|d| d.to_rfc3339()),
        }));
    }
    tx.commit().await?;

    Ok(ApiResponse::ok(list, None))
}

pub async fn lookup_pickup_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(raw_code): Path<String>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("order.view")?;

    let code = normalize_pickup_code(&raw_code);
    if code.is_empty() {
        return Err(AppError::validation_field(
            "code",
            "Kode QR pengambilan tidak boleh kosong.",
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let order = sqlx::query(
        r#"
        SELECT o.id, o.outlet_id, o.table_id, t.name AS table_name, o.sale_id,
               o.order_number, o.customer_name_snapshot, o.customer_contact_snapshot,
               o.customer_notes, o.status, o.subtotal_minor, o.discount_minor,
               o.tax_minor, o.total_minor, o.source, o.payment_method,
               o.payment_status, o.pickup_code, o.paid_at, o.completed_at,
               o.created_at::timestamptz AS created_at
        FROM orders o
        LEFT JOIN tables t ON t.id = o.table_id
        WHERE o.tenant_id = $1
          AND (UPPER(COALESCE(o.pickup_code, '')) = $2 OR UPPER(o.order_number) = $2)
        LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(&code)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "Pesanan dengan kode QR pengambilan tersebut tidak ditemukan.",
            "PICKUP_ORDER_NOT_FOUND",
        )
    })?;

    let oid: Uuid = order.try_get("id")?;
    let outlet_id: Uuid = order.try_get("outlet_id")?;
    if !ctx.can_access_outlet(outlet_id) {
        return Err(AppError::forbidden(
            "Anda tidak memiliki izin mengakses outlet pesanan ini.",
            "FORBIDDEN_OUTLET",
        ));
    }

    let sale_id: Option<Uuid> = order.try_get("sale_id").ok().flatten();
    let order_status: String = order.try_get("status")?;
    let total_minor: i64 = order.try_get("total_minor").unwrap_or(0);
    let pay_method: String = order
        .try_get::<String, _>("payment_method")
        .unwrap_or_else(|_| "cod".to_string());
    let raw_pay_status: String = order
        .try_get::<String, _>("payment_status")
        .unwrap_or_else(|_| "unpaid".to_string());
    let raw_pickup_code: Option<String> = order.try_get("pickup_code").ok().flatten();

    let verif = evaluate_qris_order_verification(
        &mut tx,
        &QrisVerificationOrderInput {
            tenant_id: ctx.tenant_id,
            outlet_id,
            sale_id,
            order_status: &order_status,
            payment_method: &pay_method,
            raw_payment_status: &raw_pay_status,
            order_total_minor: total_minor,
        },
    )
    .await?;
    let is_qris = pay_method.trim().eq_ignore_ascii_case("qris");
    let is_verified = if is_qris {
        verif.is_verified()
    } else {
        raw_pay_status == "paid"
    };
    let safe_pay_status = verif.safe_display_payment_status(&raw_pay_status);
    let safe_pickup_code = if verif.expose_pickup_credentials() {
        raw_pickup_code
    } else {
        None
    };

    let item_rows = sqlx::query(
        r#"
        SELECT id, product_variant_id, product_name_snapshot, variant_name_snapshot,
               quantity, unit_price_minor, subtotal_minor, notes, selected_modifiers
        FROM order_items
        WHERE tenant_id = $1 AND order_id = $2
        ORDER BY created_at ASC
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(oid)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let items: Vec<Value> = item_rows
        .into_iter()
        .map(|ir| {
            let sel_mods = ir
                .try_get::<Option<Value>, _>("selected_modifiers")
                .ok()
                .flatten();
            let modifiers = sel_mods.clone().unwrap_or_else(|| json!([]));
            let qty_val: f64 = ir
                .try_get::<Decimal, _>("quantity")
                .ok()
                .and_then(|d| d.to_string().parse::<f64>().ok())
                .unwrap_or(1.0);
            json!({
                "id": ir.try_get::<Uuid, _>("id").ok(),
                "product_variant_id": ir.try_get::<Uuid, _>("product_variant_id").ok(),
                "product_name": ir.try_get::<String, _>("product_name_snapshot").ok(),
                "variant_name": ir.try_get::<String, _>("variant_name_snapshot").ok(),
                "quantity": qty_val,
                "unit_price_minor": ir.try_get::<i64, _>("unit_price_minor").unwrap_or(0),
                "subtotal_minor": ir.try_get::<i64, _>("subtotal_minor").unwrap_or(0),
                "notes": ir.try_get::<Option<String>, _>("notes").ok().flatten(),
                "modifiers": modifiers,
            })
        })
        .collect();

    let paid_at: Option<DateTime<Utc>> = order.try_get("paid_at").ok().flatten();
    let completed_at: Option<DateTime<Utc>> = order.try_get("completed_at").ok().flatten();
    let created: Option<DateTime<Utc>> = order.try_get("created_at").ok();

    Ok(ApiResponse::ok(
        json!({
            "id": oid,
            "tenant_id": ctx.tenant_id,
            "outlet_id": outlet_id,
            "table_id": order.try_get::<Option<Uuid>, _>("table_id").ok().flatten(),
            "table_name": order.try_get::<Option<String>, _>("table_name").ok().flatten(),
            "sale_id": sale_id,
            "order_number": order.try_get::<String, _>("order_number").ok(),
            "pickup_code": safe_pickup_code,
            "customer_name": order.try_get::<Option<String>, _>("customer_name_snapshot").ok().flatten(),
            "customer_contact": order.try_get::<Option<String>, _>("customer_contact_snapshot").ok().flatten(),
            "customer_notes": order.try_get::<Option<String>, _>("customer_notes").ok().flatten(),
            "status": order_status,
            "payment_method": pay_method,
            "payment_status": safe_pay_status,
            "verified": is_verified,
            "verification_status": verif.status.as_code(),
            "verification_message": verif.verification_message(),
            "subtotal_minor": order.try_get::<i64, _>("subtotal_minor").unwrap_or(0),
            "discount_minor": order.try_get::<i64, _>("discount_minor").unwrap_or(0),
            "tax_minor": order.try_get::<i64, _>("tax_minor").unwrap_or(0),
            "total_minor": total_minor,
            "paid_at": if is_qris && !is_verified { None } else { paid_at.map(|d| d.to_rfc3339()) },
            "completed_at": completed_at.map(|d| d.to_rfc3339()),
            "created_at": created.map(|d| d.to_rfc3339()),
            "items": items,
        }),
        None,
    ))
}

pub async fn complete_pickup_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(order_id): Path<Uuid>,
    payload_opt: Option<Json<CompletePickupRequest>>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("order.manage")?;
    let payload = payload_opt.map(|j| j.0);

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    // Match the sale -> order lock order used by reconciliation and refund.
    let locked_sale: Option<Uuid> = sqlx::query_scalar(
        "SELECT s.id FROM sales s JOIN orders o ON o.tenant_id=s.tenant_id AND o.sale_id=s.id
         WHERE o.tenant_id=$1 AND o.id=$2 AND lower(btrim(o.payment_method))='qris' FOR UPDATE OF s",
    ).bind(ctx.tenant_id).bind(order_id).fetch_optional(&mut *tx).await?;
    let order = sqlx::query(
        r#"
        SELECT id, outlet_id, customer_id, sale_id, order_number, pickup_code,
               customer_name_snapshot, customer_notes, status,
               subtotal_minor, discount_minor, tax_minor, total_minor,
               payment_method, payment_status
        FROM orders
        WHERE tenant_id = $1 AND id = $2
        FOR UPDATE
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(order_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Pesanan tidak ditemukan.", "ORDER_NOT_FOUND"))?;

    let outlet_id: Uuid = order.try_get("outlet_id")?;
    if !ctx.can_access_outlet(outlet_id) {
        return Err(AppError::forbidden(
            "Anda tidak memiliki izin mengakses outlet pesanan ini.",
            "FORBIDDEN_OUTLET",
        ));
    }

    let status: String = order.try_get("status")?;
    let existing_sale_id: Option<Uuid> = order.try_get("sale_id").ok().flatten();
    if status == "cancelled" {
        return Err(AppError::conflict(
            "Pesanan yang sudah dibatalkan tidak bisa diselesaikan.",
            "ORDER_CANCELLED",
        ));
    }

    let customer_id: Option<Uuid> = order.try_get("customer_id").ok().flatten();
    let order_number: String = order.try_get("order_number")?;
    let pickup_code: Option<String> = order.try_get("pickup_code").ok().flatten();
    let cust_name: Option<String> = order.try_get("customer_name_snapshot").ok().flatten();
    let customer_notes: Option<String> = order.try_get("customer_notes").ok().flatten();
    let subtotal_minor: i64 = order.try_get("subtotal_minor")?;
    let discount_minor: i64 = order.try_get("discount_minor")?;
    let tax_minor: i64 = order.try_get("tax_minor")?;
    let total_minor: i64 = order.try_get("total_minor")?;
    let order_pay_method: String = order
        .try_get::<String, _>("payment_method")
        .unwrap_or_else(|_| "cod".to_string());
    let order_pay_status: String = order
        .try_get::<String, _>("payment_status")
        .unwrap_or_else(|_| "unpaid".to_string());

    if order_pay_method.trim().eq_ignore_ascii_case("qris") {
        if existing_sale_id != locked_sale {
            return Err(AppError::conflict(
                QRIS_REVIEW_MESSAGE,
                "PAYMENT_VERIFICATION_REQUIRED",
            ));
        }
        let verif = evaluate_qris_order_verification(
            &mut tx,
            &QrisVerificationOrderInput {
                tenant_id: ctx.tenant_id,
                outlet_id,
                sale_id: existing_sale_id,
                order_status: &status,
                payment_method: &order_pay_method,
                raw_payment_status: &order_pay_status,
                order_total_minor: total_minor,
            },
        )
        .await?;
        if !verif.is_verified() {
            return Err(AppError::conflict(
                QRIS_REVIEW_MESSAGE,
                "PAYMENT_VERIFICATION_REQUIRED",
            ));
        }

        let verified_sale_id = existing_sale_id.ok_or_else(|| {
            AppError::conflict(QRIS_REVIEW_MESSAGE, "PAYMENT_VERIFICATION_REQUIRED")
        })?;
        let sale_row = sqlx::query(
            "SELECT reference_number, total_minor, COALESCE(discount_minor, 0)::BIGINT AS discount_minor, queue_number FROM sales WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
        )
        .bind(ctx.tenant_id)
        .bind(verified_sale_id)
        .fetch_one(&mut *tx)
        .await?;
        let sale_ref: String = sale_row.try_get("reference_number")?;
        let sale_total: i64 = sale_row.try_get("total_minor")?;
        let sale_discount: i64 = sale_row.try_get("discount_minor")?;
        let qnum: Option<String> = sale_row.try_get("queue_number").ok().flatten();

        ensure_sale_receipt_and_journal_if_paid(
            &mut tx,
            &PaidSaleJournalContext {
                tenant_id: ctx.tenant_id,
                sale_id: verified_sale_id,
                outlet_id,
                sale_ref: &sale_ref,
                sale_total,
                discount_minor: sale_discount,
                pay_method: "qris",
                actor_user_id: auth.user_id,
            },
        )
        .await?;

        let final_rcp_num: Option<String> = sqlx::query_scalar(
            "SELECT receipt_number FROM receipts WHERE tenant_id = $1 AND sale_id = $2 LIMIT 1",
        )
        .bind(ctx.tenant_id)
        .bind(verified_sale_id)
        .fetch_optional(&mut *tx)
        .await?;

        if status == "completed" {
            tx.commit().await?;
            return Ok(ApiResponse::ok(
                json!({
                    "order_id": order_id,
                    "order_number": order_number,
                    "pickup_code": pickup_code,
                    "sale_id": verified_sale_id,
                    "receipt_number": final_rcp_num,
                    "queue_number": qnum,
                    "payment_method": "qris",
                    "total_minor": total_minor,
                    "status": "completed",
                }),
                Some("Pesanan sudah selesai sebelumnya."),
            ));
        }

        sqlx::query(
            r#"
            UPDATE orders
            SET status = 'completed',
                payment_status = 'paid',
                paid_at = COALESCE(paid_at, NOW()),
                completed_at = COALESCE(completed_at, NOW()),
                updated_at = NOW()
            WHERE tenant_id = $1 AND id = $2
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(order_id)
        .execute(&mut *tx)
        .await?;

        write_audit_log(
            &mut tx,
            Some(ctx.tenant_id),
            Some(auth.user_id),
            "order.pickup_completed",
            "Order",
            Some(order_id),
            None,
            Some(json!({ "sale_id": verified_sale_id, "receipt_number": final_rcp_num, "payment_method": "qris" })),
            auth.request_id.as_deref(),
            auth.client_ip.as_deref(),
            auth.user_agent.as_deref(),
        )
        .await?;

        tx.commit().await?;

        return Ok(ApiResponse::ok(
            json!({
                "order_id": order_id,
                "order_number": order_number,
                "pickup_code": pickup_code,
                "sale_id": verified_sale_id,
                "receipt_number": final_rcp_num,
                "queue_number": qnum,
                "payment_method": "qris",
                "total_minor": total_minor,
                "status": "completed",
            }),
            Some("Pesanan QRIS terverifikasi berhasil diselesaikan."),
        ));
    }

    // Idempotent return if COD order is already completed with sale/receipt
    if status == "completed" {
        if let Some(sid) = existing_sale_id {
            let rcp_num: Option<String> = sqlx::query_scalar(
                "SELECT receipt_number FROM receipts WHERE tenant_id = $1 AND sale_id = $2 LIMIT 1",
            )
            .bind(ctx.tenant_id)
            .bind(sid)
            .fetch_optional(&mut *tx)
            .await?;
            let qnum: Option<String> = sqlx::query_scalar(
                "SELECT queue_number FROM sales WHERE tenant_id = $1 AND id = $2 LIMIT 1",
            )
            .bind(ctx.tenant_id)
            .bind(sid)
            .fetch_optional(&mut *tx)
            .await?
            .flatten();
            tx.commit().await?;

            return Ok(ApiResponse::ok(
                json!({
                    "order_id": order_id,
                    "order_number": order_number,
                    "pickup_code": pickup_code,
                    "sale_id": sid,
                    "receipt_number": rcp_num,
                    "queue_number": qnum,
                    "payment_method": order_pay_method,
                    "total_minor": total_minor,
                    "status": "completed",
                }),
                Some("Pesanan sudah selesai sebelumnya."),
            ));
        }
    }

    if order_pay_method == "cod" {
        if let Some(cash_in) = payload.as_ref().and_then(|p| p.cash_received_minor) {
            if cash_in < total_minor {
                return Err(AppError::validation_field(
                    "cash_received_minor",
                    "Uang tunai COD yang diterima kurang dari total tagihan.",
                ));
            }
        }
    }

    let sale_pay_method = "cash";
    let sale_id = Uuid::now_v7();
    let sale_ref = format!(
        "SALE-{}",
        sale_id.simple().to_string()[20..32].to_uppercase()
    );

    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('pos_queue:' || $1::text))")
        .bind(outlet_id)
        .execute(&mut *tx)
        .await?;
    let daily_seq: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) + 1 FROM sales WHERE tenant_id = $1 AND outlet_id = $2 AND status = 'finalized' AND finalized_at::date = CURRENT_DATE",
    )
    .bind(ctx.tenant_id)
    .bind(outlet_id)
    .fetch_one(&mut *tx)
    .await?;
    let queue_number = format!("A-{:03}", daily_seq);

    let extra_note = payload
        .as_ref()
        .and_then(|p| p.notes.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let combined_notes = match (customer_notes.as_deref(), extra_note) {
        (Some(a), Some(b)) => Some(format!("{a}; {b}")),
        (Some(a), None) => Some(a.to_string()),
        (None, Some(b)) => Some(b.to_string()),
        _ => pickup_code
            .as_ref()
            .map(|p| format!("Pickup QR {p} ({order_number})")),
    };

    sqlx::query(
        r#"
        INSERT INTO sales (
            id, tenant_id, outlet_id, reference_number, status, opened_at, finalized_at,
            cashier_user_id, customer_id, customer_name_snapshot,
            subtotal_minor, discount_minor, tax_minor, total_minor, queue_number, notes, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, 'finalized', NOW(), NOW(), $5, $6, $7, $8, $9, $10, $11, $12, $13, NOW(), NOW())
        "#,
    )
    .bind(sale_id)
    .bind(ctx.tenant_id)
    .bind(outlet_id)
    .bind(&sale_ref)
    .bind(auth.user_id)
    .bind(customer_id)
    .bind(&cust_name)
    .bind(subtotal_minor)
    .bind(discount_minor)
    .bind(tax_minor)
    .bind(total_minor)
    .bind(&queue_number)
    .bind(&combined_notes)
    .execute(&mut *tx)
    .await?;

    let item_rows = sqlx::query(
        r#"
        SELECT id, product_variant_id, product_name_snapshot, variant_name_snapshot,
               quantity, unit_price_minor, subtotal_minor, notes
        FROM order_items
        WHERE tenant_id = $1 AND order_id = $2
        ORDER BY product_variant_id ASC, id ASC
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(order_id)
    .fetch_all(&mut *tx)
    .await?;

    let loc_id_opt: Option<Uuid> = sqlx::query_scalar(
        r#"
        SELECT COALESCE(
            (SELECT default_pos_location_id FROM outlets WHERE tenant_id = $1 AND id = $2 LIMIT 1),
            (SELECT id FROM inventory_locations WHERE tenant_id = $1 AND outlet_id = $2 AND is_active = true ORDER BY created_at ASC LIMIT 1),
            (SELECT id FROM inventory_locations WHERE tenant_id = $1 AND is_active = true ORDER BY created_at ASC LIMIT 1)
        )
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(outlet_id)
    .fetch_optional(&mut *tx)
    .await?
    .flatten();

    for item in &item_rows {
        let si_id = Uuid::now_v7();
        let var_id: Uuid = item.try_get("product_variant_id")?;
        let qty_dec: Decimal = item.try_get("quantity")?;
        let unit_price: i64 = item.try_get("unit_price_minor")?;
        let line_sub: i64 = item.try_get("subtotal_minor")?;

        sqlx::query(
            r#"
            INSERT INTO sale_items (
                id, tenant_id, sale_id, product_variant_id, product_name_snapshot,
                variant_name_snapshot, quantity, unit_price_minor, subtotal_minor,
                discount_minor, total_minor, notes, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 0, $9, $10, NOW(), NOW())
            "#,
        )
        .bind(si_id)
        .bind(ctx.tenant_id)
        .bind(sale_id)
        .bind(var_id)
        .bind(item.try_get::<String, _>("product_name_snapshot")?)
        .bind(item.try_get::<String, _>("variant_name_snapshot")?)
        .bind(qty_dec)
        .bind(unit_price)
        .bind(line_sub)
        .bind(item.try_get::<Option<String>, _>("notes")?)
        .execute(&mut *tx)
        .await?;

        if let Some(loc_id) = loc_id_opt {
            if let Some(inv_item_id) = sqlx::query_scalar::<_, Uuid>(
                "SELECT id FROM inventory_items WHERE tenant_id = $1 AND product_variant_id = $2 LIMIT 1",
            )
            .bind(ctx.tenant_id)
            .bind(var_id)
            .fetch_optional(&mut *tx)
            .await?
            {
                let (mov_id, _, _) = apply_inventory_delta(
                    &mut tx,
                    ctx.tenant_id,
                    inv_item_id,
                    loc_id,
                    -qty_dec,
                    "adjustment_out",
                    Some("sale"),
                    Some(sale_id),
                    Some("Pickup QR order deduction"),
                    Some(&sale_ref),
                    Some(auth.user_id),
                )
                .await?;

                let unit_cost: i64 = sqlx::query_scalar(
                    "SELECT average_cost_minor FROM inventory_cost_states WHERE tenant_id = $1 AND inventory_item_id = $2 AND location_id = $3 LIMIT 1",
                )
                .bind(ctx.tenant_id)
                .bind(inv_item_id)
                .bind(loc_id)
                .fetch_optional(&mut *tx)
                .await?
                .unwrap_or(0);
                let total_cost = (qty_dec * Decimal::from(unit_cost)).round().to_string().parse::<i64>().unwrap_or(0);
                let _ = sqlx::query(
                    r#"
                    INSERT INTO sale_consumptions (
                        id, tenant_id, sale_id, sale_item_id, inventory_item_id, location_id,
                        consumed_quantity, unit_cost_minor, total_cost_minor, inventory_movement_id, created_at
                    )
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, NOW())
                    "#,
                )
                .bind(Uuid::now_v7())
                .bind(ctx.tenant_id)
                .bind(sale_id)
                .bind(si_id)
                .bind(inv_item_id)
                .bind(loc_id)
                .bind(qty_dec)
                .bind(unit_cost)
                .bind(total_cost)
                .bind(mov_id)
                .execute(&mut *tx)
                .await;
            }
        }
    }

    let pay_id = Uuid::now_v7();
    let pay_ref = format!(
        "PAY-{}-{}",
        Utc::now().format("%Y%m%d"),
        pay_id.simple().to_string()[20..32].to_uppercase()
    );
    if total_minor > 0 {
        sqlx::query(
            r#"
            INSERT INTO payments (
                id, tenant_id, sale_id, reference_number, status, amount_minor, currency, method,
                provider, initiated_at, succeeded_at, created_by, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, 'succeeded', $5, 'IDR', $6, 'manual', NOW(), NOW(), $7, NOW(), NOW())
            "#,
        )
        .bind(pay_id)
        .bind(ctx.tenant_id)
        .bind(sale_id)
        .bind(&pay_ref)
        .bind(total_minor)
        .bind(sale_pay_method)
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;

        if sale_pay_method == "cash" {
            if let Some(open_shift_id) = sqlx::query_scalar::<_, Uuid>(
                "SELECT id FROM shifts WHERE tenant_id = $1 AND outlet_id = $2 AND status = 'open' LIMIT 1",
            )
            .bind(ctx.tenant_id)
            .bind(outlet_id)
            .fetch_optional(&mut *tx)
            .await?
            {
                let _ = sqlx::query(
                    r#"
                    INSERT INTO cash_movements (
                        id, tenant_id, outlet_id, shift_id, type, direction, amount_minor,
                        reference_type, reference_id, reason, performed_by_user_id, created_at
                    )
                    VALUES ($1, $2, $3, $4, 'sale', 'in', $5, 'payment', $6, $7, $8, NOW())
                    ON CONFLICT DO NOTHING
                    "#,
                )
                .bind(Uuid::now_v7())
                .bind(ctx.tenant_id)
                .bind(outlet_id)
                .bind(open_shift_id)
                .bind(total_minor)
                .bind(pay_id.to_string())
                .bind(format!("Pickup COD {order_number}"))
                .bind(auth.user_id)
                .execute(&mut *tx)
                .await;
            }
        }

        // Post balanced journal entry for financial reports
        let _ = ensure_default_accounts(&mut tx, ctx.tenant_id).await;
        let debit_code = if sale_pay_method == "cash" {
            "1000"
        } else {
            "1100"
        };
        let debit_acc: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM accounts WHERE tenant_id = $1 AND code = $2 LIMIT 1",
        )
        .bind(ctx.tenant_id)
        .bind(debit_code)
        .fetch_optional(&mut *tx)
        .await?;
        let rev_acc: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM accounts WHERE tenant_id = $1 AND code = '4000' LIMIT 1",
        )
        .bind(ctx.tenant_id)
        .fetch_optional(&mut *tx)
        .await?;

        if let (Some(da), Some(ra)) = (debit_acc, rev_acc) {
            let je_id = Uuid::now_v7();
            let je_num = format!(
                "JRN-{}-{}",
                Utc::now().format("%Y%m%d"),
                je_id.simple().to_string()[20..32].to_uppercase()
            );
            sqlx::query(
                r#"
                INSERT INTO journal_entries (
                    id, tenant_id, outlet_id, entry_number, entry_date, status, source_type, source_id, description, posted_at, posted_by, created_at, updated_at
                )
                VALUES ($1, $2, $3, $4, CURRENT_DATE, 'posted', 'sale', $5, $6, NOW(), $7, NOW(), NOW())
                "#,
            )
            .bind(je_id)
            .bind(ctx.tenant_id)
            .bind(outlet_id)
            .bind(&je_num)
            .bind(sale_id)
            .bind(format!("Pickup Order {order_number} ({})", order_pay_method.to_uppercase()))
            .bind(auth.user_id)
            .execute(&mut *tx)
            .await?;

            sqlx::query(
                "INSERT INTO journal_lines (id, tenant_id, journal_entry_id, account_id, debit_minor, credit_minor, description, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, 0, 'Cash/QRIS pickup settlement', NOW(), NOW())",
            )
            .bind(Uuid::now_v7())
            .bind(ctx.tenant_id)
            .bind(je_id)
            .bind(da)
            .bind(total_minor)
            .execute(&mut *tx)
            .await?;

            sqlx::query(
                "INSERT INTO journal_lines (id, tenant_id, journal_entry_id, account_id, debit_minor, credit_minor, description, created_at, updated_at) VALUES ($1, $2, $3, $4, 0, $5, 'Sales revenue', NOW(), NOW())",
            )
            .bind(Uuid::now_v7())
            .bind(ctx.tenant_id)
            .bind(je_id)
            .bind(ra)
            .bind(total_minor)
            .execute(&mut *tx)
            .await?;
        }
    }

    let rcp_id = Uuid::now_v7();
    let rcp_num = format!(
        "RCP-{}-{}",
        Utc::now().format("%Y%m%d"),
        rcp_id.simple().to_string()[20..32].to_uppercase()
    );
    sqlx::query(
        r#"
        INSERT INTO receipts (id, tenant_id, outlet_id, sale_id, receipt_number, issued_at, reprint_count, created_at, updated_at)
        VALUES ($1, $2, $3, $4, $5, NOW(), 0, NOW(), NOW())
        ON CONFLICT (tenant_id, sale_id) DO NOTHING
        "#,
    )
    .bind(rcp_id)
    .bind(ctx.tenant_id)
    .bind(outlet_id)
    .bind(sale_id)
    .bind(&rcp_num)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        UPDATE orders
        SET status = 'completed',
            payment_status = 'paid',
            paid_at = COALESCE(paid_at, NOW()),
            completed_at = NOW(),
            sale_id = $3,
            updated_at = NOW()
        WHERE tenant_id = $1 AND id = $2
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(order_id)
    .bind(sale_id)
    .execute(&mut *tx)
    .await?;

    write_audit_log(
        &mut tx,
        Some(ctx.tenant_id),
        Some(auth.user_id),
        "order.pickup_completed",
        "Order",
        Some(order_id),
        None,
        Some(json!({ "sale_id": sale_id, "receipt_number": rcp_num, "payment_method": order_pay_method })),
        auth.request_id.as_deref(),
        auth.client_ip.as_deref(),
        auth.user_agent.as_deref(),
    )
    .await?;

    let _ = enqueue_job_tx(
        &mut tx,
        "pos",
        "pos.post_checkout",
        Some(ctx.tenant_id),
        json!({ "sale_id": sale_id, "outlet_id": outlet_id, "order_id": order_id, "queue_number": queue_number }),
    )
    .await;

    let _ = enqueue_job_tx(
        &mut tx,
        "money",
        "money.payment_settled",
        Some(ctx.tenant_id),
        json!({
            "payment_id": pay_id,
            "payment_reference": pay_ref,
            "sale_id": sale_id,
            "amount_minor": total_minor,
            "method": sale_pay_method,
            "provider": "manual",
        }),
    )
    .await;

    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "order_id": order_id,
            "order_number": order_number,
            "pickup_code": pickup_code,
            "sale_id": sale_id,
            "receipt_number": rcp_num,
            "queue_number": queue_number,
            "payment_method": order_pay_method,
            "total_minor": total_minor,
            "status": "completed",
        }),
        Some(if order_pay_method.trim().eq_ignore_ascii_case("qris") {
            "Pesanan QRIS berhasil diselesaikan dan dicatat ke laporan."
        } else {
            "Pembayaran COD selesai, stok terpotong, dan masuk ke laporan usaha."
        }),
    ))
}

pub async fn show_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(order_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("order.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let order = sqlx::query(
        r#"
        SELECT id, outlet_id, table_id, table_session_id, customer_id, sale_id,
               order_number, customer_name_snapshot, customer_contact_snapshot,
               status, subtotal_minor, discount_minor, tax_minor, total_minor,
               customer_notes, source, payment_method, payment_status, pickup_code,
               created_at::timestamptz AS created_at
        FROM orders
        WHERE tenant_id = $1 AND id = $2
        LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(order_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Order not found.", "ORDER_NOT_FOUND"))?;

    let outlet_id: Uuid = order.try_get("outlet_id")?;
    if !ctx.can_access_outlet(outlet_id) {
        return Err(AppError::forbidden(
            "Akses outlet ditolak.",
            "FORBIDDEN_OUTLET",
        ));
    }
    let sale_id: Option<Uuid> = order.try_get("sale_id").ok().flatten();
    let order_status: String = order.try_get("status")?;
    let total_minor: i64 = order.try_get("total_minor")?;
    let pay_method: String = order
        .try_get::<String, _>("payment_method")
        .unwrap_or_else(|_| "cod".to_string());
    let raw_pay_status: String = order
        .try_get::<String, _>("payment_status")
        .unwrap_or_else(|_| "unpaid".to_string());
    let raw_pickup_code: Option<String> = order.try_get("pickup_code").ok().flatten();

    let verif = evaluate_qris_order_verification(
        &mut tx,
        &QrisVerificationOrderInput {
            tenant_id: ctx.tenant_id,
            outlet_id,
            sale_id,
            order_status: &order_status,
            payment_method: &pay_method,
            raw_payment_status: &raw_pay_status,
            order_total_minor: total_minor,
        },
    )
    .await?;
    let is_qris = pay_method.trim().eq_ignore_ascii_case("qris");
    let is_verified = if is_qris {
        verif.is_verified()
    } else {
        raw_pay_status == "paid"
    };
    let safe_pay_status = verif.safe_display_payment_status(&raw_pay_status);
    let safe_pickup_code = if verif.expose_pickup_credentials() {
        raw_pickup_code
    } else {
        None
    };

    let item_rows = sqlx::query(
        r#"
        SELECT id, product_variant_id, product_name_snapshot, variant_name_snapshot,
               quantity, unit_price_minor, subtotal_minor, notes, selected_modifiers
        FROM order_items
        WHERE tenant_id = $1 AND order_id = $2
        ORDER BY created_at ASC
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
            let qty_val: f64 = r
                .try_get::<Decimal, _>("quantity")
                .ok()
                .and_then(|d| d.to_string().parse::<f64>().ok())
                .unwrap_or(1.0);
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "product_variant_id": r.try_get::<Uuid, _>("product_variant_id").ok(),
                "product_name": r.try_get::<String, _>("product_name_snapshot").ok(),
                "variant_name": r.try_get::<String, _>("variant_name_snapshot").ok(),
                "quantity": qty_val,
                "unit_price_minor": r.try_get::<i64, _>("unit_price_minor").unwrap_or(0),
                "subtotal_minor": r.try_get::<i64, _>("subtotal_minor").unwrap_or(0),
                "notes": r.try_get::<Option<String>, _>("notes").ok().flatten(),
                "selected_modifiers": r.try_get::<Option<Value>, _>("selected_modifiers").ok().flatten(),
            })
        })
        .collect();

    let created: Option<DateTime<Utc>> = order.try_get("created_at").ok();
    Ok(ApiResponse::ok(
        json!({
            "id": order.try_get::<Uuid, _>("id")?,
            "outlet_id": outlet_id,
            "table_id": order.try_get::<Option<Uuid>, _>("table_id")?,
            "table_session_id": order.try_get::<Option<Uuid>, _>("table_session_id")?,
            "sale_id": sale_id,
            "order_number": order.try_get::<String, _>("order_number")?,
            "customer_name": order.try_get::<Option<String>, _>("customer_name_snapshot")?,
            "customer_contact": order.try_get::<Option<String>, _>("customer_contact_snapshot")?,
            "status": order_status,
            "payment_method": pay_method,
            "payment_status": safe_pay_status,
            "verified": is_verified,
            "verification_status": verif.status.as_code(),
            "verification_message": verif.verification_message(),
            "pickup_code": safe_pickup_code,
            "subtotal_minor": order.try_get::<i64, _>("subtotal_minor")?,
            "discount_minor": order.try_get::<i64, _>("discount_minor")?,
            "tax_minor": order.try_get::<i64, _>("tax_minor")?,
            "total_minor": total_minor,
            "customer_notes": order.try_get::<Option<String>, _>("customer_notes")?,
            "source": order.try_get::<String, _>("source")?,
            "created_at": created.map(|d| d.to_rfc3339()),
            "items": items,
        }),
        None,
    ))
}

pub async fn update_order_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(order_id): Path<Uuid>,
    Json(payload): Json<UpdateOrderStatusRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("order.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let row = sqlx::query(
        "SELECT outlet_id, sale_id, status, payment_status, payment_method, total_minor
         FROM orders WHERE tenant_id=$1 AND id=$2 FOR UPDATE",
    )
    .bind(ctx.tenant_id)
    .bind(order_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Order not found.", "ORDER_NOT_FOUND"))?;
    let outlet_id = row.try_get("outlet_id")?;
    if !ctx.can_access_outlet(outlet_id) {
        return Err(AppError::forbidden(
            "Akses outlet ditolak.",
            "FORBIDDEN_OUTLET",
        ));
    }
    let method: String = row.try_get("payment_method")?;
    if method.trim().eq_ignore_ascii_case("qris") {
        let current: String = row.try_get("status")?;
        let next = payload.status.trim();
        // Only complete-pickup can perform a QRIS handover and its side effects.
        if next.eq_ignore_ascii_case("completed") {
            return Err(AppError::conflict(
                QRIS_REVIEW_MESSAGE,
                "PAYMENT_VERIFICATION_REQUIRED",
            ));
        }
        if current == "cancelled"
            || current == "completed"
            || !matches!(
                next,
                "submitted" | "accepted" | "preparing" | "ready" | "served" | "cancelled"
            )
        {
            return Err(AppError::conflict(
                "Transisi status pesanan tidak valid.",
                "ORDER_INVALID_STATE",
            ));
        }
        if next == "served"
            && !evaluate_qris_order_verification(
                &mut tx,
                &QrisVerificationOrderInput {
                    tenant_id: ctx.tenant_id,
                    outlet_id,
                    sale_id: row.try_get("sale_id")?,
                    order_status: &current,
                    payment_method: &method,
                    raw_payment_status: &row.try_get::<String, _>("payment_status")?,
                    order_total_minor: row.try_get("total_minor")?,
                },
            )
            .await?
            .is_verified()
        {
            return Err(AppError::conflict(
                QRIS_REVIEW_MESSAGE,
                "PAYMENT_VERIFICATION_REQUIRED",
            ));
        }
    }
    let updated = sqlx::query(
        "UPDATE orders SET status = $3, updated_at = NOW() WHERE tenant_id = $1 AND id = $2",
    )
    .bind(ctx.tenant_id)
    .bind(order_id)
    .bind(payload.status.trim())
    .execute(&mut *tx)
    .await?;

    if updated.rows_affected() == 0 {
        return Err(AppError::not_found("Order not found.", "ORDER_NOT_FOUND"));
    }
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "order_id": order_id, "status": payload.status.trim() }),
        Some("Order status updated."),
    ))
}

pub async fn convert_order_to_sale(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<ConvertOrderToSaleRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("order.manage")?;

    let mut target_ids: Vec<Uuid> = Vec::new();
    if let Some(list) = payload.order_ids.as_ref() {
        target_ids.extend(list.iter().copied());
    }
    if let Some(single) = payload.order_id {
        if !target_ids.contains(&single) {
            target_ids.push(single);
        }
    }
    if target_ids.is_empty() {
        return Err(AppError::validation_field(
            "order_ids",
            "Minimal satu ID pesanan wajib dikirim.",
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    target_ids.sort_unstable();
    target_ids.dedup();
    let order_rows = sqlx::query(
        r#"
        SELECT id, outlet_id, customer_id, sale_id, order_number, status, payment_method,
               subtotal_minor, discount_minor, tax_minor, total_minor, customer_notes
        FROM orders
        WHERE tenant_id = $1 AND id = ANY($2::uuid[])
        ORDER BY id FOR UPDATE
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(&target_ids)
    .fetch_all(&mut *tx)
    .await?;

    if order_rows.len() != target_ids.len() {
        return Err(AppError::not_found("Order not found.", "ORDER_NOT_FOUND"));
    }

    let requested_outlet = payload
        .outlet_id
        .unwrap_or(order_rows[0].try_get("outlet_id")?);
    if !ctx.can_access_outlet(requested_outlet) {
        return Err(AppError::forbidden(
            "Akses outlet ditolak.",
            "FORBIDDEN_OUTLET",
        ));
    }
    let mut qris_count = 0;
    for row in &order_rows {
        if row.try_get::<Uuid, _>("outlet_id")? != requested_outlet {
            return Err(AppError::validation_field(
                "outlet_id",
                "Pesanan harus berasal dari satu outlet.",
            ));
        }
        if row
            .try_get::<String, _>("payment_method")?
            .trim()
            .eq_ignore_ascii_case("qris")
        {
            qris_count += 1;
            if matches!(
                row.try_get::<String, _>("status")?.as_str(),
                "cancelled" | "completed"
            ) {
                return Err(AppError::conflict(
                    "Pesanan telah ditutup.",
                    "ORDER_INVALID_STATE",
                ));
            }
        }
        if order_rows.len() > 1 && row.try_get::<Option<Uuid>, _>("sale_id")?.is_some() {
            return Err(AppError::conflict(
                "Pesanan telah terhubung ke transaksi.",
                "ORDER_ALREADY_CONVERTED",
            ));
        }
    }
    if qris_count > 0 && qris_count != order_rows.len() {
        return Err(AppError::conflict(
            QRIS_REVIEW_MESSAGE,
            "PAYMENT_VERIFICATION_REQUIRED",
        ));
    }
    // If single order already converted, return existing sale cleanly
    if order_rows.len() == 1 {
        if let Some(existing_sale_id) = order_rows[0].try_get::<Option<Uuid>, _>("sale_id")? {
            tx.commit().await?;
            return Ok(ApiResponse::ok(
                json!({
                    "order_id": order_rows[0].try_get::<Uuid, _>("id")?,
                    "sale": { "id": existing_sale_id, "status": "open" },
                    "sale_id": existing_sale_id,
                    "already_converted": true,
                }),
                Some("Order was already converted to a sale."),
            ));
        }
    }

    let outlet_id = requested_outlet;
    let customer_id: Option<Uuid> = order_rows
        .iter()
        .find_map(|r| r.try_get::<Option<Uuid>, _>("customer_id").ok().flatten());
    let mut subtotal = 0_i64;
    let mut discount = 0_i64;
    let mut tax = 0_i64;
    let mut notes_parts = Vec::new();
    for r in &order_rows {
        subtotal += r.try_get::<i64, _>("subtotal_minor").unwrap_or(0);
        discount += r.try_get::<i64, _>("discount_minor").unwrap_or(0);
        tax += r.try_get::<i64, _>("tax_minor").unwrap_or(0);
        if let Ok(Some(n)) = r.try_get::<Option<String>, _>("customer_notes") {
            if !n.trim().is_empty() {
                notes_parts.push(n);
            }
        }
    }
    let total = (subtotal - discount).max(0) + tax;
    let notes = if notes_parts.is_empty() {
        None
    } else {
        Some(notes_parts.join("; "))
    };

    let sale_id = Uuid::now_v7();
    let sale_ref = format!(
        "SALE-{}",
        sale_id.simple().to_string()[20..32].to_uppercase()
    );
    sqlx::query(
        r#"
        INSERT INTO sales (
            id, tenant_id, outlet_id, reference_number, status, opened_at,
            cashier_user_id, customer_id, subtotal_minor, discount_minor,
            tax_minor, total_minor, notes, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, 'open', NOW(), $5, $6, $7, $8, $9, $10, $11, NOW(), NOW())
        "#,
    )
    .bind(sale_id)
    .bind(ctx.tenant_id)
    .bind(outlet_id)
    .bind(&sale_ref)
    .bind(auth.user_id)
    .bind(customer_id)
    .bind(subtotal)
    .bind(discount)
    .bind(tax)
    .bind(total)
    .bind(&notes)
    .execute(&mut *tx)
    .await?;

    for ord in &order_rows {
        let oid: Uuid = ord.try_get("id")?;
        let item_rows = sqlx::query(
            r#"
            SELECT product_variant_id, product_name_snapshot, variant_name_snapshot,
                   quantity, unit_price_minor, subtotal_minor, notes
            FROM order_items
            WHERE tenant_id = $1 AND order_id = $2
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(oid)
        .fetch_all(&mut *tx)
        .await?;

        for item in item_rows {
            let qty_dec: Decimal = item.try_get("quantity")?;
            let unit_price: i64 = item.try_get("unit_price_minor")?;
            let line_sub: i64 = item.try_get("subtotal_minor")?;
            sqlx::query(
                r#"
                INSERT INTO sale_items (
                    id, tenant_id, sale_id, product_variant_id, product_name_snapshot,
                    variant_name_snapshot, quantity, unit_price_minor, subtotal_minor,
                    discount_minor, total_minor, notes, created_at, updated_at
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 0, $9, $10, NOW(), NOW())
                "#,
            )
            .bind(Uuid::now_v7())
            .bind(ctx.tenant_id)
            .bind(sale_id)
            .bind(item.try_get::<Uuid, _>("product_variant_id")?)
            .bind(item.try_get::<String, _>("product_name_snapshot")?)
            .bind(item.try_get::<String, _>("variant_name_snapshot")?)
            .bind(qty_dec)
            .bind(unit_price)
            .bind(line_sub)
            .bind(item.try_get::<Option<String>, _>("notes")?)
            .execute(&mut *tx)
            .await?;
        }

        sqlx::query("UPDATE orders SET status = 'converted', sale_id = $3, updated_at = NOW() WHERE tenant_id = $1 AND id = $2")
            .bind(ctx.tenant_id)
            .bind(oid)
            .bind(sale_id)
            .execute(&mut *tx)
            .await?;
    }

    write_audit_log(
        &mut tx,
        Some(ctx.tenant_id),
        Some(auth.user_id),
        "order.converted_to_sale",
        "Order",
        target_ids.first().copied(),
        None,
        Some(json!({ "sale_id": sale_id, "reference_number": sale_ref, "order_count": order_rows.len() })),
        auth.request_id.as_deref(),
        auth.client_ip.as_deref(),
        auth.user_agent.as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::success(
        json!({
            "order_id": target_ids.first().copied(),
            "sale": {
                "id": sale_id,
                "reference_number": sale_ref,
                "status": "open",
            },
            "sale_id": sale_id,
            "reference_number": sale_ref,
            "status": "open",
        }),
        Some("Order converted to POS sale."),
        StatusCode::CREATED,
    ))
}

pub async fn list_table_sessions(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<TableListQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("table.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT s.id, s.outlet_id, s.table_id, t.name AS table_name, s.booking_id,
               s.session_code, s.status, s.guest_count, s.started_at, s.ended_at
        FROM table_sessions s
        LEFT JOIN tables t ON t.id = s.table_id
        WHERE s.tenant_id = $1
          AND ($2::uuid IS NULL OR s.outlet_id = $2::uuid)
        ORDER BY s.started_at DESC
        LIMIT 100
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(query.outlet_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let started: Option<DateTime<Utc>> = r.try_get("started_at").ok();
            let ended: Option<DateTime<Utc>> = r.try_get("ended_at").ok().flatten();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "outlet_id": r.try_get::<Uuid, _>("outlet_id").ok(),
                "table_id": r.try_get::<Uuid, _>("table_id").ok(),
                "table_name": r.try_get::<Option<String>, _>("table_name").ok().flatten(),
                "booking_id": r.try_get::<Option<Uuid>, _>("booking_id").ok().flatten(),
                "session_code": r.try_get::<String, _>("session_code").ok(),
                "status": r.try_get::<String, _>("status").ok(),
                "guest_count": r.try_get::<i32, _>("guest_count").unwrap_or(1),
                "started_at": started.map(|d| d.to_rfc3339()),
                "ended_at": ended.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn create_table_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreateTableSessionRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("table.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let (id, code) = open_table_session_inner(
        &mut tx,
        ctx.tenant_id,
        payload.outlet_id,
        payload.table_id,
        payload.booking_id,
        payload.guest_count.unwrap_or(2),
        Some(auth.user_id),
    )
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::success(
        json!({ "id": id, "session_code": code, "status": "active" }),
        Some("Table session started."),
        StatusCode::CREATED,
    ))
}

pub async fn checkout_table_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(session_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("table.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let table_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT table_id FROM table_sessions WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(session_id)
    .fetch_optional(&mut *tx)
    .await?;

    let tid = table_id
        .ok_or_else(|| AppError::not_found("Table session not found.", "SESSION_NOT_FOUND"))?;
    sqlx::query(
        "UPDATE table_sessions SET status = 'closed', ended_at = NOW(), updated_at = NOW() WHERE tenant_id = $1 AND id = $2",
    )
    .bind(ctx.tenant_id)
    .bind(session_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query("UPDATE tables SET status = 'available', updated_at = NOW() WHERE tenant_id = $1 AND id = $2")
        .bind(ctx.tenant_id)
        .bind(tid)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "session_id": session_id, "status": "closed" }),
        Some("Table session checked out."),
    ))
}

// ==========================================
// PUBLIC QR TABLE ORDERING API + HTML PAGE
// ==========================================

pub async fn public_table_show(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Response, AppError> {
    let (table_id, _tenant_id, outlet_id, code, name, outlet_name, tenant_name) =
        resolve_public_table_by_token(&state, &token).await?;

    Ok(ApiResponse::ok(
        json!({
            "table_id": table_id,
            "outlet_id": outlet_id,
            "table_code": code,
            "table_name": name,
            "outlet_name": outlet_name,
            "business_name": tenant_name,
        }),
        None,
    ))
}

pub async fn public_table_menu(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Response, AppError> {
    let (_table_id, tenant_id, _outlet_id, _code, table_name, outlet_name, tenant_name) =
        resolve_public_table_by_token(&state, &token).await?;

    let mut tx = begin_tenant_tx(&state.pool, tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT p.id AS product_id, p.name AS product_name, p.description, c.name AS category_name,
               pv.id AS variant_id, pv.name AS variant_name,
               COALESCE(
                   (SELECT pr.amount FROM prices pr
                    WHERE pr.tenant_id = $1 AND pr.variant_id = pv.id AND pr.is_active = true
                    ORDER BY pr.effective_from DESC NULLS LAST LIMIT 1),
                   0
               ) AS price_minor
        FROM products p
        INNER JOIN product_variants pv ON pv.product_id = p.id AND pv.tenant_id = p.tenant_id
        LEFT JOIN categories c ON c.id = p.category_id AND c.tenant_id = p.tenant_id
        WHERE p.tenant_id = $1
          AND p.status = 'active'
          AND pv.status = 'active'
        ORDER BY c.sort_order ASC NULLS LAST, p.name ASC, pv.name ASC
        LIMIT 300
        "#,
    )
    .bind(tenant_id)
    .fetch_all(&mut *tx)
    .await?;

    let merchant_settings: Option<Value> =
        sqlx::query_scalar("SELECT settings FROM tenants WHERE id = $1 LIMIT 1")
            .bind(tenant_id)
            .fetch_optional(&mut *tx)
            .await?
            .flatten();
    tx.commit().await?;

    let static_qris = merchant_settings
        .as_ref()
        .and_then(|s| s["merchant_qris_static"].as_str())
        .map(str::trim)
        .unwrap_or("");
    let merchant_qris_configured = !static_qris.is_empty();
    let merchant_qris_enabled = state.config.public_order_qris_enabled && merchant_qris_configured;
    let merchant_qris_label = merchant_settings
        .as_ref()
        .and_then(|s| s["merchant_qris_label"].as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&tenant_name)
        .to_string();
    let payment_methods = if merchant_qris_enabled {
        vec!["qris", "cod"]
    } else {
        vec!["cod"]
    };

    let menu: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "product_id": r.try_get::<Uuid, _>("product_id").ok(),
                "product_name": r.try_get::<String, _>("product_name").ok(),
                "description": r.try_get::<Option<String>, _>("description").ok().flatten(),
                "category_name": r.try_get::<Option<String>, _>("category_name").ok().flatten(),
                "variant_id": r.try_get::<Uuid, _>("variant_id").ok(),
                "variant_name": r.try_get::<String, _>("variant_name").ok(),
                "price_minor": r.try_get::<i64, _>("price_minor").unwrap_or(0),
            })
        })
        .collect();

    Ok(ApiResponse::ok(
        json!({
            "business_name": tenant_name,
            "outlet_name": outlet_name,
            "table_name": table_name,
            "merchant_qris_configured": merchant_qris_configured,
            "merchant_qris_enabled": merchant_qris_enabled,
            "qris_verification_available": false,
            "merchant_qris_label": merchant_qris_label,
            "payment_methods": payment_methods,
            "items": menu,
        }),
        None,
    ))
}

pub async fn public_table_submit_order(
    State(state): State<AppState>,
    Path(token): Path<String>,
    Json(payload): Json<PublicSubmitOrderRequest>,
) -> Result<Response, AppError> {
    if payload.items.is_empty() {
        return Err(AppError::validation_field(
            "items",
            "Order must contain at least one item.",
        ));
    }
    let pay_method = validate_customer_payment_method(payload.payment_method.as_deref())?;
    if pay_method == "qris" && !state.config.public_order_qris_enabled {
        return Err(AppError::conflict(
            "Pembayaran QRIS mandiri belum tersedia karena jalur verifikasi pembayaran belum aktif. Silakan pilih COD / Bayar di Kasir.",
            "PUBLIC_QRIS_VERIFICATION_UNAVAILABLE",
        ));
    }

    let (table_id, tenant_id, outlet_id, _code, _table_name, _outlet_name, tenant_name) =
        resolve_public_table_by_token(&state, &token).await?;

    let order_id = Uuid::now_v7();
    let order_tail = order_id.simple().to_string()[20..32].to_uppercase();
    let order_number = format!("ORD-{order_tail}");
    let pickup_code = format!(
        "PKP-{}",
        Uuid::now_v7().simple().to_string()[20..32].to_uppercase()
    );
    let tracking_token = generate_opaque_secret(24);
    let tracking_hash = sha256_hex(&tracking_token);

    // Phase 1: short read transaction to validate variants, server prices & merchant settings
    let mut read_tx = begin_tenant_tx(&state.pool, tenant_id).await?;
    let mut subtotal_minor = 0_i64;
    let mut prepared = Vec::with_capacity(payload.items.len());

    for item in payload.items {
        let qty = item.quantity.max(1);
        let vr = sqlx::query(
            r#"
            SELECT p.name AS product_name, pv.name AS variant_name,
                   COALESCE(
                       (SELECT pr.amount FROM prices pr
                        WHERE pr.tenant_id = $1 AND pr.variant_id = pv.id AND pr.is_active = true
                        ORDER BY pr.effective_from DESC NULLS LAST LIMIT 1),
                       0
                   ) AS price_minor
            FROM product_variants pv
            INNER JOIN products p ON p.id = pv.product_id AND p.tenant_id = pv.tenant_id
            WHERE pv.tenant_id = $1 AND pv.id = $2
            LIMIT 1
            "#,
        )
        .bind(tenant_id)
        .bind(item.product_variant_id)
        .fetch_optional(&mut *read_tx)
        .await?
        .ok_or_else(|| {
            AppError::bad_request("Selected product variant not found.", "VARIANT_NOT_FOUND")
        })?;

        let unit_price: i64 = vr.try_get("price_minor")?;
        let line_sub = unit_price * i64::from(qty);
        subtotal_minor += line_sub;
        prepared.push((
            item.product_variant_id,
            vr.try_get::<String, _>("product_name")?,
            vr.try_get::<String, _>("variant_name")?,
            qty,
            unit_price,
            line_sub,
            item.notes,
            item.selected_modifiers,
        ));
    }

    let merchant_settings: Option<Value> =
        sqlx::query_scalar("SELECT settings FROM tenants WHERE id = $1 LIMIT 1")
            .bind(tenant_id)
            .fetch_optional(&mut *read_tx)
            .await?
            .flatten();
    read_tx.commit().await?;

    // Phase 2: external HTTP calls (QRIS convert / QR PNG render) outside any DB lock
    let (pay_status, dynamic_qris_payload, payment_qr_png_base64): (
        &str,
        Option<String>,
        Option<String>,
    ) = if pay_method == "qris" {
        let static_qris = merchant_settings
            .as_ref()
            .and_then(|s| s["merchant_qris_static"].as_str())
            .map(str::trim)
            .unwrap_or("");
        if static_qris.is_empty() {
            return Err(AppError::bad_request(
                "Toko belum mengonfigurasi QRIS Statis. Silakan pilih COD / Bayar di Tempat.",
                "MERCHANT_QRIS_NOT_CONFIGURED",
            ));
        }
        let amt = subtotal_minor.max(1);
        let (dyn_qris, png_b64) =
            convert_qris_via_node_or_fallback(&state, static_qris, amt).await?;
        ("pending_qris", Some(dyn_qris), png_b64)
    } else {
        ("unpaid", None, None)
    };

    let pickup_qr_png_base64 = if pay_method == "cod" {
        render_qr_png_via_service(&state, &format!("SWG-PICKUP:{pickup_code}")).await
    } else {
        None
    };

    // Phase 3: atomic DB write without holding locks across network I/O
    let mut tx = begin_tenant_tx(&state.pool, tenant_id).await?;
    let (session_id, _) =
        open_table_session_inner(&mut tx, tenant_id, outlet_id, table_id, None, 1, None).await?;

    sqlx::query(
        r#"
        INSERT INTO orders (
            id, tenant_id, outlet_id, table_id, table_session_id, order_number,
            customer_name_snapshot, customer_contact_snapshot, status,
            subtotal_minor, discount_minor, tax_minor, total_minor,
            customer_notes, idempotency_key, public_tracking_token_hash,
            source, payment_method, payment_status, pickup_code,
            pickup_qr_png_base64, dynamic_qris_payload, payment_qr_png_base64,
            created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'submitted', $9, 0, 0, $9, $10, $11, $12, 'qr_table', $13, $14, $15, $16, $17, $18, NOW(), NOW())
        "#,
    )
    .bind(order_id)
    .bind(tenant_id)
    .bind(outlet_id)
    .bind(table_id)
    .bind(session_id)
    .bind(&order_number)
    .bind(payload.customer_name.as_deref())
    .bind(payload.customer_contact.as_deref())
    .bind(subtotal_minor)
    .bind(payload.customer_notes.as_deref())
    .bind(payload.idempotency_key.as_deref())
    .bind(&tracking_hash)
    .bind(pay_method)
    .bind(pay_status)
    .bind(&pickup_code)
    .bind(&pickup_qr_png_base64)
    .bind(&dynamic_qris_payload)
    .bind(&payment_qr_png_base64)
    .execute(&mut *tx)
    .await?;

    for (vid, pname, vname, qty, unit_price, line_sub, notes, mods) in prepared {
        sqlx::query(
            r#"
            INSERT INTO order_items (
                id, tenant_id, order_id, product_variant_id, product_name_snapshot,
                variant_name_snapshot, quantity, unit_price_minor, subtotal_minor,
                notes, selected_modifiers, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, NOW(), NOW())
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(tenant_id)
        .bind(order_id)
        .bind(vid)
        .bind(&pname)
        .bind(&vname)
        .bind(Decimal::from(qty))
        .bind(unit_price)
        .bind(line_sub)
        .bind(&notes)
        .bind(&mods)
        .execute(&mut *tx)
        .await?;
    }

    let _ = enqueue_job_tx(
        &mut tx,
        "notifications",
        "notification.app",
        Some(tenant_id),
        json!({
            "type": "customer_order_created",
            "title": format!("Pesanan Masuk {order_number} ({})", pay_method.to_uppercase()),
            "message": format!("Pelanggan memesan senilai Rp{subtotal_minor} di {tenant_name} via {}.", pay_method.to_uppercase()),
            "severity": "info",
            "order_id": order_id,
            "pickup_code": if pay_method == "cod" { Some(&pickup_code) } else { None },
        }),
    )
    .await;

    tx.commit().await?;

    Ok(ApiResponse::success(
        json!({
            "order_id": order_id,
            "order_number": order_number,
            "tracking_token": tracking_token,
            "status": "submitted",
            "total_minor": subtotal_minor,
            "payment_method": pay_method,
            "payment_status": pay_status,
            "verified": false,
            "dynamic_qris_payload": dynamic_qris_payload,
            "payment_qr_png_base64": payment_qr_png_base64,
            "pickup_code": if pay_method == "cod" { Some(&pickup_code) } else { None },
            "pickup_qr_png_base64": if pay_method == "cod" { pickup_qr_png_base64 } else { None },
        }),
        Some("Order submitted."),
        StatusCode::CREATED,
    ))
}

pub async fn public_table_confirm_qris(
    State(state): State<AppState>,
    Path((token, tracking_token)): Path<(String, String)>,
) -> Result<Response, AppError> {
    let (table_id, tenant_id, outlet_id, _code, _table_name, _outlet_name, _tenant_name) =
        resolve_public_table_by_token(&state, &token).await?;

    let tracking_hash = sha256_hex(&tracking_token);
    let mut tx = begin_tenant_tx(&state.pool, tenant_id).await?;
    let r = sqlx::query(
        r#"
        SELECT id, sale_id, order_number, status, payment_method, payment_status,
               pickup_code, pickup_qr_png_base64, total_minor, metadata
        FROM orders
        WHERE tenant_id = $1
          AND outlet_id = $2
          AND table_id = $3
          AND public_tracking_token_hash = $4
        FOR UPDATE
        "#,
    )
    .bind(tenant_id)
    .bind(outlet_id)
    .bind(table_id)
    .bind(&tracking_hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Pesanan tidak ditemukan.", "ORDER_NOT_FOUND"))?;

    let order_id: Uuid = r.try_get("id")?;
    let order_status: String = r.try_get("status")?;
    let pay_method: String = r.try_get("payment_method")?;
    if !pay_method.trim().eq_ignore_ascii_case("qris") {
        return Err(AppError::bad_request(
            "Konfirmasi QRIS hanya berlaku untuk pesanan QRIS.",
            "NOT_QRIS_ORDER",
        ));
    }

    let order_number: String = r.try_get("order_number")?;
    let existing_sale_id: Option<Uuid> = r.try_get("sale_id").ok().flatten();
    let current_pay_status: String = r
        .try_get::<String, _>("payment_status")
        .unwrap_or_else(|_| "pending_qris".to_string());
    let total_minor: i64 = r.try_get("total_minor").unwrap_or(0);
    let pickup_code: Option<String> = r.try_get("pickup_code").ok().flatten();
    let pickup_qr_png: Option<String> = r.try_get("pickup_qr_png_base64").ok().flatten();
    let metadata: Option<Value> = r.try_get("metadata").ok().flatten();

    // Check independent verification from the unified server-side rule.
    // Self-confirmation or legacy `orders.payment_status = 'paid'` without evidence NEVER marks verified.
    let verif = evaluate_qris_order_verification(
        &mut tx,
        &QrisVerificationOrderInput {
            tenant_id,
            outlet_id,
            sale_id: existing_sale_id,
            order_status: &order_status,
            payment_method: &pay_method,
            raw_payment_status: &current_pay_status,
            order_total_minor: total_minor,
        },
    )
    .await?;

    if verif.is_verified() {
        if current_pay_status != "paid" {
            sqlx::query(
                r#"
                UPDATE orders
                SET payment_status = 'paid',
                    paid_at = COALESCE(paid_at, NOW()),
                    updated_at = NOW()
                WHERE tenant_id = $1 AND id = $2
                "#,
            )
            .bind(tenant_id)
            .bind(order_id)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;

        return Ok(ApiResponse::ok(
            json!({
                "order_id": order_id,
                "order_number": order_number,
                "payment_method": "qris",
                "payment_status": "paid",
                "verified": true,
                "verification_status": verif.status.as_code(),
                "pickup_code": pickup_code,
                "pickup_qr_png_base64": pickup_qr_png,
            }),
            Some("Pembayaran QRIS sudah terverifikasi oleh penerima. Tunjukkan QR Pengambilan ke merchant."),
        ));
    }

    // Record at most one idempotent check-request marker without altering historical payment columns
    // and without claiming a ticket or payment settlement.
    let already_requested = metadata
        .as_ref()
        .and_then(|m| m.get("customer_check_requested"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !already_requested && order_status != "cancelled" {
        sqlx::query(
            r#"
            UPDATE orders
            SET metadata = COALESCE(metadata, '{}'::jsonb)
                || jsonb_build_object(
                    'customer_check_requested', true,
                    'customer_check_requested_at', NOW()
                ),
                updated_at = NOW()
            WHERE tenant_id = $1 AND id = $2
            "#,
        )
        .bind(tenant_id)
        .bind(order_id)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;

    Err(AppError::conflict(
        QRIS_REVIEW_MESSAGE,
        "PAYMENT_VERIFICATION_REQUIRED",
    ))
}

pub async fn public_table_order_status(
    State(state): State<AppState>,
    Path((token, tracking_token)): Path<(String, String)>,
) -> Result<Response, AppError> {
    let (table_id, tenant_id, outlet_id, _code, _table_name, _outlet_name, _tenant_name) =
        resolve_public_table_by_token(&state, &token).await?;

    let tracking_hash = sha256_hex(&tracking_token);
    let mut tx = begin_tenant_tx(&state.pool, tenant_id).await?;
    let r = sqlx::query(
        r#"
        SELECT id, sale_id, order_number, status, payment_method, payment_status, pickup_code, total_minor,
               created_at::timestamptz AS created_at,
               updated_at::timestamptz AS updated_at
        FROM orders
        WHERE tenant_id = $1
          AND outlet_id = $2
          AND table_id = $3
          AND public_tracking_token_hash = $4
        LIMIT 1
        "#,
    )
    .bind(tenant_id)
    .bind(outlet_id)
    .bind(table_id)
    .bind(&tracking_hash)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Order tracking token not found.", "ORDER_NOT_FOUND"))?;

    let sale_id: Option<Uuid> = r.try_get("sale_id").ok().flatten();
    let order_status: String = r.try_get("status")?;
    let total_minor: i64 = r.try_get("total_minor")?;
    let created: DateTime<Utc> = r.try_get("created_at")?;
    let updated: DateTime<Utc> = r.try_get("updated_at")?;
    let pay_method = r
        .try_get::<String, _>("payment_method")
        .unwrap_or_else(|_| "cod".to_string());
    let raw_pay_status = r
        .try_get::<String, _>("payment_status")
        .unwrap_or_else(|_| "unpaid".to_string());

    let verif = evaluate_qris_order_verification(
        &mut tx,
        &QrisVerificationOrderInput {
            tenant_id,
            outlet_id,
            sale_id,
            order_status: &order_status,
            payment_method: &pay_method,
            raw_payment_status: &raw_pay_status,
            order_total_minor: total_minor,
        },
    )
    .await?;
    tx.commit().await?;

    let is_qris = pay_method.trim().eq_ignore_ascii_case("qris");
    let is_verified = if is_qris {
        verif.is_verified()
    } else {
        raw_pay_status == "paid"
    };
    let safe_pay_status = verif.safe_display_payment_status(&raw_pay_status);
    let raw_pickup_code = r.try_get::<Option<String>, _>("pickup_code").ok().flatten();
    let pickup_code = if verif.expose_pickup_credentials() {
        raw_pickup_code
    } else {
        None
    };

    Ok(ApiResponse::ok(
        json!({
            "order_id": r.try_get::<Uuid, _>("id")?,
            "order_number": r.try_get::<String, _>("order_number")?,
            "status": order_status,
            "payment_method": pay_method,
            "payment_status": safe_pay_status,
            "verified": is_verified,
            "verification_status": verif.status.as_code(),
            "verification_message": verif.verification_message(),
            "pickup_code": pickup_code,
            "total_minor": total_minor,
            "created_at": created.to_rfc3339(),
            "updated_at": updated.to_rfc3339(),
        }),
        None,
    ))
}

pub async fn public_order_html_page(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Response {
    match resolve_public_table_by_token(&state, &token).await {
        Ok((_, _, _, code, table_name, outlet_name, tenant_name)) => {
            let safe_token = escape_html(&token);
            let safe_biz = escape_html(&tenant_name);
            let safe_outlet = escape_html(&outlet_name);
            let safe_table = escape_html(&format!("{} ({})", table_name, code));
            let html = format!(
                r#"<!doctype html>
<html lang="id">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>Pesan {safe_table} - {safe_biz}</title>
  <link href="https://cdn.jsdelivr.net/npm/bootstrap@5.3.3/dist/css/bootstrap.min.css" rel="stylesheet" />
</head>
<body class="bg-light">
  <div class="container py-4" style="max-width: 720px;">
    <div class="card shadow-sm border-0 mb-3">
      <div class="card-body">
        <span class="badge text-bg-primary mb-2">Pesan &amp; Ambil di Toko</span>
        <h1 class="h4 fw-bold mb-1">{safe_biz}</h1>
        <p class="text-muted mb-0">{safe_outlet} &bull; <strong>{safe_table}</strong></p>
      </div>
    </div>
    <div id="menu-root" class="vstack gap-2">Memuat daftar menu...</div>
    <div class="card shadow-sm border-0 mt-3">
      <div class="card-body">
        <div class="mb-2">
          <label class="form-label fw-semibold">Nama Pemesan</label>
          <input id="cust-name" class="form-control" placeholder="Contoh: Ibu Sari" />
        </div>
        <div class="mb-3">
          <label class="form-label fw-semibold">Metode Pembayaran (Hanya QRIS / COD)</label>
          <div class="d-flex gap-2" id="pay-methods">
            <div class="form-check border rounded p-2 px-3 flex-fill" id="opt-qris-wrap">
              <input class="form-check-input" type="radio" name="pay_method" id="pay-qris" value="qris" />
              <label class="form-check-label fw-semibold" for="pay-qris">QRIS Toko</label>
            </div>
            <div class="form-check border rounded p-2 px-3 flex-fill">
              <input class="form-check-input" type="radio" name="pay_method" id="pay-cod" value="cod" checked />
              <label class="form-check-label fw-semibold" for="pay-cod">COD / Bayar di Tempat</label>
            </div>
          </div>
        </div>
        <button id="submit-btn" class="btn btn-primary w-100 fw-semibold">Kirim Pesanan</button>
        <div id="order-status" class="mt-3"></div>
      </div>
    </div>
  </div>
  <script>
    const token = "{safe_token}";
    const cart = new Map();
    const prices = new Map();
    function selectedPayMethod() {{
      return document.querySelector('input[name="pay_method"]:checked')?.value || "cod";
    }}
    function updateSubmitText() {{
      let qty = 0, total = 0;
      for (const [vid, q] of cart.entries()) {{
        qty += q;
        total += (prices.get(vid) || 0) * q;
      }}
      document.getElementById("submit-btn").textContent = qty
        ? `Pesan Sekarang (${{qty}} item - Rp ${{total.toLocaleString("id-ID")}})`
        : "Kirim Pesanan";
    }}
    function renderPickupQr(data) {{
      const box = document.getElementById("order-status");
      box.className = "card border-success bg-success-subtle mt-3";
      const imgHtml = data.pickup_qr_png_base64
        ? `<img src="data:image/png;base64,${{data.pickup_qr_png_base64}}" class="img-fluid rounded border bg-white p-2 my-2" style="max-width:220px;" />`
        : "";
      const note = data.payment_method === "qris"
        ? "Pembayaran QRIS selesai! Tunjukkan QR Pengambilan ini ke kasir/merchant."
        : "Pesanan COD dibuat! Tunjukkan QR Pengambilan ini dan bayar tunai saat ambil.";
      box.innerHTML = `<div class="card-body text-center">
        <div class="badge text-bg-success mb-2">QR PENGAMBILAN PESANAN</div>
        <h5 class="fw-bold mb-1">${{data.order_number || ""}}</h5>
        <div class="font-monospace fw-bold text-primary fs-5">${{data.pickup_code || ""}}</div>
        ${{imgHtml}}
        <p class="small mb-0 text-dark">${{note}}</p>
      </div>`;
    }}
    async function loadMenu() {{
      const res = await fetch(`/api/v1/public/tables/${{encodeURIComponent(token)}}/menu`);
      const json = await res.json();
      const qrisEnabled = Boolean(json?.data?.merchant_qris_enabled);
      const qrisWrap = document.getElementById("opt-qris-wrap");
      const qrisRadio = document.getElementById("pay-qris");
      if (!qrisEnabled) {{
        qrisRadio.disabled = true;
        qrisWrap.classList.add("opacity-50");
        qrisWrap.querySelector("label").textContent = "QRIS Toko (Bayar & verifikasi langsung di kasir)";
      }} else {{
        qrisRadio.checked = true;
      }}
      const root = document.getElementById("menu-root");
      const items = json?.data?.items || [];
      if (!items.length) {{ root.textContent = "Menu belum tersedia."; return; }}
      root.innerHTML = "";
      for (const item of items) {{
        prices.set(item.variant_id, item.price_minor || 0);
        const card = document.createElement("div");
        card.className = "card border-0 shadow-sm";
        card.innerHTML = `<div class="card-body d-flex justify-content-between align-items-center">
          <div><div class="fw-semibold"></div><small class="text-muted"></small></div>
          <div class="d-flex align-items-center gap-2"><span class="fw-bold">Rp ${{(item.price_minor || 0).toLocaleString("id-ID")}}</span>
          <button class="btn btn-sm btn-outline-primary">+</button></div></div>`;
        card.querySelector(".fw-semibold").textContent = item.product_name + " - " + item.variant_name;
        card.querySelector("small").textContent = item.category_name || "Menu";
        card.querySelector("button").onclick = () => {{
          cart.set(item.variant_id, (cart.get(item.variant_id) || 0) + 1);
          updateSubmitText();
        }};
        root.appendChild(card);
      }}
    }}
    document.getElementById("submit-btn").onclick = async () => {{
      if (!cart.size) return alert("Pilih minimal 1 menu.");
      const items = Array.from(cart.entries()).map(([product_variant_id, quantity]) => ({{ product_variant_id, quantity }}));
      const payment_method = selectedPayMethod();
      const res = await fetch(`/api/v1/public/tables/${{encodeURIComponent(token)}}/orders`, {{
        method: "POST",
        headers: {{ "Content-Type": "application/json" }},
        body: JSON.stringify({{ customer_name: document.getElementById("cust-name").value || "Tamu Meja", payment_method, items }})
      }});
      const json = await res.json();
      const box = document.getElementById("order-status");
      if (!res.ok) {{
        box.className = "alert alert-danger mt-3";
        box.textContent = json.message || "Gagal mengirim pesanan.";
        return;
      }}
      cart.clear();
      updateSubmitText();
      const d = json.data;
      if (d.payment_method === "cod") {{
        renderPickupQr(d);
      }} else {{
        box.className = "card border-primary mt-3";
        const qrisImg = d.payment_qr_png_base64
          ? `<img src="data:image/png;base64,${{d.payment_qr_png_base64}}" class="img-fluid rounded border bg-white p-2 my-2" style="max-width:220px;" />`
          : "";
        box.innerHTML = `<div class="card-body text-center">
          <div class="badge text-bg-primary mb-2">SCAN QRIS TOKO (${{d.order_number}})</div>
          <div class="h4 fw-bold text-primary">Rp ${{(d.total_minor || 0).toLocaleString("id-ID")}}</div>
          ${{qrisImg}}
          <p class="small text-muted">Bayar sesuai nominal via QRIS. Setelah membayar, tekan tombol di bawah untuk memeriksa apakah pembayaran Anda sudah diverifikasi kasir/sistem.</p>
          <button id="confirm-qris-btn" class="btn btn-outline-primary w-100 fw-semibold">Cek Status Pembayaran QRIS</button>
          <div id="qris-check-feedback" class="mt-2"></div>
        </div>`;
        document.getElementById("confirm-qris-btn").onclick = async () => {{
          const fb = document.getElementById("qris-check-feedback");
          try {{
            const cRes = await fetch(`/api/v1/public/tables/${{encodeURIComponent(token)}}/orders/${{encodeURIComponent(d.tracking_token)}}/confirm-qris`, {{
              method: "POST"
            }});
            const cJson = await cRes.json().catch(() => ({{}}));
            if (cRes.ok && cJson?.data?.verified === true && cJson?.data?.payment_status === "paid" && cJson?.data?.pickup_code) {{
              renderPickupQr(cJson.data);
            }} else if (cRes.status === 409) {{
              fb.className = "alert alert-warning text-start small mb-0 mt-2";
              fb.textContent = cJson?.message || "Pembayaran perlu diperiksa oleh merchant. Jangan bayar ulang.";
            }} else {{
              fb.className = "alert alert-danger text-start small mb-0 mt-2";
              fb.textContent = cJson?.message || "Pembayaran perlu diperiksa oleh merchant. Jangan bayar ulang.";
            }}
          }} catch (_err) {{
            fb.className = "alert alert-danger text-start small mb-0 mt-2";
            fb.textContent = "Koneksi terputus saat memeriksa status pembayaran. Pembayaran perlu diperiksa oleh merchant. Jangan bayar ulang.";
          }}
        }};
      }}
    }};
    loadMenu();
  </script>
</body>
</html>"#
            );
            Html(html).into_response()
        }
        Err(_) => (
            StatusCode::NOT_FOUND,
            Html("<!doctype html><html><body style='font-family:sans-serif;padding:40px'><h2>QR Meja Tidak Valid</h2><p>Link meja tidak ditemukan atau sudah dinonaktifkan.</p></body></html>".to_string()),
        )
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn time_ranges_overlap_detects_concurrent_table_bookings() {
        let t1 = Utc.with_ymd_and_hms(2026, 12, 16, 12, 0, 0).unwrap();
        let t2 = Utc.with_ymd_and_hms(2026, 12, 16, 14, 0, 0).unwrap();
        let t3 = Utc.with_ymd_and_hms(2026, 12, 16, 13, 0, 0).unwrap();
        let t4 = Utc.with_ymd_and_hms(2026, 12, 16, 15, 0, 0).unwrap();
        let t5 = Utc.with_ymd_and_hms(2026, 12, 16, 16, 0, 0).unwrap();

        assert!(time_ranges_overlap(t1, t2, t3, t4));
        assert!(!time_ranges_overlap(t1, t2, t2, t4));
        assert!(!time_ranges_overlap(t1, t2, t4, t5));
    }

    #[test]
    fn normalize_pickup_code_strips_prefix_and_uppercases() {
        assert_eq!(
            normalize_pickup_code(" swg-pickup:pkp-12ab34cd "),
            "PKP-12AB34CD"
        );
        assert_eq!(normalize_pickup_code("pkp-99ff"), "PKP-99FF");
    }

    #[test]
    fn validate_customer_payment_method_only_allows_qris_or_cod() {
        assert_eq!(validate_customer_payment_method(None).unwrap(), "cod");
        assert_eq!(
            validate_customer_payment_method(Some("cod")).unwrap(),
            "cod"
        );
        assert_eq!(
            validate_customer_payment_method(Some("QRIS")).unwrap(),
            "qris"
        );
        assert!(validate_customer_payment_method(Some("midtrans")).is_err());
        assert!(validate_customer_payment_method(Some("bank_transfer")).is_err());
    }
}
