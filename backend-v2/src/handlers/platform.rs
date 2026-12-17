use crate::{
    db::{begin_platform_tx, begin_tenant_tx, write_audit_log},
    error::AppError,
    middleware_auth::{AuthUserContext, TenantContext},
    queue::{enqueue_job_pool, enqueue_job_tx},
    response::ApiResponse,
    security::decrypt_sensitive_pii,
    AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Duration, Utc};
use rand::Rng;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct QrisSettingsRequest {
    pub static_qris: String,
    pub merchant_label: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateUpgradeRequest {
    pub plan_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct ConfirmUpgradeRequest {
    pub sender_name: Option<String>,
    pub payment_proof_note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpgradeListQuery {
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct VerifyUpgradeRequest {
    pub action: String,
    pub admin_notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PaginationQuery {
    pub per_page: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct AssignPlanRequest {
    pub plan_id: Uuid,
    pub transition_type: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePlanRequest {
    pub code: String,
    pub name: String,
    pub description: Option<String>,
    pub price_minor: i64,
    pub currency: Option<String>,
    pub billing_interval: Option<String>,
    pub is_active: Option<bool>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct UpdatePlanRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub price_minor: Option<i64>,
    pub is_active: Option<bool>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct UpdatePaymentConnectionRequest {
    pub environment: Option<String>,
    pub merchant_identifier: String,
    pub credentials: Option<Value>,
    pub configuration: Option<Value>,
    pub status: Option<String>,
    pub is_default: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct WhatsAppWebhookQuery {
    #[serde(rename = "hub.mode")]
    pub hub_mode: Option<String>,
    #[serde(rename = "hub.verify_token")]
    pub hub_verify_token: Option<String>,
    #[serde(rename = "hub.challenge")]
    pub hub_challenge: Option<String>,
}

fn ensure_superadmin(auth: &AuthUserContext) -> Result<(), AppError> {
    if !auth.is_superadmin {
        return Err(AppError::forbidden(
            "Forbidden. Superadmin privilege required.",
            "FORBIDDEN_SUPERADMIN",
        ));
    }
    Ok(())
}

pub async fn list_tenants(
    State(state): State<AppState>,
    auth: AuthUserContext,
    Query(query): Query<PaginationQuery>,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;

    let per_page = query.per_page.unwrap_or(50).clamp(1, 200);
    let mut tx = begin_platform_tx(&state.pool).await?;

    let tenant_rows = sqlx::query(
        r#"
        SELECT id, name, slug, code, business_type, status, is_active, created_at
        FROM tenants
        ORDER BY name ASC
        LIMIT $1
        "#,
    )
    .bind(per_page)
    .fetch_all(&mut *tx)
    .await?;

    let mut items = Vec::with_capacity(tenant_rows.len());
    for row in tenant_rows {
        let tenant_id: Uuid = row.try_get("id")?;
        let sub_rows = sqlx::query(
            r#"
            SELECT
                s.id AS sub_id, s.status AS sub_status, s.plan_id,
                p.id AS p_id, p.code AS p_code, p.name AS p_name,
                p.price_minor, p.currency, p.billing_interval
            FROM subscriptions s
            LEFT JOIN subscription_plans p ON p.id = s.plan_id
            WHERE s.tenant_id = $1
            ORDER BY s.created_at DESC
            LIMIT 3
            "#,
        )
        .bind(tenant_id)
        .fetch_all(&mut *tx)
        .await?;

        let subscriptions: Vec<Value> = sub_rows
            .into_iter()
            .map(|sr| {
                json!({
                    "id": sr.try_get::<Uuid, _>("sub_id").ok(),
                    "status": sr.try_get::<String, _>("sub_status").ok(),
                    "plan_id": sr.try_get::<Uuid, _>("plan_id").ok(),
                    "plan": {
                        "id": sr.try_get::<Option<Uuid>, _>("p_id").ok().flatten(),
                        "code": sr.try_get::<Option<String>, _>("p_code").ok().flatten(),
                        "name": sr.try_get::<Option<String>, _>("p_name").ok().flatten(),
                        "price_minor": sr.try_get::<Option<i64>, _>("price_minor").ok().flatten(),
                        "currency": sr.try_get::<Option<String>, _>("currency").ok().flatten(),
                        "billing_interval": sr.try_get::<Option<String>, _>("billing_interval").ok().flatten(),
                    },
                })
            })
            .collect();

        let slug: Option<String> = row.try_get("slug")?;
        let code: String = row.try_get("code")?;
        items.push(json!({
            "id": tenant_id,
            "name": row.try_get::<String, _>("name")?,
            "slug": slug.unwrap_or(code.clone()),
            "code": code,
            "business_type": row.try_get::<String, _>("business_type")?,
            "status": row.try_get::<String, _>("status")?,
            "is_active": row.try_get::<bool, _>("is_active")?,
            "subscriptions": subscriptions,
        }));
    }

    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "data": items,
            "current_page": 1,
            "per_page": per_page,
            "total": items.len(),
        }),
        None,
    ))
}

pub async fn list_subscription_plans(
    State(state): State<AppState>,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;

    let plan_rows = sqlx::query(
        r#"
        SELECT id, code, name, description, price_minor, currency,
               billing_interval, is_active, sort_order
        FROM subscription_plans
        ORDER BY sort_order ASC, name ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    let mut plans = Vec::with_capacity(plan_rows.len());
    for row in plan_rows {
        let plan_id: Uuid = row.try_get("id")?;
        let ent_rows = sqlx::query(
            r#"
            SELECT id, feature_key, is_enabled, quota_limit
            FROM subscription_plan_entitlements
            WHERE plan_id = $1
            ORDER BY feature_key ASC
            "#,
        )
        .bind(plan_id)
        .fetch_all(&state.pool)
        .await?;

        let entitlements: Vec<Value> = ent_rows
            .into_iter()
            .map(|er| {
                json!({
                    "id": er.try_get::<Uuid, _>("id").ok(),
                    "feature_key": er.try_get::<String, _>("feature_key").ok(),
                    "is_enabled": er.try_get::<bool, _>("is_enabled").ok(),
                    "quota_limit": er.try_get::<Option<i32>, _>("quota_limit").ok().flatten(),
                })
            })
            .collect();

        plans.push(json!({
            "id": plan_id,
            "code": row.try_get::<String, _>("code")?,
            "name": row.try_get::<String, _>("name")?,
            "description": row.try_get::<Option<String>, _>("description")?,
            "price_minor": row.try_get::<i64, _>("price_minor")?,
            "currency": row.try_get::<String, _>("currency")?,
            "billing_interval": row.try_get::<String, _>("billing_interval")?,
            "is_active": row.try_get::<bool, _>("is_active")?,
            "sort_order": row.try_get::<i32, _>("sort_order")?,
            "entitlements": entitlements,
        }));
    }

    Ok(ApiResponse::ok(plans, None))
}

pub async fn create_subscription_plan(
    State(state): State<AppState>,
    auth: AuthUserContext,
    Json(payload): Json<CreatePlanRequest>,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;

    let id = Uuid::now_v7();
    let currency = payload.currency.as_deref().unwrap_or("IDR");
    let interval = payload.billing_interval.as_deref().unwrap_or("monthly");
    let is_active = payload.is_active.unwrap_or(true);
    let sort_order = payload.sort_order.unwrap_or(0);

    sqlx::query(
        r#"
        INSERT INTO subscription_plans (id, code, name, description, price_minor, currency, billing_interval, is_active, sort_order, created_at, updated_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(payload.code.trim())
    .bind(payload.name.trim())
    .bind(&payload.description)
    .bind(payload.price_minor.max(0))
    .bind(currency)
    .bind(interval)
    .bind(is_active)
    .bind(sort_order)
    .execute(&state.pool)
    .await?;

    Ok(ApiResponse::created(
        json!({
            "id": id,
            "code": payload.code.trim(),
            "name": payload.name.trim(),
            "price_minor": payload.price_minor,
            "currency": currency,
            "billing_interval": interval,
            "is_active": is_active,
        }),
        Some("Subscription plan created."),
    ))
}

pub async fn update_subscription_plan(
    State(state): State<AppState>,
    auth: AuthUserContext,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdatePlanRequest>,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;

    let r = sqlx::query(
        r#"
        UPDATE subscription_plans SET
            name = COALESCE($1, name),
            description = COALESCE($2, description),
            price_minor = COALESCE($3, price_minor),
            is_active = COALESCE($4, is_active),
            sort_order = COALESCE($5, sort_order),
            updated_at = NOW()
        WHERE id = $6
        RETURNING id, code, name, description, price_minor, currency, billing_interval, is_active
        "#,
    )
    .bind(payload.name.as_deref())
    .bind(payload.description.as_deref())
    .bind(payload.price_minor)
    .bind(payload.is_active)
    .bind(payload.sort_order)
    .bind(id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("Plan not found.", "PLAN_NOT_FOUND"))?;

    Ok(ApiResponse::ok(
        json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "code": r.try_get::<String, _>("code")?,
            "name": r.try_get::<String, _>("name")?,
            "description": r.try_get::<Option<String>, _>("description")?,
            "price_minor": r.try_get::<i64, _>("price_minor")?,
            "currency": r.try_get::<String, _>("currency")?,
            "billing_interval": r.try_get::<String, _>("billing_interval")?,
            "is_active": r.try_get::<bool, _>("is_active")?,
        }),
        None,
    ))
}

pub async fn list_platform_subscriptions(
    State(state): State<AppState>,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;

    let mut tx = begin_platform_tx(&state.pool).await?;
    let rows = sqlx::query(
        r#"
        SELECT s.id, s.tenant_id, t.name AS tenant_name, s.plan_id, p.name AS plan_name,
               s.status, s.starts_at, s.current_period_end
        FROM subscriptions s
        LEFT JOIN tenants t ON t.id = s.tenant_id
        LEFT JOIN subscription_plans p ON p.id = s.plan_id
        ORDER BY s.created_at DESC
        LIMIT 50
        "#,
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let starts: Option<DateTime<Utc>> = r.try_get("starts_at").ok().flatten();
            let ends: Option<DateTime<Utc>> = r.try_get("current_period_end").ok().flatten();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "tenant_id": r.try_get::<Uuid, _>("tenant_id").ok(),
                "tenant_name": r.try_get::<Option<String>, _>("tenant_name").ok().flatten(),
                "plan_id": r.try_get::<Uuid, _>("plan_id").ok(),
                "plan_name": r.try_get::<Option<String>, _>("plan_name").ok().flatten(),
                "status": r.try_get::<String, _>("status").ok(),
                "starts_at": starts.map(|d| d.to_rfc3339()),
                "current_period_end": ends.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(json!({ "data": list }), None))
}

pub async fn assign_plan(
    State(state): State<AppState>,
    auth: AuthUserContext,
    Path(tenant_id): Path<Uuid>,
    Json(payload): Json<AssignPlanRequest>,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;

    let transition = payload.transition_type.as_deref().unwrap_or("upgrade");
    if !["upgrade", "downgrade", "renewal"].contains(&transition) {
        return Err(AppError::validation_field(
            "transition_type",
            "transition_type must be upgrade, downgrade, or renewal.",
        ));
    }

    let mut tx = begin_platform_tx(&state.pool).await?;

    let tenant_name: String = sqlx::query_scalar("SELECT name FROM tenants WHERE id = $1 LIMIT 1")
        .bind(tenant_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::not_found("Tenant not found.", "TENANT_NOT_FOUND"))?;

    let plan_row = sqlx::query(
        "SELECT id, name, billing_interval FROM subscription_plans WHERE id = $1 LIMIT 1",
    )
    .bind(payload.plan_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Subscription plan not found.", "PLAN_NOT_FOUND"))?;

    let plan_name: String = plan_row.try_get("name")?;
    let interval: String = plan_row.try_get("billing_interval")?;

    let prev_sub: Option<(Uuid, Uuid)> = sqlx::query(
        "SELECT id, plan_id FROM subscriptions WHERE tenant_id = $1 AND status IN ('active', 'trialing') ORDER BY created_at DESC LIMIT 1",
    )
    .bind(tenant_id)
    .fetch_optional(&mut *tx)
    .await?
    .and_then(|r| Some((r.try_get("id").ok()?, r.try_get("plan_id").ok()?)));

    if let Some((prev_id, _)) = prev_sub {
        sqlx::query(
            "UPDATE subscriptions SET status = 'cancelled', cancelled_at = NOW(), ended_at = NOW(), updated_at = NOW() WHERE id = $1",
        )
        .bind(prev_id)
        .execute(&mut *tx)
        .await?;
    }

    let now = Utc::now();
    let period_end = if interval == "yearly" {
        now + chrono::Duration::days(365)
    } else {
        now + chrono::Duration::days(30)
    };
    let sub_id = Uuid::now_v7();

    sqlx::query(
        r#"
        INSERT INTO subscriptions (
            id, tenant_id, plan_id, status, starts_at, current_period_start,
            current_period_end, billing_provider, metadata, created_at, updated_at
        )
        VALUES ($1, $2, $3, 'active', $4, $4, $5, 'manual', '{"assigned_by":"superadmin_rust_v2"}'::jsonb, NOW(), NOW())
        "#,
    )
    .bind(sub_id)
    .bind(tenant_id)
    .bind(payload.plan_id)
    .bind(now)
    .bind(period_end)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO subscription_events (
            id, tenant_id, subscription_id, event_type, user_id,
            from_plan_id, to_plan_id, payload, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW(), NOW())
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(tenant_id)
    .bind(sub_id)
    .bind(transition)
    .bind(auth.user_id)
    .bind(prev_sub.map(|(_, p)| p))
    .bind(payload.plan_id)
    .bind(json!({ "assigned_by": auth.user_id }))
    .execute(&mut *tx)
    .await?;

    write_audit_log(
        &mut tx,
        Some(tenant_id),
        Some(auth.user_id),
        "platform.subscription.assigned",
        "subscription",
        Some(sub_id),
        None,
        Some(
            json!({ "plan_id": payload.plan_id, "plan_name": plan_name, "transition": transition }),
        ),
        auth.request_id.as_deref(),
        auth.client_ip.as_deref(),
        auth.user_agent.as_deref(),
    )
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": sub_id,
            "tenant_id": tenant_id,
            "plan_id": payload.plan_id,
            "status": "active",
            "starts_at": now.to_rfc3339(),
            "current_period_end": period_end.to_rfc3339(),
        }),
        Some(&format!(
            "Successfully assigned {plan_name} to tenant {tenant_name}."
        )),
    ))
}

pub async fn list_payment_providers(
    State(state): State<AppState>,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;
    let rows = sqlx::query(
        "SELECT id, provider, display_name, is_enabled, supported_methods, capabilities FROM payment_provider_definitions ORDER BY provider ASC",
    )
    .fetch_all(&state.pool)
    .await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "provider": r.try_get::<String, _>("provider").ok(),
                "display_name": r.try_get::<String, _>("display_name").ok(),
                "is_enabled": r.try_get::<bool, _>("is_enabled").ok(),
                "supported_methods": r.try_get::<Option<Value>, _>("supported_methods").ok().flatten().unwrap_or_else(|| json!([])),
                "capabilities": r.try_get::<Option<Value>, _>("capabilities").ok().flatten().unwrap_or_else(|| json!({})),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn show_payment_provider(
    State(state): State<AppState>,
    auth: AuthUserContext,
    Path(provider): Path<String>,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;
    let r = sqlx::query(
        "SELECT id, provider, display_name, is_enabled, supported_methods, capabilities FROM payment_provider_definitions WHERE provider = $1 LIMIT 1",
    )
    .bind(&provider)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("Payment provider not found.", "PROVIDER_NOT_FOUND"))?;

    Ok(ApiResponse::ok(
        json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "provider": r.try_get::<String, _>("provider")?,
            "display_name": r.try_get::<String, _>("display_name")?,
            "is_enabled": r.try_get::<bool, _>("is_enabled")?,
            "supported_methods": r.try_get::<Option<Value>, _>("supported_methods")?.unwrap_or_else(|| json!([])),
            "capabilities": r.try_get::<Option<Value>, _>("capabilities")?.unwrap_or_else(|| json!({})),
        }),
        None,
    ))
}

pub async fn toggle_payment_provider(
    State(state): State<AppState>,
    auth: AuthUserContext,
    Path(provider): Path<String>,
    enable: bool,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;
    let r = sqlx::query(
        "UPDATE payment_provider_definitions SET is_enabled = $1, updated_at = NOW() WHERE provider = $2 RETURNING id, provider, is_enabled",
    )
    .bind(enable)
    .bind(&provider)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("Payment provider not found.", "PROVIDER_NOT_FOUND"))?;

    Ok(ApiResponse::ok(
        json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "provider": r.try_get::<String, _>("provider")?,
            "is_enabled": r.try_get::<bool, _>("is_enabled")?,
        }),
        Some(if enable {
            "Provider enabled."
        } else {
            "Provider disabled."
        }),
    ))
}

