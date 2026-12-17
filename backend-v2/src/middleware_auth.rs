use crate::{error::AppError, security::parse_bearer_token, AppState};
use axum::{
    extract::FromRequestParts,
    http::{header::AUTHORIZATION, request::Parts},
};
use serde_json::Value;
use sqlx::Row;
use std::collections::HashSet;
use uuid::Uuid;

#[derive(Clone, Debug)]
pub struct AuthUserContext {
    pub user_id: Uuid,
    pub name: String,
    pub email: String,
    pub phone_number: Option<String>,
    pub is_active: bool,
    pub is_superadmin: bool,
    pub token_id: Uuid,
    pub device_id: Option<String>,
    pub device_name: String,
    pub platform: Option<String>,
    pub request_id: Option<String>,
    pub client_ip: Option<String>,
    pub user_agent: Option<String>,
}

impl FromRequestParts<AppState> for AuthUserContext {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| AppError::unauthorized("Unauthenticated.", "UNAUTHENTICATED"))?;

        let raw_token = auth_header
            .strip_prefix("Bearer ")
            .or_else(|| auth_header.strip_prefix("bearer "))
            .ok_or_else(|| {
                AppError::unauthorized("Invalid authorization scheme.", "UNAUTHENTICATED")
            })?;

        let (token_id_opt, token_hash) = parse_bearer_token(raw_token)
            .ok_or_else(|| AppError::unauthorized("Invalid bearer token.", "UNAUTHENTICATED"))?;

        let row = sqlx::query(
            r#"
            SELECT
                pat.id AS pat_id,
                pat.name AS pat_name,
                pat.device_id AS pat_device_id,
                pat.platform AS pat_platform,
                u.id AS user_id,
                u.name AS user_name,
                u.email AS user_email,
                u.phone_number AS user_phone,
                u.is_active AS user_is_active,
                u.is_superadmin AS user_is_superadmin
            FROM personal_access_tokens pat
            INNER JOIN users u ON u.id = pat.tokenable_id
            WHERE pat.token = $1
              AND pat.revoked_at IS NULL
              AND (pat.expires_at IS NULL OR pat.expires_at > NOW())
              AND ($2::uuid IS NULL OR pat.id = $2::uuid)
            LIMIT 1
            "#,
        )
        .bind(&token_hash)
        .bind(token_id_opt)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::unauthorized("Unauthenticated.", "UNAUTHENTICATED"))?;

        let is_active: bool = row.try_get("user_is_active")?;
        if !is_active {
            return Err(AppError::forbidden(
                "Account is deactivated. Please contact support.",
                "ACCOUNT_DEACTIVATED",
            ));
        }

        let pat_id: Uuid = row.try_get("pat_id")?;
        // Best-effort update of last_used_at
        let _ = sqlx::query("UPDATE personal_access_tokens SET last_used_at = NOW() WHERE id = $1")
            .bind(pat_id)
            .execute(&state.pool)
            .await;

        let request_id = parts
            .headers
            .get("x-request-id")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);

        let client_ip = parts
            .headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(',').next())
            .map(|s| s.trim().to_string());

        let user_agent = parts
            .headers
            .get("user-agent")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);

        Ok(AuthUserContext {
            user_id: row.try_get("user_id")?,
            name: row.try_get("user_name")?,
            email: row.try_get("user_email")?,
            phone_number: row.try_get("user_phone")?,
            is_active,
            is_superadmin: row.try_get("user_is_superadmin")?,
            token_id: pat_id,
            device_id: row.try_get("pat_device_id")?,
            device_name: row.try_get("pat_name")?,
            platform: row.try_get("pat_platform")?,
            request_id,
            client_ip,
            user_agent,
        })
    }
}

#[derive(Clone, Debug)]
pub struct TenantContext {
    pub tenant_id: Uuid,
    pub tenant_name: String,
    pub role_slug: String,
    pub outlet_access: String,
    pub assigned_outlet_ids: Vec<Uuid>,
    pub permissions: HashSet<String>,
}

impl TenantContext {
    pub fn is_owner(&self) -> bool {
        self.role_slug.eq_ignore_ascii_case("owner")
    }

