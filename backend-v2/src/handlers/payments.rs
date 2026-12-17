use crate::{
    db::{begin_platform_tx, begin_tenant_tx, ensure_default_accounts},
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
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

pub const QRIS_REVIEW_MESSAGE: &str =
    "Pembayaran perlu diperiksa oleh merchant. Jangan bayar ulang.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QrisVerificationStatus {
    NotQris,
    Verified,
    AwaitingPayment,
    UnverifiedHistoricalPaid,
    AwaitingSettlement,
    IncompleteEvidence,
    Underpaid,
    Overpaid,
    Reversed,
    DuplicateEvidence,
    CancelledOrder,
}

impl QrisVerificationStatus {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::NotQris => "not_qris",
            Self::Verified => "verified",
            Self::AwaitingPayment => "awaiting_payment",
            Self::UnverifiedHistoricalPaid => "unverified_historical_paid",
            Self::AwaitingSettlement => "awaiting_settlement",
            Self::IncompleteEvidence => "incomplete_evidence",
            Self::Underpaid => "underpaid",
            Self::Overpaid => "overpaid",
            Self::Reversed => "reversed",
            Self::DuplicateEvidence => "duplicate_evidence",
            Self::CancelledOrder => "cancelled_order",
        }
    }
}

#[derive(Debug, Clone)]
pub struct QrisOrderVerification {
    pub status: QrisVerificationStatus,
}

impl QrisOrderVerification {
    pub fn is_verified(&self) -> bool {
        matches!(self.status, QrisVerificationStatus::Verified)
    }

    pub fn safe_display_payment_status<'a>(&self, raw_payment_status: &'a str) -> &'a str {
        match self.status {
            QrisVerificationStatus::NotQris => raw_payment_status,
            QrisVerificationStatus::Verified => "paid",
            QrisVerificationStatus::AwaitingPayment => "pending_qris",
            QrisVerificationStatus::UnverifiedHistoricalPaid
            | QrisVerificationStatus::AwaitingSettlement
            | QrisVerificationStatus::IncompleteEvidence
            | QrisVerificationStatus::Underpaid
            | QrisVerificationStatus::Overpaid
            | QrisVerificationStatus::Reversed
            | QrisVerificationStatus::DuplicateEvidence
            | QrisVerificationStatus::CancelledOrder => "needs_review",
        }
    }

    pub fn expose_pickup_credentials(&self) -> bool {
        matches!(
            self.status,
            QrisVerificationStatus::NotQris | QrisVerificationStatus::Verified
        )
    }

    pub fn verification_message(&self) -> Option<&'static str> {
        match self.status {
            QrisVerificationStatus::NotQris | QrisVerificationStatus::Verified => None,
            _ => Some(QRIS_REVIEW_MESSAGE),
        }
    }
}

pub struct QrisVerificationOrderInput<'a> {
    pub tenant_id: Uuid,
    pub outlet_id: Uuid,
    pub sale_id: Option<Uuid>,
    pub order_status: &'a str,
    pub payment_method: &'a str,
    pub raw_payment_status: &'a str,
    pub order_total_minor: i64,
}

