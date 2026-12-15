use crate::{
    db::{begin_platform_tx, begin_tenant_tx},
    error::AppError,
    middleware_auth::{AuthUserContext, TenantContext},
    queue::enqueue_job_tx,
    response::ApiResponse,
    AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    response::Response,
    Json,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct PaymentListQuery {
    pub sale_id: Option<Uuid>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePaymentRequest {
    pub sale_id: Uuid,
    pub amount_minor: i64,
    pub method: String,
    pub provider: Option<String>,
    pub client_reference: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RefundPaymentRequest {
    pub amount_minor: i64,
    pub reason: String,
}

#[derive(Debug, Deserialize)]
pub struct ReconcilePaymentRequest {
    pub payment_id: Option<Uuid>,
    pub provider: String,
    pub provider_reference: String,
    pub provider_amount_minor: i64,
    pub fee_amount_minor: Option<i64>,
    pub channel: Option<String>,
    pub outlet_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct ResolveDiscrepancyRequest {
    #[serde(alias = "resolution_notes")]
    pub notes: Option<String>,
}

pub async fn list_payments(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<PaymentListQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("payment.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT id, sale_id, reference_number, status, amount_minor, currency, method,
               provider, provider_payment_id, initiated_at, succeeded_at
        FROM payments
        WHERE tenant_id = $1
          AND ($2::uuid IS NULL OR sale_id = $2::uuid)
          AND ($3::text IS NULL OR status = $3::text)
        ORDER BY created_at DESC
        LIMIT 50
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(query.sale_id)
    .bind(query.status.as_deref())
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let init: Option<DateTime<Utc>> = r.try_get("initiated_at").ok().flatten();
            let succ: Option<DateTime<Utc>> = r.try_get("succeeded_at").ok().flatten();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "sale_id": r.try_get::<Uuid, _>("sale_id").ok(),
                "reference_number": r.try_get::<String, _>("reference_number").ok(),
                "status": r.try_get::<String, _>("status").ok(),
                "amount_minor": r.try_get::<i64, _>("amount_minor").unwrap_or(0),
                "currency": r.try_get::<String, _>("currency").ok(),
                "method": r.try_get::<String, _>("method").ok(),
                "provider": r.try_get::<Option<String>, _>("provider").ok().flatten(),
                "provider_payment_id": r.try_get::<Option<String>, _>("provider_payment_id").ok().flatten(),
                "initiated_at": init.map(|d| d.to_rfc3339()),
                "succeeded_at": succ.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub fn validate_payment_cap(
    sale_total: i64,
    committed_minor: i64,
    requested_minor: i64,
) -> Result<(), AppError> {
    if requested_minor <= 0 {
        return Err(AppError::validation_field("amount_minor", "Amount must be > 0."));
    }
    if committed_minor.saturating_add(requested_minor) > sale_total {
        return Err(AppError::conflict(
            format!(
                "Total pembayaran melebihi tagihan transaksi (Terbayar/Proses: Rp{committed_minor}, Tagihan: Rp{sale_total})."
            ),
            "OVERPAYMENT_CONFLICT",
        ));
    }
    Ok(())
}

pub fn validate_refund_cap(
    payment_amount: i64,
    already_refunded: i64,
    requested_refund: i64,
) -> Result<(), AppError> {
    if requested_refund <= 0 {
        return Err(AppError::validation_field("amount_minor", "Refund amount must be > 0."));
    }
    if already_refunded.saturating_add(requested_refund) > payment_amount {
        return Err(AppError::conflict(
            format!(
                "Nominal refund melebihi sisa dana pembayaran (Sudah refund: Rp{already_refunded}, Awal: Rp{payment_amount})."
            ),
            "REFUND_EXCEEDS_PAYMENT",
        ));
    }
    Ok(())
}

pub async fn create_payment(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreatePaymentRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("payment.create")?;

    if payload.amount_minor <= 0 {
        return Err(AppError::validation_field("amount_minor", "Amount must be > 0."));
    }
    if !["cash", "qris", "card", "bank_transfer", "e_wallet"].contains(&payload.method.as_str()) {
        return Err(AppError::validation_field("method", "Unsupported payment method."));
    }

    let id = Uuid::now_v7();
    let ref_num = format!(
        "PAY-{}-{}",
        Utc::now().format("%Y%m%d"),
        &id.to_string()[..6].to_uppercase()
    );

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;

    // Lock sale row so concurrent split/duplicate payment attempts serialize cleanly
    let sale_row = sqlx::query(
        "SELECT total_minor, status FROM sales WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(ctx.tenant_id)
    .bind(payload.sale_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Sale not found.", "SALE_NOT_FOUND"))?;

    let sale_total: i64 = sale_row.try_get("total_minor")?;
    let sale_status: String = sale_row.try_get("status")?;
    if sale_status != "finalized" {
        return Err(AppError::conflict(
            "Pembayaran hanya bisa dibuat untuk transaksi yang sudah difinalisasi.",
            "SALE_NOT_FINALIZED",
        ));
    }

    let committed_minor: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount_minor), 0)::BIGINT FROM payments WHERE tenant_id = $1 AND sale_id = $2 AND status IN ('pending', 'processing', 'succeeded')",
    )
    .bind(ctx.tenant_id)
    .bind(payload.sale_id)
    .fetch_one(&mut *tx)
    .await?;

    validate_payment_cap(sale_total, committed_minor, payload.amount_minor)?;

    sqlx::query(
        r#"
        INSERT INTO payments (
            id, tenant_id, sale_id, reference_number, status, amount_minor, currency, method,
            provider, client_reference, initiated_at, created_by, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, 'pending', $5, 'IDR', $6, $7, $8, NOW(), $9, NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(payload.sale_id)
    .bind(&ref_num)
    .bind(payload.amount_minor)
    .bind(&payload.method)
    .bind(&payload.provider)
    .bind(&payload.client_reference)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::created(
        json!({
            "id": id,
            "sale_id": payload.sale_id,
            "reference_number": ref_num,
            "status": "pending",
            "amount_minor": payload.amount_minor,
            "currency": "IDR",
            "method": payload.method,
            "provider": payload.provider,
        }),
        Some("Payment created."),
    ))
}

pub async fn show_payment(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(payment_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("payment.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let r = sqlx::query(
        "SELECT id, sale_id, reference_number, status, amount_minor, currency, method, provider, provider_payment_id, initiated_at, succeeded_at FROM payments WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(payment_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Payment not found.", "PAYMENT_NOT_FOUND"))?;
    tx.commit().await?;

    let init: Option<DateTime<Utc>> = r.try_get("initiated_at").ok().flatten();
    let succ: Option<DateTime<Utc>> = r.try_get("succeeded_at").ok().flatten();

    Ok(ApiResponse::ok(
        json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "sale_id": r.try_get::<Uuid, _>("sale_id")?,
            "reference_number": r.try_get::<String, _>("reference_number")?,
            "status": r.try_get::<String, _>("status")?,
            "amount_minor": r.try_get::<i64, _>("amount_minor")?,
            "currency": r.try_get::<String, _>("currency")?,
            "method": r.try_get::<String, _>("method")?,
            "provider": r.try_get::<Option<String>, _>("provider")?,
            "provider_payment_id": r.try_get::<Option<String>, _>("provider_payment_id")?,
            "initiated_at": init.map(|d| d.to_rfc3339()),
            "succeeded_at": succ.map(|d| d.to_rfc3339()),
        }),
        None,
    ))
}

pub async fn process_payment(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(payment_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("payment.process")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let r = sqlx::query(
        "SELECT sale_id, amount_minor, method, provider, status, reference_number FROM payments WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(ctx.tenant_id)
    .bind(payment_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Payment not found.", "PAYMENT_NOT_FOUND"))?;

    let current_status: String = r.try_get("status")?;
    if current_status == "succeeded" {
        tx.commit().await?;
        return show_payment(State(state), headers, auth, Path(payment_id)).await;
    }
    if current_status == "cancelled" || current_status == "refunded" {
        return Err(AppError::conflict(
            "Pembayaran sudah dibatalkan atau di-refund.",
            "PAYMENT_INVALID_STATE",
        ));
    }

    let sale_id: Uuid = r.try_get("sale_id")?;
    let amount: i64 = r.try_get("amount_minor")?;
    let method: String = r.try_get("method")?;
    let pay_ref: String = r.try_get("reference_number")?;
    let provider = r
        .try_get::<Option<String>, _>("provider")?
        .unwrap_or_else(|| "manual".to_string());

    // Lock parent sale to prevent concurrent double-settlement
    let _sale_lock = sqlx::query("SELECT id FROM sales WHERE tenant_id = $1 AND id = $2 FOR UPDATE")
        .bind(ctx.tenant_id)
        .bind(sale_id)
        .fetch_optional(&mut *tx)
        .await?;

    sqlx::query("UPDATE payments SET status = 'succeeded', succeeded_at = NOW(), updated_at = NOW() WHERE id = $1")
        .bind(payment_id)
        .execute(&mut *tx)
        .await?;

    let attempt_num: i32 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(attempt_number), 0)::INT + 1 FROM payment_attempts WHERE tenant_id = $1 AND payment_id = $2",
    )
    .bind(ctx.tenant_id)
    .bind(payment_id)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO payment_attempts (
            id, tenant_id, payment_id, attempt_number, status, provider, requested_amount_minor, response_code, requested_at, completed_at, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, 'succeeded', $5, $6, '200', NOW(), NOW(), NOW(), NOW())
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(ctx.tenant_id)
    .bind(payment_id)
    .bind(attempt_num)
    .bind(&provider)
    .bind(amount)
    .execute(&mut *tx)
    .await?;

    if method == "cash" {
        if let Some(outlet_id) = sqlx::query_scalar::<_, Uuid>(
            "SELECT outlet_id FROM sales WHERE tenant_id = $1 AND id = $2 LIMIT 1",
        )
        .bind(ctx.tenant_id)
        .bind(sale_id)
        .fetch_optional(&mut *tx)
        .await?
        {
            if let Some(shift_id) = sqlx::query_scalar::<_, Uuid>(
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
                    VALUES ($1, $2, $3, $4, 'sale', 'in', $5, 'payment', $6, 'Cash payment received', $7, NOW())
                    ON CONFLICT DO NOTHING
                    "#,
                )
                .bind(Uuid::now_v7())
                .bind(ctx.tenant_id)
                .bind(outlet_id)
                .bind(shift_id)
                .bind(amount)
                .bind(payment_id.to_string())
                .bind(auth.user_id)
                .execute(&mut *tx)
                .await;
            }
        }
    }

    let _ = enqueue_job_tx(
        &mut tx,
        "money",
        "money.payment_settled",
        Some(ctx.tenant_id),
        json!({
            "payment_id": payment_id,
            "payment_reference": pay_ref,
            "sale_id": sale_id,
            "amount_minor": amount,
            "method": method,
            "provider": provider,
        }),
    )
    .await;

    tx.commit().await?;
    show_payment(State(state), headers, auth, Path(payment_id)).await
}

pub async fn sync_payment_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(payment_id): Path<Uuid>,
) -> Result<Response, AppError> {
    show_payment(State(state), headers, auth, Path(payment_id)).await
}

pub async fn cancel_payment(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(payment_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("payment.cancel")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query("UPDATE payments SET status = 'cancelled', cancelled_at = NOW(), updated_at = NOW() WHERE tenant_id = $1 AND id = $2")
        .bind(ctx.tenant_id)
        .bind(payment_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    show_payment(State(state), headers, auth, Path(payment_id)).await
}

pub async fn refund_payment(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(payment_id): Path<Uuid>,
    Json(payload): Json<RefundPaymentRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("payment.refund")?;

    if payload.amount_minor <= 0 {
        return Err(AppError::validation_field("amount_minor", "Refund amount must be > 0."));
    }

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let p = sqlx::query(
        "SELECT amount_minor, sale_id, method, status, reference_number FROM payments WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(ctx.tenant_id)
    .bind(payment_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Payment not found.", "PAYMENT_NOT_FOUND"))?;

    let orig_amt: i64 = p.try_get("amount_minor")?;
    let pay_status: String = p.try_get("status")?;
    let pay_ref: String = p.try_get("reference_number")?;
    if pay_status != "succeeded" && pay_status != "partially_refunded" {
        return Err(AppError::conflict(
            "Hanya pembayaran lunas yang dapat di-refund.",
            "PAYMENT_NOT_REFUNDABLE",
        ));
    }

    let already_refunded: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount_minor), 0)::BIGINT FROM payment_refunds WHERE tenant_id = $1 AND payment_id = $2 AND status = 'completed'",
    )
    .bind(ctx.tenant_id)
    .bind(payment_id)
    .fetch_one(&mut *tx)
    .await?;

    validate_refund_cap(orig_amt, already_refunded, payload.amount_minor)?;

    let refund_id = Uuid::now_v7();
    let ref_num = format!(
        "RFD-{}-{}",
        Utc::now().format("%Y%m%d"),
        &refund_id.to_string()[..6].to_uppercase()
    );

    sqlx::query(
        r#"
        INSERT INTO payment_refunds (
            id, tenant_id, payment_id, reference_number, amount_minor, reason, status, created_by, completed_at, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, 'completed', $7, NOW(), NOW(), NOW())
        "#,
    )
    .bind(refund_id)
    .bind(ctx.tenant_id)
    .bind(payment_id)
    .bind(&ref_num)
    .bind(payload.amount_minor)
    .bind(payload.reason.trim())
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;

    let new_status = if already_refunded + payload.amount_minor >= orig_amt {
        "refunded"
    } else {
        "partially_refunded"
    };
    sqlx::query("UPDATE payments SET status = $1, updated_at = NOW() WHERE id = $2")
        .bind(new_status)
        .bind(payment_id)
        .execute(&mut *tx)
        .await?;

    let _ = enqueue_job_tx(
        &mut tx,
        "money",
        "money.refund_processed",
        Some(ctx.tenant_id),
        json!({
            "refund_id": refund_id,
            "refund_reference": ref_num,
            "payment_id": payment_id,
            "payment_reference": pay_ref,
            "amount_minor": payload.amount_minor,
            "reason": payload.reason.trim(),
        }),
    )
    .await;

    tx.commit().await?;
    Ok(ApiResponse::ok(
        json!({
            "id": refund_id,
            "payment_id": payment_id,
            "reference_number": ref_num,
            "amount_minor": payload.amount_minor,
            "status": "completed",
            "payment_status": new_status,
        }),
        Some("Refund completed."),
    ))
}

pub async fn sale_payments(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(sale_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("payment.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let sale_total: i64 = sqlx::query_scalar(
        "SELECT COALESCE(total_minor, 0)::BIGINT FROM sales WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(sale_id)
    .fetch_optional(&mut *tx)
    .await?
    .unwrap_or(0);

    let rows = sqlx::query(
        r#"
        SELECT id, sale_id, reference_number, status, amount_minor, currency, method,
               provider, provider_payment_id, initiated_at, succeeded_at
        FROM payments
        WHERE tenant_id = $1 AND sale_id = $2
        ORDER BY created_at ASC
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(sale_id)
    .fetch_all(&mut *tx)
    .await?;

    let refunded_minor: i64 = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(pr.amount_minor), 0)::BIGINT
        FROM payment_refunds pr
        INNER JOIN payments p ON p.id = pr.payment_id AND p.tenant_id = pr.tenant_id
        WHERE pr.tenant_id = $1 AND p.sale_id = $2 AND pr.status IN ('completed', 'succeeded')
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(sale_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut paid_minor = 0_i64;
    let payments: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let status = r.try_get::<String, _>("status").unwrap_or_else(|_| "pending".to_string());
            let amount = r.try_get::<i64, _>("amount_minor").unwrap_or(0);
            if status == "succeeded" || status == "partially_refunded" {
                paid_minor += amount;
            }
            let init: Option<DateTime<Utc>> = r.try_get("initiated_at").ok().flatten();
            let succ: Option<DateTime<Utc>> = r.try_get("succeeded_at").ok().flatten();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "sale_id": r.try_get::<Uuid, _>("sale_id").ok(),
                "reference_number": r.try_get::<String, _>("reference_number").ok(),
                "status": status,
                "amount_minor": amount,
                "currency": r.try_get::<String, _>("currency").ok(),
                "method": r.try_get::<String, _>("method").ok(),
                "provider": r.try_get::<Option<String>, _>("provider").ok().flatten().unwrap_or_else(|| "manual".to_string()),
                "provider_payment_id": r.try_get::<Option<String>, _>("provider_payment_id").ok().flatten(),
                "initiated_at": init.map(|d| d.to_rfc3339()),
                "succeeded_at": succ.map(|d| d.to_rfc3339()),
                "paid_at": succ.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    let net_paid = (paid_minor - refunded_minor).max(0);
    let outstanding = (sale_total - net_paid).max(0);
    Ok(ApiResponse::ok(
        json!({
            "summary": {
                "sale_total_minor": sale_total,
                "paid_minor": paid_minor,
                "refunded_minor": refunded_minor,
                "outstanding_minor": outstanding,
                "is_fully_paid": outstanding == 0 && (sale_total == 0 || net_paid > 0),
            },
            "payments": payments,
        }),
        None,
    ))
}

pub async fn handle_webhook(
    State(state): State<AppState>,
    Path(provider): Path<String>,
    Json(body): Json<Value>,
) -> Result<Response, AppError> {
    let ext_id = body["order_id"]
        .as_str()
        .or_else(|| body["merchantOrderId"].as_str())
        .or_else(|| body["transaction_id"].as_str())
        .map(str::to_string)
        .unwrap_or_else(|| Uuid::now_v7().to_string());

    let mut tx = begin_platform_tx(&state.pool).await?;
    let event_id = Uuid::now_v7();
    let _ = sqlx::query(
        r#"
        INSERT INTO payment_webhook_events (
            id, provider, external_event_id, payload, signature_verified, processing_status, received_at, processed_at, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, false, 'processed', NOW(), NOW(), NOW(), NOW())
        ON CONFLICT (provider, external_event_id) DO NOTHING
        "#,
    )
    .bind(event_id)
    .bind(&provider)
    .bind(&ext_id)
    .bind(&body)
    .execute(&mut *tx)
    .await;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "provider": provider, "external_event_id": ext_id, "status": "processed" }),
        Some("Webhook acknowledged."),
    ))
}

// --- Payment Reconciliation ---

pub async fn list_reconciliations(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("payment.reconcile")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT id, outlet_id, payment_id, provider, provider_reference, channel,
               expected_amount_minor, provider_amount_minor, fee_amount_minor, net_amount_minor,
               settlement_status, reconciliation_status, mismatch_reason, reconciled_at
        FROM payment_reconciliations
        WHERE tenant_id = $1
        ORDER BY created_at DESC
        LIMIT 100
        "#,
    )
    .bind(ctx.tenant_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let rec_at: Option<DateTime<Utc>> = r.try_get("reconciled_at").ok().flatten();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "outlet_id": r.try_get::<Option<Uuid>, _>("outlet_id").ok().flatten(),
                "payment_id": r.try_get::<Option<Uuid>, _>("payment_id").ok().flatten(),
                "provider": r.try_get::<String, _>("provider").ok(),
                "provider_reference": r.try_get::<String, _>("provider_reference").ok(),
                "channel": r.try_get::<Option<String>, _>("channel").ok().flatten(),
                "expected_amount_minor": r.try_get::<Option<i64>, _>("expected_amount_minor").ok().flatten(),
                "provider_amount_minor": r.try_get::<i64, _>("provider_amount_minor").unwrap_or(0),
                "fee_amount_minor": r.try_get::<i64, _>("fee_amount_minor").unwrap_or(0),
                "net_amount_minor": r.try_get::<Option<i64>, _>("net_amount_minor").ok().flatten(),
                "settlement_status": r.try_get::<String, _>("settlement_status").ok(),
                "reconciliation_status": r.try_get::<String, _>("reconciliation_status").ok(),
                "mismatch_reason": r.try_get::<Option<String>, _>("mismatch_reason").ok().flatten(),
                "reconciled_at": rec_at.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn reconciliation_summary(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("payment.reconcile")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let row = sqlx::query(
        r#"
        SELECT
            COUNT(*)::BIGINT AS total_records,
            COUNT(*) FILTER (WHERE reconciliation_status = 'matched')::BIGINT AS matched_count,
            COUNT(*) FILTER (WHERE reconciliation_status = 'mismatched')::BIGINT AS mismatched_count,
            COUNT(*) FILTER (WHERE reconciliation_status = 'unmatched')::BIGINT AS unmatched_count,
            COUNT(*) FILTER (WHERE reconciliation_status = 'needs_review')::BIGINT AS needs_review_count,
            COUNT(*) FILTER (WHERE reconciliation_status = 'resolved')::BIGINT AS resolved_count,
            COALESCE(SUM(provider_amount_minor), 0)::BIGINT AS total_provider_amount_minor,
            COALESCE(SUM(COALESCE(expected_amount_minor, 0)), 0)::BIGINT AS total_expected_amount_minor,
            COALESCE(SUM(fee_amount_minor), 0)::BIGINT AS total_fee_minor,
            COALESCE(SUM(COALESCE(net_amount_minor, provider_amount_minor - fee_amount_minor)), 0)::BIGINT AS total_net_amount_minor
        FROM payment_reconciliations
        WHERE tenant_id = $1
        "#,
    )
    .bind(ctx.tenant_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    let total_records = row.try_get::<i64, _>("total_records").unwrap_or(0);
    let matched_count = row.try_get::<i64, _>("matched_count").unwrap_or(0);
    let mismatched_count = row.try_get::<i64, _>("mismatched_count").unwrap_or(0);
    let unmatched_count = row.try_get::<i64, _>("unmatched_count").unwrap_or(0);
    let needs_review_count = row.try_get::<i64, _>("needs_review_count").unwrap_or(0);
    let resolved_count = row.try_get::<i64, _>("resolved_count").unwrap_or(0);
    let total_provider = row.try_get::<i64, _>("total_provider_amount_minor").unwrap_or(0);

    Ok(ApiResponse::ok(
        json!({
            "total_records": total_records,
            "total": total_records,
            "matched_count": matched_count,
            "matched": matched_count,
            "mismatched_count": mismatched_count,
            "mismatched": mismatched_count,
            "unmatched_count": unmatched_count,
            "unmatched": unmatched_count,
            "needs_review_count": needs_review_count,
            "resolved_count": resolved_count,
            "total_provider_amount_minor": total_provider,
            "total_expected_amount_minor": row.try_get::<i64, _>("total_expected_amount_minor").unwrap_or(0),
            "total_fee_minor": row.try_get::<i64, _>("total_fee_minor").unwrap_or(0),
            "total_net_amount_minor": row.try_get::<i64, _>("total_net_amount_minor").unwrap_or(0),
        }),
        None,
    ))
}

pub async fn show_reconciliation(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("payment.reconcile")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let r = sqlx::query(
        r#"
        SELECT id, tenant_id, outlet_id, payment_id, provider, provider_reference, channel,
               expected_amount_minor, provider_amount_minor, fee_amount_minor, net_amount_minor,
               currency, payment_status, settlement_status, reconciliation_status, mismatch_reason,
               reconciled_at, resolved_at, resolution_notes, metadata
        FROM payment_reconciliations
        WHERE tenant_id = $1 AND id = $2
        LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Reconciliation record not found.", "RECON_NOT_FOUND"))?;
    tx.commit().await?;

    let rec_at: Option<DateTime<Utc>> = r.try_get("reconciled_at").ok().flatten();
    let res_at: Option<DateTime<Utc>> = r.try_get("resolved_at").ok().flatten();

    Ok(ApiResponse::ok(
        json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "tenant_id": r.try_get::<Uuid, _>("tenant_id")?,
            "outlet_id": r.try_get::<Option<Uuid>, _>("outlet_id")?,
            "payment_id": r.try_get::<Option<Uuid>, _>("payment_id")?,
            "provider": r.try_get::<String, _>("provider")?,
            "provider_reference": r.try_get::<String, _>("provider_reference")?,
            "channel": r.try_get::<Option<String>, _>("channel")?,
            "expected_amount_minor": r.try_get::<Option<i64>, _>("expected_amount_minor")?,
            "provider_amount_minor": r.try_get::<i64, _>("provider_amount_minor")?,
            "fee_amount_minor": r.try_get::<i64, _>("fee_amount_minor")?,
            "net_amount_minor": r.try_get::<Option<i64>, _>("net_amount_minor")?,
            "currency": r.try_get::<String, _>("currency")?,
            "payment_status": r.try_get::<Option<String>, _>("payment_status")?,
            "settlement_status": r.try_get::<String, _>("settlement_status")?,
            "reconciliation_status": r.try_get::<String, _>("reconciliation_status")?,
            "mismatch_reason": r.try_get::<Option<String>, _>("mismatch_reason")?,
            "reconciled_at": rec_at.map(|d| d.to_rfc3339()),
            "resolved_at": res_at.map(|d| d.to_rfc3339()),
            "resolution_notes": r.try_get::<Option<String>, _>("resolution_notes")?,
            "metadata": r.try_get::<Option<Value>, _>("metadata")?,
        }),
        None,
    ))
}

pub async fn reconcile_payment(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<ReconcilePaymentRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("payment.reconcile")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let expected: Option<i64> = if let Some(pid) = payload.payment_id {
        sqlx::query_scalar("SELECT amount_minor FROM payments WHERE tenant_id = $1 AND id = $2 LIMIT 1")
            .bind(ctx.tenant_id)
            .bind(pid)
            .fetch_optional(&mut *tx)
            .await?
    } else {
        None
    };

    let status = match expected {
        Some(exp) if exp == payload.provider_amount_minor => "matched",
        Some(_) => "mismatched",
        None => "unmatched",
    };

    let fee = payload.fee_amount_minor.unwrap_or(0).max(0);
    let net = (payload.provider_amount_minor - fee).max(0);
    let rec_id = Uuid::now_v7();

    sqlx::query(
        r#"
        INSERT INTO payment_reconciliations (
            id, tenant_id, outlet_id, payment_id, provider, provider_reference, channel,
            expected_amount_minor, provider_amount_minor, fee_amount_minor, net_amount_minor,
            currency, settlement_status, reconciliation_status, reconciled_at, reconciled_by, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 'IDR', 'settled', $12, NOW(), $13, NOW(), NOW())
        ON CONFLICT (tenant_id, provider, provider_reference)
        DO UPDATE SET provider_amount_minor = EXCLUDED.provider_amount_minor,
            reconciliation_status = EXCLUDED.reconciliation_status, reconciled_at = NOW(), updated_at = NOW()
        "#,
    )
    .bind(rec_id)
    .bind(ctx.tenant_id)
    .bind(payload.outlet_id)
    .bind(payload.payment_id)
    .bind(&payload.provider)
    .bind(&payload.provider_reference)
    .bind(&payload.channel)
    .bind(expected)
    .bind(payload.provider_amount_minor)
    .bind(fee)
    .bind(net)
    .bind(status)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": rec_id,
            "reconciliation_status": status,
            "expected_amount_minor": expected,
            "provider_amount_minor": payload.provider_amount_minor,
        }),
        Some("Payment reconciled."),
    ))
}

