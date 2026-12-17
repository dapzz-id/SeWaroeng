use crate::{
    error::AppError,
    security::{parse_bearer_token, sha256_hex},
    AppState,
};
use axum::{
    body::{to_bytes, Body},
    extract::State,
    http::{
        header::AUTHORIZATION, header::CONTENT_TYPE, HeaderMap, HeaderValue, Method, Request,
        StatusCode,
    },
    middleware::Next,
    response::Response,
};
use sqlx::{PgPool, Row};
use uuid::Uuid;

#[derive(Clone, Copy)]
pub(crate) struct ReprintReplay;

pub fn compute_request_fingerprint(method: &Method, path: &str, body: &[u8]) -> String {
    let mut input = Vec::with_capacity(method.as_str().len() + path.len() + body.len() + 2);
    input.extend_from_slice(method.as_str().as_bytes());
    input.push(b':');
    input.extend_from_slice(path.as_bytes());
    input.push(b':');
    input.extend_from_slice(body);
    let mut hasher = <sha2::Sha256 as sha2::Digest>::new();
    sha2::Digest::update(&mut hasher, &input);
    hex::encode(sha2::Digest::finalize(hasher))
}

async fn resolve_active_actor_user_id(
    pool: &PgPool,
    headers: &HeaderMap,
) -> Result<Option<Uuid>, AppError> {
    let Some(auth_header) = headers.get(AUTHORIZATION).and_then(|v| v.to_str().ok()) else {
        return Ok(None);
    };
    let Some(raw_token) = auth_header
        .strip_prefix("Bearer ")
        .or_else(|| auth_header.strip_prefix("bearer "))
    else {
        return Ok(None);
    };
    let Some((token_id_opt, token_hash)) = parse_bearer_token(raw_token) else {
        return Ok(None);
    };

    let user_id: Option<Uuid> = sqlx::query_scalar(
        r#"
        SELECT u.id
        FROM personal_access_tokens pat
        INNER JOIN users u ON u.id = pat.tokenable_id
        WHERE pat.token = $1
          AND pat.revoked_at IS NULL
          AND (pat.expires_at IS NULL OR pat.expires_at > NOW())
          AND ($2::uuid IS NULL OR pat.id = $2::uuid)
          AND u.is_active = true
        LIMIT 1
        "#,
    )
    .bind(&token_hash)
    .bind(token_id_opt)
    .fetch_optional(pool)
    .await?;

    Ok(user_id)
}

async fn authorize_idempotency_replay(
    pool: &PgPool,
    headers: &HeaderMap,
    tenant_id: Option<Uuid>,
    record_user_id: Option<Uuid>,
) -> Result<bool, AppError> {
    let has_auth = headers.contains_key(AUTHORIZATION);
    let has_tenant = headers
        .get("x-tenant-id")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .is_some();

    if !has_auth && !has_tenant && record_user_id.is_none() {
        return Ok(true);
    }

    let Some(actor_user_id) = resolve_active_actor_user_id(pool, headers).await? else {
        return Ok(false);
    };

    if let Some(owner_uid) = record_user_id {
        if owner_uid != actor_user_id {
            return Ok(false);
        }
    }

    if let Some(tid) = tenant_id {
        let has_active_membership: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS(
                SELECT 1
                FROM user_tenant_memberships m
                INNER JOIN tenants t ON t.id = m.tenant_id
                WHERE m.user_id = $1
                  AND m.tenant_id = $2
                  AND m.status = 'active'
                  AND t.is_active = true
                  AND t.status = 'active'
            )
            "#,
        )
        .bind(actor_user_id)
        .bind(tid)
        .fetch_one(pool)
        .await?;
        if !has_active_membership {
            return Ok(false);
        }
    }

    Ok(true)
}