pub async fn enable_payment_provider(
    state: State<AppState>,
    auth: AuthUserContext,
    provider: Path<String>,
) -> Result<Response, AppError> {
    toggle_payment_provider(state, auth, provider, true).await
}

pub async fn disable_payment_provider(
    state: State<AppState>,
    auth: AuthUserContext,
    provider: Path<String>,
) -> Result<Response, AppError> {
    toggle_payment_provider(state, auth, provider, false).await
}

pub async fn list_tenant_payment_connections(
    State(state): State<AppState>,
    auth: AuthUserContext,
    Path(tenant_id): Path<Uuid>,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;
    let mut tx = begin_platform_tx(&state.pool).await?;
    let rows = sqlx::query(
        r#"
        SELECT id, tenant_id, provider, environment, status, is_default, merchant_identifier,
               configuration, verification_status, verified_at
        FROM tenant_payment_connections
        WHERE tenant_id = $1
        ORDER BY provider ASC
        "#,
    )
    .bind(tenant_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let ver_at: Option<DateTime<Utc>> = r.try_get("verified_at").ok().flatten();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "tenant_id": r.try_get::<Uuid, _>("tenant_id").ok(),
                "provider": r.try_get::<String, _>("provider").ok(),
                "environment": r.try_get::<String, _>("environment").ok(),
                "status": r.try_get::<String, _>("status").ok(),
                "is_default": r.try_get::<bool, _>("is_default").ok(),
                "merchant_identifier": r.try_get::<String, _>("merchant_identifier").ok(),
                "configuration": r.try_get::<Option<Value>, _>("configuration").ok().flatten().unwrap_or_else(|| json!({})),
                "verification_status": r.try_get::<String, _>("verification_status").ok(),
                "verified_at": ver_at.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn upsert_tenant_payment_connection(
    State(state): State<AppState>,
    auth: AuthUserContext,
    Path((tenant_id, provider)): Path<(Uuid, String)>,
    Json(payload): Json<UpdatePaymentConnectionRequest>,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;
    let env = payload.environment.as_deref().unwrap_or("sandbox");
    let status = payload.status.as_deref().unwrap_or("active");
    let is_default = payload.is_default.unwrap_or(false);
    let creds = payload.credentials.unwrap_or_else(|| json!({})).to_string();

    let mut tx = begin_platform_tx(&state.pool).await?;
    let id = Uuid::now_v7();
    let r = sqlx::query(
        r#"
        INSERT INTO tenant_payment_connections (
            id, tenant_id, provider, environment, status, is_default, merchant_identifier,
            encrypted_credentials, configuration, created_by, updated_by, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $10, NOW(), NOW())
        ON CONFLICT (tenant_id, provider, environment)
        DO UPDATE SET
            status = EXCLUDED.status,
            is_default = EXCLUDED.is_default,
            merchant_identifier = EXCLUDED.merchant_identifier,
            encrypted_credentials = EXCLUDED.encrypted_credentials,
            configuration = COALESCE(EXCLUDED.configuration, tenant_payment_connections.configuration),
            updated_by = EXCLUDED.updated_by,
            updated_at = NOW()
        RETURNING id, verification_status
        "#,
    )
    .bind(id)
    .bind(tenant_id)
    .bind(&provider)
    .bind(env)
    .bind(status)
    .bind(is_default)
    .bind(payload.merchant_identifier.trim())
    .bind(&creds)
    .bind(&payload.configuration)
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "tenant_id": tenant_id,
            "provider": provider,
            "environment": env,
            "status": status,
            "is_default": is_default,
            "merchant_identifier": payload.merchant_identifier.trim(),
            "verification_status": r.try_get::<String, _>("verification_status")?,
        }),
        Some("Payment connection saved."),
    ))
}

