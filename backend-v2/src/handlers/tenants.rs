use crate::{
    db::{
        begin_tenant_tx, ensure_default_accounts, resolve_membership_permissions, write_audit_log,
    },
    error::AppError,
    handlers::platform::convert_qris_static_to_dynamic_fallback,
    middleware_auth::{AuthUserContext, TenantContext},
    queue::enqueue_job_tx,
    response::ApiResponse,
    security::{
        encrypt_sensitive_pii, mask_nik, normalize_phone, sha256_hex, validate_image_data_url,
        validate_nib, validate_nik,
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
use serde_json::{json, Map, Value};
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreateTenantRequest {
    pub name: String,
    pub slug: Option<String>,
    pub business_type: Option<String>,
    pub outlet_name: Option<String>,
    pub outlet_code: Option<String>,
    pub outlet: Option<OutletNestedInput>,
    // KYC & Merchant Grouping + UU PDP No. 27/2022
    pub submit_for_verification: Option<bool>,
    pub owner_full_name: Option<String>,
    pub nik: Option<String>,
    pub nib: Option<String>,
    pub full_address: Option<String>,
    pub description: Option<String>,
    pub location_photos: Option<Vec<String>>,
    pub qris_static_image: Option<String>,
    pub merchant_qris_static: Option<String>,
    pub enabled_modules: Option<Value>,
    pub pdp_consent_accepted: Option<bool>,
    pub pdp_consent_version: Option<String>,
}

pub const SUPPORTED_BUSINESS_TYPES: &[&str] = &[
    "cafe_restaurant",
    "warung_makan",
    "minimarket",
    "toko_kelontong",
    "toko_bangunan",
    "distributor",
    "pedagang_umkm",
    "fnb",
    "retail",
    "service",
    "production",
    "online_seller",
];

pub fn nib_required_for_business_type(business_type: &str) -> bool {
    matches!(business_type, "minimarket" | "distributor")
}

pub fn default_modules_for_business_type(business_type: &str) -> Value {
    let is_culinary = matches!(business_type, "cafe_restaurant" | "warung_makan" | "fnb");
    let is_dining_floor = matches!(business_type, "cafe_restaurant" | "fnb");
    let is_retail_or_material = matches!(
        business_type,
        "minimarket"
            | "toko_kelontong"
            | "toko_bangunan"
            | "distributor"
            | "retail"
            | "pedagang_umkm"
    );
    let is_kitchen_production = is_culinary || business_type == "production";

    json!({
        "stock_opname": true,
        "purchasing": !matches!(business_type, "service"),
        "finance": true,
        "shifts": true,
        "customers_loyalty": true,
        "tables": is_dining_floor,
        "bookings": is_dining_floor,
        "orders_kds": is_culinary,
        "recipes": is_kitchen_production && !is_retail_or_material,
        "employees": !matches!(business_type, "pedagang_umkm"),
        "outlets": true,
        "whatsapp": true,
        "ai_copilot": true,
    })
}

#[derive(Debug, Deserialize)]
pub struct OutletNestedInput {
    pub name: Option<String>,
    pub code: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateTenantRequest {
    pub name: Option<String>,
    pub slug: Option<String>,
    pub business_type: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub description: Option<String>,
    pub address_line: Option<String>,
    pub city: Option<String>,
    pub province: Option<String>,
    pub postal_code: Option<String>,
    pub country_code: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub currency: Option<String>,
    pub timezone: Option<String>,
    pub status: Option<String>,
    pub settings: Option<Value>,
}

#[derive(Debug, Deserialize)]
pub struct CreateOutletRequest {
    pub name: String,
    pub code: Option<String>,
    pub address: Option<String>,
    pub address_line: Option<String>,
    pub city: Option<String>,
    pub province: Option<String>,
    pub postal_code: Option<String>,
    #[serde(alias = "phone")]
    pub phone_number: Option<String>,
    pub timezone: Option<String>,
    pub operating_hours: Option<Value>,
    pub settings: Option<Value>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateOutletRequest {
    pub name: Option<String>,
    pub address: Option<String>,
    pub address_line: Option<String>,
    pub city: Option<String>,
    pub province: Option<String>,
    pub postal_code: Option<String>,
    #[serde(alias = "phone")]
    pub phone_number: Option<String>,
    pub status: Option<String>,
    pub timezone: Option<String>,
    pub operating_hours: Option<Value>,
    pub settings: Option<Value>,
}

fn slugify(raw: &str) -> String {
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
        "warung".to_string()
    } else {
        trimmed
    }
}

pub async fn list_tenants(
    State(state): State<AppState>,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let rows = sqlx::query(
        r#"
        SELECT
            m.id AS membership_id, t.id, t.name, t.slug, t.code, t.business_type, t.status,
            t.currency, t.timezone, t.settings, t.address_line, t.description,
            m.role_id, r.slug AS role_slug, m.outlet_access,
            m.assigned_outlet_ids, m.custom_permissions,
            v.verification_status, v.nik_masked, v.nib, v.rejection_reason, v.created_at AS submitted_at
        FROM user_tenant_memberships m
        INNER JOIN tenants t ON t.id = m.tenant_id
        INNER JOIN roles r ON r.id = m.role_id
        LEFT JOIN merchant_verification_submissions v ON v.tenant_id = t.id
        WHERE m.user_id = $1
          AND m.status = 'active'
          AND (t.is_active = true OR t.status IN ('pending_verification', 'rejected'))
        ORDER BY t.created_at ASC
        "#,
    )
    .bind(auth.user_id)
    .fetch_all(&state.pool)
    .await?;

    let mut businesses = Vec::new();
    for r in rows {
        let membership_id: Uuid = r.try_get("membership_id")?;
        let role_id: Uuid = r.try_get("role_id")?;
        let role_slug: String = r.try_get("role_slug")?;
        let custom_perms: Option<Value> = r.try_get("custom_permissions")?;
        let (divisions, _extra, perms) = resolve_membership_permissions(
            &state.pool,
            membership_id,
            role_id,
            &role_slug,
            custom_perms.as_ref(),
        )
        .await?;

        let slug: Option<String> = r.try_get("slug")?;
        let code: String = r.try_get("code")?;
        let ver_status: Option<String> = r.try_get("verification_status").ok().flatten();
        let submitted_at: Option<DateTime<Utc>> = r.try_get("submitted_at").ok().flatten();
        let verification_obj = ver_status.map(|vs| {
            json!({
                "status": vs,
                "nik_masked": r.try_get::<Option<String>, _>("nik_masked").ok().flatten(),
                "nib": r.try_get::<Option<String>, _>("nib").ok().flatten(),
                "rejection_reason": r.try_get::<Option<String>, _>("rejection_reason").ok().flatten(),
                "submitted_at": submitted_at.map(|d| d.to_rfc3339()),
            })
        });

        businesses.push(json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "name": r.try_get::<String, _>("name")?,
            "slug": slug.unwrap_or(code),
            "business_type": r.try_get::<String, _>("business_type")?,
            "status": r.try_get::<String, _>("status")?,
            "address_line": r.try_get::<Option<String>, _>("address_line").ok().flatten(),
            "description": r.try_get::<Option<String>, _>("description").ok().flatten(),
            "currency": r.try_get::<String, _>("currency")?,
            "timezone": r.try_get::<String, _>("timezone")?,
            "settings": r.try_get::<Option<Value>, _>("settings")?.unwrap_or_else(|| json!({})),
            "role": role_slug,
            "divisions": divisions,
            "outlet_access": r.try_get::<String, _>("outlet_access")?,
            "assigned_outlet_ids": r.try_get::<Option<Value>, _>("assigned_outlet_ids")?.unwrap_or_else(|| json!([])),
            "permissions": perms,
            "verification": verification_obj,
        }));
    }

    Ok(ApiResponse::ok(businesses, None))
}

pub async fn create_tenant(
    State(state): State<AppState>,
    auth: AuthUserContext,
    Json(payload): Json<CreateTenantRequest>,
) -> Result<Response, AppError> {
    let name = payload.name.trim();
    if name.len() < 2 || name.len() > 255 {
        return Err(AppError::validation_field(
            "name",
            "Business name must be between 2 and 255 characters.",
        ));
    }

    let business_type = payload.business_type.as_deref().unwrap_or("fnb");
    if !SUPPORTED_BUSINESS_TYPES.contains(&business_type) {
        return Err(AppError::validation_field(
            "business_type",
            "Tipe bisnis tidak didukung.",
        ));
    }

    let is_kyc_flow = payload.submit_for_verification.unwrap_or(false)
        || payload.nik.is_some()
        || payload.pdp_consent_accepted.is_some();

    let mut tenant_status = "active".to_string();
    let mut kyc_data: Option<(
        String,
        String,
        String,
        String,
        Option<String>,
        String,
        String,
        Vec<String>,
        Option<String>,
        String,
    )> = None;

    if is_kyc_flow {
        if payload.pdp_consent_accepted != Some(true) {
            return Err(AppError::validation_field(
                "pdp_consent_accepted",
                "Anda wajib menyetujui pembagian dan pemrosesan data pribadi sesuai UU PDP No. 27 Tahun 2022 untuk verifikasi kebenaran data.",
            ));
        }

        let owner_full_name = payload
            .owner_full_name
            .as_deref()
            .map(str::trim)
            .filter(|s| s.len() >= 3 && s.len() <= 160)
            .ok_or_else(|| {
                AppError::validation_field(
                    "owner_full_name",
                    "Nama lengkap pemilik sesuai KTP wajib diisi (minimal 3 karakter).",
                )
            })?
            .to_string();

        let nik_raw = payload.nik.as_deref().unwrap_or("");
        let nik_clean = validate_nik(nik_raw)?;
        let nik_masked = mask_nik(&nik_clean);
        let nik_blind_hash = sha256_hex(&nik_clean);
        let nik_encrypted = encrypt_sensitive_pii(&nik_clean, &state.config.pii_encryption_key)?;

        let nib_required = nib_required_for_business_type(business_type);
        let nib_clean = validate_nib(payload.nib.as_deref(), nib_required)?;

        let full_address = payload
            .full_address
            .as_deref()
            .map(str::trim)
            .filter(|s| s.len() >= 10)
            .ok_or_else(|| {
                AppError::validation_field(
                    "full_address",
                    "Alamat lengkap lokasi usaha wajib diisi minimal 10 karakter.",
                )
            })?
            .to_string();

        let description = payload
            .description
            .as_deref()
            .map(str::trim)
            .filter(|s| s.len() >= 10)
            .ok_or_else(|| {
                AppError::validation_field(
                    "description",
                    "Deskripsi usaha wajib diisi minimal 10 karakter.",
                )
            })?
            .to_string();

        let raw_photos = payload.location_photos.clone().unwrap_or_default();
        if raw_photos.is_empty() {
            return Err(AppError::validation_field(
                "location_photos",
                "Foto lokasi usaha wajib diunggah (minimal 1 gambar, maksimal 2 gambar).",
            ));
        }
        if raw_photos.len() > 2 {
            return Err(AppError::validation_field(
                "location_photos",
                "Foto lokasi usaha maksimal 2 gambar.",
            ));
        }
        let mut validated_photos = Vec::with_capacity(raw_photos.len());
        for photo in raw_photos {
            validated_photos.push(validate_image_data_url(
                &photo,
                "location_photos",
                2_400_000,
            )?);
        }

        let qris_img = match payload
            .qris_static_image
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(img) => Some(validate_image_data_url(
                img,
                "qris_static_image",
                2_400_000,
            )?),
            None => None,
        };

        let consent_ver = payload
            .pdp_consent_version
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("UU-PDP-27-2022-v1")
            .to_string();

        tenant_status = "pending_verification".to_string();
        kyc_data = Some((
            owner_full_name,
            nik_encrypted,
            nik_masked,
            nik_blind_hash,
            nib_clean,
            full_address,
            description,
            validated_photos,
            qris_img,
            consent_ver,
        ));
    }

    let resolved_modules = payload
        .enabled_modules
        .clone()
        .unwrap_or_else(|| default_modules_for_business_type(business_type));

    let mut initial_settings_map = Map::new();
    initial_settings_map.insert("enabled_modules".to_string(), resolved_modules);
    if let Some(ref raw_qris) = payload.merchant_qris_static {
        let trimmed = raw_qris.trim();
        if !trimmed.is_empty() {
            convert_qris_static_to_dynamic_fallback(trimmed, 1000).map_err(|_| {
                AppError::validation_field(
                    "merchant_qris_static",
                    "Payload QRIS statis toko tidak valid (wajib standar EMVCo).",
                )
            })?;
            initial_settings_map.insert(
                "merchant_qris_static".to_string(),
                Value::String(trimmed.to_string()),
            );
        }
    }
    let initial_settings = Value::Object(initial_settings_map);

    let base_slug = slugify(payload.slug.as_deref().unwrap_or(name));
    let unique_suffix = &Uuid::now_v7().to_string()[..6];
    let slug = format!("{base_slug}-{unique_suffix}");
    let code = format!(
        "{}-{}",
        base_slug
            .to_uppercase()
            .replace('-', "")
            .chars()
            .take(6)
            .collect::<String>(),
        unique_suffix.to_uppercase()
    );

    let tenant_id = Uuid::now_v7();
    let outlet_id = Uuid::now_v7();
    let membership_id = Uuid::now_v7();
    let outlet_name = payload
        .outlet
        .as_ref()
        .and_then(|o| o.name.as_deref())
        .or(payload.outlet_name.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Outlet Pusat")
        .to_string();
    let outlet_code = payload
        .outlet
        .as_ref()
        .and_then(|o| o.code.as_deref())
        .or(payload.outlet_code.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("OUT-01")
        .to_string();

    let owner_role_id: Uuid =
        sqlx::query_scalar("SELECT id FROM roles WHERE slug = 'owner' LIMIT 1")
            .fetch_optional(&state.pool)
            .await?
            .ok_or_else(|| AppError::Internal("Owner role missing from database.".to_string()))?;

    let mut tx = begin_tenant_tx(&state.pool, tenant_id).await?;

    let addr_opt = kyc_data.as_ref().map(|k| k.5.clone()).or_else(|| {
        payload
            .full_address
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    });
    let desc_opt = kyc_data.as_ref().map(|k| k.6.clone()).or_else(|| {
        payload
            .description
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    });

    sqlx::query(
        r#"
        INSERT INTO tenants (
            id, name, slug, code, business_type, owner_user_id,
            description, address_line,
            status, is_active, currency, timezone, settings, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, true, 'IDR', 'Asia/Jakarta', $10, NOW(), NOW())
        "#,
    )
    .bind(tenant_id)
    .bind(name)
    .bind(&slug)
    .bind(&code)
    .bind(business_type)
    .bind(auth.user_id)
    .bind(&desc_opt)
    .bind(&addr_opt)
    .bind(&tenant_status)
    .bind(&initial_settings)
    .execute(&mut *tx)
    .await?;

    let mut verification_summary: Option<Value> = None;
    if let Some((
        owner_full_name,
        nik_encrypted,
        nik_masked,
        nik_blind_hash,
        nib_clean,
        full_address,
        description,
        validated_photos,
        qris_img,
        consent_ver,
    )) = kyc_data
    {
        let sub_id = Uuid::now_v7();
        sqlx::query(
            r#"
            INSERT INTO merchant_verification_submissions (
                id, tenant_id, submitted_by_user_id, business_type, owner_full_name,
                nik_encrypted, nik_masked, nik_blind_hash, nib,
                full_address, business_description, location_photos, qris_static_image,
                pdp_consent_accepted, pdp_consent_version, pdp_consent_at,
                pdp_consent_ip, pdp_consent_user_agent, verification_status,
                created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, true, $14, NOW(), $15, $16, 'pending_verification', NOW(), NOW())
            "#,
        )
        .bind(sub_id)
        .bind(tenant_id)
        .bind(auth.user_id)
        .bind(business_type)
        .bind(&owner_full_name)
        .bind(&nik_encrypted)
        .bind(&nik_masked)
        .bind(&nik_blind_hash)
        .bind(&nib_clean)
        .bind(&full_address)
        .bind(&description)
        .bind(json!(validated_photos))
        .bind(&qris_img)
        .bind(&consent_ver)
        .bind(auth.client_ip.as_deref())
        .bind(auth.user_agent.as_deref())
        .execute(&mut *tx)
        .await?;

        let _ = enqueue_job_tx(
            &mut tx,
            "notifications",
            "notification.app",
            Some(tenant_id),
            json!({
                "type": "merchant_kyc_submitted",
                "title": format!("Pengajuan Verifikasi Merchant {name}"),
                "message": "Data KYC dan lokasi usaha Anda diterima dengan persetujuan UU PDP No. 27/2022 dan sedang menunggu verifikasi Admin.",
                "severity": "info",
            }),
        )
        .await;

        verification_summary = Some(json!({
            "id": sub_id,
            "status": "pending_verification",
            "nik_masked": nik_masked,
            "nib": nib_clean,
            "pdp_consent_version": consent_ver,
        }));
    }

    sqlx::query(
        r#"
        INSERT INTO outlets (
            id, tenant_id, name, code, status, is_active, timezone, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, 'active', true, 'Asia/Jakarta', NOW(), NOW())
        "#,
    )
    .bind(outlet_id)
    .bind(tenant_id)
    .bind(&outlet_name)
    .bind(&outlet_code)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO user_tenant_memberships (
            id, user_id, tenant_id, role_id, status, outlet_access, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, 'active', 'all', NOW(), NOW())
        "#,
    )
    .bind(membership_id)
    .bind(auth.user_id)
    .bind(tenant_id)
    .bind(owner_role_id)
    .execute(&mut *tx)
    .await?;

    let loc_id = Uuid::now_v7();
    // Seed default inventory location for immediate POS & Stock Opname readiness
    sqlx::query(
        r#"
        INSERT INTO inventory_locations (
            id, tenant_id, outlet_id, name, code, type, is_active, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, 'outlet', true, NOW(), NOW())
        "#,
    )
    .bind(loc_id)
    .bind(tenant_id)
    .bind(outlet_id)
    .bind(format!("Gudang {outlet_name}"))
    .bind(format!("LOC-{outlet_code}"))
    .execute(&mut *tx)
    .await?;

    sqlx::query("UPDATE outlets SET default_pos_location_id = $1 WHERE id = $2")
        .bind(loc_id)
        .bind(outlet_id)
        .execute(&mut *tx)
        .await?;

    ensure_default_accounts(&mut tx, tenant_id).await?;

    write_audit_log(
        &mut tx,
        Some(tenant_id),
        Some(auth.user_id),
        "business.created",
        "tenant",
        Some(tenant_id),
        None,
        Some(json!({ "name": name, "slug": slug, "business_type": business_type })),
        auth.request_id.as_deref(),
        auth.client_ip.as_deref(),
        auth.user_agent.as_deref(),
    )
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::created(
        json!({
            "tenant": {
                "id": tenant_id,
                "name": name,
                "slug": slug,
                "business_type": business_type,
                "status": tenant_status,
                "address_line": addr_opt,
                "description": desc_opt,
                "currency": "IDR",
                "timezone": "Asia/Jakarta",
                "settings": initial_settings,
                "verification": verification_summary,
            },
            "outlet": {
                "id": outlet_id,
                "name": outlet_name,
                "code": outlet_code,
                "status": "active",
            },
            "membership": {
                "id": membership_id,
                "role": "owner",
                "status": "active",
                "outlet_access": "all",
            },
        }),
        Some(if tenant_status == "pending_verification" {
            "Pendaftaran merchant dikirim. Menunggu verifikasi Admin."
        } else {
            "Business and initial outlet created successfully."
        }),
    ))
}