/// Evaluates whether a QRIS order is genuinely verified using a single server-side rule.
/// Never treats raw `orders.payment_status = 'paid'`, customer claims, or amount-only match as proof.
pub async fn evaluate_qris_order_verification(
    tx: &mut Transaction<'_, Postgres>,
    input: &QrisVerificationOrderInput<'_>,
) -> Result<QrisOrderVerification, AppError> {
    if !input.payment_method.trim().eq_ignore_ascii_case("qris") {
        return Ok(QrisOrderVerification {
            status: QrisVerificationStatus::NotQris,
        });
    }

    if input.order_status.eq_ignore_ascii_case("cancelled") {
        return Ok(QrisOrderVerification {
            status: QrisVerificationStatus::CancelledOrder,
        });
    }

    let Some(sale_id) = input.sale_id else {
        let status = if input.raw_payment_status.eq_ignore_ascii_case("paid")
            || input.order_status.eq_ignore_ascii_case("completed")
        {
            QrisVerificationStatus::UnverifiedHistoricalPaid
        } else {
            QrisVerificationStatus::AwaitingPayment
        };
        return Ok(QrisOrderVerification { status });
    };

    let sale_row = sqlx::query(
        r#"
        SELECT s.outlet_id, s.status, s.total_minor,
               COALESCE((
                   SELECT SUM(o.total_minor)::BIGINT
                   FROM orders o
                   WHERE o.tenant_id = s.tenant_id
                     AND o.sale_id = s.id
                     AND o.status <> 'cancelled'
               ), 0)::BIGINT AS active_orders_total,
               COALESCE((
                   SELECT COUNT(*)::BIGINT
                   FROM orders o
                   WHERE o.tenant_id = s.tenant_id
                     AND o.sale_id = s.id
                     AND (o.status = 'cancelled' OR o.outlet_id <> s.outlet_id
                       OR LOWER(BTRIM(o.payment_method)) <> 'qris')
               ), 0)::BIGINT AS cancelled_orders_cnt
        FROM sales s
        WHERE s.tenant_id = $1 AND s.id = $2
        LIMIT 1
        "#,
    )
    .bind(input.tenant_id)
    .bind(sale_id)
    .fetch_optional(&mut **tx)
    .await?;

    let Some(sale) = sale_row else {
        let status = if input.raw_payment_status.eq_ignore_ascii_case("paid")
            || input.order_status.eq_ignore_ascii_case("completed")
        {
            QrisVerificationStatus::UnverifiedHistoricalPaid
        } else {
            QrisVerificationStatus::IncompleteEvidence
        };
        return Ok(QrisOrderVerification { status });
    };

    let sale_outlet_id: Uuid = sale.try_get("outlet_id")?;
    let sale_status: String = sale.try_get("status")?;
    let sale_total_minor: i64 = sale.try_get("total_minor")?;
    let active_orders_total: i64 = sale.try_get("active_orders_total")?;
    let cancelled_orders_cnt: i64 = sale.try_get("cancelled_orders_cnt")?;

    let agg = sqlx::query(
        r#"
        WITH pay_eval AS (
            SELECT
                p.id,
                p.status,
                p.method,
                p.currency,
                p.amount_minor,
                COALESCE(ref.refunded_minor, 0)::BIGINT AS refunded_minor,
                COALESCE(rec.recon_cnt, 0)::BIGINT AS recon_cnt,
                COALESCE(rec.matched_settled_cnt, 0)::BIGINT AS matched_settled_cnt,
                COALESCE(rec.awaiting_settlement_cnt, 0)::BIGINT AS awaiting_settlement_cnt,
                COALESCE(rec.failed_settlement_cnt, 0)::BIGINT AS failed_settlement_cnt,
                COALESCE(rec.exact_clean_cnt, 0)::BIGINT AS exact_clean_cnt,
                COALESCE(rec.overpaid_cnt, 0)::BIGINT AS overpaid_cnt,
                COALESCE(rec.cross_payment_ref_reuse_cnt, 0)::BIGINT AS cross_payment_ref_reuse_cnt,
                COALESCE(rec.max_provider_amount_minor, 0)::BIGINT AS max_provider_amount_minor
            FROM payments p
            LEFT JOIN LATERAL (
                SELECT COALESCE(SUM(pr.amount_minor), 0)::BIGINT AS refunded_minor
                FROM payment_refunds pr
                WHERE pr.tenant_id = p.tenant_id
                  AND pr.payment_id = p.id
                  AND pr.status IN ('completed', 'succeeded')
            ) ref ON true
            LEFT JOIN LATERAL (
                SELECT
                    COUNT(*)::BIGINT AS recon_cnt,
                    COUNT(*) FILTER (
                        WHERE r.reconciliation_status = 'matched'
                          AND r.settlement_status = 'settled'
                          AND r.payment_status IS NOT DISTINCT FROM 'succeeded'
                    )::BIGINT AS matched_settled_cnt,
                    COUNT(*) FILTER (
                        WHERE r.settlement_status = 'pending'
                          AND r.reconciliation_status IN ('matched', 'unmatched', 'needs_review')
                    )::BIGINT AS awaiting_settlement_cnt,
                    COUNT(*) FILTER (
                        WHERE r.settlement_status = 'failed'
                    )::BIGINT AS failed_settlement_cnt,
                    COUNT(*) FILTER (
                        WHERE r.reconciliation_status = 'matched'
                          AND r.settlement_status = 'settled'
                          AND r.payment_status IS NOT DISTINCT FROM 'succeeded'
                          AND r.currency = 'IDR'
                          AND NULLIF(BTRIM(r.provider), '') IS NOT NULL
                          AND NULLIF(BTRIM(r.provider_reference), '') IS NOT NULL
                          AND (r.outlet_id IS NULL OR r.outlet_id = $3)
                          AND (r.channel IS NULL OR LOWER(BTRIM(r.channel)) = 'qris')
                          AND (p.provider IS NULL OR LOWER(BTRIM(p.provider)) = LOWER(BTRIM(r.provider)))
                          AND (p.provider_payment_id IS NULL OR BTRIM(p.provider_payment_id) = BTRIM(r.provider_reference))
                          AND r.provider_amount_minor = p.amount_minor
                          AND (r.expected_amount_minor IS NULL OR r.expected_amount_minor = p.amount_minor)
                    )::BIGINT AS exact_clean_cnt,
                    COUNT(*) FILTER (
                        WHERE r.provider_amount_minor > p.amount_minor
                    )::BIGINT AS overpaid_cnt,
                    COUNT(*) FILTER (
                        WHERE EXISTS (
                            SELECT 1
                            FROM payment_reconciliations r2
                            WHERE r2.tenant_id = r.tenant_id
                              AND LOWER(BTRIM(r2.provider)) = LOWER(BTRIM(r.provider))
                              AND BTRIM(r2.provider_reference) = BTRIM(r.provider_reference)
                              AND r2.id <> r.id
                        )
                    )::BIGINT AS cross_payment_ref_reuse_cnt,
                    COALESCE(MAX(r.provider_amount_minor), 0)::BIGINT AS max_provider_amount_minor
                FROM payment_reconciliations r
                WHERE r.tenant_id = p.tenant_id
                  AND r.payment_id = p.id
            ) rec ON true
            WHERE p.tenant_id = $1 AND p.sale_id = $2
        ),
        annotated AS (
            SELECT *,
                (
                    status = 'succeeded'
                    AND method = 'qris'
                    AND currency = 'IDR'
                    AND amount_minor > 0
                    AND refunded_minor = 0
                    AND recon_cnt = 1
                    AND exact_clean_cnt = 1
                    AND overpaid_cnt = 0
                    AND cross_payment_ref_reuse_cnt = 0
                ) AS is_clean_verified
            FROM pay_eval
        )
        SELECT
            COALESCE(SUM(amount_minor) FILTER (WHERE is_clean_verified), 0)::BIGINT AS clean_verified_sum,
            COALESCE(COUNT(*) FILTER (WHERE is_clean_verified), 0)::BIGINT AS clean_verified_cnt,
            COALESCE(SUM(recon_cnt), 0)::BIGINT AS total_recon_rows_cnt,
            COALESCE(SUM(recon_cnt) FILTER (WHERE NOT is_clean_verified), 0)::BIGINT AS other_recon_rows_cnt,
            COALESCE(COUNT(*) FILTER (WHERE status IN ('succeeded', 'partially_refunded', 'refunded') AND NOT is_clean_verified), 0)::BIGINT AS other_settled_or_refunded_cnt,
            COALESCE(COUNT(*) FILTER (WHERE status IN ('succeeded', 'partially_refunded', 'refunded')), 0)::BIGINT AS settled_or_refunded_cnt,
            COALESCE(COUNT(*) FILTER (WHERE recon_cnt > 1), 0)::BIGINT AS duplicate_recon_on_payment_cnt,
            COALESCE(SUM(matched_settled_cnt), 0)::BIGINT AS total_matched_settled_cnt,
            COALESCE(SUM(cross_payment_ref_reuse_cnt), 0)::BIGINT AS cross_payment_ref_reuse_cnt,
            COALESCE(SUM(refunded_minor), 0)::BIGINT AS total_refunded_minor,
            COALESCE(COUNT(*) FILTER (WHERE status IN ('refunded', 'partially_refunded')), 0)::BIGINT AS refunded_payments_cnt,
            COALESCE(SUM(failed_settlement_cnt), 0)::BIGINT AS failed_settlement_cnt,
            COALESCE(SUM(awaiting_settlement_cnt), 0)::BIGINT AS awaiting_settlement_cnt,
            COALESCE(SUM(overpaid_cnt), 0)::BIGINT AS overpaid_cnt,
            COALESCE(MAX(max_provider_amount_minor), 0)::BIGINT AS max_single_provider_amount_minor,
            COALESCE(SUM(CASE WHEN recon_cnt > 0 THEN LEAST(amount_minor, max_provider_amount_minor) ELSE 0 END), 0)::BIGINT AS evidenced_payment_sum,
            COALESCE(SUM(CASE WHEN recon_cnt > 0 THEN max_provider_amount_minor ELSE 0 END), 0)::BIGINT AS total_provider_amount_sum
        FROM annotated
        "#,
    )
    .bind(input.tenant_id)
    .bind(sale_id)
    .bind(input.outlet_id)
    .fetch_one(&mut **tx)
    .await?;

    let clean_verified_sum: i64 = agg.try_get("clean_verified_sum")?;
    let clean_verified_cnt: i64 = agg.try_get("clean_verified_cnt")?;
    let total_recon_rows_cnt: i64 = agg.try_get("total_recon_rows_cnt")?;
    let other_recon_rows_cnt: i64 = agg.try_get("other_recon_rows_cnt")?;
    let other_settled_or_refunded_cnt: i64 = agg.try_get("other_settled_or_refunded_cnt")?;
    let settled_or_refunded_cnt: i64 = agg.try_get("settled_or_refunded_cnt")?;
    let duplicate_recon_on_payment_cnt: i64 = agg.try_get("duplicate_recon_on_payment_cnt")?;
    let total_matched_settled_cnt: i64 = agg.try_get("total_matched_settled_cnt")?;
    let cross_payment_ref_reuse_cnt: i64 = agg.try_get("cross_payment_ref_reuse_cnt")?;
    let total_refunded_minor: i64 = agg.try_get("total_refunded_minor")?;
    let refunded_payments_cnt: i64 = agg.try_get("refunded_payments_cnt")?;
    let failed_settlement_cnt: i64 = agg.try_get("failed_settlement_cnt")?;
    let awaiting_settlement_cnt: i64 = agg.try_get("awaiting_settlement_cnt")?;
    let overpaid_cnt: i64 = agg.try_get("overpaid_cnt")?;
    let max_single_provider_amount_minor: i64 = agg.try_get("max_single_provider_amount_minor")?;
    let evidenced_payment_sum: i64 = agg.try_get("evidenced_payment_sum")?;
    let total_provider_amount_sum: i64 = agg.try_get("total_provider_amount_sum")?;

    let required_total = active_orders_total.max(input.order_total_minor);

    if sale_status == "finalized"
        && sale_outlet_id == input.outlet_id
        && input.order_total_minor > 0
        && cancelled_orders_cnt == 0
        && sale_total_minor == active_orders_total
        && clean_verified_cnt > 0
        && clean_verified_sum == required_total
        && other_recon_rows_cnt == 0
        && other_settled_or_refunded_cnt == 0
    {
        return Ok(QrisOrderVerification {
            status: QrisVerificationStatus::Verified,
        });
    }

    let status = if sale_status == "cancelled" || cancelled_orders_cnt > 0 {
        QrisVerificationStatus::CancelledOrder
    } else if total_recon_rows_cnt == 0 {
        if input.raw_payment_status.eq_ignore_ascii_case("paid")
            || input.order_status.eq_ignore_ascii_case("completed")
            || settled_or_refunded_cnt > 0
        {
            QrisVerificationStatus::UnverifiedHistoricalPaid
        } else {
            QrisVerificationStatus::AwaitingPayment
        }
    } else if cross_payment_ref_reuse_cnt > 0
        || duplicate_recon_on_payment_cnt > 0
        || (total_matched_settled_cnt > clean_verified_cnt
            && total_provider_amount_sum > required_total)
    {
        QrisVerificationStatus::DuplicateEvidence
    } else if total_refunded_minor > 0 || refunded_payments_cnt > 0 || failed_settlement_cnt > 0 {
        QrisVerificationStatus::Reversed
    } else if overpaid_cnt > 0
        || max_single_provider_amount_minor > required_total
        || total_provider_amount_sum > required_total
    {
        QrisVerificationStatus::Overpaid
    } else if awaiting_settlement_cnt > 0 {
        QrisVerificationStatus::AwaitingSettlement
    } else if evidenced_payment_sum > 0 && evidenced_payment_sum < required_total {
        QrisVerificationStatus::Underpaid
    } else {
        QrisVerificationStatus::IncompleteEvidence
    };

    Ok(QrisOrderVerification { status })
}