pub async fn verify_tenant_payment_connection(
    State(state): State<AppState>,
    auth: AuthUserContext,
    Path((tenant_id, provider)): Path<(Uuid, String)>,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;
    let mut tx = begin_platform_tx(&state.pool).await?;
    sqlx::query(
        "UPDATE tenant_payment_connections SET verification_status = 'verified', verified_at = NOW(), updated_at = NOW() WHERE tenant_id = $1 AND provider = $2",
    )
    .bind(tenant_id)
    .bind(&provider)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "tenant_id": tenant_id, "provider": provider, "verification_status": "verified" }),
        Some("Connection verified."),
    ))
}

// --- Tenant Subscription Self-Service ---

pub async fn tenant_subscription_show(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("subscription.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let sub = sqlx::query(
        r#"
        SELECT s.id, s.status, s.starts_at, s.current_period_start, s.current_period_end, s.trial_ends_at,
               p.id AS plan_id, p.code AS plan_code, p.name AS plan_name, p.price_minor, p.billing_interval
        FROM subscriptions s
        INNER JOIN subscription_plans p ON p.id = s.plan_id
        WHERE s.tenant_id = $1
        ORDER BY s.created_at DESC
        LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;

    let Some(r) = sub else {
        return Ok(ApiResponse::ok(json!(null), None));
    };

    let starts: Option<DateTime<Utc>> = r.try_get("starts_at").ok().flatten();
    let ends: Option<DateTime<Utc>> = r.try_get("current_period_end").ok().flatten();

    Ok(ApiResponse::ok(
        json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "status": r.try_get::<String, _>("status")?,
            "starts_at": starts.map(|d| d.to_rfc3339()),
            "current_period_end": ends.map(|d| d.to_rfc3339()),
            "plan": {
                "id": r.try_get::<Uuid, _>("plan_id")?,
                "code": r.try_get::<String, _>("plan_code")?,
                "name": r.try_get::<String, _>("plan_name")?,
                "price_minor": r.try_get::<i64, _>("price_minor")?,
                "billing_interval": r.try_get::<String, _>("billing_interval")?,
            },
        }),
        None,
    ))
}

pub async fn tenant_subscription_usage(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("subscription.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let outlets_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM outlets WHERE tenant_id = $1 AND is_active = true",
    )
    .bind(ctx.tenant_id)
    .fetch_one(&mut *tx)
    .await?;
    let staff_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM user_tenant_memberships WHERE tenant_id = $1 AND status = 'active'",
    )
    .bind(ctx.tenant_id)
    .fetch_one(&mut *tx)
    .await?;
    let products_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM products WHERE tenant_id = $1 AND status = 'active'",
    )
    .bind(ctx.tenant_id)
    .fetch_one(&mut *tx)
    .await?;
    let monthly_tx_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sales WHERE tenant_id = $1 AND status = 'finalized' AND date_trunc('month', finalized_at) = date_trunc('month', NOW())",
    )
    .bind(ctx.tenant_id)
    .fetch_one(&mut *tx)
    .await?;

    let quota_rows = sqlx::query(
        r#"
        SELECT e.feature_key, e.quota_limit
        FROM subscriptions s
        INNER JOIN subscription_plan_entitlements e ON e.plan_id = s.plan_id
        WHERE s.tenant_id = $1 AND s.status IN ('active', 'trialing')
          AND e.feature_key IN ('max_outlets', 'max_users', 'max_products', 'max_monthly_transactions')
        ORDER BY s.created_at DESC
        "#,
    )
    .bind(ctx.tenant_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let find_limit = |key: &str| -> Option<i64> {
        quota_rows
            .iter()
            .find(|r| r.try_get::<String, _>("feature_key").ok().as_deref() == Some(key))
            .and_then(|r| r.try_get::<Option<i32>, _>("quota_limit").ok().flatten())
            .map(i64::from)
    };

    let build_dim = |current: i64, limit: Option<i64>| -> Value {
        let is_unlimited = limit.is_none();
        let remaining = limit.map(|l| (l - current).max(0));
        json!({
            "limit": limit,
            "current": current,
            "remaining": remaining,
            "is_unlimited": is_unlimited,
        })
    };

    Ok(ApiResponse::ok(
        json!({
            "max_outlets": build_dim(outlets_count, find_limit("max_outlets")),
            "max_users": build_dim(staff_count, find_limit("max_users")),
            "max_products": build_dim(products_count, find_limit("max_products")),
            "max_monthly_transactions": build_dim(monthly_tx_count, find_limit("max_monthly_transactions")),
            "outlets_used": outlets_count,
            "staff_used": staff_count,
        }),
        None,
    ))
}

pub async fn tenant_subscription_entitlements(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("subscription.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT e.feature_key, e.is_enabled, e.quota_limit
        FROM subscriptions s
        INNER JOIN subscription_plan_entitlements e ON e.plan_id = s.plan_id
        WHERE s.tenant_id = $1 AND s.status IN ('active', 'trialing')
        ORDER BY s.created_at DESC
        "#,
    )
    .bind(ctx.tenant_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut features_map = serde_json::Map::new();
    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let key = r.try_get::<String, _>("feature_key").unwrap_or_default();
            let enabled = r.try_get::<bool, _>("is_enabled").unwrap_or(false);
            if !key.is_empty() {
                features_map.insert(key.clone(), Value::Bool(enabled));
            }
            json!({
                "feature_key": key,
                "is_enabled": enabled,
                "quota_limit": r.try_get::<Option<i32>, _>("quota_limit").ok().flatten(),
            })
        })
        .collect();

    Ok(ApiResponse::ok(
        json!({
            "features": Value::Object(features_map),
            "items": list,
        }),
        None,
    ))
}

pub async fn tenant_subscription_cancel(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("subscription.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        "UPDATE subscriptions SET status = 'cancelled', cancelled_at = NOW(), updated_at = NOW() WHERE tenant_id = $1 AND status IN ('active', 'trialing')",
    )
    .bind(ctx.tenant_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "status": "cancelled" }),
        Some("Subscription cancelled."),
    ))
}

// --- WhatsApp Tenant Connection & Messaging ---

pub async fn whatsapp_show_connection(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("whatsapp.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let row = sqlx::query(
        "SELECT id, tenant_id, provider, environment, status, is_default, phone_number_id, business_account_id, configuration, verification_status, verified_at FROM tenant_whatsapp_connections WHERE tenant_id = $1 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;

    let providers = json!([
        { "id": "meta_cloud", "provider": "meta_cloud", "display_name": "Meta Cloud API (Official)", "is_enabled": true },
        { "id": "fonnte", "provider": "fonnte", "display_name": "Fonnte WhatsApp Gateway", "is_enabled": true },
        { "id": "mock", "provider": "mock", "display_name": "Simulasi / Uji Coba", "is_enabled": true }
    ]);

    let conn_obj = row.map(|r| {
        let ver_at: Option<DateTime<Utc>> = r.try_get("verified_at").ok().flatten();
        json!({
            "id": r.try_get::<Uuid, _>("id").ok(),
            "tenant_id": r.try_get::<Uuid, _>("tenant_id").ok(),
            "provider": r.try_get::<String, _>("provider").ok(),
            "environment": r.try_get::<String, _>("environment").ok(),
            "status": r.try_get::<String, _>("status").ok(),
            "is_default": r.try_get::<bool, _>("is_default").unwrap_or(true),
            "phone_number_id": r.try_get::<Option<String>, _>("phone_number_id").ok().flatten(),
            "business_account_id": r.try_get::<Option<String>, _>("business_account_id").ok().flatten(),
            "configuration": r.try_get::<Option<Value>, _>("configuration").ok().flatten().unwrap_or_else(|| json!({})),
            "verification_status": r.try_get::<String, _>("verification_status").ok(),
            "verified_at": ver_at.map(|d| d.to_rfc3339()),
        })
    });

    let connections = match &conn_obj {
        Some(c) => vec![c.clone()],
        None => vec![],
    };

    Ok(ApiResponse::ok(
        json!({
            "connection": conn_obj,
            "connections": connections,
            "available_providers": providers,
        }),
        None,
    ))
}

pub async fn whatsapp_update_connection(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(body): Json<Value>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("whatsapp.manage")?;

    let provider = body["provider"].as_str().unwrap_or("meta_cloud");
    let env = body["environment"].as_str().unwrap_or("sandbox");
    let status = body["status"].as_str().unwrap_or("active");
    let phone_id = body["phone_number_id"].as_str();
    let waba_id = body["business_account_id"].as_str();
    let creds = body["credentials"].clone().to_string();

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        r#"
        INSERT INTO tenant_whatsapp_connections (
            id, tenant_id, provider, environment, status, is_default, phone_number_id, business_account_id,
            encrypted_credentials, configuration, created_by, updated_by, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, true, $6, $7, $8, $9, $10, $10, NOW(), NOW())
        ON CONFLICT (tenant_id, provider, environment)
        DO UPDATE SET status = EXCLUDED.status, phone_number_id = EXCLUDED.phone_number_id,
            business_account_id = EXCLUDED.business_account_id, encrypted_credentials = EXCLUDED.encrypted_credentials,
            configuration = COALESCE(EXCLUDED.configuration, tenant_whatsapp_connections.configuration), updated_at = NOW()
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(ctx.tenant_id)
    .bind(provider)
    .bind(env)
    .bind(status)
    .bind(phone_id)
    .bind(waba_id)
    .bind(&creds)
    .bind(body.get("configuration").cloned())
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    whatsapp_show_connection(State(state), headers, auth).await
}

pub async fn whatsapp_verify_connection(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("whatsapp.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        "UPDATE tenant_whatsapp_connections SET verification_status = 'verified', verified_at = NOW(), updated_at = NOW() WHERE tenant_id = $1",
    )
    .bind(ctx.tenant_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "verification_status": "verified" }),
        Some("WhatsApp connection verified."),
    ))
}

