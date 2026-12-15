use crate::{
    db::{begin_tenant_tx, write_audit_log},
    error::AppError,
    middleware_auth::{AuthUserContext, TenantContext},
    response::ApiResponse,
    security::{hash_password_argon2id, normalize_phone},
    AppState,
};
use axum::{
    extract::{Path, Query, State},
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
pub struct EmployeeListQuery {
    pub role: Option<String>,
    pub status: Option<String>,
    pub search: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateEmployeeRequest {
    pub name: String,
    pub email: String,
    pub phone_number: Option<String>,
    pub password: Option<String>,
    pub role_id: Option<Uuid>,
    pub role_slug: Option<String>,
    pub outlet_access: String,
    pub assigned_outlet_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateEmployeeRequest {
    pub name: Option<String>,
    pub phone_number: Option<String>,
    pub role_id: Option<Uuid>,
    pub role_slug: Option<String>,
    pub status: Option<String>,
    pub outlet_access: Option<String>,
    pub assigned_outlet_ids: Option<Vec<Uuid>>,
}

pub async fn list_roles(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("employee.manage")?;

    let rows = sqlx::query(
        "SELECT id, name, slug, description FROM roles WHERE slug != 'platform_superadmin' ORDER BY name ASC",
    )
    .fetch_all(&state.pool)
    .await?;

    let mut roles = Vec::with_capacity(rows.len());
    for r in rows {
        let role_id: Uuid = r.try_get("id")?;
        let perms = sqlx::query_scalar::<_, String>(
            "SELECT p.slug FROM permissions p INNER JOIN role_permissions rp ON rp.permission_id = p.id WHERE rp.role_id = $1 ORDER BY p.slug ASC",
        )
        .bind(role_id)
        .fetch_all(&state.pool)
        .await?;

        roles.push(json!({
            "id": role_id,
            "name": r.try_get::<String, _>("name")?,
            "slug": r.try_get::<String, _>("slug")?,
            "description": r.try_get::<Option<String>, _>("description")?,
            "permissions": perms,
        }));
    }

    Ok(ApiResponse::ok(roles, None))
}

pub async fn list_employees(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<EmployeeListQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("employee.manage")?;

    let search_pattern = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));

    let rows = sqlx::query(
        r#"
        SELECT
            m.id, m.tenant_id, m.user_id, m.role_id, m.status, m.outlet_access,
            m.assigned_outlet_ids, m.created_at,
            u.name AS user_name, u.email AS user_email, u.phone_number AS user_phone, u.is_active AS user_active,
            r.name AS role_name, r.slug AS role_slug
        FROM user_tenant_memberships m
        INNER JOIN users u ON u.id = m.user_id
        INNER JOIN roles r ON r.id = m.role_id
        WHERE m.tenant_id = $1
          AND ($2::text IS NULL OR r.slug = $2::text)
          AND ($3::text IS NULL OR m.status = $3::text)
          AND ($4::text IS NULL OR LOWER(u.name) LIKE $4::text OR LOWER(u.email) LIKE $4::text OR LOWER(COALESCE(u.phone_number, '')) LIKE $4::text)
        ORDER BY m.created_at DESC
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(query.role.as_deref())
    .bind(query.status.as_deref())
    .bind(&search_pattern)
    .fetch_all(&state.pool)
    .await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let created_at: Option<DateTime<Utc>> = r.try_get("created_at").ok().flatten();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "tenant_id": r.try_get::<Uuid, _>("tenant_id").ok(),
                "user_id": r.try_get::<Uuid, _>("user_id").ok(),
                "name": r.try_get::<String, _>("user_name").ok(),
                "email": r.try_get::<String, _>("user_email").ok(),
                "phone_number": r.try_get::<Option<String>, _>("user_phone").ok().flatten(),
                "role_id": r.try_get::<Uuid, _>("role_id").ok(),
                "role_name": r.try_get::<String, _>("role_name").ok(),
                "role": r.try_get::<String, _>("role_slug").ok(),
                "status": r.try_get::<String, _>("status").ok(),
                "is_active": r.try_get::<bool, _>("user_active").ok(),
                "outlet_access": r.try_get::<String, _>("outlet_access").ok(),
                "assigned_outlet_ids": r.try_get::<Option<Value>, _>("assigned_outlet_ids").ok().flatten().unwrap_or_else(|| json!([])),
                "created_at": created_at.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn create_employee(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreateEmployeeRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("employee.manage")?;

    let name = payload.name.trim();
    let email = payload.email.trim().to_lowercase();
    if name.is_empty() || email.is_empty() || !email.contains('@') {
        return Err(AppError::validation_field(
            "email",
            "Valid employee name and email are required.",
        ));
    }

    if payload.outlet_access != "all" && payload.outlet_access != "specific" {
        return Err(AppError::validation_field(
            "outlet_access",
            "outlet_access must be all or specific.",
        ));
    }

    let role_row = if let Some(rid) = payload.role_id {
        sqlx::query("SELECT id, name, slug FROM roles WHERE id = $1 AND slug != 'platform_superadmin' LIMIT 1")
            .bind(rid)
            .fetch_optional(&state.pool)
            .await?
    } else {
        let slug = payload.role_slug.as_deref().unwrap_or("cashier");
        sqlx::query("SELECT id, name, slug FROM roles WHERE slug = $1 AND slug != 'platform_superadmin' LIMIT 1")
            .bind(slug)
            .fetch_optional(&state.pool)
            .await?
    }
    .ok_or_else(|| AppError::validation_field("role_slug", "Invalid role selected."))?;

    let role_id: Uuid = role_row.try_get("id")?;
    let role_name: String = role_row.try_get("name")?;
    let role_slug: String = role_row.try_get("slug")?;

    let norm_phone = payload
        .phone_number
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(normalize_phone);

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;

    let existing_user: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM users WHERE LOWER(email) = $1 LIMIT 1")
            .bind(&email)
            .fetch_optional(&mut *tx)
            .await?;

    let user_id = if let Some(uid) = existing_user {
        let already_member: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM user_tenant_memberships WHERE tenant_id = $1 AND user_id = $2 LIMIT 1",
        )
        .bind(ctx.tenant_id)
        .bind(uid)
        .fetch_optional(&mut *tx)
        .await?;
        if already_member.is_some() {
            return Err(AppError::conflict(
                "This user is already an employee of this business.",
                "DUPLICATE_EMPLOYEE",
            ));
        }
        uid
    } else {
        let uid = Uuid::now_v7();
        let raw_pw = payload
            .password
            .as_deref()
            .filter(|s| s.len() >= 8)
            .unwrap_or("SeWaroeng123");
        let pw_hash = hash_password_argon2id(raw_pw)?;
        sqlx::query(
            r#"
            INSERT INTO users (id, name, email, phone_number, password, is_active, is_superadmin, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, true, false, NOW(), NOW())
            "#,
        )
        .bind(uid)
        .bind(name)
        .bind(&email)
        .bind(&norm_phone)
        .bind(&pw_hash)
        .execute(&mut *tx)
        .await?;
        uid
    };

    let membership_id = Uuid::now_v7();
    let assigned_json = json!(payload.assigned_outlet_ids.unwrap_or_default());

    sqlx::query(
        r#"
        INSERT INTO user_tenant_memberships (
            id, user_id, tenant_id, role_id, status, outlet_access, assigned_outlet_ids, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, 'active', $5, $6, NOW(), NOW())
        "#,
    )
    .bind(membership_id)
    .bind(user_id)
    .bind(ctx.tenant_id)
    .bind(role_id)
    .bind(&payload.outlet_access)
    .bind(&assigned_json)
    .execute(&mut *tx)
    .await?;

    write_audit_log(
        &mut tx,
        Some(ctx.tenant_id),
        Some(auth.user_id),
        "employee.added",
        "user_tenant_membership",
        Some(membership_id),
        None,
        Some(json!({ "email": email, "role": role_slug })),
        auth.request_id.as_deref(),
        auth.client_ip.as_deref(),
        auth.user_agent.as_deref(),
    )
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::success(
        json!({
            "id": membership_id,
            "tenant_id": ctx.tenant_id,
            "user_id": user_id,
            "name": name,
            "email": email,
            "phone_number": norm_phone,
            "role_id": role_id,
            "role_name": role_name,
            "role": role_slug,
            "status": "active",
            "outlet_access": payload.outlet_access,
            "assigned_outlet_ids": assigned_json,
        }),
        Some("Employee added successfully."),
        StatusCode::CREATED,
    ))
}

pub async fn show_employee(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("employee.manage")?;

    let r = sqlx::query(
        r#"
        SELECT m.id, m.tenant_id, m.user_id, m.role_id, m.status, m.outlet_access, m.assigned_outlet_ids,
               u.name AS user_name, u.email AS user_email, u.phone_number AS user_phone,
               r.name AS role_name, r.slug AS role_slug
        FROM user_tenant_memberships m
        INNER JOIN users u ON u.id = m.user_id
        INNER JOIN roles r ON r.id = m.role_id
        WHERE m.tenant_id = $1 AND m.id = $2
        LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::not_found("Employee not found.", "EMPLOYEE_NOT_FOUND"))?;

    Ok(ApiResponse::ok(
        json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "tenant_id": r.try_get::<Uuid, _>("tenant_id")?,
            "user_id": r.try_get::<Uuid, _>("user_id")?,
            "name": r.try_get::<String, _>("user_name")?,
            "email": r.try_get::<String, _>("user_email")?,
            "phone_number": r.try_get::<Option<String>, _>("user_phone")?,
            "role_id": r.try_get::<Uuid, _>("role_id")?,
            "role_name": r.try_get::<String, _>("role_name")?,
            "role": r.try_get::<String, _>("role_slug")?,
            "status": r.try_get::<String, _>("status")?,
            "outlet_access": r.try_get::<String, _>("outlet_access")?,
            "assigned_outlet_ids": r.try_get::<Option<Value>, _>("assigned_outlet_ids")?.unwrap_or_else(|| json!([])),
        }),
        None,
    ))
}