/// Read-only audit query returning exactly ONE row per QRIS order requiring merchant/ops inspection.
/// Handles nullable columns explicitly, prevents JOIN row fan-out via per-payment CTE aggregation,
/// and never treats unlinked pending/failed attempts as overriding a cleanly verified full payment.
pub const HISTORICAL_QRIS_AUDIT_SQL: &str = r#"
WITH sale_order_totals AS (
    SELECT
        o.tenant_id,
        o.sale_id,
        COALESCE(SUM(o.total_minor) FILTER (WHERE o.status <> 'cancelled'), 0)::BIGINT AS active_orders_total,
        COUNT(*) FILTER (WHERE o.status = 'cancelled')::BIGINT AS cancelled_orders_cnt
    FROM orders o
    WHERE o.sale_id IS NOT NULL
    GROUP BY o.tenant_id, o.sale_id
),
recon_ref_counts AS (
    SELECT
        pr.tenant_id,
        LOWER(BTRIM(pr.provider)) AS provider_norm,
        BTRIM(pr.provider_reference) AS provider_ref_norm,
        COUNT(*)::BIGINT AS linked_payment_cnt
    FROM payment_reconciliations pr
    GROUP BY pr.tenant_id, LOWER(BTRIM(pr.provider)), BTRIM(pr.provider_reference)
),
payment_eval AS (
    SELECT
        p.tenant_id,
        p.sale_id,
        p.id AS payment_id,
        p.status AS payment_status,
        p.method,
        p.currency,
        p.amount_minor,
        s.outlet_id AS sale_outlet_id,
        COALESCE(ref.refunded_minor, 0)::BIGINT AS refunded_minor,
        COALESCE(rec.recon_cnt, 0)::BIGINT AS recon_cnt,
        COALESCE(rec.matched_settled_cnt, 0)::BIGINT AS matched_settled_cnt,
        COALESCE(rec.awaiting_settlement_cnt, 0)::BIGINT AS awaiting_settlement_cnt,
        COALESCE(rec.failed_settlement_cnt, 0)::BIGINT AS failed_settlement_cnt,
        COALESCE(rec.incomplete_cnt, 0)::BIGINT AS incomplete_cnt,
        COALESCE(rec.overpaid_cnt, 0)::BIGINT AS overpaid_cnt,
        COALESCE(rec.underpaid_cnt, 0)::BIGINT AS underpaid_cnt,
        COALESCE(rec.cross_payment_ref_reuse_cnt, 0)::BIGINT AS cross_payment_ref_reuse_cnt,
        COALESCE(rec.max_provider_amount_minor, 0)::BIGINT AS max_provider_amount_minor,
        COALESCE(rec.sum_provider_amount_minor, 0)::BIGINT AS sum_provider_amount_minor,
        rec.sample_provider,
        rec.sample_provider_reference
    FROM payments p
    INNER JOIN sales s ON s.tenant_id = p.tenant_id AND s.id = p.sale_id
    LEFT JOIN LATERAL (
        SELECT COALESCE(SUM(prf.amount_minor), 0)::BIGINT AS refunded_minor
        FROM payment_refunds prf
        WHERE prf.tenant_id = p.tenant_id
          AND prf.payment_id = p.id
          AND prf.status IN ('completed', 'succeeded')
    ) ref ON true
    LEFT JOIN LATERAL (
        SELECT
            COUNT(*)::BIGINT AS recon_cnt,
            COUNT(*) FILTER (
                WHERE r.reconciliation_status = 'matched'
                  AND r.settlement_status = 'settled'
                  AND r.payment_status IS NOT DISTINCT FROM 'succeeded'
            )::BIGINT AS matched_settled_cnt,
            COUNT(*) FILTER (
                WHERE r.settlement_status = 'pending'
                   OR (r.reconciliation_status = 'matched' AND r.settlement_status <> 'settled' AND r.settlement_status <> 'failed')
            )::BIGINT AS awaiting_settlement_cnt,
            COUNT(*) FILTER (WHERE r.settlement_status = 'failed')::BIGINT AS failed_settlement_cnt,
            COUNT(*) FILTER (
                WHERE r.payment_status IS NULL
                   OR r.payment_status IS DISTINCT FROM 'succeeded'
                   OR r.currency IS DISTINCT FROM 'IDR'
                   OR NULLIF(BTRIM(r.provider), '') IS NULL
                   OR NULLIF(BTRIM(r.provider_reference), '') IS NULL
                   OR (r.outlet_id IS NOT NULL AND r.outlet_id IS DISTINCT FROM s.outlet_id)
                   OR (r.channel IS NOT NULL AND LOWER(BTRIM(r.channel)) <> 'qris')
                   OR (p.provider IS NOT NULL AND LOWER(BTRIM(p.provider)) <> LOWER(BTRIM(r.provider)))
                   OR (p.provider_payment_id IS NOT NULL AND BTRIM(p.provider_payment_id) <> BTRIM(r.provider_reference))
                   OR r.reconciliation_status IN ('unmatched', 'needs_review')
            )::BIGINT AS incomplete_cnt,
            COUNT(*) FILTER (WHERE r.provider_amount_minor > p.amount_minor)::BIGINT AS overpaid_cnt,
            COUNT(*) FILTER (
                WHERE r.provider_amount_minor < p.amount_minor
                   OR (r.expected_amount_minor IS NOT NULL AND r.expected_amount_minor <> p.amount_minor)
            )::BIGINT AS underpaid_cnt,
            COUNT(*) FILTER (WHERE COALESCE(rc.linked_payment_cnt, 0) > 1)::BIGINT AS cross_payment_ref_reuse_cnt,
            COALESCE(MAX(r.provider_amount_minor), 0)::BIGINT AS max_provider_amount_minor,
            COALESCE(SUM(r.provider_amount_minor), 0)::BIGINT AS sum_provider_amount_minor,
            MIN(r.provider) AS sample_provider,
            MIN(r.provider_reference) AS sample_provider_reference
        FROM payment_reconciliations r
        LEFT JOIN recon_ref_counts rc
          ON rc.tenant_id = r.tenant_id
         AND rc.provider_norm = LOWER(BTRIM(r.provider))
         AND rc.provider_ref_norm = BTRIM(r.provider_reference)
        WHERE r.tenant_id = p.tenant_id
          AND r.payment_id = p.id
    ) rec ON true
),
payment_classified AS (
    SELECT *,
        (
            payment_status = 'succeeded'
            AND method = 'qris'
            AND currency = 'IDR'
            AND amount_minor > 0
            AND refunded_minor = 0
            AND recon_cnt = 1
            AND matched_settled_cnt = 1
            AND incomplete_cnt = 0
            AND overpaid_cnt = 0
            AND underpaid_cnt = 0
            AND cross_payment_ref_reuse_cnt = 0
        ) AS is_clean_verified
    FROM payment_eval
),
sale_rollup AS (
    SELECT
        pe.tenant_id,
        pe.sale_id,
        COALESCE(SUM(pe.amount_minor) FILTER (WHERE pe.is_clean_verified), 0)::BIGINT AS clean_verified_sum,
        COALESCE(COUNT(*) FILTER (WHERE pe.is_clean_verified), 0)::BIGINT AS clean_verified_cnt,
        COALESCE(SUM(pe.recon_cnt), 0)::BIGINT AS total_recon_rows_cnt,
        COALESCE(SUM(pe.recon_cnt) FILTER (WHERE NOT pe.is_clean_verified), 0)::BIGINT AS other_recon_rows_cnt,
        COALESCE(COUNT(*) FILTER (WHERE pe.payment_status IN ('succeeded', 'partially_refunded', 'refunded') AND NOT pe.is_clean_verified), 0)::BIGINT AS other_settled_or_refunded_cnt,
        COALESCE(COUNT(*) FILTER (WHERE pe.payment_status IN ('succeeded', 'partially_refunded', 'refunded')), 0)::BIGINT AS settled_or_refunded_cnt,
        COALESCE(COUNT(*) FILTER (WHERE pe.recon_cnt > 1), 0)::BIGINT AS duplicate_recon_on_payment_cnt,
        COALESCE(SUM(pe.matched_settled_cnt), 0)::BIGINT AS total_matched_settled_cnt,
        COALESCE(SUM(pe.cross_payment_ref_reuse_cnt), 0)::BIGINT AS cross_payment_ref_reuse_cnt,
        COALESCE(SUM(pe.refunded_minor), 0)::BIGINT AS total_refunded_minor,
        COALESCE(COUNT(*) FILTER (WHERE pe.payment_status IN ('refunded', 'partially_refunded')), 0)::BIGINT AS refunded_payments_cnt,
        COALESCE(SUM(pe.failed_settlement_cnt), 0)::BIGINT AS failed_settlement_cnt,
        COALESCE(SUM(pe.awaiting_settlement_cnt), 0)::BIGINT AS awaiting_settlement_cnt,
        COALESCE(SUM(pe.incomplete_cnt), 0)::BIGINT AS incomplete_cnt,
        COALESCE(SUM(pe.overpaid_cnt), 0)::BIGINT AS overpaid_cnt,
        COALESCE(SUM(pe.underpaid_cnt), 0)::BIGINT AS underpaid_cnt,
        COALESCE(MAX(pe.max_provider_amount_minor), 0)::BIGINT AS max_single_provider_amount_minor,
        COALESCE(SUM(CASE WHEN pe.recon_cnt > 0 THEN pe.sum_provider_amount_minor ELSE 0 END), 0)::BIGINT AS total_provider_amount_sum,
        MIN(pe.sample_provider) FILTER (WHERE pe.recon_cnt > 0) AS sample_provider,
        MIN(pe.sample_provider_reference) FILTER (WHERE pe.recon_cnt > 0) AS sample_provider_reference
    FROM payment_classified pe
    GROUP BY pe.tenant_id, pe.sale_id
)
SELECT
    o.tenant_id,
    t.name AS tenant_name,
    o.outlet_id,
    o.id AS order_id,
    o.order_number,
    o.status AS order_status,
    o.payment_method,
    o.payment_status AS raw_payment_status,
    o.pickup_code,
    o.total_minor AS order_total_minor,
    o.paid_at,
    o.created_at::timestamptz AS order_created_at,
    o.sale_id,
    s.status AS sale_status,
    s.total_minor AS sale_total_minor,
    COALESCE(sr.clean_verified_sum, 0)::BIGINT AS verified_amount_minor,
    COALESCE(sr.total_provider_amount_sum, 0)::BIGINT AS provider_amount_sum_minor,
    sr.sample_provider,
    sr.sample_provider_reference,
    CASE
        WHEN COALESCE(sr.cross_payment_ref_reuse_cnt, 0) > 0
          OR COALESCE(sr.duplicate_recon_on_payment_cnt, 0) > 0
          OR (COALESCE(sr.total_matched_settled_cnt, 0) > COALESCE(sr.clean_verified_cnt, 0)
              AND COALESCE(sr.total_provider_amount_sum, 0) > GREATEST(COALESCE(sot.active_orders_total, o.total_minor), o.total_minor))
        THEN 'BUKTI_GANDA'
        WHEN COALESCE(sr.total_refunded_minor, 0) > 0
          OR COALESCE(sr.refunded_payments_cnt, 0) > 0
          OR COALESCE(sr.failed_settlement_cnt, 0) > 0
        THEN 'PEMBALIKAN'
        WHEN COALESCE(sr.overpaid_cnt, 0) > 0
          OR COALESCE(sr.max_single_provider_amount_minor, 0) > GREATEST(COALESCE(sot.active_orders_total, o.total_minor), o.total_minor)
          OR COALESCE(sr.total_provider_amount_sum, 0) > GREATEST(COALESCE(sot.active_orders_total, o.total_minor), o.total_minor)
        THEN 'KELEBIHAN'
        WHEN (
            COALESCE(sr.underpaid_cnt, 0) > 0
            OR (
                COALESCE(sr.total_recon_rows_cnt, 0) > 0
                AND COALESCE(sr.total_provider_amount_sum, 0) > 0
                AND COALESCE(sr.total_provider_amount_sum, 0) < GREATEST(COALESCE(sot.active_orders_total, o.total_minor), o.total_minor)
            )
        )
        THEN 'KEKURANGAN'
        WHEN COALESCE(sr.total_recon_rows_cnt, 0) = 0
        THEN 'TANPA_BUKTI'
        ELSE 'BUKTI_BELUM_LENGKAP'
    END AS audit_category,
    CASE
        WHEN o.status = 'cancelled' AND COALESCE(sr.total_recon_rows_cnt, 0) > 0
        THEN 'Order dibatalkan tetapi terdapat bukti rekonsiliasi/pembayaran terlambat.'
        WHEN COALESCE(sr.cross_payment_ref_reuse_cnt, 0) > 0
        THEN 'Referensi bukti penyedia dipakai pada lebih dari satu payment.'
        WHEN COALESCE(sr.duplicate_recon_on_payment_cnt, 0) > 0
        THEN 'Satu payment memiliki lebih dari satu baris rekonsiliasi.'
        WHEN COALESCE(sr.total_refunded_minor, 0) > 0 OR COALESCE(sr.refunded_payments_cnt, 0) > 0
        THEN 'Terdapat refund/pembalikan atas pembayaran yang terkait.'
        WHEN COALESCE(sr.failed_settlement_cnt, 0) > 0
        THEN 'Settlement penyedia tercatat gagal.'
        WHEN COALESCE(sr.overpaid_cnt, 0) > 0 OR COALESCE(sr.total_provider_amount_sum, 0) > GREATEST(COALESCE(sot.active_orders_total, o.total_minor), o.total_minor)
        THEN 'Nominal bukti penyedia melebihi tagihan (memerlukan pemeriksaan selisih).'
        WHEN COALESCE(sr.underpaid_cnt, 0) > 0 OR (COALESCE(sr.total_recon_rows_cnt, 0) > 0 AND COALESCE(sr.total_provider_amount_sum, 0) < GREATEST(COALESCE(sot.active_orders_total, o.total_minor), o.total_minor))
        THEN 'Nominal bukti penyedia kurang dari tagihan.'
        WHEN COALESCE(sr.total_recon_rows_cnt, 0) = 0
        THEN 'Tidak ada bukti rekonsiliasi independen untuk pesanan QRIS berstatus lunas/selesai/dibayar.'
        WHEN COALESCE(sr.awaiting_settlement_cnt, 0) > 0
        THEN 'Bukti pembayaran penyedia ada namun pencairan (settlement_status) belum settled.'
        ELSE 'Bukti rekonsiliasi belum lengkap/valid (payment_status, outlet, currency, atau status sale tidak memenuhi syarat).'
    END AS audit_reason