pub async fn whatsapp_list_messages(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("whatsapp.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        "SELECT id, recipient_phone, message_type, template_name, status, provider, created_at FROM whatsapp_messages WHERE tenant_id = $1 ORDER BY created_at DESC LIMIT 50",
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
                "recipient_phone": r.try_get::<String, _>("recipient_phone").ok(),
                "message_type": r.try_get::<String, _>("message_type").ok(),
                "template_name": r.try_get::<Option<String>, _>("template_name").ok().flatten(),
                "status": r.try_get::<String, _>("status").ok(),
                "provider": r.try_get::<String, _>("provider").ok(),
                "created_at": created.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn whatsapp_record_outbound(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    payload: Option<Json<Value>>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("whatsapp.send")?;

    let body = payload.map(|p| p.0).unwrap_or_else(|| json!({}));
    let phone = body["recipient_phone"]
        .as_str()
        .or_else(|| body["phone"].as_str())
        .unwrap_or("081200000000");
    let msg_id = Uuid::now_v7();

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        r#"
        INSERT INTO whatsapp_messages (
            id, tenant_id, recipient_phone, message_type, payload, status, provider, sent_at, created_by, created_at, updated_at
        )
        VALUES ($1, $2, $3, 'transactional_receipt', $4, 'sent', 'mock', NOW(), $5, NOW(), NOW())
        "#,
    )
    .bind(msg_id)
    .bind(ctx.tenant_id)
    .bind(phone)
    .bind(&body)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "id": msg_id, "status": "sent", "recipient_phone": phone }),
        Some("WhatsApp message queued."),
    ))
}

pub async fn whatsapp_show_message(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(msg_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("whatsapp.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let r = sqlx::query(
        "SELECT id, recipient_phone, message_type, template_name, payload, status, provider, created_at FROM whatsapp_messages WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(msg_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("WhatsApp message not found.", "WHATSAPP_MESSAGE_NOT_FOUND"))?;
    tx.commit().await?;

    let created: Option<DateTime<Utc>> = r.try_get("created_at").ok().flatten();
    Ok(ApiResponse::ok(
        json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "recipient_phone": r.try_get::<String, _>("recipient_phone")?,
            "message_type": r.try_get::<String, _>("message_type")?,
            "template_name": r.try_get::<Option<String>, _>("template_name")?,
            "payload": r.try_get::<Option<Value>, _>("payload")?,
            "status": r.try_get::<String, _>("status")?,
            "provider": r.try_get::<String, _>("provider")?,
            "created_at": created.map(|d| d.to_rfc3339()),
        }),
        None,
    ))
}

pub async fn whatsapp_query(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    payload: Option<Json<Value>>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("whatsapp.view")?;

    let body = payload.map(|p| p.0).unwrap_or_else(|| json!({}));
    let query_text = body["query"].as_str().unwrap_or("summary");

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let msg_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM whatsapp_messages WHERE tenant_id = $1")
            .bind(ctx.tenant_id)
            .fetch_one(&mut *tx)
            .await?;
    let sales_today: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(total_minor), 0)::BIGINT FROM sales WHERE tenant_id = $1 AND status = 'finalized' AND finalized_at::date = CURRENT_DATE",
    )
    .bind(ctx.tenant_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "query": query_text,
            "messages_sent_total": msg_count,
            "today_sales_minor": sales_today,
        }),
        None,
    ))
}

pub async fn whatsapp_get_preferences(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("whatsapp.view")?;
    let settings: Option<Value> =
        sqlx::query_scalar("SELECT settings FROM tenants WHERE id = $1 LIMIT 1")
            .bind(ctx.tenant_id)
            .fetch_one(&state.pool)
            .await?;

    let prefs = settings
        .and_then(|s| s.get("whatsapp_preferences").cloned())
        .unwrap_or_else(|| {
            json!({
                "daily_sales_summary": true,
                "low_stock": true,
                "booking_reminder": true,
                "payment_settlement": true,
                "anomaly_alert": true,
            })
        });
    Ok(ApiResponse::ok(prefs, None))
}

pub async fn whatsapp_update_preferences(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(body): Json<Value>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("whatsapp.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        "UPDATE tenants SET settings = COALESCE(settings, '{}'::jsonb) || jsonb_build_object('whatsapp_preferences', $1), updated_at = NOW() WHERE id = $2",
    )
    .bind(&body)
    .bind(ctx.tenant_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(body, Some("WhatsApp preferences updated.")))
}

pub async fn whatsapp_verify_webhook(Query(q): Query<WhatsAppWebhookQuery>) -> Response {
    if q.hub_mode.as_deref() == Some("subscribe") {
        if let Some(ch) = q.hub_challenge {
            return (StatusCode::OK, ch).into_response();
        }
    }
    (StatusCode::FORBIDDEN, "Verification failed").into_response()
}

pub async fn whatsapp_handle_webhook(Json(_body): Json<Value>) -> Response {
    ApiResponse::ok(json!({ "received": true }), Some("Webhook processed."))
}

// =========================================================================
// QRIS STATIC-TO-DYNAMIC (Node.js qris-service + EMVCo fallback) & QUEUE
// =========================================================================

fn crc16_ccitt_emvco(payload: &str) -> String {
    let mut crc: u16 = 0xffff;
    for b in payload.bytes() {
        let mut x = ((crc >> 8) as u8 ^ b) as u16;
        x ^= x >> 4;
        crc = (crc << 8) ^ (x << 12) ^ (x << 5) ^ x;
    }
    format!("{crc:04X}")
}

pub(crate) fn convert_qris_static_to_dynamic_fallback(
    static_qris: &str,
    amount_minor: i64,
) -> Result<String, AppError> {
    let q = static_qris.trim();
    if q.len() < 24 || !q.starts_with("0002") {
        return Err(AppError::validation_field(
            "static_qris",
            "Format QRIS statis tidak valid (wajib standar EMVCo).",
        ));
    }

    let bytes = q.as_bytes();
    let mut idx = 0usize;
    let mut tags: Vec<(String, String)> = Vec::new();
    while idx + 4 <= bytes.len() {
        let tag = std::str::from_utf8(&bytes[idx..idx + 2])
            .map_err(|_| AppError::validation_field("static_qris", "Tag QRIS tidak valid."))?
            .to_string();
        let len_str = std::str::from_utf8(&bytes[idx + 2..idx + 4]).map_err(|_| {
            AppError::validation_field("static_qris", "Panjang TLV QRIS tidak valid.")
        })?;
        let len: usize = len_str.parse().map_err(|_| {
            AppError::validation_field("static_qris", "Header panjang TLV QRIS bukan angka.")
        })?;
        let val_start = idx + 4;
        let val_end = val_start + len;
        if val_end > bytes.len() {
            return Err(AppError::validation_field(
                "static_qris",
                "Payload QRIS terpotong.",
            ));
        }
        let val = std::str::from_utf8(&bytes[val_start..val_end])
            .map_err(|_| AppError::validation_field("static_qris", "Nilai TLV QRIS bukan UTF-8."))?
            .to_string();
        tags.push((tag, val));
        idx = val_end;
    }

    let mut rebuilt = String::new();
    let amt_str = amount_minor.to_string();
    let amt_tlv = format!("54{:02}{}", amt_str.len(), amt_str);
    let mut inserted_amount = false;

    for (tag, val) in tags {
        if tag == "63" || tag == "54" || tag == "55" || tag == "56" || tag == "57" {
            continue;
        }
        if tag == "01" {
            rebuilt.push_str("010212");
            continue;
        }
        if tag == "58" && !inserted_amount {
            rebuilt.push_str(&amt_tlv);
            inserted_amount = true;
        }
        rebuilt.push_str(&format!("{tag}{:02}{val}", val.len()));
    }

    if !inserted_amount {
        rebuilt.push_str(&amt_tlv);
    }
    rebuilt.push_str("6304");
    let crc = crc16_ccitt_emvco(&rebuilt);
    Ok(format!("{rebuilt}{crc}"))
}

