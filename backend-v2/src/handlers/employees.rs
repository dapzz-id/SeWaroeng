use crate::{
    db::{
        begin_tenant_tx, ensure_default_divisions, resolve_membership_permissions, write_audit_log,
    },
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
use sqlx::{PgPool, Postgres, Row, Transaction};
use std::collections::BTreeSet;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct EmployeeListQuery {
    pub role: Option<String>,
    pub division_id: Option<Uuid>,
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
    pub division_ids: Option<Vec<Uuid>>,
    pub custom_permissions: Option<Vec<String>>,
    pub outlet_access: Option<String>,
    pub assigned_outlet_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateEmployeeRequest {
    pub name: Option<String>,
    pub phone_number: Option<String>,
    pub password: Option<String>,
    pub role_id: Option<Uuid>,
    pub role_slug: Option<String>,
    pub division_ids: Option<Vec<Uuid>>,
    pub custom_permissions: Option<Vec<String>>,
    pub status: Option<String>,
    pub outlet_access: Option<String>,
    pub assigned_outlet_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertDivisionRequest {
    pub name: String,
    pub description: Option<String>,
    pub permissions: Vec<String>,
}

fn slugify_division(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.trim().to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "divisi".to_string()
    } else {
        trimmed
    }
}

fn require_employee_read(ctx: &TenantContext) -> Result<(), AppError> {
    if ctx.is_owner()
        || ctx.permissions.contains("employee.manage")
        || ctx.permissions.contains("employee.view")
    {
        Ok(())
    } else {
        Err(AppError::forbidden(
            "Anda tidak memiliki izin melihat data karyawan dan divisi.",
            "FORBIDDEN_PERMISSION",
        ))
    }
}

pub fn build_permissions_catalog() -> Value {
    json!([
        {
            "group": "Kasir & Penjualan",
            "items": [
                {
                    "key": "pos_sell",
                    "label": "Buka Kasir & Transaksi Penjualan",
                    "description": "Mencatat pesanan, memproses pembayaran, dan mencetak struk.",
                    "grants": ["pos.view", "pos.sell", "pos.create", "pos.finalize", "pos.history.view", "payment.view", "payment.create", "payment.process", "receipt.view", "receipt.reprint"]
                },
                {
                    "key": "pos_discount_cancel",
                    "label": "Beri Diskon, Batalkan Nota & Refund",
                    "description": "Memberikan potongan harga, void, atau pengembalian dana.",
                    "grants": ["pos.discount", "pos.cancel", "pos.refund", "pos.void", "payment.refund", "payment.cancel"]
                },
                {
                    "key": "shifts",
                    "label": "Buka / Tutup Kasir & Mutasi Laci",
                    "description": "Membuka shift kasir, mencatat kas masuk/keluar, dan tutup kasir.",
                    "grants": ["shift.view", "shift.open", "shift.close", "cash.view", "cash.in", "cash.out", "cash.adjust"]
                },
                {
                    "key": "orders_kds",
                    "label": "Pesanan Masuk & Dapur",
                    "description": "Melihat antrean pesanan dapur/barista dan memperbarui status siap.",
                    "grants": ["order.view", "order.manage"]
                },
                {
                    "key": "tables_bookings",
                    "label": "Daftar Meja, Denah & Reservasi",
                    "description": "Mengatur denah meja, QR meja, check-in, dan reservasi tamu.",
                    "grants": ["table.view", "table.manage", "booking.view", "booking.manage"]
                }
            ]
        },
        {
            "group": "Produk, Resep & Stok",
            "items": [
                {
                    "key": "catalog_view",
                    "label": "Lihat Daftar Produk & Harga",
                    "description": "Melihat katalog menu, barang jualan, dan harga.",
                    "grants": ["catalog.view"]
                },
                {
                    "key": "catalog_manage",
                    "label": "Tambah & Ubah Produk, Kategori, Harga",
                    "description": "Menambah produk baru, mengubah harga, dan mengatur kategori/opsi.",
                    "grants": ["catalog.view", "catalog.create", "catalog.update", "catalog.archive", "catalog.category.manage", "catalog.modifier.manage"]
                },
                {
                    "key": "recipes",
                    "label": "Resep & Modal Masak",
                    "description": "Melihat dan mengatur takaran bahan baku serta HPP per porsi.",
                    "grants": ["recipe.view", "recipe.cost.view", "recipe.create", "recipe.update", "recipe.publish", "recipe.archive"]
                },
                {
                    "key": "inventory_ops",
                    "label": "Stok Barang & Stock Opname (Gudang)",
                    "description": "Cek stok, ubah stok, buat stock opname (inti & eceran), dan transfer barang.",
                    "grants": ["inventory.view", "inventory.adjust", "inventory.opname.create", "inventory.opname.review", "inventory.transfer.create", "inventory.transfer.receive", "inventory.threshold.manage"]
                },
                {
                    "key": "inventory_approve",
                    "label": "Setujui Stock Opname & Lokasi Gudang",
                    "description": "Mengesahkan hasil stock opname dan mengelola gudang/lokasi stok.",
                    "grants": ["inventory.opname.approve", "inventory.transfer.approve", "inventory.location.manage"]
                },
                {
                    "key": "purchasing",
                    "label": "Belanja Stok & Pemasok (PO / GRN)",
                    "description": "Mengelola daftar pemasok, membuat PO, dan menerima kiriman barang.",
                    "grants": ["purchasing.view", "purchasing.supplier.manage", "purchasing.create", "purchasing.update", "purchasing.submit", "purchasing.approve", "purchasing.receive", "purchasing.cancel"]
                }
            ]
        },
        {
            "group": "Pelanggan, Keuangan & Pengaturan",
            "items": [
                {
                    "key": "customers_loyalty",
                    "label": "Pelanggan & Poin Loyalitas",
                    "description": "Mengelola data pelanggan, riwayat belanja, dan tukar poin/hadiah.",
                    "grants": ["customer.view", "customer.create", "customer.update", "customer.history.view", "loyalty.view", "loyalty.manage", "loyalty.adjust", "loyalty.redeem", "loyalty.report"]
                },
                {
                    "key": "finance",
                    "label": "Keuangan, Pengeluaran & Laporan",
                    "description": "Mencatat biaya operasional, melihat laba rugi, arus kas, dan dashboard.",
                    "grants": ["dashboard.view", "report.view", "finance.view", "finance.report.view", "finance.expense.view", "finance.expense.create", "finance.expense.update", "finance.expense.post", "finance.expense.reverse", "payment.reconcile"]
                },
                {
                    "key": "employees",
                    "label": "Kelola Karyawan, Divisi & Hak Akses",
                    "description": "Menambah/mengubah akun staf, divisi kerja, dan hak akses fitur.",
                    "grants": ["employee.view", "employee.manage"]
                },
                {
                    "key": "store_settings",
                    "label": "Pengaturan Usaha, Cabang & WhatsApp",
                    "description": "Mengubah profil toko, mengaktifkan/mematikan modul fitur, cabang, dan WhatsApp.",
                    "grants": ["outlet.view", "outlet.create", "outlet.update", "business.update", "tenant.update", "whatsapp.view", "whatsapp.manage", "whatsapp.send", "notification.view", "notification.read"]
                }
            ]
        }
    ])
}

pub async fn permissions_catalog(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    require_employee_read(&ctx)?;
    Ok(ApiResponse::ok(build_permissions_catalog(), None))
}

pub async fn list_roles(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    require_employee_read(&ctx)?;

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

// ==========================================
// DIVISIONS CRUD (Tenant-Scoped)
// ==========================================

pub async fn list_divisions(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    require_employee_read(&ctx)?;

    ensure_default_divisions(&state.pool, ctx.tenant_id).await?;

    let rows = sqlx::query(
        r#"
        SELECT d.id, d.name, d.slug, d.description, d.permissions, d.is_default, d.created_at,
               (SELECT COUNT(*) FROM membership_divisions md WHERE md.division_id = d.id) AS member_count
        FROM tenant_divisions d
        WHERE d.tenant_id = $1
        ORDER BY d.is_default DESC, d.name ASC
        "#,
    )
    .bind(ctx.tenant_id)
    .fetch_all(&state.pool)
    .await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let created: Option<DateTime<Utc>> = r.try_get("created_at").ok();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "name": r.try_get::<String, _>("name").ok(),
                "slug": r.try_get::<String, _>("slug").ok(),
                "description": r.try_get::<Option<String>, _>("description").ok().flatten(),
                "permissions": r.try_get::<Value, _>("permissions").unwrap_or_else(|_| json!([])),
                "is_default": r.try_get::<bool, _>("is_default").unwrap_or(false),
                "member_count": r.try_get::<i64, _>("member_count").unwrap_or(0),
                "created_at": created.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn create_division(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<UpsertDivisionRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("employee.manage")?;

    let name = payload.name.trim();
    if name.len() < 2 {
        return Err(AppError::validation_field(
            "name",
            "Nama divisi minimal 2 karakter.",
        ));
    }

    let clean_perms: BTreeSet<String> = payload
        .permissions
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let perms_vec: Vec<String> = clean_perms.into_iter().collect();

    let id = Uuid::now_v7();
    let base_slug = slugify_division(name);
    let exists_slug: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM tenant_divisions WHERE tenant_id = $1 AND slug = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(&base_slug)
    .fetch_optional(&state.pool)
    .await?;

    let slug = if exists_slug.is_some() {
        format!("{}-{}", base_slug, &id.to_string()[..6])
    } else {
        base_slug
    };

    sqlx::query(
        r#"
        INSERT INTO tenant_divisions (
            id, tenant_id, name, slug, description, permissions, is_default, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, false, NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(name)
    .bind(&slug)
    .bind(payload.description.as_deref().map(str::trim))
    .bind(json!(&perms_vec))
    .execute(&state.pool)
    .await?;

    Ok(ApiResponse::success(
        json!({
            "id": id,
            "name": name,
            "slug": slug,
            "description": payload.description,
            "permissions": perms_vec,
            "is_default": false,
            "member_count": 0,
        }),
        Some("Divisi berhasil dibuat."),
        StatusCode::CREATED,
    ))
}

pub async fn update_division(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(division_id): Path<Uuid>,
    Json(payload): Json<UpsertDivisionRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("employee.manage")?;

    let name = payload.name.trim();
    if name.len() < 2 {
        return Err(AppError::validation_field(
            "name",
            "Nama divisi minimal 2 karakter.",
        ));
    }

    let clean_perms: BTreeSet<String> = payload
        .permissions
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let perms_vec: Vec<String> = clean_perms.into_iter().collect();

    let updated = sqlx::query(
        r#"
        UPDATE tenant_divisions
        SET name = $3, description = $4, permissions = $5, updated_at = NOW()
        WHERE tenant_id = $1 AND id = $2
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(division_id)
    .bind(name)
    .bind(payload.description.as_deref().map(str::trim))
    .bind(json!(&perms_vec))
    .execute(&state.pool)
    .await?;

    if updated.rows_affected() == 0 {
        return Err(AppError::not_found(
            "Divisi tidak ditemukan.",
            "DIVISION_NOT_FOUND",
        ));
    }

    let member_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM membership_divisions WHERE division_id = $1")
            .bind(division_id)
            .fetch_one(&state.pool)
            .await?;

    Ok(ApiResponse::ok(
        json!({
            "id": division_id,
            "name": name,
            "description": payload.description,
            "permissions": perms_vec,
            "member_count": member_count,
        }),
        Some("Divisi dan hak aksesnya berhasil diperbarui."),
    ))
}

pub async fn delete_division(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(division_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("employee.manage")?;

    let deleted = sqlx::query("DELETE FROM tenant_divisions WHERE tenant_id = $1 AND id = $2")
        .bind(ctx.tenant_id)
        .bind(division_id)
        .execute(&state.pool)
        .await?;

    if deleted.rows_affected() == 0 {
        return Err(AppError::not_found(
            "Divisi tidak ditemukan.",
            "DIVISION_NOT_FOUND",
        ));
    }

    Ok(ApiResponse::ok(json!([]), Some("Divisi berhasil dihapus.")))
}

// ==========================================
// EMPLOYEES CRUD WITH MULTI-DIVISION + EXTRA USER PERMISSIONS
// ==========================================

async fn sync_membership_divisions(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: Uuid,
    membership_id: Uuid,
    division_ids: &[Uuid],
) -> Result<(), AppError> {
    sqlx::query("DELETE FROM membership_divisions WHERE membership_id = $1")
        .bind(membership_id)
        .execute(&mut **tx)
        .await?;

    for div_id in division_ids {
        let belongs: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM tenant_divisions WHERE id = $1 AND tenant_id = $2 LIMIT 1",
        )
        .bind(div_id)
        .bind(tenant_id)
        .fetch_optional(&mut **tx)
        .await?;

        if belongs.is_some() {
            sqlx::query(
                "INSERT INTO membership_divisions (membership_id, division_id, created_at) VALUES ($1, $2, NOW()) ON CONFLICT DO NOTHING",
            )
            .bind(membership_id)
            .bind(div_id)
            .execute(&mut **tx)
            .await?;
        }
    }

    Ok(())
}

async fn fetch_outlet_name_map(
    pool: &PgPool,
    tenant_id: Uuid,
) -> Result<Vec<(Uuid, String)>, AppError> {
    let mut tx = begin_tenant_tx(pool, tenant_id).await?;
    let rows = sqlx::query("SELECT id, name FROM outlets WHERE tenant_id = $1 ORDER BY name ASC")
        .bind(tenant_id)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;

    Ok(rows
        .into_iter()
        .filter_map(|r| {
            Some((
                r.try_get::<Uuid, _>("id").ok()?,
                r.try_get::<String, _>("name").ok()?,
            ))
        })
        .collect())
}

async fn format_employee_row(
    pool: &PgPool,
    r: &sqlx::postgres::PgRow,
    all_outlets: &[(Uuid, String)],
) -> Result<Value, AppError> {
    let membership_id: Uuid = r.try_get("id")?;
    let role_id: Uuid = r.try_get("role_id")?;
    let role_name: String = r.try_get("role_name")?;
    let role_slug: String = r.try_get("role_slug")?;
    let custom_perms_val: Option<Value> = r.try_get("custom_permissions")?;
    let outlet_access: String = r.try_get("outlet_access")?;
    let assigned_val: Value = r
        .try_get::<Option<Value>, _>("assigned_outlet_ids")?
        .unwrap_or_else(|| json!([]));

    let (divisions, extra_perms, effective_perms) = resolve_membership_permissions(
        pool,
        membership_id,
        role_id,
        &role_slug,
        custom_perms_val.as_ref(),
    )
    .await?;

    let division_ids: Vec<String> = divisions
        .iter()
        .filter_map(|d| d.get("id").and_then(Value::as_str).map(str::to_string))
        .collect();

    let assigned_ids: Vec<String> = assigned_val
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();

    let permitted_outlets: Vec<Value> = if outlet_access == "all" {
        all_outlets
            .iter()
            .map(|(oid, oname)| json!({ "id": oid, "name": oname }))
            .collect()
    } else {
        all_outlets
            .iter()
            .filter(|(oid, _)| assigned_ids.contains(&oid.to_string()))
            .map(|(oid, oname)| json!({ "id": oid, "name": oname }))
            .collect()
    };

    let created_at: Option<DateTime<Utc>> = r.try_get("created_at").ok().flatten();

    Ok(json!({
        "id": membership_id,
        "tenant_id": r.try_get::<Uuid, _>("tenant_id")?,
        "user_id": r.try_get::<Uuid, _>("user_id")?,
        "name": r.try_get::<String, _>("user_name")?,
        "email": r.try_get::<String, _>("user_email")?,
        "phone_number": r.try_get::<Option<String>, _>("user_phone")?,
        "role_id": role_id,
        "role_name": role_name,
        "role": {
            "id": role_id,
            "name": role_name,
            "slug": role_slug,
            "permissions": effective_perms,
        },
        "role_slug": role_slug,
        "divisions": divisions,
        "division_ids": division_ids,
        "custom_permissions": extra_perms,
        "effective_permissions": effective_perms,
        "status": r.try_get::<String, _>("status")?,
        "is_active": r.try_get::<bool, _>("user_active").unwrap_or(true),
        "outlet_access": outlet_access,
        "assigned_outlet_ids": assigned_val,
        "permitted_outlets": permitted_outlets,
        "created_at": created_at.map(|d| d.to_rfc3339()),
    }))
}

pub async fn list_employees(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<EmployeeListQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    require_employee_read(&ctx)?;

    ensure_default_divisions(&state.pool, ctx.tenant_id).await?;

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
            m.assigned_outlet_ids, m.custom_permissions, m.created_at,
            u.name AS user_name, u.email AS user_email, u.phone_number AS user_phone, u.is_active AS user_active,
            r.name AS role_name, r.slug AS role_slug
        FROM user_tenant_memberships m
        INNER JOIN users u ON u.id = m.user_id
        INNER JOIN roles r ON r.id = m.role_id
        WHERE m.tenant_id = $1
          AND ($2::text IS NULL OR r.slug = $2::text)
          AND ($3::text IS NULL OR m.status = $3::text)
          AND ($4::text IS NULL OR LOWER(u.name) LIKE $4::text OR LOWER(u.email) LIKE $4::text OR LOWER(COALESCE(u.phone_number, '')) LIKE $4::text)
          AND ($5::uuid IS NULL OR EXISTS (SELECT 1 FROM membership_divisions md WHERE md.membership_id = m.id AND md.division_id = $5::uuid))
        ORDER BY CASE WHEN r.slug = 'owner' THEN 0 ELSE 1 END, m.created_at DESC
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(query.role.as_deref())
    .bind(query.status.as_deref())
    .bind(&search_pattern)
    .bind(query.division_id)
    .fetch_all(&state.pool)
    .await?;

    let all_outlets = fetch_outlet_name_map(&state.pool, ctx.tenant_id).await?;
    let mut list = Vec::with_capacity(rows.len());
    for r in &rows {
        list.push(format_employee_row(&state.pool, r, &all_outlets).await?);
    }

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
            "Nama lengkap dan email karyawan yang valid wajib diisi.",
        ));
    }

    let outlet_access = payload.outlet_access.as_deref().unwrap_or("all");
    if outlet_access != "all" && outlet_access != "specific" {
        return Err(AppError::validation_field(
            "outlet_access",
            "Akses cabang harus 'all' atau 'specific'.",
        ));
    }

    let role_row = if let Some(rid) = payload.role_id {
        sqlx::query("SELECT id, name, slug FROM roles WHERE id = $1 AND slug != 'platform_superadmin' LIMIT 1")
            .bind(rid)
            .fetch_optional(&state.pool)
            .await?
    } else {
        let slug = payload.role_slug.as_deref().unwrap_or("staff");
        let found = sqlx::query("SELECT id, name, slug FROM roles WHERE slug = $1 AND slug != 'platform_superadmin' LIMIT 1")
            .bind(slug)
            .fetch_optional(&state.pool)
            .await?;
        if found.is_some() {
            found
        } else {
            sqlx::query("SELECT id, name, slug FROM roles WHERE slug = 'cashier' LIMIT 1")
                .fetch_optional(&state.pool)
                .await?
        }
    }
    .ok_or_else(|| AppError::validation_field("role_slug", "Peran karyawan tidak valid."))?;

    let role_id: Uuid = role_row.try_get("id")?;
    let role_slug: String = role_row.try_get("slug")?;

    let norm_phone = payload
        .phone_number
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(normalize_phone);

    let custom_perms: Vec<String> = payload
        .custom_permissions
        .unwrap_or_default()
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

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
                "Email tersebut sudah terdaftar sebagai karyawan di usaha ini.",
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
    let custom_json = json!(&custom_perms);

    sqlx::query(
        r#"
        INSERT INTO user_tenant_memberships (
            id, user_id, tenant_id, role_id, status, outlet_access, assigned_outlet_ids, custom_permissions, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, 'active', $5, $6, $7, NOW(), NOW())
        "#,
    )
    .bind(membership_id)
    .bind(user_id)
    .bind(ctx.tenant_id)
    .bind(role_id)
    .bind(outlet_access)
    .bind(&assigned_json)
    .bind(&custom_json)
    .execute(&mut *tx)
    .await?;

    let div_ids = payload.division_ids.unwrap_or_default();
    if !div_ids.is_empty() {
        sync_membership_divisions(&mut tx, ctx.tenant_id, membership_id, &div_ids).await?;
    }

    write_audit_log(
        &mut tx,
        Some(ctx.tenant_id),
        Some(auth.user_id),
        "employee.added",
        "user_tenant_membership",
        Some(membership_id),
        None,
        Some(json!({ "email": email, "role": role_slug, "division_ids": div_ids, "custom_permissions": custom_perms })),
        auth.request_id.as_deref(),
        auth.client_ip.as_deref(),
        auth.user_agent.as_deref(),
    )
    .await?;

    tx.commit().await?;

    let r = sqlx::query(
        r#"
        SELECT
            m.id, m.tenant_id, m.user_id, m.role_id, m.status, m.outlet_access,
            m.assigned_outlet_ids, m.custom_permissions, m.created_at,
            u.name AS user_name, u.email AS user_email, u.phone_number AS user_phone, u.is_active AS user_active,
            r.name AS role_name, r.slug AS role_slug
        FROM user_tenant_memberships m
        INNER JOIN users u ON u.id = m.user_id
        INNER JOIN roles r ON r.id = m.role_id
        WHERE m.tenant_id = $1 AND m.id = $2
        LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(membership_id)
    .fetch_one(&state.pool)
    .await?;

    let all_outlets = fetch_outlet_name_map(&state.pool, ctx.tenant_id).await?;
    let formatted = format_employee_row(&state.pool, &r, &all_outlets).await?;

    Ok(ApiResponse::success(
        formatted,
        Some("Karyawan berhasil ditambahkan."),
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
    require_employee_read(&ctx)?;

    let r = sqlx::query(
        r#"
        SELECT m.id, m.tenant_id, m.user_id, m.role_id, m.status, m.outlet_access,
               m.assigned_outlet_ids, m.custom_permissions, m.created_at,
               u.name AS user_name, u.email AS user_email, u.phone_number AS user_phone, u.is_active AS user_active,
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
    .ok_or_else(|| AppError::not_found("Karyawan tidak ditemukan.", "EMPLOYEE_NOT_FOUND"))?;

    let all_outlets = fetch_outlet_name_map(&state.pool, ctx.tenant_id).await?;
    let formatted = format_employee_row(&state.pool, &r, &all_outlets).await?;

    Ok(ApiResponse::ok(formatted, None))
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
        "SELECT id, user_id, role_id, status, outlet_access, assigned_outlet_ids, custom_permissions FROM user_tenant_memberships WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Karyawan tidak ditemukan.", "EMPLOYEE_NOT_FOUND"))?;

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

    let status = payload.status.unwrap_or_else(|| {
        existing
            .try_get("status")
            .unwrap_or_else(|_| "active".to_string())
    });
    let outlet_access = payload.outlet_access.unwrap_or_else(|| {
        existing
            .try_get("outlet_access")
            .unwrap_or_else(|_| "all".to_string())
    });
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

    let custom_perms_json = match payload.custom_permissions {
        Some(list) => {
            let clean: BTreeSet<String> = list
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            json!(clean.into_iter().collect::<Vec<_>>())
        }
        None => existing
            .try_get::<Option<Value>, _>("custom_permissions")
            .ok()
            .flatten()
            .unwrap_or_else(|| json!([])),
    };

    if let Some(ref name) = payload.name {
        let trimmed = name.trim();
        if !trimmed.is_empty() {
            sqlx::query("UPDATE users SET name = $1, updated_at = NOW() WHERE id = $2")
                .bind(trimmed)
                .bind(user_id)
                .execute(&mut *tx)
                .await?;
        }
    }
    if let Some(ref phone) = payload.phone_number {
        let trimmed = phone.trim();
        let val = if trimmed.is_empty() {
            None
        } else {
            Some(normalize_phone(trimmed))
        };
        sqlx::query("UPDATE users SET phone_number = $1, updated_at = NOW() WHERE id = $2")
            .bind(val)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
    }
    if let Some(ref raw_pw) = payload.password {
        if raw_pw.len() >= 8 {
            let pw_hash = hash_password_argon2id(raw_pw)?;
            sqlx::query("UPDATE users SET password = $1, updated_at = NOW() WHERE id = $2")
                .bind(&pw_hash)
                .bind(user_id)
                .execute(&mut *tx)
                .await?;
        }
    }

    sqlx::query(
        r#"
        UPDATE user_tenant_memberships
        SET role_id = $1, status = $2, outlet_access = $3, assigned_outlet_ids = $4, custom_permissions = $5, updated_at = NOW()
        WHERE id = $6 AND tenant_id = $7
        "#,
    )
    .bind(role_id)
    .bind(&status)
    .bind(&outlet_access)
    .bind(&assigned_ids)
    .bind(&custom_perms_json)
    .bind(id)
    .bind(ctx.tenant_id)
    .execute(&mut *tx)
    .await?;

    if let Some(ref div_ids) = payload.division_ids {
        sync_membership_divisions(&mut tx, ctx.tenant_id, id, div_ids).await?;
    }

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
    .ok_or_else(|| AppError::not_found("Karyawan tidak ditemukan.", "EMPLOYEE_NOT_FOUND"))?;

    let role_slug: String = row.try_get("role_slug")?;
    if role_slug == "owner" {
        return Err(AppError::forbidden(
            "Pemilik usaha utama tidak dapat dihapus.",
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
    Ok(ApiResponse::ok(
        json!([]),
        Some("Karyawan berhasil dihapus."),
    ))
}