FROM orders o
INNER JOIN tenants t ON t.id = o.tenant_id
LEFT JOIN sales s ON s.tenant_id = o.tenant_id AND s.id = o.sale_id
LEFT JOIN sale_order_totals sot ON sot.tenant_id = o.tenant_id AND sot.sale_id = o.sale_id
LEFT JOIN sale_rollup sr ON sr.tenant_id = o.tenant_id AND sr.sale_id = o.sale_id
WHERE LOWER(BTRIM(o.payment_method)) = 'qris'
  AND NOT (
      o.status <> 'cancelled'
      AND s.id IS NOT NULL
      AND s.status = 'finalized'
      AND s.outlet_id = o.outlet_id
      AND NOT EXISTS (SELECT 1 FROM orders other_order
          WHERE other_order.tenant_id=o.tenant_id AND other_order.sale_id=s.id
            AND (other_order.outlet_id<>s.outlet_id OR LOWER(BTRIM(other_order.payment_method))<>'qris'))
      AND o.total_minor > 0
      AND COALESCE(sot.cancelled_orders_cnt, 0) = 0
      AND s.total_minor = COALESCE(sot.active_orders_total, 0)
      AND COALESCE(sr.clean_verified_cnt, 0) > 0
      AND COALESCE(sr.clean_verified_sum, 0) = GREATEST(COALESCE(sot.active_orders_total, 0), o.total_minor)
      AND COALESCE(sr.other_recon_rows_cnt, 0) = 0
      AND COALESCE(sr.other_settled_or_refunded_cnt, 0) = 0
  )
  AND (
      o.payment_status = 'paid'
      OR o.status = 'completed'
      OR COALESCE(sr.total_recon_rows_cnt, 0) > 0
      OR COALESCE(sr.settled_or_refunded_cnt, 0) > 0
  )
ORDER BY o.created_at DESC, o.id DESC
"#;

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
    pub currency: Option<String>,
    pub settlement_status: Option<String>,
    pub payment_status: Option<String>,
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
        return Err(AppError::validation_field(
            "amount_minor",
            "Amount must be > 0.",
        ));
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
        return Err(AppError::validation_field(
            "amount_minor",
            "Refund amount must be > 0.",
        ));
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
        return Err(AppError::validation_field(
            "amount_minor",
            "Amount must be > 0.",
        ));
    }
    if !["cash", "qris", "card", "bank_transfer", "e_wallet"].contains(&payload.method.as_str()) {
        return Err(AppError::validation_field(
            "method",
            "Unsupported payment method.",
        ));
    }

    let id = Uuid::now_v7();
    let ref_num = format!(
        "PAY-{}-{}",
        Utc::now().format("%Y%m%d"),
        id.simple().to_string()[20..32].to_uppercase()
    );

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;

    // Lock sale row so concurrent split/duplicate payment attempts serialize cleanly
    let sale_row = sqlx::query(
        "SELECT total_minor, status, outlet_id FROM sales WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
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

    if !ctx.can_access_outlet(sale_row.try_get("outlet_id")?) {
        return Err(AppError::forbidden(
            "Akses outlet ditolak.",
            "FORBIDDEN_OUTLET",
        ));
    }
    if payload.method != "qris" && has_qris_order(&mut tx, ctx.tenant_id, payload.sale_id).await? {
        return Err(verification_required());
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

fn verification_required() -> AppError {
    AppError::conflict(QRIS_REVIEW_MESSAGE, "PAYMENT_VERIFICATION_REQUIRED")
}

async fn has_qris_order(
    tx: &mut Transaction<'_, Postgres>,
    tenant: Uuid,
    sale: Uuid,
) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM orders WHERE tenant_id=$1 AND sale_id=$2 AND lower(btrim(payment_method))='qris')",
    ).bind(tenant).bind(sale).fetch_one(&mut **tx).await?)
}