pub(crate) async fn convert_qris_via_node_or_fallback(
    state: &AppState,
    static_qris: &str,
    amount_minor: i64,
) -> Result<(String, Option<String>), AppError> {
    let url = format!("{}/api/qris/convert", state.config.qris_service_url);
    let payload_str = json!({
        "static_qris": static_qris,
        "amount": amount_minor,
    })
    .to_string();

    let resp = state
        .http_client
        .post(&url)
        .header("Content-Type", "application/json")
        .body(payload_str)
        .send()
        .await;

    if let Ok(r) = resp {
        if r.status().is_success() {
            if let Ok(bytes) = r.bytes().await {
                if let Ok(body) = serde_json::from_slice::<Value>(&bytes) {
                    if let Some(dyn_qris) = body["dynamic_qris"].as_str() {
                        let png_b64 = body["qr_png_base64"].as_str().map(str::to_string);
                        return Ok((dyn_qris.to_string(), png_b64));
                    }
                }
            }
        }
    }

    let dyn_qris = convert_qris_static_to_dynamic_fallback(static_qris, amount_minor)?;
    let png_b64 = render_qr_png_via_service(state, &dyn_qris).await;
    Ok((dyn_qris, png_b64))
}

pub(crate) async fn render_qr_png_via_service(state: &AppState, text: &str) -> Option<String> {
    let url = format!("{}/api/qr/render", state.config.qris_service_url);
    let payload_str = json!({ "text": text }).to_string();
    let resp = state
        .http_client
        .post(&url)
        .header("Content-Type", "application/json")
        .body(payload_str)
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?;
    let body = serde_json::from_slice::<Value>(&bytes).ok()?;
    body["data"]["qr_png_base64"].as_str().map(str::to_string)
}

pub async fn get_qris_settings(
    State(state): State<AppState>,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;

    let row = sqlx::query(
        "SELECT value, updated_at FROM platform_settings WHERE key = 'qris_static' LIMIT 1",
    )
    .fetch_optional(&state.pool)
    .await?;

    let (static_qris, merchant_label, updated_at) = match row {
        Some(r) => {
            let val: Value = r.try_get("value")?;
            let upd: DateTime<Utc> = r.try_get("updated_at")?;
            (
                val["static_qris"].as_str().unwrap_or("").to_string(),
                val["merchant_label"]
                    .as_str()
                    .unwrap_or("SeWaroeng Pusat")
                    .to_string(),
                Some(upd.to_rfc3339()),
            )
        }
        None => (String::new(), "SeWaroeng Pusat".to_string(), None),
    };

    Ok(ApiResponse::ok(
        json!({
            "static_qris": static_qris,
            "merchant_label": merchant_label,
            "configured": !static_qris.is_empty(),
            "updated_at": updated_at,
        }),
        None,
    ))
}

pub async fn update_qris_settings(
    State(state): State<AppState>,
    auth: AuthUserContext,
    Json(payload): Json<QrisSettingsRequest>,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;

    let qris_trimmed = payload.static_qris.trim();
    convert_qris_static_to_dynamic_fallback(qris_trimmed, 1000)?;

    let label = payload
        .merchant_label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("SeWaroeng Pusat")
        .to_string();

    let val = json!({
        "static_qris": qris_trimmed,
        "merchant_label": label,
    });

    sqlx::query(
        r#"
        INSERT INTO platform_settings (key, value, updated_by, updated_at)
        VALUES ('qris_static', $1, $2, NOW())
        ON CONFLICT (key) DO UPDATE SET
            value = EXCLUDED.value,
            updated_by = EXCLUDED.updated_by,
            updated_at = NOW()
        "#,
    )
    .bind(&val)
    .bind(auth.user_id)
    .execute(&state.pool)
    .await?;

    Ok(ApiResponse::ok(
        json!({
            "static_qris": qris_trimmed,
            "merchant_label": label,
            "configured": true,
        }),
        Some("Pengaturan QRIS Statis Pusat berhasil disimpan."),
    ))
}

pub async fn tenant_list_subscription_plans(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("subscription.view")?;

    let rows = sqlx::query(
        r#"
        SELECT id, code, name, description, price_minor, currency, billing_interval
        FROM subscription_plans
        WHERE is_active = true
        ORDER BY sort_order ASC, price_minor ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    let plans: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "code": r.try_get::<String, _>("code").ok(),
                "name": r.try_get::<String, _>("name").ok(),
                "description": r.try_get::<Option<String>, _>("description").ok().flatten(),
                "price_minor": r.try_get::<i64, _>("price_minor").unwrap_or(0),
                "currency": r.try_get::<String, _>("currency").unwrap_or_else(|_| "IDR".to_string()),
                "billing_interval": r.try_get::<String, _>("billing_interval").unwrap_or_else(|_| "monthly".to_string()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(plans, None))
}

fn format_upgrade_tx_row(r: &sqlx::postgres::PgRow) -> Value {
    let user_conf: Option<DateTime<Utc>> = r.try_get("user_confirmed_at").ok().flatten();
    let verified_at: Option<DateTime<Utc>> = r.try_get("verified_at").ok().flatten();
    let expires_at: Option<DateTime<Utc>> = r.try_get("expires_at").ok();
    let created_at: Option<DateTime<Utc>> = r.try_get("created_at").ok();
    json!({
        "id": r.try_get::<Uuid, _>("id").ok(),
        "reference_code": r.try_get::<String, _>("reference_code").ok(),
        "tenant_id": r.try_get::<Uuid, _>("tenant_id").ok(),
        "tenant_name": r.try_get::<Option<String>, _>("tenant_name").ok().flatten(),
        "target_plan_id": r.try_get::<Uuid, _>("target_plan_id").ok(),
        "plan_name": r.try_get::<Option<String>, _>("plan_name").ok().flatten(),
        "plan_code": r.try_get::<Option<String>, _>("plan_code").ok().flatten(),
        "base_amount_minor": r.try_get::<i64, _>("base_amount_minor").unwrap_or(0),
        "unique_code": r.try_get::<i32, _>("unique_code").unwrap_or(0),
        "total_amount_minor": r.try_get::<i64, _>("total_amount_minor").unwrap_or(0),
        "dynamic_qris_payload": r.try_get::<String, _>("dynamic_qris_payload").unwrap_or_default(),
        "qr_png_base64": r.try_get::<Option<String>, _>("qr_png_base64").ok().flatten(),
        "status": r.try_get::<String, _>("status").unwrap_or_else(|_| "pending_payment".to_string()),
        "sender_name": r.try_get::<Option<String>, _>("sender_name").ok().flatten(),
        "payment_proof_note": r.try_get::<Option<String>, _>("payment_proof_note").ok().flatten(),
        "user_confirmed_at": user_conf.map(|d| d.to_rfc3339()),
        "verified_at": verified_at.map(|d| d.to_rfc3339()),
        "admin_notes": r.try_get::<Option<String>, _>("admin_notes").ok().flatten(),
        "expires_at": expires_at.map(|d| d.to_rfc3339()),
        "created_at": created_at.map(|d| d.to_rfc3339()),
    })
}

pub async fn tenant_list_subscription_upgrades(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("subscription.view")?;

    let rows = sqlx::query(
        r#"
        SELECT u.*, t.name AS tenant_name, p.name AS plan_name, p.code AS plan_code
        FROM subscription_upgrade_transactions u
        LEFT JOIN tenants t ON t.id = u.tenant_id
        LEFT JOIN subscription_plans p ON p.id = u.target_plan_id
        WHERE u.tenant_id = $1
        ORDER BY u.created_at DESC
        LIMIT 30
        "#,
    )
    .bind(ctx.tenant_id)
    .fetch_all(&state.pool)
    .await?;

    let list: Vec<Value> = rows.iter().map(format_upgrade_tx_row).collect();
    Ok(ApiResponse::ok(list, None))
}

pub async fn tenant_create_subscription_upgrade(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreateUpgradeRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("subscription.manage")?;

    let plan = sqlx::query(
        "SELECT id, code, name, price_minor FROM subscription_plans WHERE id = $1 AND is_active = true LIMIT 1",
    )
    .bind(payload.plan_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("Paket langganan tidak ditemukan.", "PLAN_NOT_FOUND"))?;

    let base_amount: i64 = plan.try_get("price_minor")?;
    if base_amount <= 0 {
        return Err(AppError::bad_request(
            "Paket gratis tidak memerlukan pembayaran QRIS.",
            "FREE_PLAN_NO_PAYMENT",
        ));
    }

    let qris_setting: Option<Value> =
        sqlx::query_scalar("SELECT value FROM platform_settings WHERE key = 'qris_static' LIMIT 1")
            .fetch_optional(&state.pool)
            .await?;

    let static_qris = qris_setting
        .as_ref()
        .and_then(|v| v["static_qris"].as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::bad_request(
                "QRIS Pusat belum dikonfigurasi oleh Superadmin.",
                "QRIS_NOT_CONFIGURED",
            )
        })?
        .to_string();

    let unique_code: i32 = rand::thread_rng().gen_range(101..=999);
    let total_amount = base_amount + i64::from(unique_code);

    let (dynamic_qris, qr_png_base64) =
        convert_qris_via_node_or_fallback(&state, &static_qris, total_amount).await?;

    let tx_id = Uuid::now_v7();
    let ref_code = format!(
        "UPG-{}-{}",
        Utc::now().format("%Y%m%d"),
        &tx_id.to_string()[..6].to_uppercase()
    );
    let expires_at = Utc::now() + Duration::minutes(30);

    sqlx::query(
        r#"
        INSERT INTO subscription_upgrade_transactions (
            id, reference_code, tenant_id, requested_by_user_id, target_plan_id,
            base_amount_minor, unique_code, total_amount_minor, static_qris_snapshot,
            dynamic_qris_payload, qr_png_base64, status, expires_at, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 'pending_payment', $12, NOW(), NOW())
        "#,
    )
    .bind(tx_id)
    .bind(&ref_code)
    .bind(ctx.tenant_id)
    .bind(auth.user_id)
    .bind(payload.plan_id)
    .bind(base_amount)
    .bind(unique_code)
    .bind(total_amount)
    .bind(&static_qris)
    .bind(&dynamic_qris)
    .bind(&qr_png_base64)
    .bind(expires_at)
    .execute(&state.pool)
    .await?;

    let saved = sqlx::query(
        r#"
        SELECT u.*, t.name AS tenant_name, p.name AS plan_name, p.code AS plan_code
        FROM subscription_upgrade_transactions u
        LEFT JOIN tenants t ON t.id = u.tenant_id
        LEFT JOIN subscription_plans p ON p.id = u.target_plan_id
        WHERE u.id = $1
        LIMIT 1
        "#,
    )
    .bind(tx_id)
    .fetch_one(&state.pool)
    .await?;

    Ok(ApiResponse::created(
        format_upgrade_tx_row(&saved),
        Some("Tagihan QRIS Dinamis berhasil dibuat. Scan & bayar sesuai nominal tepat 3 digit akhir."),
    ))
}