    pub fn require_permission(&self, permission: &str) -> Result<(), AppError> {
        if self.is_owner()
            || self.permissions.contains(permission)
            || self.permissions.contains("*")
        {
            Ok(())
        } else {
            Err(AppError::forbidden(
                format!("Missing required permission: {permission}"),
                "FORBIDDEN_PERMISSION",
            ))
        }
    }

    pub fn can_access_outlet(&self, outlet_id: Uuid) -> bool {
        self.is_owner()
            || self.outlet_access == "all"
            || self.assigned_outlet_ids.contains(&outlet_id)
    }

    pub async fn from_headers(
        headers: &axum::http::HeaderMap,
        state: &AppState,
        user_id: Uuid,
    ) -> Result<Self, AppError> {
        let tenant_header = headers
            .get("x-tenant-id")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                AppError::bad_request(
                    "X-Tenant-ID header is required for tenant-scoped routes.",
                    "TENANT_CONTEXT_REQUIRED",
                )
            })?;

        let tenant_id = Uuid::parse_str(tenant_header).map_err(|_| {
            AppError::bad_request("X-Tenant-ID must be a valid UUID.", "INVALID_TENANT_ID")
        })?;

        let row = sqlx::query(
            r#"
            SELECT
                t.name AS tenant_name,
                t.is_active AS tenant_is_active,
                t.status AS tenant_status,
                m.id AS membership_id,
                m.role_id AS role_id,
                r.slug AS role_slug,
                m.outlet_access AS outlet_access,
                m.assigned_outlet_ids AS assigned_outlet_ids,
                m.custom_permissions AS custom_permissions
            FROM user_tenant_memberships m
            INNER JOIN tenants t ON t.id = m.tenant_id
            INNER JOIN roles r ON r.id = m.role_id
            WHERE m.user_id = $1
              AND m.tenant_id = $2
              AND m.status = 'active'
            LIMIT 1
            "#,
        )
        .bind(user_id)
        .bind(tenant_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| {
            AppError::forbidden(
                "Access denied to the requested business or business does not exist.",
                "TENANT_ACCESS_DENIED",
            )
        })?;

        let tenant_active: bool = row.try_get("tenant_is_active")?;
        let tenant_status: String = row.try_get("tenant_status")?;
        if tenant_status == "pending_verification" {
            return Err(AppError::forbidden(
                "Pendaftaran merchant Anda sedang menunggu verifikasi Admin.",
                "MERCHANT_PENDING_VERIFICATION",
            ));
        }
        if tenant_status == "rejected" {
            return Err(AppError::forbidden(
                "Pengajuan verifikasi merchant ditolak. Silakan periksa catatan Admin.",
                "MERCHANT_VERIFICATION_REJECTED",
            ));
        }
        if !tenant_active || tenant_status != "active" {
            return Err(AppError::forbidden(
                "This business is suspended or archived.",
                "BUSINESS_SUSPENDED",
            ));
        }

        let role_id: Uuid = row.try_get("role_id")?;
        let membership_id: Uuid = row.try_get("membership_id")?;
        let role_slug: String = row.try_get("role_slug")?;
        let custom_perms: Option<Value> = row.try_get("custom_permissions")?;

        let (_, _, effective_perms) = crate::db::resolve_membership_permissions(
            &state.pool,
            membership_id,
            role_id,
            &role_slug,
            custom_perms.as_ref(),
        )
        .await?;

        let permissions: HashSet<String> = effective_perms.into_iter().collect();

        let mut assigned_outlet_ids = Vec::new();
        if let Ok(Some(outlets_json)) = row.try_get::<Option<Value>, _>("assigned_outlet_ids") {
            if let Some(arr) = outlets_json.as_array() {
                for item in arr {
                    if let Some(s) = item.as_str() {
                        if let Ok(uid) = Uuid::parse_str(s) {
                            assigned_outlet_ids.push(uid);
                        }
                    }
                }
            }
        }

        Ok(TenantContext {
            tenant_id,
            tenant_name: row.try_get("tenant_name")?,
            role_slug,
            outlet_access: row.try_get("outlet_access")?,
            assigned_outlet_ids,
            permissions,
        })
    }
}