pub async fn import_reconciliation_batch(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(body): Json<Value>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("payment.reconcile")?;
    let outlet_id: Option<Uuid> = body["outlet_id"].as_str().and_then(|s| Uuid::parse_str(s).ok());
    let rows = body["items"]
        .as_array()
        .or_else(|| body["records"].as_array())
        .cloned()
        .unwrap_or_default();

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let mut imported = 0usize;
    for item in &rows {
        let provider = item["provider"].as_str().unwrap_or("manual");
        let prov_ref = match item["provider_reference"].as_str() {
            Some(r) if !r.trim().is_empty() => r.trim(),
            _ => continue,
        };
        let prov_amt = item["provider_amount_minor"].as_i64().unwrap_or(0);
        let fee_amt = item["fee_amount_minor"].as_i64().unwrap_or(0).max(0);
        let net_amt = (prov_amt - fee_amt).max(0);
        let channel = item["channel"].as_str();
        let rec_id = Uuid::now_v7();
        sqlx::query(
            r#"
            INSERT INTO payment_reconciliations (
                id, tenant_id, outlet_id, provider, provider_reference, channel,
                provider_amount_minor, fee_amount_minor, net_amount_minor, currency,
                settlement_status, reconciliation_status, reconciled_at, reconciled_by,
                created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'IDR', 'settled', 'unmatched', NOW(), $10, NOW(), NOW())
            ON CONFLICT (tenant_id, provider, provider_reference)
            DO UPDATE SET provider_amount_minor = EXCLUDED.provider_amount_minor,
                fee_amount_minor = EXCLUDED.fee_amount_minor,
                net_amount_minor = EXCLUDED.net_amount_minor,
                updated_at = NOW()
            "#,
        )
        .bind(rec_id)
        .bind(ctx.tenant_id)
        .bind(outlet_id)
        .bind(provider)
        .bind(prov_ref)
        .bind(channel)
        .bind(prov_amt)
        .bind(fee_amt)
        .bind(net_amt)
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;
        imported += 1;
    }
    tx.commit().await?;

    Ok(ApiResponse::ok(json!({ "imported": imported }), Some("Batch imported.")))
}