pub async fn tenant_confirm_subscription_upgrade(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(id): Path<Uuid>,
    Json(payload): Json<ConfirmUpgradeRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("subscription.manage")?;

    let row = sqlx::query(
        r#"
        UPDATE subscription_upgrade_transactions
        SET status = 'user_confirmed',
            sender_name = COALESCE($1, sender_name),
            payment_proof_note = COALESCE($2, payment_proof_note),
            user_confirmed_at = NOW(),
            updated_at = NOW()
        WHERE id = $3 AND tenant_id = $4 AND status IN ('pending_payment', 'paid_unreconciled')
        RETURNING reference_code, total_amount_minor
        "#,
    )
    .bind(payload.sender_name.as_deref().map(str::trim))
    .bind(payload.payment_proof_note.as_deref().map(str::trim))
    .bind(id)
    .bind(ctx.tenant_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| {
        AppError::bad_request(
            "Transaksi upgrade tidak ditemukan atau sudah diproses.",
            "UPGRADE_TX_INVALID_STATE",
        )
    })?;

    let ref_code: String = row.try_get("reference_code")?;
    let total: i64 = row.try_get("total_amount_minor")?;

    let _ = enqueue_job_pool(
        &state.pool,
        "billing",
        "subscription.upgrade_confirmed",
        Some(ctx.tenant_id),
        json!({ "upgrade_id": id, "reference_code": ref_code, "total_amount_minor": total }),
    )
    .await;

    let updated = sqlx::query(
        r#"
        SELECT u.*, t.name AS tenant_name, p.name AS plan_name, p.code AS plan_code
        FROM subscription_upgrade_transactions u
        LEFT JOIN tenants t ON t.id = u.tenant_id
        LEFT JOIN subscription_plans p ON p.id = u.target_plan_id
        WHERE u.id = $1
        LIMIT 1
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;

    Ok(ApiResponse::ok(
        format_upgrade_tx_row(&updated),
        Some("Konfirmasi pembayaran dicatat. Menunggu verifikasi mutasi Admin."),
    ))
}

pub async fn list_platform_subscription_upgrades(
    State(state): State<AppState>,
    auth: AuthUserContext,
    Query(query): Query<UpgradeListQuery>,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;

    let status_filter = query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "all");

    let rows = sqlx::query(
        r#"
        SELECT u.*, t.name AS tenant_name, p.name AS plan_name, p.code AS plan_code
        FROM subscription_upgrade_transactions u
        LEFT JOIN tenants t ON t.id = u.tenant_id
        LEFT JOIN subscription_plans p ON p.id = u.target_plan_id
        WHERE ($1::text IS NULL OR u.status = $1::text)
        ORDER BY u.created_at DESC
        LIMIT 100
        "#,
    )
    .bind(status_filter)
    .fetch_all(&state.pool)
    .await?;

    let summary_row = sqlx::query(
        r#"
        SELECT
            COUNT(*)::BIGINT AS total,
            COUNT(*) FILTER (WHERE status = 'pending_payment')::BIGINT AS pending_payment,
            COUNT(*) FILTER (WHERE status = 'user_confirmed')::BIGINT AS user_confirmed,
            COUNT(*) FILTER (WHERE status = 'paid_unreconciled')::BIGINT AS paid_unreconciled,
            COUNT(*) FILTER (WHERE status = 'verified_paid')::BIGINT AS verified_paid,
            COUNT(*) FILTER (WHERE status = 'rejected')::BIGINT AS rejected,
            COUNT(*) FILTER (WHERE status = 'expired')::BIGINT AS expired
        FROM subscription_upgrade_transactions
        "#,
    )
    .fetch_one(&state.pool)
    .await?;

    let items: Vec<Value> = rows.iter().map(format_upgrade_tx_row).collect();
    Ok(ApiResponse::ok(
        json!({
            "summary": {
                "total": summary_row.try_get::<i64, _>("total").unwrap_or(0),
                "pending_payment": summary_row.try_get::<i64, _>("pending_payment").unwrap_or(0),
                "user_confirmed": summary_row.try_get::<i64, _>("user_confirmed").unwrap_or(0),
                "paid_unreconciled": summary_row.try_get::<i64, _>("paid_unreconciled").unwrap_or(0),
                "verified_paid": summary_row.try_get::<i64, _>("verified_paid").unwrap_or(0),
                "rejected": summary_row.try_get::<i64, _>("rejected").unwrap_or(0),
                "expired": summary_row.try_get::<i64, _>("expired").unwrap_or(0),
            },
            "items": items,
        }),
        None,
    ))
}

