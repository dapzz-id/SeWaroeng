use crate::{
    db::begin_tenant_tx,
    error::AppError,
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
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct OpenShiftRequest {
    pub opening_cash_minor: i64,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CashMovementRequest {
    pub amount_minor: i64,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CloseShiftRequest {
    pub closing_cash_minor: i64,
    pub notes: Option<String>,
}

async fn compute_shift_summary(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: Uuid,
    shift_id: Uuid,
    opening_cash: i64,
) -> Result<(Value, Vec<Value>), AppError> {
    let rows = sqlx::query(
        r#"
        SELECT id, type, direction, amount_minor, reference_type, reference_id, reason, created_at
        FROM cash_movements
        WHERE tenant_id = $1 AND shift_id = $2
        ORDER BY created_at ASC
        "#,
    )
    .bind(tenant_id)
    .bind(shift_id)
    .fetch_all(&mut **tx)
    .await?;

    let mut total_sales_cash: i64 = 0;
    let mut total_cash_in: i64 = 0;
    let mut total_cash_out: i64 = 0;
    let mut total_refunds: i64 = 0;
    let mut total_adjustments: i64 = 0;
    let mut expected_cash: i64 = opening_cash;

    let mut movs = Vec::with_capacity(rows.len());
    for r in rows {
        let mtype: String = r.try_get("type")?;
        let dir: String = r.try_get("direction")?;
        let amt: i64 = r.try_get("amount_minor")?;
        let created: Option<DateTime<Utc>> = r.try_get("created_at").ok().flatten();

        match mtype.as_str() {
            "opening" => {}
            "sale" => {
                total_sales_cash += amt;
                expected_cash += amt;
            }
            "cash_in" => {
                total_cash_in += amt;
                expected_cash += amt;
            }
            "cash_out" => {
                total_cash_out += amt;
                expected_cash -= amt;
            }
            "refund" => {
                total_refunds += amt;
                expected_cash -= amt;
            }
            "adjustment" => {
                if dir == "in" {
                    total_adjustments += amt;
                    expected_cash += amt;
                } else {
                    total_adjustments -= amt;
                    expected_cash -= amt;
                }
            }
            _ => {}
        }

        movs.push(json!({
            "id": r.try_get::<Uuid, _>("id").ok(),
            "type": mtype,
            "direction": dir,
            "amount_minor": amt,
            "reference_type": r.try_get::<Option<String>, _>("reference_type").ok().flatten(),
            "reference_id": r.try_get::<Option<String>, _>("reference_id").ok().flatten(),
            "reason": r.try_get::<Option<String>, _>("reason").ok().flatten(),
            "created_at": created.map(|d| d.to_rfc3339()),
        }));
    }

    let summary = json!({
        "opening_cash_minor": opening_cash,
        "total_sales_cash_minor": total_sales_cash,
        "total_cash_in_minor": total_cash_in,
        "total_cash_out_minor": total_cash_out,
        "total_refunds_minor": total_refunds,
        "total_adjustments_minor": total_adjustments,
        "expected_cash_minor": expected_cash,
    });

    Ok((summary, movs))
}

fn format_shift(row: &sqlx::postgres::PgRow, movements: Vec<Value>) -> Value {
    let opened: Option<DateTime<Utc>> = row.try_get("opened_at").ok().flatten();
    let closed: Option<DateTime<Utc>> = row.try_get("closed_at").ok().flatten();
    json!({
        "id": row.try_get::<Uuid, _>("id").ok(),
        "tenant_id": row.try_get::<Uuid, _>("tenant_id").ok(),
        "outlet_id": row.try_get::<Uuid, _>("outlet_id").ok(),
        "opened_by_user_id": row.try_get::<Uuid, _>("opened_by_user_id").ok(),
        "closed_by_user_id": row.try_get::<Option<Uuid>, _>("closed_by_user_id").ok().flatten(),
        "status": row.try_get::<String, _>("status").ok(),
        "opened_at": opened.map(|d| d.to_rfc3339()),
        "closed_at": closed.map(|d| d.to_rfc3339()),
        "opening_cash_minor": row.try_get::<i64, _>("opening_cash_minor").unwrap_or(0),
        "closing_cash_minor": row.try_get::<Option<i64>, _>("closing_cash_minor").ok().flatten(),
        "expected_cash_minor": row.try_get::<Option<i64>, _>("expected_cash_minor").ok().flatten(),
        "variance_minor": row.try_get::<Option<i64>, _>("variance_minor").ok().flatten(),
        "notes": row.try_get::<Option<String>, _>("notes").ok().flatten(),
        "movements": movements,
    })
}

pub async fn list_shifts(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(outlet_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("shift.view")?;
    if !ctx.can_access_outlet(outlet_id) {
        return Err(AppError::forbidden(
            "Outlet access denied.",
            "OUTLET_ACCESS_DENIED",
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT id, tenant_id, outlet_id, opened_by_user_id, closed_by_user_id, status,
               opened_at, closed_at, opening_cash_minor, closing_cash_minor, expected_cash_minor, variance_minor, notes
        FROM shifts
        WHERE tenant_id = $1 AND outlet_id = $2
        ORDER BY opened_at DESC
        LIMIT 30
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(outlet_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows.iter().map(|r| format_shift(r, vec![])).collect();
    Ok(ApiResponse::ok(list, None))
}

pub async fn open_shift(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(outlet_id): Path<Uuid>,
    Json(payload): Json<OpenShiftRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("shift.open")?;
    if !ctx.can_access_outlet(outlet_id) {
        return Err(AppError::forbidden(
            "Outlet access denied.",
            "OUTLET_ACCESS_DENIED",
        ));
    }
    if payload.opening_cash_minor < 0 {
        return Err(AppError::validation_field(
            "opening_cash_minor",
            "opening_cash_minor must be >= 0.",
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let existing_open: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM shifts WHERE tenant_id = $1 AND outlet_id = $2 AND status = 'open' LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(outlet_id)
    .fetch_optional(&mut *tx)
    .await?;
    if existing_open.is_some() {
        return Err(AppError::conflict(
            "An active shift is already open for this outlet.",
            "SHIFT_ALREADY_OPEN",
        ));
    }

    let shift_id = Uuid::now_v7();
    // Respect chk_shifts_state_invariants: closing columns remain NULL while status='open'
    sqlx::query(
        r#"
        INSERT INTO shifts (
            id, tenant_id, outlet_id, opened_by_user_id, status, opened_at, opening_cash_minor, notes, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, 'open', NOW(), $5, $6, NOW(), NOW())
        "#,
    )
    .bind(shift_id)
    .bind(ctx.tenant_id)
    .bind(outlet_id)
    .bind(auth.user_id)
    .bind(payload.opening_cash_minor)
    .bind(&payload.notes)
    .execute(&mut *tx)
    .await?;

    if payload.opening_cash_minor > 0 {
        sqlx::query(
            r#"
            INSERT INTO cash_movements (
                id, tenant_id, outlet_id, shift_id, type, direction, amount_minor, reason, performed_by_user_id, created_at
            )
            VALUES ($1, $2, $3, $4, 'opening', 'in', $5, 'Opening drawer balance', $6, NOW())
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(ctx.tenant_id)
        .bind(outlet_id)
        .bind(shift_id)
        .bind(payload.opening_cash_minor)
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;
    }

    let row = sqlx::query(
        "SELECT id, tenant_id, outlet_id, opened_by_user_id, closed_by_user_id, status, opened_at, closed_at, opening_cash_minor, closing_cash_minor, expected_cash_minor, variance_minor, notes FROM shifts WHERE id = $1",
    )
    .bind(shift_id)
    .fetch_one(&mut *tx)
    .await?;
    let (summary, movs) =
        compute_shift_summary(&mut tx, ctx.tenant_id, shift_id, payload.opening_cash_minor).await?;
    tx.commit().await?;

    Ok(ApiResponse::created(
        json!({
            "shift": format_shift(&row, movs),
            "summary": summary,
        }),
        Some("Shift opened successfully."),
    ))
}

pub async fn current_shift(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(outlet_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("shift.view")?;
    if !ctx.can_access_outlet(outlet_id) {
        return Err(AppError::forbidden(
            "Outlet access denied.",
            "OUTLET_ACCESS_DENIED",
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let row = sqlx::query(
        r#"
        SELECT id, tenant_id, outlet_id, opened_by_user_id, closed_by_user_id, status,
               opened_at, closed_at, opening_cash_minor, closing_cash_minor, expected_cash_minor, variance_minor, notes
        FROM shifts
        WHERE tenant_id = $1 AND outlet_id = $2 AND status = 'open'
        LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(outlet_id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(r) = row else {
        tx.commit().await?;
        return Ok(ApiResponse::ok(
            json!({ "shift": Value::Null, "summary": Value::Null }),
            None,
        ));
    };

    let sid: Uuid = r.try_get("id")?;
    let opening: i64 = r.try_get("opening_cash_minor")?;
    let (summary, movs) = compute_shift_summary(&mut tx, ctx.tenant_id, sid, opening).await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "shift": format_shift(&r, movs),
            "summary": summary,
        }),
        None,
    ))
}

pub async fn shift_summary(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(shift_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("cash.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let r = sqlx::query(
        r#"
        SELECT id, tenant_id, outlet_id, opened_by_user_id, closed_by_user_id, status,
               opened_at, closed_at, opening_cash_minor, closing_cash_minor, expected_cash_minor, variance_minor, notes
        FROM shifts WHERE tenant_id = $1 AND id = $2 LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(shift_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Shift not found.", "SHIFT_NOT_FOUND"))?;

    let opening: i64 = r.try_get("opening_cash_minor")?;
    let (summary, movs) = compute_shift_summary(&mut tx, ctx.tenant_id, shift_id, opening).await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "shift": format_shift(&r, movs),
            "summary": summary,
        }),
        None,
    ))
}

async fn record_drawer_movement(
    state: AppState,
    headers: HeaderMap,
    auth: AuthUserContext,
    shift_id: Uuid,
    perm: &str,
    mtype: &str,
    direction: &str,
    payload: CashMovementRequest,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission(perm)?;

    if payload.amount_minor <= 0 {
        return Err(AppError::validation_field(
            "amount_minor",
            "Amount must be > 0.",
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let s = sqlx::query("SELECT outlet_id, status, opening_cash_minor FROM shifts WHERE tenant_id = $1 AND id = $2 FOR UPDATE")
        .bind(ctx.tenant_id)
        .bind(shift_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::not_found("Shift not found.", "SHIFT_NOT_FOUND"))?;

    if s.try_get::<String, _>("status")? != "open" {
        return Err(AppError::bad_request(
            "Shift is already closed.",
            "SHIFT_CLOSED",
        ));
    }
    let outlet_id: Uuid = s.try_get("outlet_id")?;

    sqlx::query(
        r#"
        INSERT INTO cash_movements (
            id, tenant_id, outlet_id, shift_id, type, direction, amount_minor, reason, performed_by_user_id, created_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW())
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(ctx.tenant_id)
    .bind(outlet_id)
    .bind(shift_id)
    .bind(mtype)
    .bind(direction)
    .bind(payload.amount_minor)
    .bind(payload.reason.as_deref().unwrap_or(mtype))
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    shift_summary(State(state), headers, auth, Path(shift_id)).await
}

pub async fn cash_in(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(shift_id): Path<Uuid>,
    Json(payload): Json<CashMovementRequest>,
) -> Result<Response, AppError> {
    record_drawer_movement(
        state, headers, auth, shift_id, "cash.in", "cash_in", "in", payload,
    )
    .await
}

pub async fn cash_out(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(shift_id): Path<Uuid>,
    Json(payload): Json<CashMovementRequest>,
) -> Result<Response, AppError> {
    record_drawer_movement(
        state, headers, auth, shift_id, "cash.out", "cash_out", "out", payload,
    )
    .await
}

pub async fn cash_adjust(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(shift_id): Path<Uuid>,
    Json(payload): Json<CashMovementRequest>,
) -> Result<Response, AppError> {
    record_drawer_movement(
        state,
        headers,
        auth,
        shift_id,
        "cash.adjust",
        "adjustment",
        "in",
        payload,
    )
    .await
}

pub async fn close_shift(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(shift_id): Path<Uuid>,
    Json(payload): Json<CloseShiftRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("shift.close")?;

    if payload.closing_cash_minor < 0 {
        return Err(AppError::validation_field(
            "closing_cash_minor",
            "closing_cash_minor must be >= 0.",
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let s = sqlx::query(
        "SELECT status, opening_cash_minor FROM shifts WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(ctx.tenant_id)
    .bind(shift_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Shift not found.", "SHIFT_NOT_FOUND"))?;

    if s.try_get::<String, _>("status")? != "open" {
        return Err(AppError::bad_request(
            "Shift is already closed.",
            "SHIFT_CLOSED",
        ));
    }

    let opening: i64 = s.try_get("opening_cash_minor")?;
    let (summary, _) = compute_shift_summary(&mut tx, ctx.tenant_id, shift_id, opening).await?;
    let expected = summary["expected_cash_minor"].as_i64().unwrap_or(opening);
    let variance = payload.closing_cash_minor - expected;

    sqlx::query(
        r#"
        UPDATE shifts
        SET status = 'closed',
            closed_at = NOW(),
            closed_by_user_id = $1,
            closing_cash_minor = $2,
            expected_cash_minor = $3,
            variance_minor = $4,
            notes = COALESCE($5, notes),
            updated_at = NOW()
        WHERE id = $6
        "#,
    )
    .bind(auth.user_id)
    .bind(payload.closing_cash_minor)
    .bind(expected)
    .bind(variance)
    .bind(&payload.notes)
    .bind(shift_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    shift_summary(State(state), headers, auth, Path(shift_id)).await
}
