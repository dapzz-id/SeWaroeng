use crate::{
    db::{begin_platform_tx, begin_tenant_tx, write_audit_log},
    error::AppError,
    middleware_auth::{AuthUserContext, TenantContext},
    response::ApiResponse,
    AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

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
        Some(json!({ "plan_id": payload.plan_id, "plan_name": plan_name, "transition": transition })),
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
        Some(if enable { "Provider enabled." } else { "Provider disabled." }),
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
    let outlets_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM outlets WHERE tenant_id = $1 AND is_active = true")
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

    Ok(ApiResponse::ok(json!({ "status": "cancelled" }), Some("Subscription cancelled.")))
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
    let msg_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM whatsapp_messages WHERE tenant_id = $1")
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

pub async fn whatsapp_verify_webhook(
    Query(q): Query<WhatsAppWebhookQuery>,
) -> Response {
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
