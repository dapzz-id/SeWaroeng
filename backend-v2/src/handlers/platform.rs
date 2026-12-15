use crate::{
    db::{begin_platform_tx, write_audit_log},
    error::AppError,
    middleware_auth::AuthUserContext,
    response::ApiResponse,
    AppState,
};
use axum::{
    extract::{Path, Query, State},
    response::Response,
    Json,
};
use chrono::Utc;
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