pub async fn resolve_discrepancy(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(id): Path<Uuid>,
    Json(payload): Json<ResolveDiscrepancyRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("payment.reconcile")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        "UPDATE payment_reconciliations SET reconciliation_status = 'resolved', resolved_at = NOW(), resolved_by = $1, resolution_notes = $2, updated_at = NOW() WHERE tenant_id = $3 AND id = $4",
    )
    .bind(auth.user_id)
    .bind(&payload.notes)
    .bind(ctx.tenant_id)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    show_reconciliation(State(state), headers, auth, Path(id)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_payment_cap_blocks_concurrent_overpayment() {
        assert!(validate_payment_cap(50_000, 30_000, 20_000).is_ok());
        let err = validate_payment_cap(50_000, 50_000, 10_000)
            .expect_err("must reject duplicate/overpayment");
        assert!(matches!(err, AppError::Conflict { code: "OVERPAYMENT_CONFLICT", .. }));
    }

    #[test]
    fn validate_refund_cap_blocks_over_refund() {
        assert!(validate_refund_cap(50_000, 20_000, 30_000).is_ok());
        let err = validate_refund_cap(50_000, 40_000, 20_000)
            .expect_err("must reject refund exceeding payment amount");
        assert!(matches!(err, AppError::Conflict { code: "REFUND_EXCEEDS_PAYMENT", .. }));
    }
}