pub async fn verify_platform_subscription_upgrade(
    State(state): State<AppState>,
    auth: AuthUserContext,
    Path(id): Path<Uuid>,
    Json(payload): Json<VerifyUpgradeRequest>,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;

    let action = payload.action.trim().to_lowercase();
    if !["approve", "mark_unreconciled", "reject"].contains(&action.as_str()) {
        return Err(AppError::validation_field(
            "action",
            "action harus berupa approve, mark_unreconciled, atau reject.",
        ));
    }

    let mut tx = begin_platform_tx(&state.pool).await?;
    let existing = sqlx::query(
        r#"
        SELECT u.id, u.tenant_id, u.target_plan_id, u.reference_code, u.total_amount_minor, u.status AS current_status,
               p.name AS plan_name, p.billing_interval
        FROM subscription_upgrade_transactions u
        INNER JOIN subscription_plans p ON p.id = u.target_plan_id
        WHERE u.id = $1
        FOR UPDATE
        "#,
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Transaksi upgrade tidak ditemukan.", "UPGRADE_NOT_FOUND"))?;

    let current_status: String = existing.try_get("current_status")?;
    if current_status == "verified_paid" {
        return Err(AppError::conflict(
            "Transaksi upgrade QRIS ini sudah pernah diverifikasi.",
            "UPGRADE_ALREADY_VERIFIED",
        ));
    }

    let tenant_id: Uuid = existing.try_get("tenant_id")?;
    let plan_id: Uuid = existing.try_get("target_plan_id")?;
    let ref_code: String = existing.try_get("reference_code")?;
    let plan_name: String = existing.try_get("plan_name")?;
    let interval: String = existing.try_get("billing_interval")?;

    let new_status = match action.as_str() {
        "approve" => "verified_paid",
        "mark_unreconciled" => "paid_unreconciled",
        _ => "rejected",
    };

    sqlx::query(
        r#"
        UPDATE subscription_upgrade_transactions
        SET status = $1,
            admin_notes = COALESCE($2, admin_notes),
            verified_by = $3,
            verified_at = CASE WHEN $1 = 'verified_paid' THEN NOW() ELSE verified_at END,
            updated_at = NOW()
        WHERE id = $4
        "#,
    )
    .bind(new_status)
    .bind(payload.admin_notes.as_deref())
    .bind(auth.user_id)
    .bind(id)
    .execute(&mut *tx)
    .await?;

    if action == "approve" {
        let prev_sub: Option<(Uuid, Uuid)> = sqlx::query_as(
            "SELECT id, plan_id FROM subscriptions WHERE tenant_id = $1 AND status IN ('active', 'trialing') ORDER BY created_at DESC LIMIT 1",
        )
        .bind(tenant_id)
        .fetch_optional(&mut *tx)
        .await?;

        if let Some((prev_id, _)) = prev_sub {
            sqlx::query("UPDATE subscriptions SET status = 'expired', ended_at = NOW(), updated_at = NOW() WHERE id = $1")
                .bind(prev_id)
                .execute(&mut *tx)
                .await?;
        }

        let now = Utc::now();
        let period_end = if interval == "yearly" {
            now + Duration::days(365)
        } else {
            now + Duration::days(30)
        };
        let sub_id = Uuid::now_v7();

        sqlx::query(
            r#"
            INSERT INTO subscriptions (
                id, tenant_id, plan_id, status, starts_at, current_period_start,
                current_period_end, billing_provider, metadata, created_at, updated_at
            )
            VALUES ($1, $2, $3, 'active', $4, $4, $5, 'qris_dinamis', $6, NOW(), NOW())
            "#,
        )
        .bind(sub_id)
        .bind(tenant_id)
        .bind(plan_id)
        .bind(now)
        .bind(period_end)
        .bind(json!({ "upgrade_reference": ref_code, "verified_by": auth.user_id }))
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO subscription_events (
                id, tenant_id, subscription_id, event_type, user_id,
                from_plan_id, to_plan_id, payload, created_at, updated_at
            )
            VALUES ($1, $2, $3, 'upgrade_qris_verified', $4, $5, $6, $7, NOW(), NOW())
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(tenant_id)
        .bind(sub_id)
        .bind(auth.user_id)
        .bind(prev_sub.map(|(_, p)| p))
        .bind(plan_id)
        .bind(json!({ "reference_code": ref_code }))
        .execute(&mut *tx)
        .await?;

        write_audit_log(
            &mut tx,
            Some(tenant_id),
            Some(auth.user_id),
            "platform.subscription_upgrade.verified",
            "subscription_upgrade_transaction",
            Some(id),
            None,
            Some(json!({ "reference_code": ref_code, "plan_name": plan_name })),
            None,
            None,
            None,
        )
        .await?;
    }

    let _ = enqueue_job_tx(
        &mut tx,
        "money",
        "money.upgrade_verified",
        Some(tenant_id),
        json!({
            "upgrade_id": id,
            "reference_code": ref_code,
            "plan_name": plan_name,
            "status": new_status,
        }),
    )
    .await;

    tx.commit().await?;

    let updated = sqlx::query(
        r#"
        SELECT u.*, t.name AS tenant_name, p.name AS plan_name, p.code AS plan_code
        FROM subscription_upgrade_transactions u
        LEFT JOIN tenants t ON t.id = u.tenant_id
        LEFT JOIN subscription_plans p ON p.id = u.target_plan_id
        WHERE u.id = $1
        LIMIT 1
        "#,
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;

    Ok(ApiResponse::ok(
        format_upgrade_tx_row(&updated),
        Some(match action.as_str() {
            "approve" => "Pembayaran QRIS terverifikasi dan paket langganan berhasil diaktifkan.",
            "mark_unreconciled" => "Ditandai Terbayar (Belum Sinkron) untuk tindak lanjut admin.",
            _ => "Transaksi upgrade QRIS ditolak.",
        }),
    ))
}

pub async fn list_platform_queues(
    State(state): State<AppState>,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;

    let stats_rows = sqlx::query(
        r#"
        SELECT queue,
               COUNT(*) FILTER (WHERE status = 'pending')::BIGINT AS pending,
               COUNT(*) FILTER (WHERE status = 'processing')::BIGINT AS processing,
               COUNT(*) FILTER (WHERE status = 'completed')::BIGINT AS completed,
               COUNT(*) FILTER (WHERE status = 'failed')::BIGINT AS failed,
               COUNT(*) FILTER (WHERE status = 'dead')::BIGINT AS dead
        FROM background_jobs
        GROUP BY queue
        ORDER BY queue ASC
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    let recent_rows = sqlx::query(
        r#"
        SELECT id, queue, job_type, tenant_id, status, attempts, max_attempts, last_error, created_at, completed_at
        FROM background_jobs
        ORDER BY created_at DESC
        LIMIT 25
        "#,
    )
    .fetch_all(&state.pool)
    .await?;

    let email_row = sqlx::query(
        r#"
        SELECT COUNT(*) FILTER (WHERE status = 'queued')::BIGINT AS queued,
               COUNT(*) FILTER (WHERE status = 'sent')::BIGINT AS sent,
               COUNT(*) FILTER (WHERE status = 'logged')::BIGINT AS logged,
               COUNT(*) FILTER (WHERE status = 'failed')::BIGINT AS failed
        FROM email_outbox
        "#,
    )
    .fetch_one(&state.pool)
    .await?;

    let queues: Vec<Value> = stats_rows
        .into_iter()
        .map(|r| {
            json!({
                "queue_name": r.try_get::<String, _>("queue").unwrap_or_default(),
                "pending": r.try_get::<i64, _>("pending").unwrap_or(0),
                "processing": r.try_get::<i64, _>("processing").unwrap_or(0),
                "completed": r.try_get::<i64, _>("completed").unwrap_or(0),
                "failed": r.try_get::<i64, _>("failed").unwrap_or(0),
                "dead": r.try_get::<i64, _>("dead").unwrap_or(0),
            })
        })
        .collect();

    let recent: Vec<Value> = recent_rows
        .into_iter()
        .map(|r| {
            let created: Option<DateTime<Utc>> = r.try_get("created_at").ok();
            let completed: Option<DateTime<Utc>> = r.try_get("completed_at").ok().flatten();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "queue_name": r.try_get::<String, _>("queue").ok(),
                "job_type": r.try_get::<String, _>("job_type").ok(),
                "tenant_id": r.try_get::<Option<Uuid>, _>("tenant_id").ok().flatten(),
                "status": r.try_get::<String, _>("status").ok(),
                "attempts": r.try_get::<i32, _>("attempts").unwrap_or(0),
                "max_attempts": r.try_get::<i32, _>("max_attempts").unwrap_or(3),
                "last_error": r.try_get::<Option<String>, _>("last_error").ok().flatten(),
                "created_at": created.map(|d| d.to_rfc3339()),
                "completed_at": completed.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(
        json!({
            "queues": queues,
            "recent_jobs": recent,
            "email_outbox": {
                "queued": email_row.try_get::<i64, _>("queued").unwrap_or(0),
                "sent": email_row.try_get::<i64, _>("sent").unwrap_or(0),
                "logged": email_row.try_get::<i64, _>("logged").unwrap_or(0),
                "failed": email_row.try_get::<i64, _>("failed").unwrap_or(0),
            },
        }),
        None,
    ))
}

#[derive(Debug, Deserialize)]
pub struct MerchantVerificationListQuery {
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ReviewMerchantVerificationRequest {
    pub action: String, // "approve" | "reject"
    pub rejection_reason: Option<String>,
    pub admin_notes: Option<String>,
    pub merchant_qris_static: Option<String>,
}

pub async fn list_merchant_verifications(
    State(state): State<AppState>,
    auth: AuthUserContext,
    Query(query): Query<MerchantVerificationListQuery>,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;

    let status_filter = query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let rows = sqlx::query(
        r#"
        SELECT v.id, v.tenant_id, v.submitted_by_user_id, v.business_type,
               v.owner_full_name, v.nik_masked, v.nib, v.full_address,
               v.business_description, jsonb_array_length(v.location_photos) AS photo_count,
               (v.qris_static_image IS NOT NULL AND v.qris_static_image <> '') AS has_qris_image,
               v.pdp_consent_accepted, v.pdp_consent_version, v.pdp_consent_at,
               v.verification_status, v.reviewed_at, v.rejection_reason, v.admin_notes,
               v.created_at,
               t.name AS tenant_name, t.slug AS tenant_slug, t.status AS tenant_status,
               t.settings AS tenant_settings,
               u.email AS owner_email
        FROM merchant_verification_submissions v
        INNER JOIN tenants t ON t.id = v.tenant_id
        LEFT JOIN users u ON u.id = v.submitted_by_user_id
        WHERE ($1::text IS NULL OR v.verification_status = $1::text)
        ORDER BY v.created_at DESC
        LIMIT 100
        "#,
    )
    .bind(status_filter)
    .fetch_all(&state.pool)
    .await?;

    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let consent_at: Option<DateTime<Utc>> = r.try_get("pdp_consent_at").ok();
            let reviewed_at: Option<DateTime<Utc>> = r.try_get("reviewed_at").ok().flatten();
            let created_at: Option<DateTime<Utc>> = r.try_get("created_at").ok();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "tenant_id": r.try_get::<Uuid, _>("tenant_id").ok(),
                "tenant_name": r.try_get::<String, _>("tenant_name").ok(),
                "tenant_slug": r.try_get::<Option<String>, _>("tenant_slug").ok().flatten(),
                "tenant_status": r.try_get::<String, _>("tenant_status").ok(),
                "tenant_settings": r.try_get::<Option<Value>, _>("tenant_settings").ok().flatten().unwrap_or_else(|| json!({})),
                "owner_email": r.try_get::<Option<String>, _>("owner_email").ok().flatten(),
                "business_type": r.try_get::<String, _>("business_type").ok(),
                "owner_full_name": r.try_get::<String, _>("owner_full_name").ok(),
                "nik_masked": r.try_get::<String, _>("nik_masked").ok(),
                "nib": r.try_get::<Option<String>, _>("nib").ok().flatten(),
                "full_address": r.try_get::<String, _>("full_address").ok(),
                "business_description": r.try_get::<String, _>("business_description").ok(),
                "photo_count": r.try_get::<i32, _>("photo_count").unwrap_or(0),
                "has_qris_image": r.try_get::<bool, _>("has_qris_image").unwrap_or(false),
                "pdp_consent_accepted": r.try_get::<bool, _>("pdp_consent_accepted").unwrap_or(false),
                "pdp_consent_version": r.try_get::<String, _>("pdp_consent_version").ok(),
                "pdp_consent_at": consent_at.map(|d| d.to_rfc3339()),
                "verification_status": r.try_get::<String, _>("verification_status").ok(),
                "reviewed_at": reviewed_at.map(|d| d.to_rfc3339()),
                "rejection_reason": r.try_get::<Option<String>, _>("rejection_reason").ok().flatten(),
                "admin_notes": r.try_get::<Option<String>, _>("admin_notes").ok().flatten(),
                "created_at": created_at.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(items, None))
}

pub async fn show_merchant_verification_detail(
    State(state): State<AppState>,
    auth: AuthUserContext,
    Path(id): Path<Uuid>,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;

    let mut tx = begin_platform_tx(&state.pool).await?;
    let row = sqlx::query(
        r#"
        SELECT v.*, t.name AS tenant_name, t.slug AS tenant_slug, t.settings AS tenant_settings,
               u.email AS owner_email
        FROM merchant_verification_submissions v
        INNER JOIN tenants t ON t.id = v.tenant_id
        LEFT JOIN users u ON u.id = v.submitted_by_user_id
        WHERE v.id = $1
        LIMIT 1
        "#,
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "Pengajuan verifikasi tidak ditemukan.",
            "VERIFICATION_NOT_FOUND",
        )
    })?;

    let tenant_id: Uuid = row.try_get("tenant_id")?;
    let nik_enc: String = row.try_get("nik_encrypted")?;
    let nik_plain = decrypt_sensitive_pii(&nik_enc, &state.config.pii_encryption_key)
        .unwrap_or_else(|_| row.try_get::<String, _>("nik_masked").unwrap_or_default());

    // Mandatory UU PDP audit trail whenever full decrypted PII is accessed
    write_audit_log(
        &mut tx,
        Some(tenant_id),
        Some(auth.user_id),
        "platform.merchant_kyc.viewed",
        "merchant_verification_submission",
        Some(id),
        None,
        Some(json!({ "nik_masked": row.try_get::<String, _>("nik_masked").ok(), "purpose": "superadmin_kyc_review" })),
        auth.request_id.as_deref(),
        auth.client_ip.as_deref(),
        auth.user_agent.as_deref(),
    )
    .await?;
    tx.commit().await?;

    let consent_at: Option<DateTime<Utc>> = row.try_get("pdp_consent_at").ok();
    let reviewed_at: Option<DateTime<Utc>> = row.try_get("reviewed_at").ok().flatten();
    let created_at: Option<DateTime<Utc>> = row.try_get("created_at").ok();

    Ok(ApiResponse::ok(
        json!({
            "id": row.try_get::<Uuid, _>("id")?,
            "tenant_id": tenant_id,
            "tenant_name": row.try_get::<String, _>("tenant_name")?,
            "tenant_slug": row.try_get::<Option<String>, _>("tenant_slug")?,
            "tenant_settings": row.try_get::<Option<Value>, _>("tenant_settings")?.unwrap_or_else(|| json!({})),
            "owner_email": row.try_get::<Option<String>, _>("owner_email").ok().flatten(),
            "business_type": row.try_get::<String, _>("business_type")?,
            "owner_full_name": row.try_get::<String, _>("owner_full_name")?,
            "nik_masked": row.try_get::<String, _>("nik_masked")?,
            "nik_decrypted": nik_plain,
            "nib": row.try_get::<Option<String>, _>("nib").ok().flatten(),
            "full_address": row.try_get::<String, _>("full_address")?,
            "business_description": row.try_get::<String, _>("business_description")?,
            "location_photos": row.try_get::<Value, _>("location_photos")?,
            "qris_static_image": row.try_get::<Option<String>, _>("qris_static_image").ok().flatten(),
            "pdp_consent_accepted": row.try_get::<bool, _>("pdp_consent_accepted")?,
            "pdp_consent_version": row.try_get::<String, _>("pdp_consent_version")?,
            "pdp_consent_at": consent_at.map(|d| d.to_rfc3339()),
            "verification_status": row.try_get::<String, _>("verification_status")?,
            "reviewed_at": reviewed_at.map(|d| d.to_rfc3339()),
            "rejection_reason": row.try_get::<Option<String>, _>("rejection_reason").ok().flatten(),
            "admin_notes": row.try_get::<Option<String>, _>("admin_notes").ok().flatten(),
            "created_at": created_at.map(|d| d.to_rfc3339()),
        }),
        None,
    ))
}

pub async fn review_merchant_verification(
    State(state): State<AppState>,
    auth: AuthUserContext,
    Path(id): Path<Uuid>,
    Json(payload): Json<ReviewMerchantVerificationRequest>,
) -> Result<Response, AppError> {
    ensure_superadmin(&auth)?;
    let action = payload.action.trim().to_lowercase();
    if action != "approve" && action != "reject" {
        return Err(AppError::validation_field(
            "action",
            "action harus approve atau reject.",
        ));
    }

    if action == "reject"
        && payload
            .rejection_reason
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .is_none()
    {
        return Err(AppError::validation_field(
            "rejection_reason",
            "Alasan penolakan wajib diisi agar pemilik usaha mengetahui bagian yang perlu diperbaiki.",
        ));
    }

    let mut tx = begin_platform_tx(&state.pool).await?;
    let sub = sqlx::query(
        r#"
        SELECT v.id, v.tenant_id, v.submitted_by_user_id, v.verification_status,
               t.name AS tenant_name, t.settings AS tenant_settings,
               u.email AS owner_email
        FROM merchant_verification_submissions v
        INNER JOIN tenants t ON t.id = v.tenant_id
        LEFT JOIN users u ON u.id = v.submitted_by_user_id
        WHERE v.id = $1
        FOR UPDATE
        "#,
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "Pengajuan verifikasi tidak ditemukan.",
            "VERIFICATION_NOT_FOUND",
        )
    })?;

    let tenant_id: Uuid = sub.try_get("tenant_id")?;
    let tenant_name: String = sub.try_get("tenant_name")?;
    let owner_email: Option<String> = sub.try_get("owner_email").ok().flatten();
    let mut tenant_settings = sub
        .try_get::<Option<Value>, _>("tenant_settings")?
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();

    if let Some(ref raw_qris) = payload.merchant_qris_static {
        let trimmed = raw_qris.trim();
        if !trimmed.is_empty() {
            convert_qris_static_to_dynamic_fallback(trimmed, 1000).map_err(|_| {
                AppError::validation_field(
                    "merchant_qris_static",
                    "Payload QRIS statis tidak valid (wajib standar EMVCo).",
                )
            })?;
            tenant_settings.insert(
                "merchant_qris_static".to_string(),
                Value::String(trimmed.to_string()),
            );
        }
    }

    let (new_ver_status, new_tenant_status) = if action == "approve" {
        ("approved", "active")
    } else {
        ("rejected", "rejected")
    };

    sqlx::query(
        r#"
        UPDATE merchant_verification_submissions
        SET verification_status = $1,
            reviewed_by = $2,
            reviewed_at = NOW(),
            rejection_reason = $3,
            admin_notes = $4,
            updated_at = NOW()
        WHERE id = $5
        "#,
    )
    .bind(new_ver_status)
    .bind(auth.user_id)
    .bind(payload.rejection_reason.as_deref().map(str::trim))
    .bind(payload.admin_notes.as_deref().map(str::trim))
    .bind(id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "UPDATE tenants SET status = $1, is_active = true, settings = $2, updated_at = NOW() WHERE id = $3",
    )
    .bind(new_tenant_status)
    .bind(Value::Object(tenant_settings))
    .bind(tenant_id)
    .execute(&mut *tx)
    .await?;

    // Assign default Free / Trial subscription when approving a newly verified merchant
    if action == "approve" {
        let has_sub: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM subscriptions WHERE tenant_id = $1)")
                .bind(tenant_id)
                .fetch_one(&mut *tx)
                .await?;
        if !has_sub {
            if let Some(free_plan_id) = sqlx::query_scalar::<_, Uuid>(
                "SELECT id FROM subscription_plans WHERE is_active = true ORDER BY price_minor ASC, sort_order ASC LIMIT 1",
            )
            .fetch_optional(&mut *tx)
            .await?
            {
                let now = Utc::now();
                let _ = sqlx::query(
                    r#"
                    INSERT INTO subscriptions (
                        id, tenant_id, plan_id, status, starts_at, current_period_start,
                        current_period_end, trial_ends_at, billing_provider, metadata, created_at, updated_at
                    )
                    VALUES ($1, $2, $3, 'trialing', $4, $4, $5, $5, 'manual', '{"source":"merchant_kyc_approval"}'::jsonb, NOW(), NOW())
                    "#,
                )
                .bind(Uuid::now_v7())
                .bind(tenant_id)
                .bind(free_plan_id)
                .bind(now)
                .bind(now + Duration::days(14))
                .execute(&mut *tx)
                .await;
            }
        }
    }

    write_audit_log(
        &mut tx,
        Some(tenant_id),
        Some(auth.user_id),
        if action == "approve" {
            "platform.merchant_kyc.approved"
        } else {
            "platform.merchant_kyc.rejected"
        },
        "merchant_verification_submission",
        Some(id),
        None,
        Some(json!({ "status": new_ver_status, "rejection_reason": payload.rejection_reason })),
        auth.request_id.as_deref(),
        auth.client_ip.as_deref(),
        auth.user_agent.as_deref(),
    )
    .await?;

    let notif_title = if action == "approve" {
        format!("Usaha Disetujui: {tenant_name}")
    } else {
        format!("Verifikasi Usaha Ditolak: {tenant_name}")
    };
    let notif_msg = if action == "approve" {
        format!(
            "Selamat! Akun merchant {tenant_name} telah diverifikasi dan sekarang aktif digunakan."
        )
    } else {
        format!(
            "Pengajuan merchant {tenant_name} ditolak dengan alasan: {}",
            payload.rejection_reason.as_deref().unwrap_or("-")
        )
    };
    let _ = enqueue_job_tx(
        &mut tx,
        "notifications",
        "notification.app",
        Some(tenant_id),
        json!({
            "type": if action == "approve" { "merchant_kyc_approved" } else { "merchant_kyc_rejected" },
            "title": notif_title,
            "message": notif_msg,
            "severity": if action == "approve" { "info" } else { "high" },
        }),
    )
    .await;

    if let Some(email) = owner_email {
        let _ = enqueue_job_tx(
            &mut tx,
            "email",
            "notification.email",
            Some(tenant_id),
            json!({
                "recipient_email": email,
                "subject": notif_title,
                "body_text": notif_msg,
                "template_key": if action == "approve" { "merchant_kyc_approved" } else { "merchant_kyc_rejected" },
            }),
        )
        .await;
    }

    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": id,
            "tenant_id": tenant_id,
            "verification_status": new_ver_status,
            "tenant_status": new_tenant_status,
        }),
        Some(if action == "approve" {
            "Merchant berhasil diverifikasi dan diaktifkan."
        } else {
            "Pengajuan merchant ditolak dengan alasan tercatat."
        }),
    ))
}