pub async fn update_employee(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateEmployeeRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("employee.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let existing = sqlx::query(
        "SELECT id, user_id, role_id, status, outlet_access, assigned_outlet_ids FROM user_tenant_memberships WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Employee not found.", "EMPLOYEE_NOT_FOUND"))?;

    let user_id: Uuid = existing.try_get("user_id")?;
    let mut role_id: Uuid = existing.try_get("role_id")?;

    if let Some(rid) = payload.role_id {
        role_id = rid;
    } else if let Some(ref slug) = payload.role_slug {
        if let Some(rid) = sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM roles WHERE slug = $1 AND slug != 'platform_superadmin' LIMIT 1",
        )
        .bind(slug)
        .fetch_optional(&mut *tx)
        .await?
        {
            role_id = rid;
        }
    }

    let status = payload
        .status
        .unwrap_or_else(|| existing.try_get("status").unwrap_or_else(|_| "active".to_string()));
    let outlet_access = payload
        .outlet_access
        .unwrap_or_else(|| existing.try_get("outlet_access").unwrap_or_else(|_| "all".to_string()));
    let assigned_ids = payload
        .assigned_outlet_ids
        .map(|v| json!(v))
        .unwrap_or_else(|| {
            existing
                .try_get::<Option<Value>, _>("assigned_outlet_ids")
                .ok()
                .flatten()
                .unwrap_or_else(|| json!([]))
        });

    if let Some(ref name) = payload.name {
        sqlx::query("UPDATE users SET name = $1, updated_at = NOW() WHERE id = $2")
            .bind(name.trim())
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
    }
    if let Some(ref phone) = payload.phone_number {
        sqlx::query("UPDATE users SET phone_number = $1, updated_at = NOW() WHERE id = $2")
            .bind(normalize_phone(phone))
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
    }

    sqlx::query(
        r#"
        UPDATE user_tenant_memberships
        SET role_id = $1, status = $2, outlet_access = $3, assigned_outlet_ids = $4, updated_at = NOW()
        WHERE id = $5 AND tenant_id = $6
        "#,
    )
    .bind(role_id)
    .bind(&status)
    .bind(&outlet_access)
    .bind(&assigned_ids)
    .bind(id)
    .bind(ctx.tenant_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    show_employee(State(state), headers, auth, Path(id)).await
}

