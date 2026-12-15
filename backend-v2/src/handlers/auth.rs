use crate::{
    db::write_audit_log,
    error::AppError,
    middleware_auth::AuthUserContext,
    response::ApiResponse,
    security::{
        generate_sanctum_token, hash_password_argon2id, is_valid_indonesian_phone, mask_identity,
        normalize_phone, validate_password_policy, verify_dummy_password, verify_password,
    },
    AppState,
};
use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::Response,
    Json,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub name: String,
    pub email: String,
    pub phone_number: Option<String>,
    pub password: String,
    pub device_name: Option<String>,
    pub device_id: Option<String>,
    pub platform: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: Option<String>,
    pub phone_number: Option<String>,
    pub identity: Option<String>,
    pub password: String,
    pub device_name: Option<String>,
    pub device_id: Option<String>,
    pub platform: Option<String>,
}

fn header_str(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
}

fn client_ip(headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(|s| s.trim().to_string())
        .or_else(|| header_str(headers, "x-real-ip"))
}

pub async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<RegisterRequest>,
) -> Result<Response, AppError> {
    let name = payload.name.trim();
    if name.is_empty() || name.len() > 255 {
        return Err(AppError::validation_field(
            "name",
            "Name is required and must not exceed 255 characters.",
        ));
    }

    let email = payload.email.trim().to_lowercase();
    if email.is_empty() || !email.contains('@') || !email.contains('.') || email.len() > 255 {
        return Err(AppError::validation_field(
            "email",
            "Please provide a valid email address.",
        ));
    }

    if let Some(err) = validate_password_policy(&payload.password) {
        return Err(AppError::validation_field("password", err));
    }

    let mut normalized_phone: Option<String> = None;
    if let Some(raw_phone) = payload.phone_number.as_deref() {
        let trimmed = raw_phone.trim();
        if !trimmed.is_empty() {
            let norm = normalize_phone(trimmed);
            if !is_valid_indonesian_phone(&norm) {
                return Err(AppError::validation_field(
                    "phone_number",
                    "The provided phone number is not a valid Indonesian mobile number.",
                ));
            }
            normalized_phone = Some(norm);
        }
    }

    // Ensure unique email / phone before insert
    let existing_email: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM users WHERE LOWER(email) = $1 LIMIT 1")
            .bind(&email)
            .fetch_optional(&state.pool)
            .await?;
    if existing_email.is_some() {
        return Err(AppError::validation_field(
            "email",
            "The email has already been taken.",
        ));
    }

    if let Some(ref phone) = normalized_phone {
        let existing_phone: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM users WHERE phone_number = $1 LIMIT 1")
                .bind(phone)
                .fetch_optional(&state.pool)
                .await?;
        if existing_phone.is_some() {
            return Err(AppError::validation_field(
                "phone_number",
                "The phone number has already been taken.",
            ));
        }
    }

    let password_hash = hash_password_argon2id(&payload.password)?;
    let user_id = Uuid::now_v7();
    let (token_id, plain_text_token, token_sha256) = generate_sanctum_token();
    let device_name = payload
        .device_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Default Device")
        .to_string();
    let platform = payload
        .platform
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("unknown")
        .to_string();
    let ip = client_ip(&headers);
    let ua = header_str(&headers, "user-agent");
    let req_id = header_str(&headers, "x-request-id");

    let mut tx = state.pool.begin().await?;

    sqlx::query(
        r#"
        INSERT INTO users (
            id, name, email, phone_number, password, is_active, is_superadmin, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, true, false, NOW(), NOW())
        "#,
    )
    .bind(user_id)
    .bind(name)
    .bind(&email)
    .bind(&normalized_phone)
    .bind(&password_hash)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO personal_access_tokens (
            id, tokenable_type, tokenable_id, name, token, abilities,
            device_id, platform, ip_address, created_at, updated_at
        )
        VALUES ($1, 'App\\Models\\User', $2, $3, $4, '["*"]', $5, $6, $7, NOW(), NOW())
        "#,
    )
    .bind(token_id)
    .bind(user_id)
    .bind(&device_name)
    .bind(&token_sha256)
    .bind(&payload.device_id)
    .bind(&platform)
    .bind(&ip)
    .execute(&mut *tx)
    .await?;

    write_audit_log(
        &mut tx,
        None,
        Some(user_id),
        "auth.registered",
        "user",
        Some(user_id),
        None,
        Some(json!({
            "user_id": user_id,
            "email": email,
            "phone_number": normalized_phone,
            "device_id": payload.device_id,
        })),
        req_id.as_deref(),
        ip.as_deref(),
        ua.as_deref(),
    )
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::created(
        json!({
            "user": {
                "id": user_id,
                "name": name,
                "email": email,
                "phone_number": normalized_phone,
                "is_active": true,
                "is_superadmin": false,
            },
            "session": {
                "id": token_id,
                "device_id": payload.device_id,
                "device_name": device_name,
                "platform": platform,
                "expires_at": Value::Null,
            },
            "token": plain_text_token,
        }),
        Some("User registered successfully."),
    ))
}

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<LoginRequest>,
) -> Result<Response, AppError> {
    let raw_identity = payload
        .identity
        .as_deref()
        .or(payload.email.as_deref())
        .or(payload.phone_number.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            AppError::validation_field("identity", "Please provide an email or phone number.")
        })?;

    if payload.password.is_empty() || payload.password.len() > 128 {
        return Err(AppError::validation_field(
            "password",
            "Password is required and must not exceed 128 characters.",
        ));
    }

    let ip = client_ip(&headers).unwrap_or_else(|| "unknown".to_string());
    let ua = header_str(&headers, "user-agent");
    let req_id = header_str(&headers, "x-request-id");

    let rate_key = format!("login:{}|{}", raw_identity.to_lowercase(), ip);
    if let Some(retry_after) = state.login_rate_limiter.check_blocked(&rate_key) {
        return Err(AppError::RateLimited {
            retry_after_seconds: retry_after,
        });
    }

    let user_row = if raw_identity.contains('@') {
        sqlx::query(
            r#"
            SELECT id, name, email, phone_number, password, is_active, is_superadmin
            FROM users
            WHERE LOWER(email) = $1
            LIMIT 1
            "#,
        )
        .bind(raw_identity.to_lowercase())
        .fetch_optional(&state.pool)
        .await?
    } else {
        let norm_phone = normalize_phone(raw_identity);
        sqlx::query(
            r#"
            SELECT id, name, email, phone_number, password, is_active, is_superadmin
            FROM users
            WHERE phone_number = $1
            LIMIT 1
            "#,
        )
        .bind(norm_phone)
        .fetch_optional(&state.pool)
        .await?
    };

    let (password_valid, needs_rehash) = if let Some(ref row) = user_row {
        let stored_hash: String = row.try_get("password")?;
        verify_password(&payload.password, &stored_hash)
    } else {
        verify_dummy_password(&payload.password);
        (false, false)
    };

    let Some(user_row) = user_row else {
        state.login_rate_limiter.hit(&rate_key);
        let mut tx = state.pool.begin().await?;
        write_audit_log(
            &mut tx,
            None,
            None,
            "auth.login_failed",
            "user",
            None,
            None,
            Some(json!({ "attempted_identity": mask_identity(raw_identity) })),
            req_id.as_deref(),
            Some(&ip),
            ua.as_deref(),
        )
        .await?;
        tx.commit().await?;
        return Err(AppError::unauthorized(
            "Invalid credentials.",
            "INVALID_CREDENTIALS",
        ));
    };

    let user_id: Uuid = user_row.try_get("id")?;
    if !password_valid {
        state.login_rate_limiter.hit(&rate_key);
        let mut tx = state.pool.begin().await?;
        write_audit_log(
            &mut tx,
            None,
            None,
            "auth.login_failed",
            "user",
            Some(user_id),
            None,
            Some(json!({ "attempted_identity": mask_identity(raw_identity) })),
            req_id.as_deref(),
            Some(&ip),
            ua.as_deref(),
        )
        .await?;
        tx.commit().await?;
        return Err(AppError::unauthorized(
            "Invalid credentials.",
            "INVALID_CREDENTIALS",
        ));
    }

    let is_active: bool = user_row.try_get("is_active")?;
    if !is_active {
        return Err(AppError::forbidden(
            "Account is deactivated. Please contact support.",
            "ACCOUNT_DEACTIVATED",
        ));
    }

    state.login_rate_limiter.clear(&rate_key);

    let (token_id, plain_text_token, token_sha256) = generate_sanctum_token();
    let device_name = payload
        .device_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Default Device")
        .to_string();
    let platform = payload
        .platform
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("unknown")
        .to_string();

    let mut tx = state.pool.begin().await?;

    // Upgrade legacy bcrypt hash transparently to Argon2id on successful login
    if needs_rehash {
        let upgraded = hash_password_argon2id(&payload.password)?;
        sqlx::query("UPDATE users SET password = $1, updated_at = NOW() WHERE id = $2")
            .bind(upgraded)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
    }

    sqlx::query(
        r#"
        INSERT INTO personal_access_tokens (
            id, tokenable_type, tokenable_id, name, token, abilities,
            device_id, platform, ip_address, created_at, updated_at
        )
        VALUES ($1, 'App\\Models\\User', $2, $3, $4, '["*"]', $5, $6, $7, NOW(), NOW())
        "#,
    )
    .bind(token_id)
    .bind(user_id)
    .bind(&device_name)
    .bind(&token_sha256)
    .bind(&payload.device_id)
    .bind(&platform)
    .bind(&ip)
    .execute(&mut *tx)
    .await?;

    write_audit_log(
        &mut tx,
        None,
        Some(user_id),
        "auth.login",
        "user",
        Some(user_id),
        None,
        Some(json!({
            "device_id": payload.device_id,
            "device_name": device_name,
            "platform": platform,
        })),
        req_id.as_deref(),
        Some(&ip),
        ua.as_deref(),
    )
    .await?;

    tx.commit().await?;

    let tenants_rows = sqlx::query(
        r#"
        SELECT m.tenant_id, t.name AS tenant_name, r.slug AS role_slug, m.status
        FROM user_tenant_memberships m
        LEFT JOIN tenants t ON t.id = m.tenant_id
        LEFT JOIN roles r ON r.id = m.role_id
        WHERE m.user_id = $1
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await?;

    let tenants: Vec<Value> = tenants_rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.try_get::<Uuid, _>("tenant_id").ok(),
                "name": r.try_get::<Option<String>, _>("tenant_name").ok().flatten(),
                "role": r.try_get::<Option<String>, _>("role_slug").ok().flatten(),
                "status": r.try_get::<String, _>("status").ok(),
            })
        })
        .collect();

    Ok(ApiResponse::ok(
        json!({
            "user": {
                "id": user_id,
                "name": user_row.try_get::<String, _>("name")?,
                "email": user_row.try_get::<String, _>("email")?,
                "phone_number": user_row.try_get::<Option<String>, _>("phone_number")?,
                "is_active": is_active,
                "is_superadmin": user_row.try_get::<bool, _>("is_superadmin")?,
            },
            "session": {
                "id": token_id,
                "device_id": payload.device_id,
                "device_name": device_name,
                "platform": platform,
                "expires_at": Value::Null,
            },
            "token": plain_text_token,
            "tenants": tenants,
        }),
        Some("Authenticated successfully."),
    ))
}