pub async fn show_tenant(
    State(state): State<AppState>,
    auth: AuthUserContext,
    Path(tenant_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let row = sqlx::query(
        r#"
        SELECT
            t.id, t.name, t.slug, t.code, t.business_type, t.status, t.is_active,
            t.phone, t.email, t.description, t.address_line, t.city, t.province,
            t.postal_code, t.country_code,
            t.latitude::FLOAT8 AS latitude, t.longitude::FLOAT8 AS longitude,
            t.currency, t.timezone, t.settings,
            m.id AS membership_id, m.role_id, r.slug AS role_slug,
            m.outlet_access, m.assigned_outlet_ids, m.custom_permissions
        FROM user_tenant_memberships m
        INNER JOIN tenants t ON t.id = m.tenant_id
        INNER JOIN roles r ON r.id = m.role_id
        WHERE m.user_id = $1 AND m.tenant_id = $2 AND m.status = 'active'
        LIMIT 1
        "#,
    )
    .bind(auth.user_id)
    .bind(tenant_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| {
        AppError::forbidden(
            "Access denied to the requested business or business does not exist.",
            "TENANT_ACCESS_DENIED",
        )
    })?;

    let is_active: bool = row.try_get("is_active")?;
    let status: String = row.try_get("status")?;
    if !is_active || status != "active" {
        return Err(AppError::forbidden(
            "This business is suspended or archived.",
            "BUSINESS_SUSPENDED",
        ));
    }

    let membership_id: Uuid = row.try_get("membership_id")?;
    let role_id: Uuid = row.try_get("role_id")?;
    let role_slug: String = row.try_get("role_slug")?;
    let outlet_access: String = row.try_get("outlet_access")?;
    let assigned_outlet_ids: Value = row
        .try_get::<Option<Value>, _>("assigned_outlet_ids")?
        .unwrap_or_else(|| json!([]));
    let custom_perms: Option<Value> = row.try_get("custom_permissions")?;

    let (_divisions, _extra, perms) = resolve_membership_permissions(
        &state.pool,
        membership_id,
        role_id,
        &role_slug,
        custom_perms.as_ref(),
    )
    .await?;

    let mut outlet_tx = begin_tenant_tx(&state.pool, tenant_id).await?;
    let outlets_rows = sqlx::query(
        r#"
        SELECT id, tenant_id, name, code, status, address, address_line,
               city, province, postal_code, phone_number,
               latitude::FLOAT8 AS latitude, longitude::FLOAT8 AS longitude,
               timezone, operating_hours, settings
        FROM outlets
        WHERE tenant_id = $1 AND status = 'active'
        ORDER BY created_at ASC
        "#,
    )
    .bind(tenant_id)
    .fetch_all(&mut *outlet_tx)
    .await?;
    outlet_tx.commit().await?;

    let assigned_set: Vec<String> = assigned_outlet_ids
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();

    let outlets: Vec<Value> = outlets_rows
        .into_iter()
        .filter(|o| {
            if role_slug == "owner" || outlet_access == "all" {
                return true;
            }
            o.try_get::<Uuid, _>("id")
                .map(|id| assigned_set.contains(&id.to_string()))
                .unwrap_or(false)
        })
        .map(|o| {
            json!({
                "id": o.try_get::<Uuid, _>("id").ok(),
                "tenant_id": o.try_get::<Uuid, _>("tenant_id").ok(),
                "name": o.try_get::<String, _>("name").ok(),
                "code": o.try_get::<String, _>("code").ok(),
                "status": o.try_get::<String, _>("status").ok(),
                "address": o.try_get::<Option<String>, _>("address").ok().flatten(),
                "address_line": o.try_get::<Option<String>, _>("address_line").ok().flatten(),
                "city": o.try_get::<Option<String>, _>("city").ok().flatten(),
                "province": o.try_get::<Option<String>, _>("province").ok().flatten(),
                "postal_code": o.try_get::<Option<String>, _>("postal_code").ok().flatten(),
                "phone_number": o.try_get::<Option<String>, _>("phone_number").ok().flatten(),
                "latitude": o.try_get::<Option<f64>, _>("latitude").ok().flatten(),
                "longitude": o.try_get::<Option<f64>, _>("longitude").ok().flatten(),
                "timezone": o.try_get::<Option<String>, _>("timezone").ok().flatten(),
                "operating_hours": o.try_get::<Option<Value>, _>("operating_hours").ok().flatten(),
                "settings": o.try_get::<Option<Value>, _>("settings").ok().flatten().unwrap_or_else(|| json!({})),
            })
        })
        .collect();

    let slug: Option<String> = row.try_get("slug")?;
    let code: String = row.try_get("code")?;

    Ok(ApiResponse::ok(
        json!({
            "id": row.try_get::<Uuid, _>("id")?,
            "name": row.try_get::<String, _>("name")?,
            "slug": slug.unwrap_or(code),
            "business_type": row.try_get::<String, _>("business_type")?,
            "status": status,
            "phone": row.try_get::<Option<String>, _>("phone")?,
            "email": row.try_get::<Option<String>, _>("email")?,
            "description": row.try_get::<Option<String>, _>("description")?,
            "address_line": row.try_get::<Option<String>, _>("address_line")?,
            "city": row.try_get::<Option<String>, _>("city")?,
            "province": row.try_get::<Option<String>, _>("province")?,
            "postal_code": row.try_get::<Option<String>, _>("postal_code")?,
            "country_code": row.try_get::<Option<String>, _>("country_code")?,
            "latitude": row.try_get::<Option<f64>, _>("latitude")?,
            "longitude": row.try_get::<Option<f64>, _>("longitude")?,
            "currency": row.try_get::<String, _>("currency")?,
            "timezone": row.try_get::<String, _>("timezone")?,
            "settings": row.try_get::<Option<Value>, _>("settings")?.unwrap_or_else(|| json!({})),
            "role": role_slug,
            "permissions": perms,
            "membership": {
                "id": row.try_get::<Uuid, _>("membership_id")?,
                "role": role_slug,
                "outlet_access": outlet_access,
                "assigned_outlet_ids": assigned_outlet_ids,
                "permissions": perms,
            },
            "outlets": outlets,
        }),
        None,
    ))
}

pub async fn update_tenant(
    State(state): State<AppState>,
    auth: AuthUserContext,
    Path(tenant_id): Path<Uuid>,
    Json(payload): Json<UpdateTenantRequest>,
) -> Result<Response, AppError> {
    let mut headers = HeaderMap::new();
    headers.insert(
        "x-tenant-id",
        tenant_id
            .to_string()
            .parse()
            .map_err(|_| AppError::Internal("Invalid UUID header".to_string()))?,
    );
    let tenant_ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    if !tenant_ctx.is_owner() {
        tenant_ctx.require_permission("business.update")?;
    }

    if payload.status.is_some() && !tenant_ctx.is_owner() {
        return Err(AppError::forbidden(
            "Only the business owner can change business status.",
            "FORBIDDEN_PERMISSION",
        ));
    }

    let current = sqlx::query(
        r#"
        SELECT name, slug, business_type, phone, email, description,
               address_line, city, province, postal_code, country_code,
               latitude::FLOAT8 AS latitude, longitude::FLOAT8 AS longitude,
               currency, timezone, status, is_active, settings
        FROM tenants WHERE id = $1 LIMIT 1
        "#,
    )
    .bind(tenant_id)
    .fetch_one(&state.pool)
    .await?;

    let new_name = payload
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| s.len() >= 2)
        .map(str::to_string)
        .unwrap_or_else(|| current.try_get::<String, _>("name").unwrap_or_default());

    let new_slug = if let Some(ref s) = payload.slug {
        let norm = slugify(s);
        let taken: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM tenants WHERE slug = $1 AND id != $2 LIMIT 1")
                .bind(&norm)
                .bind(tenant_id)
                .fetch_optional(&state.pool)
                .await?;
        if taken.is_some() {
            return Err(AppError::validation_field(
                "slug",
                "This business slug is already taken.",
            ));
        }
        norm
    } else {
        current
            .try_get::<Option<String>, _>("slug")?
            .unwrap_or_else(|| slugify(&new_name))
    };

    let new_btype = payload.business_type.unwrap_or_else(|| {
        current
            .try_get::<String, _>("business_type")
            .unwrap_or_else(|_| "fnb".to_string())
    });
    let new_phone = payload
        .phone
        .map(|p| normalize_phone(&p))
        .or_else(|| current.try_get::<Option<String>, _>("phone").ok().flatten());
    let new_email = payload
        .email
        .or_else(|| current.try_get::<Option<String>, _>("email").ok().flatten());
    let new_desc = payload.description.or_else(|| {
        current
            .try_get::<Option<String>, _>("description")
            .ok()
            .flatten()
    });
    let new_addr = payload.address_line.or_else(|| {
        current
            .try_get::<Option<String>, _>("address_line")
            .ok()
            .flatten()
    });
    let new_city = payload
        .city
        .or_else(|| current.try_get::<Option<String>, _>("city").ok().flatten());
    let new_prov = payload.province.or_else(|| {
        current
            .try_get::<Option<String>, _>("province")
            .ok()
            .flatten()
    });
    let new_postal = payload.postal_code.or_else(|| {
        current
            .try_get::<Option<String>, _>("postal_code")
            .ok()
            .flatten()
    });
    let new_country = payload
        .country_code
        .or_else(|| {
            current
                .try_get::<Option<String>, _>("country_code")
                .ok()
                .flatten()
        })
        .unwrap_or_else(|| "ID".to_string());
    let new_lat = payload
        .latitude
        .or_else(|| current.try_get::<Option<f64>, _>("latitude").ok().flatten());
    let new_lng = payload.longitude.or_else(|| {
        current
            .try_get::<Option<f64>, _>("longitude")
            .ok()
            .flatten()
    });
    let new_currency = payload.currency.unwrap_or_else(|| {
        current
            .try_get::<String, _>("currency")
            .unwrap_or_else(|_| "IDR".to_string())
    });
    let new_tz = payload.timezone.unwrap_or_else(|| {
        current
            .try_get::<String, _>("timezone")
            .unwrap_or_else(|_| "Asia/Jakarta".to_string())
    });
    let new_status = payload.status.unwrap_or_else(|| {
        current
            .try_get::<String, _>("status")
            .unwrap_or_else(|_| "active".to_string())
    });
    let new_is_active = new_status == "active";

    // Merge incoming settings & enabled_modules cleanly with existing settings JSONB
    let mut merged_settings = current
        .try_get::<Option<Value>, _>("settings")?
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();

    if let Some(Value::Object(incoming)) = payload.settings {
        for (k, v) in incoming {
            if k == "enabled_modules" {
                if let Value::Object(in_mods) = v {
                    let mut existing_mods = merged_settings
                        .get("enabled_modules")
                        .and_then(|e| e.as_object())
                        .cloned()
                        .unwrap_or_else(Map::new);
                    for (mk, mv) in in_mods {
                        if mv.is_boolean() {
                            existing_mods.insert(mk, mv);
                        }
                    }
                    merged_settings
                        .insert("enabled_modules".to_string(), Value::Object(existing_mods));
                }
            } else if k == "merchant_qris_static" {
                if let Some(raw_qris) = v.as_str() {
                    let trimmed = raw_qris.trim();
                    if !trimmed.is_empty() {
                        convert_qris_static_to_dynamic_fallback(trimmed, 1000).map_err(|_| {
                            AppError::validation_field(
                                "merchant_qris_static",
                                "Format QRIS statis toko tidak valid (wajib standar EMVCo).",
                            )
                        })?;
                    }
                    merged_settings.insert(k, Value::String(trimmed.to_string()));
                } else {
                    merged_settings.insert(k, v);
                }
            } else {
                merged_settings.insert(k, v);
            }
        }
    }
    let settings_val = Value::Object(merged_settings);

    let mut tx = begin_tenant_tx(&state.pool, tenant_id).await?;

    sqlx::query(
        r#"
        UPDATE tenants SET
            name = $1, slug = $2, business_type = $3, phone = $4, email = $5,
            description = $6, address_line = $7, city = $8, province = $9,
            postal_code = $10, country_code = $11, latitude = $12, longitude = $13,
            currency = $14, timezone = $15, status = $16, is_active = $17,
            settings = $18, updated_at = NOW()
        WHERE id = $19
        "#,
    )
    .bind(&new_name)
    .bind(&new_slug)
    .bind(&new_btype)
    .bind(&new_phone)
    .bind(&new_email)
    .bind(&new_desc)
    .bind(&new_addr)
    .bind(&new_city)
    .bind(&new_prov)
    .bind(&new_postal)
    .bind(&new_country)
    .bind(new_lat)
    .bind(new_lng)
    .bind(&new_currency)
    .bind(&new_tz)
    .bind(&new_status)
    .bind(new_is_active)
    .bind(&settings_val)
    .bind(tenant_id)
    .execute(&mut *tx)
    .await?;

    write_audit_log(
        &mut tx,
        Some(tenant_id),
        Some(auth.user_id),
        "business_updated",
        "tenant",
        Some(tenant_id),
        None,
        Some(json!({ "name": new_name, "business_type": new_btype, "settings": settings_val })),
        auth.request_id.as_deref(),
        auth.client_ip.as_deref(),
        auth.user_agent.as_deref(),
    )
    .await?;

    tx.commit().await?;

    let perms_list: Vec<String> = tenant_ctx.permissions.iter().cloned().collect();
    let assigned_list = json!(tenant_ctx.assigned_outlet_ids);

    Ok(ApiResponse::ok(
        json!({
            "id": tenant_id,
            "name": new_name,
            "slug": new_slug,
            "business_type": new_btype,
            "status": new_status,
            "phone": new_phone,
            "email": new_email,
            "description": new_desc,
            "address_line": new_addr,
            "city": new_city,
            "province": new_prov,
            "postal_code": new_postal,
            "country_code": new_country,
            "latitude": new_lat,
            "longitude": new_lng,
            "currency": new_currency,
            "timezone": new_tz,
            "settings": settings_val,
            "role": tenant_ctx.role_slug,
            "outlet_access": tenant_ctx.outlet_access,
            "assigned_outlet_ids": assigned_list,
            "permissions": perms_list,
        }),
        Some("Business profile updated successfully."),
    ))
}