// Caller locks the sale before reading its orders. A sale without a QRIS
// order retains the ordinary POS settlement rules.
pub(crate) async fn qris_orders_allow_receipt(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: Uuid,
    sale_id: Uuid,
) -> Result<bool, AppError> {
    let rows = sqlx::query(
        "SELECT outlet_id, status, payment_method, payment_status, total_minor
         FROM orders WHERE tenant_id=$1 AND sale_id=$2 AND lower(btrim(payment_method))='qris'
         ORDER BY id FOR SHARE",
    )
    .bind(tenant_id)
    .bind(sale_id)
    .fetch_all(&mut **tx)
    .await?;
    for row in rows {
        let check = evaluate_qris_order_verification(
            tx,
            &QrisVerificationOrderInput {
                tenant_id,
                sale_id: Some(sale_id),
                outlet_id: row.try_get("outlet_id")?,
                order_status: &row.try_get::<String, _>("status")?,
                payment_method: &row.try_get::<String, _>("payment_method")?,
                raw_payment_status: &row.try_get::<String, _>("payment_status")?,
                order_total_minor: row.try_get("total_minor")?,
            },
        )
        .await?;
        if !check.is_verified() {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(crate) struct PaidSaleJournalContext<'a> {
    pub tenant_id: Uuid,
    pub sale_id: Uuid,
    pub outlet_id: Uuid,
    pub sale_ref: &'a str,
    pub sale_total: i64,
    pub discount_minor: i64,
    pub pay_method: &'a str,
    pub actor_user_id: Uuid,
}

async fn apply_reconciled_sale(
    tx: &mut Transaction<'_, Postgres>,
    sale: &PaidSaleJournalContext<'_>,
) -> Result<(), AppError> {
    if !qris_orders_allow_receipt(tx, sale.tenant_id, sale.sale_id).await? {
        // A partial payment may be valid without fully paying the order.
        return Ok(());
    }
    sqlx::query(
        "UPDATE orders SET payment_status='paid', paid_at=COALESCE(paid_at,NOW()), updated_at=NOW()
         WHERE tenant_id=$1 AND sale_id=$2 AND lower(btrim(payment_method))='qris'
           AND status <> 'cancelled' AND payment_status <> 'paid'",
    )
    .bind(sale.tenant_id)
    .bind(sale.sale_id)
    .execute(&mut **tx)
    .await?;
    ensure_sale_receipt_and_journal_if_paid(tx, sale).await
}

pub(crate) async fn ensure_sale_receipt_and_journal_if_paid(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ctx: &PaidSaleJournalContext<'_>,
) -> Result<(), AppError> {
    let settled_minor: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount_minor), 0)::BIGINT FROM payments WHERE tenant_id = $1 AND sale_id = $2 AND status IN ('succeeded', 'partially_refunded')",
    )
    .bind(ctx.tenant_id)
    .bind(ctx.sale_id)
    .fetch_one(&mut **tx)
    .await?;

    if ctx.sale_total > 0 && settled_minor < ctx.sale_total {
        return Ok(());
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
    .bind(ctx.outlet_id)
    .bind(ctx.sale_id)
    .bind(&rcp_num)
    .execute(&mut **tx)
    .await?;

    if ctx.sale_total > 0 {
        let existing_je: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM journal_entries WHERE tenant_id = $1 AND source_type = 'sale' AND source_id = $2 AND status = 'posted' LIMIT 1",
        )
        .bind(ctx.tenant_id)
        .bind(ctx.sale_id)
        .fetch_optional(&mut **tx)
        .await?;

        if existing_je.is_none() {
            let _ = ensure_default_accounts(tx, ctx.tenant_id).await;
            let debit_code = if ctx.pay_method == "cash" {
                "1000"
            } else {
                "1100"
            };
            let debit_acc: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM accounts WHERE tenant_id = $1 AND code = $2 LIMIT 1",
            )
            .bind(ctx.tenant_id)
            .bind(debit_code)
            .fetch_optional(&mut **tx)
            .await?;
            let rev_acc: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM accounts WHERE tenant_id = $1 AND code = '4000' LIMIT 1",
            )
            .bind(ctx.tenant_id)
            .fetch_optional(&mut **tx)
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
                    ON CONFLICT (tenant_id, source_type, source_id) WHERE source_id IS NOT NULL AND status = 'posted' DO NOTHING
                    "#,
                )
                .bind(je_id)
                .bind(ctx.tenant_id)
                .bind(ctx.outlet_id)
                .bind(&je_num)
                .bind(ctx.sale_id)
                .bind(format!("POS Sale {} (disc: {})", ctx.sale_ref, ctx.discount_minor))
                .bind(ctx.actor_user_id)
                .execute(&mut **tx)
                .await?;

                let posted_je: Option<Uuid> = sqlx::query_scalar(
                    "SELECT id FROM journal_entries WHERE tenant_id = $1 AND id = $2 LIMIT 1",
                )
                .bind(ctx.tenant_id)
                .bind(je_id)
                .fetch_optional(&mut **tx)
                .await?;

                if posted_je.is_some() {
                    sqlx::query(
                        "INSERT INTO journal_lines (id, tenant_id, journal_entry_id, account_id, debit_minor, credit_minor, description, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, 0, 'Cash/Clearing receipt', NOW(), NOW())",
                    )
                    .bind(Uuid::now_v7())
                    .bind(ctx.tenant_id)
                    .bind(je_id)
                    .bind(da)
                    .bind(ctx.sale_total)
                    .execute(&mut **tx)
                    .await?;

                    sqlx::query(
                        "INSERT INTO journal_lines (id, tenant_id, journal_entry_id, account_id, debit_minor, credit_minor, description, created_at, updated_at) VALUES ($1, $2, $3, $4, 0, $5, 'Sales revenue', NOW(), NOW())",
                    )
                    .bind(Uuid::now_v7())
                    .bind(ctx.tenant_id)
                    .bind(je_id)
                    .bind(ra)
                    .bind(ctx.sale_total)
                    .execute(&mut **tx)
                    .await?;
                }
            }
        }
    }

    Ok(())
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
    let lookup_sale_id: Uuid =
        sqlx::query_scalar("SELECT sale_id FROM payments WHERE tenant_id = $1 AND id = $2 LIMIT 1")
            .bind(ctx.tenant_id)
            .bind(payment_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| AppError::not_found("Payment not found.", "PAYMENT_NOT_FOUND"))?;

    // Consistent lock order: sales -> orders -> payments
    let sale_row = sqlx::query(
        "SELECT id, outlet_id, reference_number, total_minor, COALESCE(discount_minor, 0)::BIGINT AS discount_minor, status FROM sales WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(ctx.tenant_id)
    .bind(lookup_sale_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Sale not found.", "SALE_NOT_FOUND"))?;

    let sale_id: Uuid = sale_row.try_get("id")?;
    let sale_outlet_id: Uuid = sale_row.try_get("outlet_id")?;
    let sale_ref: String = sale_row.try_get("reference_number")?;
    let sale_total: i64 = sale_row.try_get("total_minor")?;
    let sale_discount: i64 = sale_row.try_get("discount_minor")?;
    let sale_status: String = sale_row.try_get("status")?;

    if !ctx.can_access_outlet(sale_outlet_id) {
        return Err(AppError::forbidden(
            "Anda tidak memiliki izin mengakses outlet transaksi ini.",
            "FORBIDDEN_OUTLET",
        ));
    }

    if has_qris_order(&mut tx, ctx.tenant_id, sale_id).await? {
        return Err(verification_required());
    }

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
    if current_status == "cancelled" || current_status == "refunded" || sale_status == "cancelled" {
        return Err(AppError::conflict(
            "Pembayaran sudah dibatalkan atau di-refund.",
            "PAYMENT_INVALID_STATE",
        ));
    }

    let amount: i64 = r.try_get("amount_minor")?;
    let method: String = r.try_get("method")?;
    let pay_ref: String = r.try_get("reference_number")?;
    let provider = r
        .try_get::<Option<String>, _>("provider")?
        .unwrap_or_else(|| "manual".to_string());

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
        if let Some(shift_id) = sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM shifts WHERE tenant_id = $1 AND outlet_id = $2 AND status = 'open' LIMIT 1",
        )
        .bind(ctx.tenant_id)
        .bind(sale_outlet_id)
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
            .bind(sale_outlet_id)
            .bind(shift_id)
            .bind(amount)
            .bind(payment_id.to_string())
            .bind(auth.user_id)
            .execute(&mut *tx)
            .await;
        }
    }

    ensure_sale_receipt_and_journal_if_paid(
        &mut tx,
        &PaidSaleJournalContext {
            tenant_id: ctx.tenant_id,
            sale_id,
            outlet_id: sale_outlet_id,
            sale_ref: &sale_ref,
            sale_total,
            discount_minor: sale_discount,
            pay_method: &method,
            actor_user_id: auth.user_id,
        },
    )
    .await?;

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
        return Err(AppError::validation_field(
            "amount_minor",
            "Refund amount must be > 0.",
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let sale = sqlx::query(
        "SELECT s.id, s.outlet_id FROM sales s JOIN payments p ON p.tenant_id=s.tenant_id AND p.sale_id=s.id
         WHERE p.tenant_id=$1 AND p.id=$2 FOR UPDATE OF s",
    ).bind(ctx.tenant_id).bind(payment_id).fetch_optional(&mut *tx).await?
        .ok_or_else(||AppError::not_found("Payment not found.", "PAYMENT_NOT_FOUND"))?;
    if !ctx.can_access_outlet(sale.try_get("outlet_id")?) {
        return Err(AppError::forbidden(
            "Akses outlet ditolak.",
            "FORBIDDEN_OUTLET",
        ));
    }
    sqlx::query("SELECT id FROM orders WHERE tenant_id=$1 AND sale_id=$2 ORDER BY id FOR UPDATE")
        .bind(ctx.tenant_id)
        .bind(sale.try_get::<Uuid, _>("id")?)
        .fetch_all(&mut *tx)
        .await?;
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
        refund_id.simple().to_string()[20..32].to_uppercase()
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
    let total_provider = row
        .try_get::<i64, _>("total_provider_amount_minor")
        .unwrap_or(0);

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

async fn validate_evidence_outlet(
    tx: &mut Transaction<'_, Postgres>,
    ctx: &TenantContext,
    outlet_id: Option<Uuid>,
) -> Result<(), AppError> {
    if outlet_id.is_some_and(|id| !ctx.can_access_outlet(id))
        || (outlet_id.is_none() && !ctx.is_owner() && ctx.outlet_access != "all")
    {
        return Err(AppError::forbidden(
            "Akses outlet ditolak.",
            "FORBIDDEN_OUTLET",
        ));
    }
    if let Some(outlet) = outlet_id {
        let owned: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM outlets WHERE tenant_id=$1 AND id=$2)")
                .bind(ctx.tenant_id)
                .bind(outlet)
                .fetch_one(&mut **tx)
                .await?;
        if !owned {
            return Err(AppError::validation_field(
                "outlet_id",
                "Outlet tidak valid.",
            ));
        }
    }
    Ok(())
}

async fn lock_evidence(
    tx: &mut Transaction<'_, Postgres>,
    tenant: Uuid,
    provider: &str,
    reference: &str,
) -> Result<(), AppError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('pay_recon_ev:' || $1::uuid::text), hashtext(lower($2) || ':' || $3))")
        .bind(tenant).bind(provider).bind(reference).execute(&mut **tx).await?;
    Ok(())
}