pub async fn logout(
    State(state): State<AppState>,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let mut tx = state.pool.begin().await?;

    write_audit_log(
        &mut tx,
        None,
        Some(auth.user_id),
        "auth.logout",
        "personal_access_token",
        Some(auth.token_id),
        Some(json!({ "session_id": auth.token_id, "device_id": auth.device_id })),
        None,
        auth.request_id.as_deref(),
        auth.client_ip.as_deref(),
        auth.user_agent.as_deref(),
    )
    .await?;

    sqlx::query("DELETE FROM personal_access_tokens WHERE id = $1")
        .bind(auth.token_id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!([]),
        Some("Token revoked successfully."),
    ))
}

pub async fn auth_me(auth: AuthUserContext) -> Result<Response, AppError> {
    Ok(ApiResponse::ok(
        json!({
            "user": {
                "id": auth.user_id,
                "name": auth.name,
                "email": auth.email,
                "phone_number": auth.phone_number,
                "is_active": auth.is_active,
                "is_superadmin": auth.is_superadmin,
            },
            "session": {
                "id": auth.token_id,
                "device_id": auth.device_id,
                "device_name": auth.device_name,
                "platform": auth.platform,
                "expires_at": Value::Null,
            },
        }),
        None,
    ))
}

pub async fn me_with_memberships(
    State(state): State<AppState>,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let rows = sqlx::query(
        r#"
        SELECT
            m.id AS membership_id,
            m.tenant_id,
            t.name AS tenant_name,
            r.id AS role_id,
            r.slug AS role_slug,
            m.outlet_access,
            m.assigned_outlet_ids,
            m.custom_permissions
        FROM user_tenant_memberships m
        INNER JOIN tenants t ON t.id = m.tenant_id
        INNER JOIN roles r ON r.id = m.role_id
        WHERE m.user_id = $1 AND m.status = 'active'
        "#,
    )
    .bind(auth.user_id)
    .fetch_all(&state.pool)
    .await?;

    let mut memberships = Vec::new();
    for r in rows {
        let membership_id: Uuid = r.try_get("membership_id")?;
        let role_id: Uuid = r.try_get("role_id")?;
        let role_slug: String = r.try_get("role_slug")?;
        let custom_perms: Option<Value> = r.try_get("custom_permissions")?;
        let (divisions, extra_perms, perms) = crate::db::resolve_membership_permissions(
            &state.pool,
            membership_id,
            role_id,
            &role_slug,
            custom_perms.as_ref(),
        )
        .await?;

        memberships.push(json!({
            "id": membership_id,
            "tenant_id": r.try_get::<Uuid, _>("tenant_id")?,
            "tenant_name": r.try_get::<String, _>("tenant_name")?,
            "role": role_slug,
            "divisions": divisions,
            "custom_permissions": extra_perms,
            "outlet_access": r.try_get::<String, _>("outlet_access")?,
            "assigned_outlet_ids": r.try_get::<Option<Value>, _>("assigned_outlet_ids")?.unwrap_or_else(|| json!([])),
            "permissions": perms,
        }));
    }

    Ok(ApiResponse::ok(
        json!({
            "id": auth.user_id,
            "name": auth.name,
            "email": auth.email,
            "phone_number": auth.phone_number,
            "is_active": auth.is_active,
            "is_superadmin": auth.is_superadmin,
            "memberships": memberships,
        }),
        None,
    ))
}