pub async fn list_outlets(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT id, tenant_id, name, code, address, address_line, city, province,
               postal_code, phone_number, status, is_active, timezone, operating_hours, settings
        FROM outlets
        WHERE tenant_id = $1
        ORDER BY created_at ASC
        "#,
    )
    .bind(ctx.tenant_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .filter(|r| {
            r.try_get::<Uuid, _>("id")
                .map(|id| ctx.can_access_outlet(id))
                .unwrap_or(false)
        })
        .map(|r| {
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "tenant_id": r.try_get::<Uuid, _>("tenant_id").ok(),
                "name": r.try_get::<String, _>("name").ok(),
                "code": r.try_get::<String, _>("code").ok(),
                "address": r.try_get::<Option<String>, _>("address").ok().flatten(),
                "address_line": r.try_get::<Option<String>, _>("address_line").ok().flatten(),
                "city": r.try_get::<Option<String>, _>("city").ok().flatten(),
                "province": r.try_get::<Option<String>, _>("province").ok().flatten(),
                "postal_code": r.try_get::<Option<String>, _>("postal_code").ok().flatten(),
                "phone_number": r.try_get::<Option<String>, _>("phone_number").ok().flatten(),
                "status": r.try_get::<String, _>("status").ok(),
                "is_active": r.try_get::<bool, _>("is_active").ok(),
                "timezone": r.try_get::<Option<String>, _>("timezone").ok().flatten(),
                "operating_hours": r.try_get::<Option<Value>, _>("operating_hours").ok().flatten(),
                "settings": r.try_get::<Option<Value>, _>("settings").ok().flatten().unwrap_or_else(|| json!({})),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn create_outlet(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreateOutletRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("outlet.create")?;

    let name = payload.name.trim();
    if name.len() < 2 {
        return Err(AppError::validation_field(
            "name",
            "Outlet name must be at least 2 characters.",
        ));
    }

    let outlet_id = Uuid::now_v7();
    let code = payload
        .code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("OUT-{}", &outlet_id.to_string()[..6].to_uppercase()));
    let phone = payload.phone_number.map(|p| normalize_phone(&p));
    let timezone = payload
        .timezone
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Asia/Jakarta")
        .to_string();
    let operating_hours = payload.operating_hours.unwrap_or_else(|| json!({}));
    let settings = payload.settings.unwrap_or_else(|| json!({}));

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;

    sqlx::query(
        r#"
        INSERT INTO outlets (
            id, tenant_id, name, code, address, address_line, city, province,
            postal_code, phone_number, status, is_active, timezone, operating_hours, settings,
            created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'active', true, $11, $12, $13, NOW(), NOW())
        "#,
    )
    .bind(outlet_id)
    .bind(ctx.tenant_id)
    .bind(name)
    .bind(&code)
    .bind(&payload.address)
    .bind(&payload.address_line)
    .bind(&payload.city)
    .bind(&payload.province)
    .bind(&payload.postal_code)
    .bind(&phone)
    .bind(&timezone)
    .bind(&operating_hours)
    .bind(&settings)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::success(
        json!({
            "id": outlet_id,
            "tenant_id": ctx.tenant_id,
            "name": name,
            "code": code,
            "address": payload.address,
            "address_line": payload.address_line,
            "city": payload.city,
            "province": payload.province,
            "postal_code": payload.postal_code,
            "phone_number": phone,
            "status": "active",
            "is_active": true,
            "timezone": timezone,
            "operating_hours": operating_hours,
            "settings": settings,
        }),
        Some("Outlet created successfully."),
        StatusCode::CREATED,
    ))
}

pub async fn show_outlet(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(outlet_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    if !ctx.can_access_outlet(outlet_id) {
        return Err(AppError::forbidden(
            "You do not have access to this outlet.",
            "OUTLET_ACCESS_DENIED",
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let r = sqlx::query(
        r#"
        SELECT id, tenant_id, name, code, address, address_line, city, province,
               postal_code, phone_number, status, is_active, timezone, operating_hours, settings
        FROM outlets
        WHERE tenant_id = $1 AND id = $2
        LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(outlet_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Outlet not found.", "OUTLET_NOT_FOUND"))?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "tenant_id": r.try_get::<Uuid, _>("tenant_id")?,
            "name": r.try_get::<String, _>("name")?,
            "code": r.try_get::<String, _>("code")?,
            "address": r.try_get::<Option<String>, _>("address")?,
            "address_line": r.try_get::<Option<String>, _>("address_line")?,
            "city": r.try_get::<Option<String>, _>("city")?,
            "province": r.try_get::<Option<String>, _>("province")?,
            "postal_code": r.try_get::<Option<String>, _>("postal_code")?,
            "phone_number": r.try_get::<Option<String>, _>("phone_number")?,
            "status": r.try_get::<String, _>("status")?,
            "is_active": r.try_get::<bool, _>("is_active")?,
            "timezone": r.try_get::<Option<String>, _>("timezone")?,
            "operating_hours": r.try_get::<Option<Value>, _>("operating_hours")?,
            "settings": r.try_get::<Option<Value>, _>("settings")?.unwrap_or_else(|| json!({})),
        }),
        None,
    ))
}

pub async fn update_outlet(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(outlet_id): Path<Uuid>,
    Json(payload): Json<UpdateOutletRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    if !ctx.can_access_outlet(outlet_id) {
        return Err(AppError::forbidden(
            "You do not have access to this outlet.",
            "OUTLET_ACCESS_DENIED",
        ));
    }

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;

    let current = sqlx::query(
        r#"
        SELECT code, name, address, address_line, city, province, postal_code,
               phone_number, status, is_active, timezone, operating_hours, settings
        FROM outlets WHERE tenant_id = $1 AND id = $2 LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(outlet_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Outlet not found.", "OUTLET_NOT_FOUND"))?;

    let code = current.try_get::<String, _>("code").unwrap_or_default();
    let name = payload
        .name
        .unwrap_or_else(|| current.try_get::<String, _>("name").unwrap_or_default());
    let status = payload.status.unwrap_or_else(|| {
        current
            .try_get::<String, _>("status")
            .unwrap_or_else(|_| "active".to_string())
    });
    let is_active = status == "active";
    let timezone = payload
        .timezone
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            current
                .try_get::<Option<String>, _>("timezone")
                .ok()
                .flatten()
        });
    let operating_hours = payload.operating_hours.or_else(|| {
        current
            .try_get::<Option<Value>, _>("operating_hours")
            .ok()
            .flatten()
    });
    let settings = payload
        .settings
        .or_else(|| {
            current
                .try_get::<Option<Value>, _>("settings")
                .ok()
                .flatten()
        })
        .unwrap_or_else(|| json!({}));

    sqlx::query(
        r#"
        UPDATE outlets SET
            name = $1, address = COALESCE($2, address), address_line = COALESCE($3, address_line),
            city = COALESCE($4, city), province = COALESCE($5, province),
            postal_code = COALESCE($6, postal_code), phone_number = COALESCE($7, phone_number),
            status = $8, is_active = $9, timezone = $10, operating_hours = $11,
            settings = $12, updated_at = NOW()
        WHERE tenant_id = $13 AND id = $14
        "#,
    )
    .bind(&name)
    .bind(&payload.address)
    .bind(&payload.address_line)
    .bind(&payload.city)
    .bind(&payload.province)
    .bind(&payload.postal_code)
    .bind(payload.phone_number.map(|p| normalize_phone(&p)))
    .bind(&status)
    .bind(is_active)
    .bind(&timezone)
    .bind(&operating_hours)
    .bind(&settings)
    .bind(ctx.tenant_id)
    .bind(outlet_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": outlet_id,
            "tenant_id": ctx.tenant_id,
            "code": code,
            "name": name,
            "status": status,
            "is_active": is_active,
            "timezone": timezone,
            "operating_hours": operating_hours,
            "settings": settings,
        }),
        Some("Outlet updated successfully."),
    ))
}