fn evidence_conflict() -> AppError {
    AppError::conflict(
        "Identitas atau nominal bukti tidak cocok. Perlu pemeriksaan merchant.",
        "EVIDENCE_CONFLICT",
    )
}

pub async fn reconcile_payment(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<ReconcilePaymentRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("payment.reconcile")?;

    let provider_raw = payload.provider.trim();
    if provider_raw.is_empty() {
        return Err(AppError::validation_field(
            "provider",
            "Penyedia pembayaran wajib diisi.",
        ));
    }
    let provider_norm = provider_raw.to_ascii_lowercase();
    let provider = provider_norm.as_str();
    let provider_ref = payload.provider_reference.trim();
    if provider_ref.is_empty() {
        return Err(AppError::validation_field(
            "provider_reference",
            "Referensi bukti penyedia wajib diisi.",
        ));
    }
    if payload.provider_amount_minor <= 0 {
        return Err(AppError::validation_field(
            "provider_amount_minor",
            "Nominal bukti penyedia harus lebih besar dari 0.",
        ));
    }

    let fee = payload.fee_amount_minor.unwrap_or(0).max(0);
    let net = (payload.provider_amount_minor - fee).max(0);
    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;

    // Consistent lock order across endpoints:
    // evidence_advisory_lock -> sales -> orders -> payments -> payment_reconciliations
    if payload.currency.as_deref().is_some_and(|c| c != "IDR") {
        return Err(evidence_conflict());
    }
    if payload
        .settlement_status
        .as_deref()
        .is_some_and(|v| v != "settled")
        || payload
            .payment_status
            .as_deref()
            .is_some_and(|v| v != "succeeded")
    {
        return Err(verification_required());
    }
    lock_evidence(&mut tx, ctx.tenant_id, provider, provider_ref).await?;

    if let Some(pid) = payload.payment_id {
        let sale_id: Uuid = sqlx::query_scalar(
            "SELECT sale_id FROM payments WHERE tenant_id = $1 AND id = $2 LIMIT 1",
        )
        .bind(ctx.tenant_id)
        .bind(pid)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::not_found("Payment not found.", "PAYMENT_NOT_FOUND"))?;

        let sale_row = sqlx::query(
            "SELECT id, outlet_id, reference_number, total_minor, COALESCE(discount_minor, 0)::BIGINT AS discount_minor, status FROM sales WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
        )
        .bind(ctx.tenant_id)
        .bind(sale_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::not_found("Sale not found.", "SALE_NOT_FOUND"))?;

        let sale_outlet_id: Uuid = sale_row.try_get("outlet_id")?;
        let sale_ref: String = sale_row.try_get("reference_number")?;
        let sale_total: i64 = sale_row.try_get("total_minor")?;
        let sale_discount: i64 = sale_row.try_get("discount_minor")?;
        let sale_status: String = sale_row.try_get("status")?;

        if !ctx.can_access_outlet(sale_outlet_id) {
            return Err(AppError::forbidden(
                "Anda tidak memiliki izin mengakses outlet transaksi ini.",
                "FORBIDDEN_OUTLET",
            ));
        }
        if let Some(req_outlet) = payload.outlet_id {
            if req_outlet != sale_outlet_id {
                return Err(AppError::validation_field(
                    "outlet_id",
                    "Outlet rekonsiliasi tidak sesuai dengan outlet transaksi.",
                ));
            }
        }

        let order_rows = sqlx::query(
            "SELECT id, status, payment_method, outlet_id FROM orders WHERE tenant_id = $1 AND sale_id = $2 ORDER BY id ASC FOR UPDATE",
        )
        .bind(ctx.tenant_id)
        .bind(sale_id)
        .fetch_all(&mut *tx)
        .await?;
        let mut has_cancelled_order = false;
        let mut linked_qris = false;
        let mut all_qris_here = true;
        for row in &order_rows {
            let is_qris = row
                .try_get::<String, _>("payment_method")?
                .trim()
                .eq_ignore_ascii_case("qris");
            linked_qris |= is_qris;
            all_qris_here &= is_qris && row.try_get::<Uuid, _>("outlet_id")? == sale_outlet_id;
            has_cancelled_order |= row
                .try_get::<String, _>("status")?
                .eq_ignore_ascii_case("cancelled");
        }

        let pay_row = sqlx::query(
            "SELECT amount_minor, status, currency, method, provider, provider_payment_id FROM payments WHERE tenant_id = $1 AND id = $2 AND sale_id = $3 FOR UPDATE",
        )
        .bind(ctx.tenant_id)
        .bind(pid)
        .bind(sale_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::not_found("Payment not found.", "PAYMENT_NOT_FOUND"))?;

        let expected: i64 = pay_row.try_get("amount_minor")?;
        let pay_status: String = pay_row.try_get("status")?;
        let pay_currency: String = pay_row.try_get("currency")?;
        let pay_method: String = pay_row.try_get("method")?;

        if linked_qris {
            if pay_method != "qris" || !all_qris_here {
                return Err(verification_required());
            }
            if payload
                .channel
                .as_deref()
                .is_some_and(|ch| !ch.trim().eq_ignore_ascii_case("qris"))
                || pay_row
                    .try_get::<Option<String>, _>("provider")?
                    .is_some_and(|p| !p.trim().eq_ignore_ascii_case(provider))
                || pay_row
                    .try_get::<Option<String>, _>("provider_payment_id")?
                    .is_some_and(|r| r.trim() != provider_ref)
            {
                return Err(evidence_conflict());
            }
        }
        let journal = PaidSaleJournalContext {
            tenant_id: ctx.tenant_id,
            sale_id,
            outlet_id: sale_outlet_id,
            sale_ref: &sale_ref,
            sale_total,
            discount_minor: sale_discount,
            pay_method: &pay_method,
            actor_user_id: auth.user_id,
        };

        let existing_pid_rec = sqlx::query(
            r#"
            SELECT id, provider, provider_reference, reconciliation_status, settlement_status
            FROM payment_reconciliations
            WHERE tenant_id = $1 AND payment_id = $2
            FOR UPDATE
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(pid)
        .fetch_all(&mut *tx)
        .await?;

        for pr in &existing_pid_rec {
            let pr_prov: String = pr.try_get("provider")?;
            let pr_ref: String = pr.try_get("provider_reference")?;
            let pr_status: String = pr.try_get("reconciliation_status")?;
            let pr_settle: String = pr.try_get("settlement_status")?;
            let same_evidence =
                pr_prov.trim().eq_ignore_ascii_case(provider) && pr_ref.trim() == provider_ref;
            if !same_evidence && pr_status == "matched" && pr_settle == "settled" {
                return Err(AppError::conflict(
                    "Transaksi ini sudah memiliki bukti rekonsiliasi sah yang berbeda. Perlu pemeriksaan selisih atau bukti ganda.",
                    "DUPLICATE_PAYMENT_EVIDENCE",
                ));
            }
        }

        let mut records = sqlx::query(
            r#"
            SELECT id, payment_id, reconciliation_status, settlement_status, expected_amount_minor, provider_amount_minor, outlet_id, currency, channel, provider, provider_reference, payment_status
            FROM payment_reconciliations
            WHERE tenant_id = $1
              AND LOWER(BTRIM(provider)) = LOWER($2)
              AND BTRIM(provider_reference) = $3
            FOR UPDATE
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(provider)
        .bind(provider_ref)
        .fetch_all(&mut *tx)
        .await?;

        if records.len() > 1 {
            return Err(evidence_conflict());
        }
        let existing_rec = records.pop();
        if let Some(ref er) = existing_rec {
            let er_id: Uuid = er.try_get("id")?;
            let er_pid: Option<Uuid> = er.try_get("payment_id")?;
            if er_pid.is_some() && er_pid != Some(pid) {
                return Err(AppError::conflict(
                    "Referensi bukti pembayaran sudah digunakan pada transaksi lain.",
                    "EVIDENCE_ALREADY_USED",
                ));
            }
            let recorded_outlet = er.try_get::<Option<Uuid>, _>("outlet_id")?;
            if er.try_get::<i64, _>("provider_amount_minor")? != payload.provider_amount_minor
                || er.try_get::<String, _>("currency")? != "IDR"
                || recorded_outlet.is_some_and(|v| v != sale_outlet_id)
                || (linked_qris && er_pid.is_none() && recorded_outlet.is_none())
                || er
                    .try_get::<Option<i64>, _>("expected_amount_minor")?
                    .is_some_and(|n| n != expected)
                || (linked_qris
                    && er
                        .try_get::<Option<String>, _>("channel")?
                        .is_some_and(|c| !c.trim().eq_ignore_ascii_case("qris")))
            {
                return Err(evidence_conflict());
            }
            let er_recon: String = er.try_get("reconciliation_status")?;
            let er_settle: String = er.try_get("settlement_status")?;
            if er_pid == Some(pid) && er_recon == "matched" && er_settle == "settled" {
                if linked_qris
                    && (pay_status != "succeeded"
                        || has_cancelled_order
                        || sale_status != "finalized"
                        || er
                            .try_get::<Option<String>, _>("payment_status")?
                            .as_deref()
                            != Some("succeeded"))
                {
                    return Err(verification_required());
                }
                if sale_status == "finalized" && !has_cancelled_order && pay_status == "succeeded" {
                    apply_reconciled_sale(&mut tx, &journal).await?;
                }
                tx.commit().await?;
                return Ok(ApiResponse::ok(
                    json!({
                        "id": er_id,
                        "reconciliation_status": er_recon,
                        "expected_amount_minor": er.try_get::<Option<i64>, _>("expected_amount_minor").ok().flatten(),
                        "provider_amount_minor": er.try_get::<i64, _>("provider_amount_minor").unwrap_or(payload.provider_amount_minor),
                        "idempotent_replay": true,
                    }),
                    Some("Payment already reconciled."),
                ));
            }
            // A retry is not evidence that a previously disputed or pending
            // settlement has changed. Only link a clean, unallocated import.
            if linked_qris
                && (er_recon != "unmatched" || er_settle != "settled" || er_pid.is_some())
            {
                return Err(verification_required());
            }
        }

        let is_match = expected == payload.provider_amount_minor
            && pay_currency == "IDR"
            && sale_status == "finalized"
            && !has_cancelled_order
            && matches!(pay_status.as_str(), "pending" | "processing" | "succeeded");
        let (status, settlement_status, mismatch_reason) = if is_match {
            ("matched", "settled", None)
        } else if sale_status == "cancelled" || has_cancelled_order {
            ("needs_review", "disputed", Some("order_cancelled"))
        } else if payload.provider_amount_minor > expected {
            (
                "needs_review",
                "disputed",
                Some("overpayment_requires_review"),
            )
        } else if payload.provider_amount_minor < expected {
            ("mismatched", "disputed", Some("underpayment"))
        } else {
            ("mismatched", "disputed", Some("currency_or_state_mismatch"))
        };

        let rec_id = existing_rec
            .as_ref()
            .and_then(|r| r.try_get::<Uuid, _>("id").ok())
            .unwrap_or_else(Uuid::now_v7);

        let (stored_provider, stored_ref) = match &existing_rec {
            Some(row) => (
                row.try_get::<String, _>("provider")?,
                row.try_get::<String, _>("provider_reference")?,
            ),
            None => (provider.to_owned(), provider_ref.to_owned()),
        };
        let upsert_res = sqlx::query(
            r#"
            INSERT INTO payment_reconciliations (
                id, tenant_id, outlet_id, payment_id, provider, provider_reference, channel,
                expected_amount_minor, provider_amount_minor, fee_amount_minor, net_amount_minor,
                currency, payment_status, settlement_status, reconciliation_status, mismatch_reason,
                reconciled_at, reconciled_by, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 'IDR', $12, $13, $14, $15, NOW(), $16, NOW(), NOW())
            ON CONFLICT (tenant_id, provider, provider_reference)
            DO UPDATE SET outlet_id = EXCLUDED.outlet_id,
                payment_id = EXCLUDED.payment_id,
                expected_amount_minor = EXCLUDED.expected_amount_minor,
                provider_amount_minor = EXCLUDED.provider_amount_minor,
                fee_amount_minor = EXCLUDED.fee_amount_minor,
                net_amount_minor = EXCLUDED.net_amount_minor,
                payment_status = EXCLUDED.payment_status,
                settlement_status = EXCLUDED.settlement_status,
                reconciliation_status = EXCLUDED.reconciliation_status,
                mismatch_reason = EXCLUDED.mismatch_reason,
                reconciled_at = NOW(),
                reconciled_by = EXCLUDED.reconciled_by,
                updated_at = NOW()
            WHERE (payment_reconciliations.payment_id IS NULL OR payment_reconciliations.payment_id = EXCLUDED.payment_id)
              AND payment_reconciliations.reconciliation_status <> 'matched'
            "#,
        )
        .bind(rec_id)
        .bind(ctx.tenant_id)
        .bind(sale_outlet_id)
        .bind(pid)
        .bind(&stored_provider)
        .bind(&stored_ref)
        .bind(&payload.channel)
        .bind(expected)
        .bind(payload.provider_amount_minor)
        .bind(fee)
        .bind(net)
        .bind(if is_match { "succeeded" } else { pay_status.as_str() })
        .bind(settlement_status)
        .bind(status)
        .bind(mismatch_reason)
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;

        if upsert_res.rows_affected() == 0 {
            return Err(AppError::conflict(
                "Referensi bukti pembayaran sudah digunakan pada transaksi lain.",
                "EVIDENCE_ALREADY_USED",
            ));
        }

        if is_match {
            if pay_status == "pending" || pay_status == "processing" {
                let already_settled: i64 = sqlx::query_scalar(
                    "SELECT COALESCE(SUM(amount_minor), 0)::BIGINT FROM payments WHERE tenant_id = $1 AND sale_id = $2 AND status IN ('succeeded', 'partially_refunded')",
                )
                .bind(ctx.tenant_id)
                .bind(sale_id)
                .fetch_one(&mut *tx)
                .await?;
                validate_payment_cap(sale_total, already_settled, expected)?;

                sqlx::query(
                    r#"
                    UPDATE payments
                    SET status = 'succeeded',
                        provider = COALESCE(provider, $3),
                        provider_payment_id = COALESCE(provider_payment_id, $4),
                        succeeded_at = COALESCE(succeeded_at, NOW()),
                        updated_at = NOW()
                    WHERE tenant_id = $1 AND id = $2
                    "#,
                )
                .bind(ctx.tenant_id)
                .bind(pid)
                .bind(provider)
                .bind(provider_ref)
                .execute(&mut *tx)
                .await?;

                let attempt_num: i32 = sqlx::query_scalar(
                    "SELECT COALESCE(MAX(attempt_number), 0)::INT + 1 FROM payment_attempts WHERE tenant_id = $1 AND payment_id = $2",
                )
                .bind(ctx.tenant_id)
                .bind(pid)
                .fetch_one(&mut *tx)
                .await?;

                sqlx::query(
                    r#"
                    INSERT INTO payment_attempts (
                        id, tenant_id, payment_id, attempt_number, status, provider,
                        provider_reference, requested_amount_minor, response_code,
                        requested_at, completed_at, created_at, updated_at
                    )
                    VALUES ($1, $2, $3, $4, 'succeeded', $5, $6, $7, '200', NOW(), NOW(), NOW(), NOW())
                    "#,
                )
                .bind(Uuid::now_v7())
                .bind(ctx.tenant_id)
                .bind(pid)
                .bind(attempt_num)
                .bind(provider)
                .bind(provider_ref)
                .bind(expected)
                .execute(&mut *tx)
                .await?;
            }

            apply_reconciled_sale(&mut tx, &journal).await?;
        }

        tx.commit().await?;

        return Ok(ApiResponse::ok(
            json!({
                "id": rec_id,
                "reconciliation_status": status,
                "expected_amount_minor": expected,
                "provider_amount_minor": payload.provider_amount_minor,
            }),
            Some(if is_match {
                "Payment reconciled."
            } else {
                "Payment reconciliation recorded with mismatch."
            }),
        ));
    }

    validate_evidence_outlet(&mut tx, &ctx, payload.outlet_id).await?;

    // A second import must not edit the amount or recipient of a stored proof.
    let mut existing = sqlx::query(
        "SELECT id, payment_id, reconciliation_status, provider_amount_minor, outlet_id, currency
         FROM payment_reconciliations WHERE tenant_id=$1
           AND LOWER(BTRIM(provider))=LOWER($2) AND BTRIM(provider_reference)=$3 FOR UPDATE",
    )
    .bind(ctx.tenant_id)
    .bind(provider)
    .bind(provider_ref)
    .fetch_all(&mut *tx)
    .await?;
    if existing.len() > 1 {
        return Err(evidence_conflict());
    }
    if let Some(row) = existing.pop() {
        if row.try_get::<Option<Uuid>, _>("payment_id")?.is_some()
            || row.try_get::<String, _>("reconciliation_status")? != "unmatched"
        {
            return Err(AppError::conflict(
                "Referensi bukti sudah digunakan.",
                "EVIDENCE_ALREADY_USED",
            ));
        }
        if row.try_get::<i64, _>("provider_amount_minor")? != payload.provider_amount_minor
            || row.try_get::<Option<Uuid>, _>("outlet_id")? != payload.outlet_id
            || row.try_get::<String, _>("currency")? != "IDR"
        {
            return Err(evidence_conflict());
        }
        let id: Uuid = row.try_get("id")?;
        tx.commit().await?;
        return Ok(ApiResponse::ok(
            json!({"id":id,"reconciliation_status":"unmatched",
            "expected_amount_minor":Value::Null,"provider_amount_minor":payload.provider_amount_minor,
            "idempotent_replay":true}),
            Some("Payment already recorded."),
        ));
    }
    let rec_id = Uuid::now_v7();

    let unmatched_upsert = sqlx::query(
        r#"
        INSERT INTO payment_reconciliations (
            id, tenant_id, outlet_id, payment_id, provider, provider_reference, channel,
            expected_amount_minor, provider_amount_minor, fee_amount_minor, net_amount_minor,
            currency, settlement_status, reconciliation_status, reconciled_at, reconciled_by, created_at, updated_at
        )
        VALUES ($1, $2, $3, NULL, $4, $5, $6, NULL, $7, $8, $9, 'IDR', 'settled', 'unmatched', NOW(), $10, NOW(), NOW())
        ON CONFLICT (tenant_id, provider, provider_reference) DO NOTHING
        "#,
    )
    .bind(rec_id)
    .bind(ctx.tenant_id)
    .bind(payload.outlet_id)
    .bind(provider)
    .bind(provider_ref)
    .bind(&payload.channel)
    .bind(payload.provider_amount_minor)
    .bind(fee)
    .bind(net)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;

    if unmatched_upsert.rows_affected() == 0 {
        return Err(AppError::conflict(
            "Referensi bukti pembayaran sudah tertaut pada transaksi terverifikasi.",
            "EVIDENCE_ALREADY_USED",
        ));
    }
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": rec_id,
            "reconciliation_status": "unmatched",
            "expected_amount_minor": Value::Null,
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
    let outlet_id = match body.get("outlet_id") {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            serde_json::from_value::<Uuid>(value.clone())
                .map_err(|_| AppError::validation_field("outlet_id", "Outlet tidak valid."))?,
        ),
    };
    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    validate_evidence_outlet(&mut tx, &ctx, outlet_id).await?;
    let mut rows = body["items"]
        .as_array()
        .or_else(|| body["records"].as_array())
        .cloned()
        .unwrap_or_default();

    // Acquire evidence locks in the same order for overlapping, reversed batches.
    rows.sort_by_cached_key(|item| {
        (
            item["provider"]
                .as_str()
                .unwrap_or("manual")
                .trim()
                .to_ascii_lowercase(),
            item["provider_reference"]
                .as_str()
                .unwrap_or_default()
                .trim()
                .to_owned(),
        )
    });
    let mut imported = 0usize;
    for item in &rows {
        let provider = item["provider"]
            .as_str()
            .unwrap_or("manual")
            .trim()
            .to_ascii_lowercase();
        let prov_ref = match item["provider_reference"].as_str() {
            Some(r) if !r.trim().is_empty() => r.trim(),
            _ => continue,
        };
        if provider.is_empty() {
            continue;
        }
        let prov_amt = item["provider_amount_minor"].as_i64().unwrap_or(0);
        if prov_amt <= 0
            || item
                .get("settlement_status")
                .is_some_and(|v| v.as_str() != Some("settled"))
            || item
                .get("payment_status")
                .is_some_and(|v| v.as_str() != Some("succeeded"))
            || item
                .get("currency")
                .is_some_and(|v| v.as_str() != Some("IDR"))
            || item.get("outlet_id").is_some_and(|v| {
                serde_json::from_value::<Option<Uuid>>(v.clone()).ok() != Some(outlet_id)
            })
        {
            return Err(evidence_conflict());
        }
        let fee_amt = item["fee_amount_minor"].as_i64().unwrap_or(0).max(0);
        let net_amt = (prov_amt - fee_amt).max(0);
        let channel = item["channel"].as_str();
        let rec_id = Uuid::now_v7();
        lock_evidence(&mut tx, ctx.tenant_id, &provider, prov_ref).await?;
        let known: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM payment_reconciliations WHERE tenant_id=$1
             AND LOWER(BTRIM(provider))=LOWER($2) AND BTRIM(provider_reference)=$3)",
        )
        .bind(ctx.tenant_id)
        .bind(&provider)
        .bind(prov_ref)
        .fetch_one(&mut *tx)
        .await?;
        if known {
            continue;
        }
        let res = sqlx::query(
            r#"
            INSERT INTO payment_reconciliations (
                id, tenant_id, outlet_id, provider, provider_reference, channel,
                provider_amount_minor, fee_amount_minor, net_amount_minor, currency,
                settlement_status, reconciliation_status, reconciled_at, reconciled_by,
                created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'IDR', 'settled', 'unmatched', NOW(), $10, NOW(), NOW())
            ON CONFLICT (tenant_id, provider, provider_reference) DO NOTHING
        "#,
        )
        .bind(rec_id)
        .bind(ctx.tenant_id)
        .bind(outlet_id)
        .bind(&provider)
        .bind(prov_ref)
        .bind(channel)
        .bind(prov_amt)
        .bind(fee_amt)
        .bind(net_amt)
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;
        if res.rows_affected() > 0 {
            imported += 1;
        }
    }
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "imported": imported }),
        Some("Batch imported."),
    ))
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
    let evidence = sqlx::query(
        "SELECT outlet_id,reconciliation_status FROM payment_reconciliations
        WHERE tenant_id=$1 AND id=$2 FOR UPDATE",
    )
    .bind(ctx.tenant_id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Bukti tidak ditemukan.", "RECONCILIATION_NOT_FOUND"))?;
    if evidence
        .try_get::<Option<Uuid>, _>("outlet_id")?
        .is_some_and(|oid| !ctx.can_access_outlet(oid))
    {
        return Err(AppError::forbidden(
            "Akses outlet ditolak.",
            "FORBIDDEN_OUTLET",
        ));
    }
    if evidence.try_get::<String, _>("reconciliation_status")? == "matched" {
        return Err(evidence_conflict());
    }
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
        assert!(matches!(
            err,
            AppError::Conflict {
                code: "OVERPAYMENT_CONFLICT",
                ..
            }
        ));
    }

    #[test]
    fn validate_refund_cap_blocks_over_refund() {
        assert!(validate_refund_cap(50_000, 20_000, 30_000).is_ok());
        let err = validate_refund_cap(50_000, 40_000, 20_000)
            .expect_err("must reject refund exceeding payment amount");
        assert!(matches!(
            err,
            AppError::Conflict {
                code: "REFUND_EXCEEDS_PAYMENT",
                ..
            }
        ));
    }
}