/// Idempotency middleware for mutating requests carrying `Idempotency-Key`.
pub async fn idempotency_middleware(
    State(state): State<AppState>,
    req: Request<Body>,
    next: Next,
) -> Result<Response, AppError> {
    let method = req.method().clone();
    if method != Method::POST && method != Method::PUT && method != Method::PATCH {
        return Ok(next.run(req).await);
    }

    let Some(idem_key) = req
        .headers()
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
    else {
        return Ok(next.run(req).await);
    };

    let tenant_id = req
        .headers()
        .get("x-tenant-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| Uuid::parse_str(s.trim()).ok());

    let path = req.uri().path().to_string();
    let is_confirm_qris = path.ends_with("/confirm-qris");
    let (parts, body) = req.into_parts();
    let body_bytes = to_bytes(body, 16 * 1024 * 1024)
        .await
        .map_err(|_| AppError::bad_request("Request body too large.", "PAYLOAD_TOO_LARGE"))?;

    let fingerprint = compute_request_fingerprint(&method, &path, &body_bytes);

    let existing = if let Some(tid) = tenant_id {
        sqlx::query(
            r#"
            SELECT id, user_id, request_fingerprint, status, response_status, response_body
            FROM idempotency_records
            WHERE tenant_id = $1 AND idempotency_key = $2 AND expires_at > NOW()
            LIMIT 1
            "#,
        )
        .bind(tid)
        .bind(&idem_key)
        .fetch_optional(&state.pool)
        .await?
    } else {
        sqlx::query(
            r#"
            SELECT id, user_id, request_fingerprint, status, response_status, response_body
            FROM idempotency_records
            WHERE tenant_id IS NULL AND idempotency_key = $1 AND expires_at > NOW()
            LIMIT 1
            "#,
        )
        .bind(&idem_key)
        .fetch_optional(&state.pool)
        .await?
    };

    if let Some(row) = existing {
        let saved_fp: String = row.try_get("request_fingerprint")?;
        if saved_fp != fingerprint {
            return Err(AppError::conflict(
                "Idempotency-Key reused with a different request payload.",
                "IDEMPOTENCY_CONFLICT",
            ));
        }

        // Never replay cached /confirm-qris responses (prevents stale pre-patch "paid" replay
        // and enforces live table/outlet/tenant token validation & current DB state check).
        if is_confirm_qris {
            let rebuilt_req = Request::from_parts(parts, Body::from(body_bytes));
            return Ok(next.run(rebuilt_req).await);
        }

        let record_user_id: Option<Uuid> = row.try_get("user_id").ok().flatten();
        let status_str: String = row.try_get("status")?;
        if status_str == "completed"
            && authorize_idempotency_replay(&state.pool, &parts.headers, tenant_id, record_user_id)
                .await?
        {
            // A cached acknowledgement must never reopen a reversed QRIS payment.
            // Recheck live state, but do not increment the reprint count on replay.
            if path.ends_with("/complete-pickup")
                || path.ends_with("/payment-reconciliation/reconcile")
                || path.ends_with("/receipt/reprint")
            {
                let mut request = Request::from_parts(parts, Body::from(body_bytes));
                if path.ends_with("/receipt/reprint") {
                    request.extensions_mut().insert(ReprintReplay);
                }
                return Ok(next.run(request).await);
            }
            let code = row
                .try_get::<Option<i32>, _>("response_status")?
                .and_then(|c| StatusCode::from_u16(c as u16).ok())
                .unwrap_or(StatusCode::OK);
            let cached_body = row
                .try_get::<Option<String>, _>("response_body")?
                .unwrap_or_else(|| "{}".to_string());

            let mut builder = Response::builder()
                .status(code)
                .header(CONTENT_TYPE, "application/json");
            if let Ok(hv) = HeaderValue::from_str("true") {
                builder = builder.header("x-idempotency-replayed", hv);
            }
            return builder
                .body(Body::from(cached_body))
                .map_err(|e| AppError::Internal(format!("Replay error: {e}")));
        }
    } else if !is_confirm_qris {
        let actor_user_id = resolve_active_actor_user_id(&state.pool, &parts.headers)
            .await
            .ok()
            .flatten();
        // Reserve key best-effort (avoid breaking request if race insert occurs)
        let _ = sqlx::query(
            r#"
            INSERT INTO idempotency_records (
                id, tenant_id, user_id, idempotency_key, request_fingerprint, status, expires_at, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, 'processing', NOW() + INTERVAL '24 hours', NOW(), NOW())
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(tenant_id)
        .bind(actor_user_id)
        .bind(&idem_key)
        .bind(&fingerprint)
        .execute(&state.pool)
        .await;
    }

    let rebuilt_req = Request::from_parts(parts, Body::from(body_bytes));
    let response = next.run(rebuilt_req).await;
    if is_confirm_qris {
        return Ok(response);
    }

    let status = response.status();

    if status.is_success() {
        let (resp_parts, resp_body) = response.into_parts();
        let resp_bytes = to_bytes(resp_body, 8 * 1024 * 1024)
            .await
            .unwrap_or_default();
        let resp_text = String::from_utf8_lossy(&resp_bytes).to_string();

        if let Some(tid) = tenant_id {
            let _ = sqlx::query(
                r#"
                UPDATE idempotency_records
                SET status = 'completed', response_status = $1, response_body = $2, updated_at = NOW()
                WHERE tenant_id = $3 AND idempotency_key = $4
                "#,
            )
            .bind(status.as_u16() as i32)
            .bind(&resp_text)
            .bind(tid)
            .bind(&idem_key)
            .execute(&state.pool)
            .await;
        } else {
            let _ = sqlx::query(
                r#"
                UPDATE idempotency_records
                SET status = 'completed', response_status = $1, response_body = $2, updated_at = NOW()
                WHERE tenant_id IS NULL AND idempotency_key = $3
                "#,
            )
            .bind(status.as_u16() as i32)
            .bind(&resp_text)
            .bind(&idem_key)
            .execute(&state.pool)
            .await;
        }

        let _ = sha256_hex(""); // keep import clean
        return Ok(Response::from_parts(resp_parts, Body::from(resp_bytes)));
    }

    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_is_deterministic_and_sensitive_to_body() {
        let fp1 = compute_request_fingerprint(&Method::POST, "/api/v1/pos/sales", b"{\"a\":1}");
        let fp2 = compute_request_fingerprint(&Method::POST, "/api/v1/pos/sales", b"{\"a\":1}");
        let fp3 = compute_request_fingerprint(&Method::POST, "/api/v1/pos/sales", b"{\"a\":2}");
        assert_eq!(fp1, fp2);
        assert_ne!(fp1, fp3);
        assert_eq!(fp1.len(), 64);
    }
}