pub async fn tenant_context_info(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    Ok(ApiResponse::ok(
        json!({
            "tenant_id": ctx.tenant_id,
            "tenant_name": ctx.tenant_name,
            "role": ctx.role_slug,
            "outlet_access": ctx.outlet_access,
            "assigned_outlet_ids": ctx.assigned_outlet_ids,
        }),
        None,
    ))
}

pub async fn verify_outlet_access(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(outlet_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    if !ctx.can_access_outlet(outlet_id) {
        return Err(AppError::forbidden(
            "You do not have access to this outlet.",
            "OUTLET_ACCESS_DENIED",
        ));
    }
    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let name: String =
        sqlx::query_scalar("SELECT name FROM outlets WHERE tenant_id = $1 AND id = $2 LIMIT 1")
            .bind(ctx.tenant_id)
            .bind(outlet_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| AppError::not_found("Outlet not found.", "OUTLET_NOT_FOUND"))?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "outlet_id": outlet_id,
            "name": name,
            "authorized": true,
        }),
        None,
    ))
}

pub async fn owner_only_action(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    if !ctx.is_owner() {
        return Err(AppError::forbidden(
            "This action is restricted to tenant owners only.",
            "OWNER_ONLY_ACTION",
        ));
    }
    Ok(ApiResponse::ok(json!([]), Some("Owner action executed.")))
}