pub async fn sessions(
    State(state): State<AppState>,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let rows = sqlx::query(
        r#"
        SELECT id, name, device_id, platform, ip_address, last_used_at, created_at
        FROM personal_access_tokens
        WHERE tokenable_id = $1 AND revoked_at IS NULL
        ORDER BY last_used_at DESC NULLS LAST, created_at DESC
        "#,
    )
    .bind(auth.user_id)
    .fetch_all(&state.pool)
    .await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let id: Uuid = r.try_get("id").unwrap_or_default();
            let last_used: Option<DateTime<Utc>> = r.try_get("last_used_at").ok().flatten();
            let created: Option<DateTime<Utc>> = r.try_get("created_at").ok().flatten();
            json!({
                "id": id,
                "device_name": r.try_get::<String, _>("name").ok(),
                "device_id": r.try_get::<Option<String>, _>("device_id").ok().flatten(),
                "platform": r.try_get::<Option<String>, _>("platform").ok().flatten(),
                "ip_address": r.try_get::<Option<String>, _>("ip_address").ok().flatten(),
                "last_used_at": last_used.map(|d| d.to_rfc3339()),
                "created_at": created.map(|d| d.to_rfc3339()),
                "is_current": id == auth.token_id,
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn revoke_session(
    State(state): State<AppState>,
    auth: AuthUserContext,
    Path(session_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let existing = sqlx::query(
        "SELECT id, device_id FROM personal_access_tokens WHERE id = $1 AND tokenable_id = $2 LIMIT 1",
    )
    .bind(session_id)
    .bind(auth.user_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("Session not found.", "SESSION_NOT_FOUND"))?;

    let device_id: Option<String> = existing.try_get("device_id")?;
    let mut tx = state.pool.begin().await?;
    write_audit_log(
        &mut tx,
        None,
        Some(auth.user_id),
        "auth.token_revoked",
        "personal_access_token",
        Some(session_id),
        Some(json!({ "session_id": session_id, "device_id": device_id })),
        None,
        auth.request_id.as_deref(),
        auth.client_ip.as_deref(),
        auth.user_agent.as_deref(),
    )
    .await?;

    sqlx::query("DELETE FROM personal_access_tokens WHERE id = $1")
        .bind(session_id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    Ok(ApiResponse::success(
        json!([]),
        Some("Session revoked successfully."),
        StatusCode::OK,
    ))
}