pub async fn delete_employee(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("employee.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let row = sqlx::query(
        r#"
        SELECT m.id, r.slug AS role_slug
        FROM user_tenant_memberships m
        INNER JOIN roles r ON r.id = m.role_id
        WHERE m.tenant_id = $1 AND m.id = $2
        LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Employee not found.", "EMPLOYEE_NOT_FOUND"))?;

    let role_slug: String = row.try_get("role_slug")?;
    if role_slug == "owner" {
        return Err(AppError::forbidden(
            "Cannot remove the business owner.",
            "CANNOT_REMOVE_OWNER",
        ));
    }

    sqlx::query("DELETE FROM user_tenant_memberships WHERE id = $1 AND tenant_id = $2")
        .bind(id)
        .bind(ctx.tenant_id)
        .execute(&mut *tx)
        .await?;

    write_audit_log(
        &mut tx,
        Some(ctx.tenant_id),
        Some(auth.user_id),
        "employee.removed",
        "user_tenant_membership",
        Some(id),
        None,
        None,
        auth.request_id.as_deref(),
        auth.client_ip.as_deref(),
        auth.user_agent.as_deref(),
    )
    .await?;

    tx.commit().await?;
    Ok(ApiResponse::ok(json!([]), Some("Employee removed successfully.")))
}