pub async fn pos_sell_action(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("pos.sell")?;
    Ok(ApiResponse::ok(
        json!([]),
        Some("POS sell action executed."),
    ))
}

pub async fn finance_action(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("finance.view")?;
    Ok(ApiResponse::ok(json!([]), Some("Finance action executed.")))
}

#[derive(Debug, Deserialize)]
pub struct CreateTestRecordRequest {
    pub name: String,
    pub secret_data: Option<String>,
}

pub async fn list_test_records(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        "SELECT id, tenant_id, name, secret_data FROM tenant_test_records WHERE tenant_id = $1 ORDER BY created_at DESC LIMIT 50",
    )
    .bind(ctx.tenant_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "tenant_id": r.try_get::<Uuid, _>("tenant_id").ok(),
                "name": r.try_get::<String, _>("name").ok(),
                "secret_data": r.try_get::<Option<String>, _>("secret_data").ok().flatten(),
            })
        })
        .collect();
    Ok(ApiResponse::ok(list, None))
}

pub async fn create_test_record(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreateTestRecordRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    let name = payload.name.trim();
    if name.is_empty() {
        return Err(AppError::validation_field("name", "Name is required."));
    }
    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        "INSERT INTO tenant_test_records (id, tenant_id, name, secret_data, created_at, updated_at) VALUES ($1, $2, $3, $4, NOW(), NOW())",
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(name)
    .bind(payload.secret_data.as_deref())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::success(
        json!({
            "id": id,
            "tenant_id": ctx.tenant_id,
            "name": name,
            "secret_data": payload.secret_data,
        }),
        None,
        StatusCode::CREATED,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nib_is_required_only_for_minimarket_and_distributor() {
        assert!(nib_required_for_business_type("minimarket"));
        assert!(nib_required_for_business_type("distributor"));
        assert!(!nib_required_for_business_type("warung_makan"));
        assert!(!nib_required_for_business_type("toko_bangunan"));
        assert!(!nib_required_for_business_type("pedagang_umkm"));
    }

    #[test]
    fn business_type_presets_configure_appropriate_modules() {
        let cafe = default_modules_for_business_type("cafe_restaurant");
        assert_eq!(cafe["tables"], Value::Bool(true));
        assert_eq!(cafe["orders_kds"], Value::Bool(true));

        let material = default_modules_for_business_type("toko_bangunan");
        assert_eq!(material["stock_opname"], Value::Bool(true));
        assert_eq!(material["purchasing"], Value::Bool(true));
        assert_eq!(material["tables"], Value::Bool(false));
        assert_eq!(material["bookings"], Value::Bool(false));
    }
}
