use crate::{
    db::{begin_tenant_tx, write_audit_log},
    error::AppError,
    middleware_auth::{AuthUserContext, TenantContext},
    response::ApiResponse,
    security::normalize_phone,
    AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::Response,
    Json,
};
use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CustomerListQuery {
    pub search: Option<String>,
    pub per_page: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateCustomerRequest {
    pub name: String,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub notes: Option<String>,
    pub is_active: Option<bool>,
    pub marketing_opt_in: Option<bool>,
    pub whatsapp_opt_in: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateCustomerRequest {
    pub name: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub notes: Option<String>,
    pub is_active: Option<bool>,
    pub marketing_opt_in: Option<bool>,
    pub whatsapp_opt_in: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProgramRequest {
    pub name: Option<String>,
    pub status: Option<String>,
    pub points_per_currency: Option<i32>,
    pub earn_unit_amount_minor: Option<i64>,
    pub minimum_earn_amount_minor: Option<i64>,
    pub redemption_value_minor: Option<i64>,
    pub rounding_policy: Option<String>,
    pub expiration_days: Option<i32>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTierRequest {
    pub name: String,
    pub rank: Option<i32>,
    pub min_points_earned: Option<i64>,
    pub multiplier_bps: Option<i32>,
    pub perks: Option<Value>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateTierRequest {
    pub name: Option<String>,
    pub rank: Option<i32>,
    pub min_points_earned: Option<i64>,
    pub multiplier_bps: Option<i32>,
    pub perks: Option<Value>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct CreateRewardRequest {
    pub name: String,
    pub description: Option<String>,
    pub points_cost: i64,
    pub reward_type: Option<String>,
    pub discount_amount_minor: Option<i64>,
    pub discount_percent: Option<i32>,
    pub min_purchase_minor: Option<i64>,
    pub stock: Option<i32>,
    pub validity_days: Option<i32>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateRewardRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub points_cost: Option<i64>,
    pub reward_type: Option<String>,
    pub discount_amount_minor: Option<i64>,
    pub discount_percent: Option<i32>,
    pub min_purchase_minor: Option<i64>,
    pub stock: Option<i32>,
    pub validity_days: Option<i32>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct AdjustPointsRequest {
    pub points: i64,
    #[serde(rename = "type")]
    pub ledger_type: Option<String>,
    #[serde(alias = "reason")]
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RedeemRewardRequest {
    pub reward_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct ValidateVoucherRequest {
    pub code: String,
    pub subtotal_minor: Option<i64>,
    pub customer_id: Option<Uuid>,
}

async fn ensure_loyalty_program(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: Uuid,
) -> Result<Uuid, AppError> {
    if let Some(id) = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM loyalty_programs WHERE tenant_id = $1 LIMIT 1",
    )
    .bind(tenant_id)
    .fetch_optional(&mut **tx)
    .await?
    {
        return Ok(id);
    }

    let program_id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO loyalty_programs (
            id, tenant_id, name, status, points_per_currency, earn_unit_amount_minor,
            minimum_earn_amount_minor, redemption_value_minor, rounding_policy,
            is_active, created_at, updated_at
        )
        VALUES ($1, $2, 'Program Loyalitas Pelanggan', 'active', 1, 100000, 1000000, 10000, 'floor', true, NOW(), NOW())
        "#,
    )
    .bind(program_id)
    .bind(tenant_id)
    .execute(&mut **tx)
    .await?;

    Ok(program_id)
}

async fn ensure_customer_loyalty_account(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: Uuid,
    customer_id: Uuid,
) -> Result<(Uuid, Uuid), AppError> {
    let program_id = ensure_loyalty_program(tx, tenant_id).await?;
    if let Some(id) = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM customer_loyalty_accounts WHERE tenant_id = $1 AND customer_id = $2 LIMIT 1",
    )
    .bind(tenant_id)
    .bind(customer_id)
    .fetch_optional(&mut **tx)
    .await?
    {
        return Ok((id, program_id));
    }

    let base_tier_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM loyalty_tiers WHERE tenant_id = $1 AND loyalty_program_id = $2 AND is_active = true ORDER BY rank ASC LIMIT 1",
    )
    .bind(tenant_id)
    .bind(program_id)
    .fetch_optional(&mut **tx)
    .await?;

    let account_id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO customer_loyalty_accounts (
            id, tenant_id, customer_id, loyalty_program_id, tier_id,
            current_balance, lifetime_earned, lifetime_redeemed, status, joined_at, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, 0, 0, 0, 'active', NOW(), NOW(), NOW())
        "#,
    )
    .bind(account_id)
    .bind(tenant_id)
    .bind(customer_id)
    .bind(program_id)
    .bind(base_tier_id)
    .execute(&mut **tx)
    .await?;

    Ok((account_id, program_id))
}

pub async fn list_customers(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<CustomerListQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("customer.view")?;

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
        SELECT id, tenant_id, name, phone, email, notes, is_active, marketing_opt_in,
               whatsapp_opt_in, whatsapp_opted_out, created_at
        FROM customers
        WHERE tenant_id = $1
          AND ($2::text IS NULL
               OR LOWER(name) LIKE $2::text
               OR LOWER(COALESCE(phone, '')) LIKE $2::text
               OR LOWER(COALESCE(email, '')) LIKE $2::text)
        ORDER BY name ASC
        LIMIT $3
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(&search_pattern)
    .bind(limit)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let created: Option<DateTime<Utc>> = r.try_get("created_at").ok();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "tenant_id": r.try_get::<Uuid, _>("tenant_id").ok(),
                "name": r.try_get::<String, _>("name").ok(),
                "phone": r.try_get::<Option<String>, _>("phone").ok().flatten(),
                "email": r.try_get::<Option<String>, _>("email").ok().flatten(),
                "notes": r.try_get::<Option<String>, _>("notes").ok().flatten(),
                "is_active": r.try_get::<bool, _>("is_active").unwrap_or(true),
                "marketing_opt_in": r.try_get::<bool, _>("marketing_opt_in").unwrap_or(false),
                "whatsapp_opt_in": r.try_get::<bool, _>("whatsapp_opt_in").unwrap_or(false),
                "whatsapp_opted_out": r.try_get::<bool, _>("whatsapp_opted_out").unwrap_or(false),
                "created_at": created.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn create_customer(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreateCustomerRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("customer.create")?;

    let name = payload.name.trim();
    if name.is_empty() {
        return Err(AppError::validation_field(
            "name",
            "Customer name is required.",
        ));
    }

    let phone = payload
        .phone
        .as_deref()
        .map(normalize_phone)
        .filter(|s| !s.is_empty());
    let email = payload
        .email
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let id = Uuid::now_v7();
    let is_active = payload.is_active.unwrap_or(true);
    let marketing = payload.marketing_opt_in.unwrap_or(false);
    let wa_opt = payload.whatsapp_opt_in.unwrap_or(false);

    sqlx::query(
        r#"
        INSERT INTO customers (
            id, tenant_id, name, phone, email, notes, is_active,
            marketing_opt_in, whatsapp_opt_in, whatsapp_opted_out, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, false, NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(name)
    .bind(&phone)
    .bind(&email)
    .bind(payload.notes.as_deref())
    .bind(is_active)
    .bind(marketing)
    .bind(wa_opt)
    .execute(&mut *tx)
    .await?;

    write_audit_log(
        &mut tx,
        Some(ctx.tenant_id),
        Some(auth.user_id),
        "customer.created",
        "Customer",
        Some(id),
        None,
        Some(json!({ "name": name, "phone": phone, "email": email })),
        auth.request_id.as_deref(),
        auth.client_ip.as_deref(),
        auth.user_agent.as_deref(),
    )
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::success(
        json!({
            "id": id,
            "tenant_id": ctx.tenant_id,
            "name": name,
            "phone": phone,
            "email": email,
            "notes": payload.notes,
            "is_active": is_active,
            "marketing_opt_in": marketing,
            "whatsapp_opt_in": wa_opt,
        }),
        Some("Customer created."),
        StatusCode::CREATED,
    ))
}

pub async fn show_customer(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(customer_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("customer.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let r = sqlx::query(
        r#"
        SELECT id, tenant_id, name, phone, email, notes, is_active,
               marketing_opt_in, whatsapp_opt_in, whatsapp_opted_out, created_at
        FROM customers
        WHERE tenant_id = $1 AND id = $2
        LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(customer_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Customer not found.", "CUSTOMER_NOT_FOUND"))?;
    tx.commit().await?;

    let created: Option<DateTime<Utc>> = r.try_get("created_at").ok();
    Ok(ApiResponse::ok(
        json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "tenant_id": r.try_get::<Uuid, _>("tenant_id")?,
            "name": r.try_get::<String, _>("name")?,
            "phone": r.try_get::<Option<String>, _>("phone")?,
            "email": r.try_get::<Option<String>, _>("email")?,
            "notes": r.try_get::<Option<String>, _>("notes")?,
            "is_active": r.try_get::<bool, _>("is_active")?,
            "marketing_opt_in": r.try_get::<bool, _>("marketing_opt_in")?,
            "whatsapp_opt_in": r.try_get::<bool, _>("whatsapp_opt_in").unwrap_or(false),
            "whatsapp_opted_out": r.try_get::<bool, _>("whatsapp_opted_out").unwrap_or(false),
            "created_at": created.map(|d| d.to_rfc3339()),
        }),
        None,
    ))
}

pub async fn update_customer(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(customer_id): Path<Uuid>,
    Json(payload): Json<UpdateCustomerRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("customer.update")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let existing = sqlx::query(
        "SELECT id, name, phone, email, notes, is_active, marketing_opt_in, whatsapp_opt_in FROM customers WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(customer_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Customer not found.", "CUSTOMER_NOT_FOUND"))?;

    let name = payload
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| existing.try_get::<String, _>("name").unwrap_or_default());
    let phone = match payload.phone.as_deref() {
        Some(p) => {
            let norm = normalize_phone(p);
            if norm.is_empty() {
                None
            } else {
                Some(norm)
            }
        }
        None => existing
            .try_get::<Option<String>, _>("phone")
            .ok()
            .flatten(),
    };
    let email = match payload.email.as_deref() {
        Some(e) => {
            let t = e.trim().to_lowercase();
            if t.is_empty() {
                None
            } else {
                Some(t)
            }
        }
        None => existing
            .try_get::<Option<String>, _>("email")
            .ok()
            .flatten(),
    };
    let notes = payload.notes.or_else(|| {
        existing
            .try_get::<Option<String>, _>("notes")
            .ok()
            .flatten()
    });
    let is_active = payload
        .is_active
        .unwrap_or_else(|| existing.try_get::<bool, _>("is_active").unwrap_or(true));
    let marketing = payload.marketing_opt_in.unwrap_or_else(|| {
        existing
            .try_get::<bool, _>("marketing_opt_in")
            .unwrap_or(false)
    });
    let wa_opt = payload.whatsapp_opt_in.unwrap_or_else(|| {
        existing
            .try_get::<bool, _>("whatsapp_opt_in")
            .unwrap_or(false)
    });

    sqlx::query(
        r#"
        UPDATE customers
        SET name = $3, phone = $4, email = $5, notes = $6, is_active = $7,
            marketing_opt_in = $8, whatsapp_opt_in = $9, updated_at = NOW()
        WHERE tenant_id = $1 AND id = $2
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(customer_id)
    .bind(&name)
    .bind(&phone)
    .bind(&email)
    .bind(&notes)
    .bind(is_active)
    .bind(marketing)
    .bind(wa_opt)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": customer_id,
            "tenant_id": ctx.tenant_id,
            "name": name,
            "phone": phone,
            "email": email,
            "notes": notes,
            "is_active": is_active,
            "marketing_opt_in": marketing,
            "whatsapp_opt_in": wa_opt,
        }),
        Some("Customer updated."),
    ))
}

pub async fn customer_history(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(customer_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("customer.history.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT s.id, s.outlet_id, o.name AS outlet_name, s.reference_number,
               s.status, s.total_minor, s.finalized_at, s.created_at
        FROM sales s
        LEFT JOIN outlets o ON o.id = s.outlet_id AND o.tenant_id = s.tenant_id
        WHERE s.tenant_id = $1 AND s.customer_id = $2
        ORDER BY s.created_at DESC
        LIMIT 50
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(customer_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let finalized: Option<DateTime<Utc>> = r.try_get("finalized_at").ok().flatten();
            let created: Option<DateTime<Utc>> = r.try_get("created_at").ok();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "outlet_id": r.try_get::<Uuid, _>("outlet_id").ok(),
                "outlet_name": r.try_get::<Option<String>, _>("outlet_name").ok().flatten(),
                "reference_number": r.try_get::<String, _>("reference_number").ok(),
                "status": r.try_get::<String, _>("status").ok(),
                "total_minor": r.try_get::<i64, _>("total_minor").unwrap_or(0),
                "finalized_at": finalized.map(|d| d.to_rfc3339()),
                "created_at": created.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn customer_summary(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(customer_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("customer.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let customer = sqlx::query(
        "SELECT id, name, phone, email FROM customers WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(customer_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Customer not found.", "CUSTOMER_NOT_FOUND"))?;

    let stats = sqlx::query(
        r#"
        SELECT COUNT(*) AS visit_count,
               COALESCE(SUM(total_minor), 0)::BIGINT AS total_spend_minor,
               MAX(finalized_at) AS last_visit_at
        FROM sales
        WHERE tenant_id = $1 AND customer_id = $2 AND status = 'finalized'
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(customer_id)
    .fetch_one(&mut *tx)
    .await?;

    let points_balance: Option<i64> = sqlx::query_scalar(
        "SELECT current_balance FROM customer_loyalty_accounts WHERE tenant_id = $1 AND customer_id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(customer_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;

    let last_visit: Option<DateTime<Utc>> = stats.try_get("last_visit_at").ok().flatten();
    let visits: i64 = stats.try_get("visit_count").unwrap_or(0);
    let total_spend: i64 = stats.try_get("total_spend_minor").unwrap_or(0);

    Ok(ApiResponse::ok(
        json!({
            "customer_id": customer.try_get::<Uuid, _>("id")?,
            "name": customer.try_get::<String, _>("name")?,
            "phone": customer.try_get::<Option<String>, _>("phone")?,
            "email": customer.try_get::<Option<String>, _>("email")?,
            "transaction_count": visits,
            "total_spend_minor": total_spend,
            "average_order_value_minor": if visits > 0 { total_spend / visits } else { 0 },
            "last_visit_at": last_visit.map(|d| d.to_rfc3339()),
            "loyalty_points": points_balance.unwrap_or(0),
        }),
        None,
    ))
}

// ==========================================
// LOYALTY DOMAIN
// ==========================================

pub async fn show_program(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("loyalty.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let program_id = ensure_loyalty_program(&mut tx, ctx.tenant_id).await?;
    let row = sqlx::query(
        r#"
        SELECT id, tenant_id, name, status, points_per_currency, earn_unit_amount_minor,
               minimum_earn_amount_minor, redemption_value_minor, rounding_policy,
               expiration_days, is_active
        FROM loyalty_programs
        WHERE id = $1
        "#,
    )
    .bind(program_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": row.try_get::<Uuid, _>("id")?,
            "tenant_id": row.try_get::<Uuid, _>("tenant_id")?,
            "name": row.try_get::<String, _>("name")?,
            "status": row.try_get::<String, _>("status")?,
            "points_per_currency": row.try_get::<i32, _>("points_per_currency")?,
            "earn_unit_amount_minor": row.try_get::<i64, _>("earn_unit_amount_minor")?,
            "minimum_earn_amount_minor": row.try_get::<i64, _>("minimum_earn_amount_minor")?,
            "redemption_value_minor": row.try_get::<i64, _>("redemption_value_minor")?,
            "rounding_policy": row.try_get::<String, _>("rounding_policy")?,
            "expiration_days": row.try_get::<Option<i32>, _>("expiration_days")?,
            "is_active": row.try_get::<bool, _>("is_active")?,
        }),
        None,
    ))
}

pub async fn update_program(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<UpdateProgramRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("loyalty.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let program_id = ensure_loyalty_program(&mut tx, ctx.tenant_id).await?;
    let existing = sqlx::query(
        "SELECT name, status, points_per_currency, earn_unit_amount_minor, minimum_earn_amount_minor, redemption_value_minor, rounding_policy, expiration_days, is_active FROM loyalty_programs WHERE id = $1",
    )
    .bind(program_id)
    .fetch_one(&mut *tx)
    .await?;

    let name = payload
        .name
        .unwrap_or_else(|| existing.try_get::<String, _>("name").unwrap_or_default());
    let status = payload.status.unwrap_or_else(|| {
        existing
            .try_get::<String, _>("status")
            .unwrap_or_else(|_| "active".into())
    });
    let points_per_currency = payload.points_per_currency.unwrap_or_else(|| {
        existing
            .try_get::<i32, _>("points_per_currency")
            .unwrap_or(1)
    });
    let earn_unit = payload.earn_unit_amount_minor.unwrap_or_else(|| {
        existing
            .try_get::<i64, _>("earn_unit_amount_minor")
            .unwrap_or(100000)
    });
    let min_earn = payload.minimum_earn_amount_minor.unwrap_or_else(|| {
        existing
            .try_get::<i64, _>("minimum_earn_amount_minor")
            .unwrap_or(1000000)
    });
    let redeem_val = payload.redemption_value_minor.unwrap_or_else(|| {
        existing
            .try_get::<i64, _>("redemption_value_minor")
            .unwrap_or(10000)
    });
    let rounding = payload.rounding_policy.unwrap_or_else(|| {
        existing
            .try_get::<String, _>("rounding_policy")
            .unwrap_or_else(|_| "floor".into())
    });
    let exp_days = payload.expiration_days.or_else(|| {
        existing
            .try_get::<Option<i32>, _>("expiration_days")
            .ok()
            .flatten()
    });
    let is_active = payload
        .is_active
        .unwrap_or_else(|| existing.try_get::<bool, _>("is_active").unwrap_or(true));

    sqlx::query(
        r#"
        UPDATE loyalty_programs
        SET name = $2, status = $3, points_per_currency = $4, earn_unit_amount_minor = $5,
            minimum_earn_amount_minor = $6, redemption_value_minor = $7, rounding_policy = $8,
            expiration_days = $9, is_active = $10, updated_at = NOW()
        WHERE id = $1
        "#,
    )
    .bind(program_id)
    .bind(&name)
    .bind(&status)
    .bind(points_per_currency)
    .bind(earn_unit)
    .bind(min_earn)
    .bind(redeem_val)
    .bind(&rounding)
    .bind(exp_days)
    .bind(is_active)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": program_id,
            "tenant_id": ctx.tenant_id,
            "name": name,
            "status": status,
            "points_per_currency": points_per_currency,
            "earn_unit_amount_minor": earn_unit,
            "minimum_earn_amount_minor": min_earn,
            "redemption_value_minor": redeem_val,
            "rounding_policy": rounding,
            "expiration_days": exp_days,
            "is_active": is_active,
        }),
        Some("Loyalty program updated."),
    ))
}

pub async fn list_tiers(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("loyalty.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        "SELECT id, loyalty_program_id, name, rank, min_points_earned, multiplier_bps, perks, is_active FROM loyalty_tiers WHERE tenant_id = $1 ORDER BY rank ASC",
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
                "loyalty_program_id": r.try_get::<Uuid, _>("loyalty_program_id").ok(),
                "name": r.try_get::<String, _>("name").ok(),
                "rank": r.try_get::<i32, _>("rank").unwrap_or(1),
                "min_points_earned": r.try_get::<i64, _>("min_points_earned").unwrap_or(0),
                "multiplier_bps": r.try_get::<i32, _>("multiplier_bps").unwrap_or(10000),
                "perks": r.try_get::<Option<Value>, _>("perks").ok().flatten(),
                "is_active": r.try_get::<bool, _>("is_active").unwrap_or(true),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn create_tier(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreateTierRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("loyalty.manage")?;

    let name = payload.name.trim();
    if name.is_empty() {
        return Err(AppError::validation_field("name", "Tier name is required."));
    }

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let program_id = ensure_loyalty_program(&mut tx, ctx.tenant_id).await?;
    let next_rank: i32 = sqlx::query_scalar::<_, i64>(
        "SELECT COALESCE(MAX(rank), 0) + 1 FROM loyalty_tiers WHERE tenant_id = $1 AND loyalty_program_id = $2",
    )
    .bind(ctx.tenant_id)
    .bind(program_id)
    .fetch_one(&mut *tx)
    .await? as i32;

    let id = Uuid::now_v7();
    let rank = payload.rank.unwrap_or(next_rank);
    let min_points = payload.min_points_earned.unwrap_or(0).max(0);
    let mult = payload.multiplier_bps.unwrap_or(10000).max(100);
    let active = payload.is_active.unwrap_or(true);

    sqlx::query(
        r#"
        INSERT INTO loyalty_tiers (
            id, tenant_id, loyalty_program_id, name, rank, min_points_earned,
            multiplier_bps, perks, is_active, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(program_id)
    .bind(name)
    .bind(rank)
    .bind(min_points)
    .bind(mult)
    .bind(&payload.perks)
    .bind(active)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::success(
        json!({
            "id": id,
            "loyalty_program_id": program_id,
            "name": name,
            "rank": rank,
            "min_points_earned": min_points,
            "multiplier_bps": mult,
            "perks": payload.perks,
            "is_active": active,
        }),
        Some("Loyalty tier created."),
        StatusCode::CREATED,
    ))
}

pub async fn update_tier(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(tier_id): Path<Uuid>,
    Json(payload): Json<UpdateTierRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("loyalty.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let existing = sqlx::query(
        "SELECT name, rank, min_points_earned, multiplier_bps, perks, is_active FROM loyalty_tiers WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(tier_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Tier not found.", "LOYALTY_TIER_NOT_FOUND"))?;

    let name = payload
        .name
        .unwrap_or_else(|| existing.try_get::<String, _>("name").unwrap_or_default());
    let rank = payload
        .rank
        .unwrap_or_else(|| existing.try_get::<i32, _>("rank").unwrap_or(1));
    let min_points = payload
        .min_points_earned
        .unwrap_or_else(|| existing.try_get::<i64, _>("min_points_earned").unwrap_or(0));
    let mult = payload.multiplier_bps.unwrap_or_else(|| {
        existing
            .try_get::<i32, _>("multiplier_bps")
            .unwrap_or(10000)
    });
    let perks = payload
        .perks
        .or_else(|| existing.try_get::<Option<Value>, _>("perks").ok().flatten());
    let is_active = payload
        .is_active
        .unwrap_or_else(|| existing.try_get::<bool, _>("is_active").unwrap_or(true));

    sqlx::query(
        "UPDATE loyalty_tiers SET name = $3, rank = $4, min_points_earned = $5, multiplier_bps = $6, perks = $7, is_active = $8, updated_at = NOW() WHERE tenant_id = $1 AND id = $2",
    )
    .bind(ctx.tenant_id)
    .bind(tier_id)
    .bind(&name)
    .bind(rank)
    .bind(min_points)
    .bind(mult)
    .bind(&perks)
    .bind(is_active)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": tier_id,
            "name": name,
            "rank": rank,
            "min_points_earned": min_points,
            "multiplier_bps": mult,
            "perks": perks,
            "is_active": is_active,
        }),
        Some("Loyalty tier updated."),
    ))
}

pub async fn list_rewards(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("loyalty.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT id, loyalty_program_id, name, description, points_cost, reward_type,
               discount_amount_minor, discount_percent, min_purchase_minor,
               stock, validity_days, is_active
        FROM loyalty_rewards
        WHERE tenant_id = $1
        ORDER BY points_cost ASC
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
                "loyalty_program_id": r.try_get::<Uuid, _>("loyalty_program_id").ok(),
                "name": r.try_get::<String, _>("name").ok(),
                "description": r.try_get::<Option<String>, _>("description").ok().flatten(),
                "points_cost": r.try_get::<i64, _>("points_cost").unwrap_or(0),
                "reward_type": r.try_get::<String, _>("reward_type").ok(),
                "discount_amount_minor": r.try_get::<i64, _>("discount_amount_minor").unwrap_or(0),
                "discount_percent": r.try_get::<Option<i32>, _>("discount_percent").ok().flatten(),
                "min_purchase_minor": r.try_get::<i64, _>("min_purchase_minor").unwrap_or(0),
                "stock": r.try_get::<Option<i32>, _>("stock").ok().flatten(),
                "validity_days": r.try_get::<i32, _>("validity_days").unwrap_or(30),
                "is_active": r.try_get::<bool, _>("is_active").unwrap_or(true),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn create_reward(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreateRewardRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("loyalty.manage")?;

    let name = payload.name.trim();
    if name.is_empty() {
        return Err(AppError::validation_field(
            "name",
            "Reward name is required.",
        ));
    }
    if payload.points_cost <= 0 {
        return Err(AppError::validation_field(
            "points_cost",
            "points_cost must be positive.",
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let program_id = ensure_loyalty_program(&mut tx, ctx.tenant_id).await?;
    let id = Uuid::now_v7();
    let rtype = payload.reward_type.as_deref().unwrap_or("discount_fixed");
    let disc_minor = payload.discount_amount_minor.unwrap_or(0).max(0);
    let min_purchase = payload.min_purchase_minor.unwrap_or(0).max(0);
    let validity_days = payload.validity_days.unwrap_or(30).max(1);
    let is_active = payload.is_active.unwrap_or(true);

    sqlx::query(
        r#"
        INSERT INTO loyalty_rewards (
            id, tenant_id, loyalty_program_id, name, description, points_cost, reward_type,
            discount_amount_minor, discount_percent, min_purchase_minor, stock,
            validity_days, is_active, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(program_id)
    .bind(name)
    .bind(payload.description.as_deref())
    .bind(payload.points_cost)
    .bind(rtype)
    .bind(disc_minor)
    .bind(payload.discount_percent)
    .bind(min_purchase)
    .bind(payload.stock)
    .bind(validity_days)
    .bind(is_active)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::success(
        json!({
            "id": id,
            "loyalty_program_id": program_id,
            "name": name,
            "points_cost": payload.points_cost,
            "reward_type": rtype,
            "discount_amount_minor": disc_minor,
            "discount_percent": payload.discount_percent,
            "min_purchase_minor": min_purchase,
            "stock": payload.stock,
            "validity_days": validity_days,
            "is_active": is_active,
        }),
        Some("Loyalty reward created."),
        StatusCode::CREATED,
    ))
}

pub async fn update_reward(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(reward_id): Path<Uuid>,
    Json(payload): Json<UpdateRewardRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("loyalty.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let existing = sqlx::query(
        "SELECT name, description, points_cost, reward_type, discount_amount_minor, discount_percent, min_purchase_minor, stock, validity_days, is_active FROM loyalty_rewards WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(reward_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Reward not found.", "LOYALTY_REWARD_NOT_FOUND"))?;

    let name = payload
        .name
        .unwrap_or_else(|| existing.try_get::<String, _>("name").unwrap_or_default());
    let description = payload.description.or_else(|| {
        existing
            .try_get::<Option<String>, _>("description")
            .ok()
            .flatten()
    });
    let points_cost = payload
        .points_cost
        .unwrap_or_else(|| existing.try_get::<i64, _>("points_cost").unwrap_or(100));
    let rtype = payload.reward_type.unwrap_or_else(|| {
        existing
            .try_get::<String, _>("reward_type")
            .unwrap_or_else(|_| "discount_fixed".into())
    });
    let disc_minor = payload.discount_amount_minor.unwrap_or_else(|| {
        existing
            .try_get::<i64, _>("discount_amount_minor")
            .unwrap_or(0)
    });
    let disc_pct = payload.discount_percent.or_else(|| {
        existing
            .try_get::<Option<i32>, _>("discount_percent")
            .ok()
            .flatten()
    });
    let min_purch = payload.min_purchase_minor.unwrap_or_else(|| {
        existing
            .try_get::<i64, _>("min_purchase_minor")
            .unwrap_or(0)
    });
    let stock = payload
        .stock
        .or_else(|| existing.try_get::<Option<i32>, _>("stock").ok().flatten());
    let validity_days = payload
        .validity_days
        .unwrap_or_else(|| existing.try_get::<i32, _>("validity_days").unwrap_or(30));
    let is_active = payload
        .is_active
        .unwrap_or_else(|| existing.try_get::<bool, _>("is_active").unwrap_or(true));

    sqlx::query(
        r#"
        UPDATE loyalty_rewards
        SET name = $3, description = $4, points_cost = $5, reward_type = $6,
            discount_amount_minor = $7, discount_percent = $8, min_purchase_minor = $9,
            stock = $10, validity_days = $11, is_active = $12, updated_at = NOW()
        WHERE tenant_id = $1 AND id = $2
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(reward_id)
    .bind(&name)
    .bind(&description)
    .bind(points_cost)
    .bind(&rtype)
    .bind(disc_minor)
    .bind(disc_pct)
    .bind(min_purch)
    .bind(stock)
    .bind(validity_days)
    .bind(is_active)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": reward_id,
            "name": name,
            "points_cost": points_cost,
            "reward_type": rtype,
            "discount_amount_minor": disc_minor,
            "discount_percent": disc_pct,
            "min_purchase_minor": min_purch,
            "stock": stock,
            "validity_days": validity_days,
            "is_active": is_active,
        }),
        Some("Loyalty reward updated."),
    ))
}

pub async fn show_customer_account(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(customer_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("loyalty.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let (account_id, _) =
        ensure_customer_loyalty_account(&mut tx, ctx.tenant_id, customer_id).await?;
    let r = sqlx::query(
        r#"
        SELECT a.id, a.customer_id, a.loyalty_program_id, a.tier_id, t.name AS tier_name,
               a.current_balance, a.lifetime_earned, a.lifetime_redeemed, a.status, a.joined_at
        FROM customer_loyalty_accounts a
        LEFT JOIN loyalty_tiers t ON t.id = a.tier_id
        WHERE a.id = $1
        "#,
    )
    .bind(account_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    let joined: Option<DateTime<Utc>> = r.try_get("joined_at").ok();
    Ok(ApiResponse::ok(
        json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "customer_id": r.try_get::<Uuid, _>("customer_id")?,
            "loyalty_program_id": r.try_get::<Uuid, _>("loyalty_program_id")?,
            "tier_id": r.try_get::<Option<Uuid>, _>("tier_id")?,
            "tier_name": r.try_get::<Option<String>, _>("tier_name")?,
            "current_balance": r.try_get::<i64, _>("current_balance")?,
            "lifetime_earned": r.try_get::<i64, _>("lifetime_earned")?,
            "lifetime_redeemed": r.try_get::<i64, _>("lifetime_redeemed")?,
            "status": r.try_get::<String, _>("status")?,
            "joined_at": joined.map(|d| d.to_rfc3339()),
        }),
        None,
    ))
}

pub async fn list_customer_ledger(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(customer_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("loyalty.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT id, loyalty_account_id, type, points, balance_after,
               reference_type, reference_id, notes, created_at
        FROM loyalty_point_ledgers
        WHERE tenant_id = $1 AND customer_id = $2
        ORDER BY created_at DESC
        LIMIT 100
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(customer_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let created: Option<DateTime<Utc>> = r.try_get("created_at").ok();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "loyalty_account_id": r.try_get::<Uuid, _>("loyalty_account_id").ok(),
                "type": r.try_get::<String, _>("type").ok(),
                "points": r.try_get::<i64, _>("points").unwrap_or(0),
                "balance_after": r.try_get::<i64, _>("balance_after").unwrap_or(0),
                "reference_type": r.try_get::<Option<String>, _>("reference_type").ok().flatten(),
                "reference_id": r.try_get::<Option<Uuid>, _>("reference_id").ok().flatten(),
                "notes": r.try_get::<Option<String>, _>("notes").ok().flatten(),
                "created_at": created.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn adjust_customer_points(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(customer_id): Path<Uuid>,
    Json(payload): Json<AdjustPointsRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("loyalty.adjust")?;

    if payload.points == 0 {
        return Err(AppError::validation_field(
            "points",
            "Points adjustment cannot be zero.",
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let (account_id, program_id) =
        ensure_customer_loyalty_account(&mut tx, ctx.tenant_id, customer_id).await?;
    let acct = sqlx::query(
        "SELECT current_balance, lifetime_earned, lifetime_redeemed FROM customer_loyalty_accounts WHERE id = $1 FOR UPDATE",
    )
    .bind(account_id)
    .fetch_one(&mut *tx)
    .await?;

    let cur_bal: i64 = acct.try_get("current_balance")?;
    let life_earned: i64 = acct.try_get("lifetime_earned")?;
    let life_redeemed: i64 = acct.try_get("lifetime_redeemed")?;

    let new_bal = cur_bal + payload.points;
    if new_bal < 0 {
        return Err(AppError::bad_request(
            "Insufficient loyalty points balance.",
            "INSUFFICIENT_POINTS",
        ));
    }

    let new_earned = if payload.points > 0 {
        life_earned + payload.points
    } else {
        life_earned
    };
    let new_redeemed = if payload.points < 0 {
        life_redeemed + (-payload.points)
    } else {
        life_redeemed
    };

    sqlx::query(
        "UPDATE customer_loyalty_accounts SET current_balance = $2, lifetime_earned = $3, lifetime_redeemed = $4, updated_at = NOW() WHERE id = $1",
    )
    .bind(account_id)
    .bind(new_bal)
    .bind(new_earned)
    .bind(new_redeemed)
    .execute(&mut *tx)
    .await?;

    let ledger_id = Uuid::now_v7();
    let ltype = payload.ledger_type.as_deref().unwrap_or("adjustment");
    sqlx::query(
        r#"
        INSERT INTO loyalty_point_ledgers (
            id, tenant_id, loyalty_program_id, loyalty_account_id, customer_id,
            type, points, balance_after, notes, created_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW())
        "#,
    )
    .bind(ledger_id)
    .bind(ctx.tenant_id)
    .bind(program_id)
    .bind(account_id)
    .bind(customer_id)
    .bind(ltype)
    .bind(payload.points)
    .bind(new_bal)
    .bind(payload.notes.as_deref())
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "ledger_id": ledger_id,
            "loyalty_account_id": account_id,
            "points_delta": payload.points,
            "current_balance": new_bal,
        }),
        Some("Loyalty points adjusted."),
    ))
}

pub async fn redeem_reward(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(customer_id): Path<Uuid>,
    Json(payload): Json<RedeemRewardRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("loyalty.redeem")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let (account_id, program_id) =
        ensure_customer_loyalty_account(&mut tx, ctx.tenant_id, customer_id).await?;
    let reward = sqlx::query(
        r#"
        SELECT id, name, points_cost, discount_amount_minor, discount_percent,
               min_purchase_minor, stock, validity_days, is_active
        FROM loyalty_rewards
        WHERE tenant_id = $1 AND id = $2
        FOR UPDATE
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(payload.reward_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Reward not found.", "LOYALTY_REWARD_NOT_FOUND"))?;

    if !reward.try_get::<bool, _>("is_active")? {
        return Err(AppError::bad_request(
            "Reward is inactive.",
            "REWARD_INACTIVE",
        ));
    }

    let stock: Option<i32> = reward.try_get("stock")?;
    if let Some(s) = stock {
        if s <= 0 {
            return Err(AppError::bad_request(
                "Reward is out of stock.",
                "REWARD_OUT_OF_STOCK",
            ));
        }
        sqlx::query(
            "UPDATE loyalty_rewards SET stock = stock - 1, updated_at = NOW() WHERE id = $1",
        )
        .bind(payload.reward_id)
        .execute(&mut *tx)
        .await?;
    }

    let points_cost: i64 = reward.try_get("points_cost")?;
    let acct = sqlx::query(
        "SELECT current_balance, lifetime_redeemed FROM customer_loyalty_accounts WHERE id = $1 FOR UPDATE",
    )
    .bind(account_id)
    .fetch_one(&mut *tx)
    .await?;

    let cur_bal: i64 = acct.try_get("current_balance")?;
    let life_redeemed: i64 = acct.try_get("lifetime_redeemed")?;
    if cur_bal < points_cost {
        return Err(AppError::bad_request(
            "Insufficient loyalty points.",
            "INSUFFICIENT_POINTS",
        ));
    }

    let new_bal = cur_bal - points_cost;
    sqlx::query(
        "UPDATE customer_loyalty_accounts SET current_balance = $2, lifetime_redeemed = $3, updated_at = NOW() WHERE id = $1",
    )
    .bind(account_id)
    .bind(new_bal)
    .bind(life_redeemed + points_cost)
    .execute(&mut *tx)
    .await?;

    let voucher_id = Uuid::now_v7();
    let code = format!("VCR-{}", &voucher_id.to_string()[..8].to_uppercase());
    let validity_days: i32 = reward.try_get("validity_days")?;
    let expires_at = Utc::now() + Duration::days(i64::from(validity_days));

    let reward_name = reward.try_get::<String, _>("name")?;
    let disc_amt = reward.try_get::<i64, _>("discount_amount_minor")?;
    let disc_pct = reward.try_get::<Option<i32>, _>("discount_percent")?;
    let min_purch = reward.try_get::<i64, _>("min_purchase_minor")?;
    let issued_at = Utc::now();

    sqlx::query(
        r#"
        INSERT INTO loyalty_vouchers (
            id, tenant_id, loyalty_program_id, customer_id, reward_id, code, status,
            discount_amount_minor, discount_percent, min_purchase_minor,
            issued_at, expires_at, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, 'active', $7, $8, $9, $10, $11, NOW(), NOW())
        "#,
    )
    .bind(voucher_id)
    .bind(ctx.tenant_id)
    .bind(program_id)
    .bind(customer_id)
    .bind(payload.reward_id)
    .bind(&code)
    .bind(disc_amt)
    .bind(disc_pct)
    .bind(min_purch)
    .bind(issued_at)
    .bind(expires_at)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO loyalty_point_ledgers (
            id, tenant_id, loyalty_program_id, loyalty_account_id, customer_id,
            type, points, balance_after, reference_type, reference_id, notes, created_at
        )
        VALUES ($1, $2, $3, $4, $5, 'redemption', $6, $7, 'LoyaltyVoucher', $8, $9, NOW())
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(ctx.tenant_id)
    .bind(program_id)
    .bind(account_id)
    .bind(customer_id)
    .bind(-points_cost)
    .bind(new_bal)
    .bind(voucher_id)
    .bind(format!("Redeemed reward: {reward_name}"))
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::success(
        json!({
            "id": voucher_id,
            "voucher_id": voucher_id,
            "code": code,
            "status": "active",
            "reward_name": reward_name,
            "discount_amount_minor": disc_amt,
            "discount_percent": disc_pct,
            "min_purchase_minor": min_purch,
            "is_valid": true,
            "issued_at": issued_at.to_rfc3339(),
            "points_spent": points_cost,
            "current_balance": new_bal,
            "expires_at": expires_at.to_rfc3339(),
        }),
        Some("Reward redeemed successfully."),
        StatusCode::CREATED,
    ))
}

pub async fn list_customer_vouchers(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(customer_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("loyalty.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT v.id, v.reward_id, r.name AS reward_name, v.code, v.status,
               v.discount_amount_minor, v.discount_percent, v.min_purchase_minor,
               v.issued_at, v.expires_at, v.used_at
        FROM loyalty_vouchers v
        LEFT JOIN loyalty_rewards r ON r.id = v.reward_id
        WHERE v.tenant_id = $1 AND v.customer_id = $2
        ORDER BY v.issued_at DESC
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(customer_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let issued: Option<DateTime<Utc>> = r.try_get("issued_at").ok();
            let expires: Option<DateTime<Utc>> = r.try_get("expires_at").ok();
            let used: Option<DateTime<Utc>> = r.try_get("used_at").ok().flatten();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "reward_id": r.try_get::<Uuid, _>("reward_id").ok(),
                "reward_name": r.try_get::<Option<String>, _>("reward_name").ok().flatten(),
                "code": r.try_get::<String, _>("code").ok(),
                "status": r.try_get::<String, _>("status").ok(),
                "discount_amount_minor": r.try_get::<i64, _>("discount_amount_minor").unwrap_or(0),
                "discount_percent": r.try_get::<Option<i32>, _>("discount_percent").ok().flatten(),
                "min_purchase_minor": r.try_get::<i64, _>("min_purchase_minor").unwrap_or(0),
                "issued_at": issued.map(|d| d.to_rfc3339()),
                "expires_at": expires.map(|d| d.to_rfc3339()),
                "used_at": used.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn validate_voucher(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<ValidateVoucherRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("pos.sell")?;

    let code = payload.code.trim().to_uppercase();
    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let v = sqlx::query(
        r#"
        SELECT id, customer_id, code, status, discount_amount_minor,
               discount_percent, min_purchase_minor, expires_at
        FROM loyalty_vouchers
        WHERE tenant_id = $1 AND UPPER(code) = $2
        LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(&code)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Voucher not found.", "VOUCHER_NOT_FOUND"))?;
    tx.commit().await?;

    let status: String = v.try_get("status")?;
    let expires_at: DateTime<Utc> = v.try_get("expires_at")?;
    let customer_id: Uuid = v.try_get("customer_id")?;
    let min_purch: i64 = v.try_get("min_purchase_minor")?;
    let subtotal = payload.subtotal_minor.unwrap_or(min_purch);

    if status != "active" {
        return Err(AppError::bad_request(
            "Voucher is no longer active.",
            "VOUCHER_INACTIVE",
        ));
    }
    if expires_at < Utc::now() {
        return Err(AppError::bad_request(
            "Voucher has expired.",
            "VOUCHER_EXPIRED",
        ));
    }
    if let Some(cid) = payload.customer_id {
        if cid != customer_id {
            return Err(AppError::bad_request(
                "Voucher belongs to a different customer.",
                "VOUCHER_CUSTOMER_MISMATCH",
            ));
        }
    }
    if subtotal < min_purch {
        return Err(AppError::bad_request(
            "Purchase subtotal does not meet voucher minimum.",
            "VOUCHER_MIN_PURCHASE_NOT_MET",
        ));
    }

    let disc_minor: i64 = v.try_get("discount_amount_minor")?;
    let disc_pct: Option<i32> = v.try_get("discount_percent")?;
    let computed_discount = if let Some(pct) = disc_pct {
        ((subtotal * i64::from(pct)) / 100).min(subtotal)
    } else {
        disc_minor.min(subtotal)
    };

    Ok(ApiResponse::ok(
        json!({
            "valid": true,
            "voucher_id": v.try_get::<Uuid, _>("id")?,
            "code": code,
            "customer_id": customer_id,
            "computed_discount_minor": computed_discount,
        }),
        None,
    ))
}

pub async fn reconcile_account(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(account_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("loyalty.report")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let acct = sqlx::query(
        "SELECT id, current_balance FROM customer_loyalty_accounts WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(account_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Loyalty account not found.", "LOYALTY_ACCOUNT_NOT_FOUND"))?;

    let cached_balance: i64 = acct.try_get("current_balance")?;
    let ledger_sum: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(points), 0)::BIGINT FROM loyalty_point_ledgers WHERE tenant_id = $1 AND loyalty_account_id = $2",
    )
    .bind(ctx.tenant_id)
    .bind(account_id)
    .fetch_one(&mut *tx)
    .await?;

    let drifted = cached_balance != ledger_sum;
    if drifted {
        sqlx::query("UPDATE customer_loyalty_accounts SET current_balance = $2, updated_at = NOW() WHERE id = $1")
            .bind(account_id)
            .bind(ledger_sum)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "account_id": account_id,
            "cached_balance_before": cached_balance,
            "ledger_sum": ledger_sum,
            "was_reconciled": drifted,
        }),
        None,
    ))
}
