use crate::{
    db::begin_tenant_tx,
    error::AppError,
    middleware_auth::{AuthUserContext, TenantContext},
    response::ApiResponse,
    AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::Response,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreateCategoryRequest {
    pub name: String,
    pub parent_id: Option<Uuid>,
    pub sort_order: Option<i32>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateCategoryRequest {
    pub name: Option<String>,
    pub sort_order: Option<i32>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ProductListQuery {
    pub category_id: Option<Uuid>,
    pub outlet_id: Option<Uuid>,
    pub status: Option<String>,
    pub search: Option<String>,
    pub page: Option<i64>,
    pub per_page: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateProductVariantInput {
    pub name: String,
    pub sku: Option<String>,
    pub barcode: Option<String>,
    pub price: Option<i64>,
    pub is_default: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct CreateProductRequest {
    pub category_id: Option<Uuid>,
    pub name: String,
    pub sku: Option<String>,
    pub barcode: Option<String>,
    pub description: Option<String>,
    pub product_type: Option<String>,
    pub status: Option<String>,
    pub sort_order: Option<i32>,
    pub price: Option<i64>,
    pub base_unit: Option<String>,
    pub track_inventory: Option<bool>,
    pub variants: Option<Vec<CreateProductVariantInput>>,
    pub modifier_group_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProductRequest {
    pub category_id: Option<Uuid>,
    pub name: Option<String>,
    pub sku: Option<String>,
    pub description: Option<String>,
    pub status: Option<String>,
    pub sort_order: Option<i32>,
    pub modifier_group_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Deserialize)]
pub struct AvailabilityRequest {
    pub outlet_id: Uuid,
    pub is_available: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreateVariantRequest {
    pub name: String,
    pub sku: Option<String>,
    pub is_default: Option<bool>,
    pub status: Option<String>,
    pub price: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateVariantRequest {
    pub name: Option<String>,
    pub sku: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AddBarcodeRequest {
    pub barcode: String,
    #[serde(rename = "type")]
    pub barcode_type: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PriceResolveQuery {
    pub variant_id: Uuid,
    pub outlet_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct PriceListQuery {
    pub variant_id: Option<Uuid>,
    pub outlet_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePriceRequest {
    pub variant_id: Uuid,
    pub outlet_id: Option<Uuid>,
    pub amount: i64,
    pub currency: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdatePriceRequest {
    pub amount: Option<i64>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct CreateModifierGroupRequest {
    pub name: String,
    pub selection_mode: Option<String>,
    pub min_selection: Option<i32>,
    pub max_selection: Option<i32>,
    pub is_required: Option<bool>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateModifierGroupRequest {
    pub name: Option<String>,
    pub selection_mode: Option<String>,
    pub min_selection: Option<i32>,
    pub max_selection: Option<i32>,
    pub is_required: Option<bool>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateModifierRequest {
    pub name: String,
    pub price_delta: Option<i64>,
    pub status: Option<String>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateModifierRequest {
    pub name: Option<String>,
    pub price_delta: Option<i64>,
    pub status: Option<String>,
    pub sort_order: Option<i32>,
}

pub async fn list_categories(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT id, tenant_id, parent_id, name, slug, sort_order, status
        FROM categories
        WHERE tenant_id = $1
        ORDER BY sort_order ASC, name ASC
        "#,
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
                "parent_id": r.try_get::<Option<Uuid>, _>("parent_id").ok().flatten(),
                "name": r.try_get::<String, _>("name").ok(),
                "slug": r.try_get::<Option<String>, _>("slug").ok().flatten(),
                "sort_order": r.try_get::<i32, _>("sort_order").ok(),
                "status": r.try_get::<String, _>("status").ok(),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn show_category(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(category_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let r = sqlx::query(
        "SELECT id, tenant_id, parent_id, name, slug, sort_order, status FROM categories WHERE tenant_id = $1 AND id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(category_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Category not found.", "CATEGORY_NOT_FOUND"))?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "tenant_id": r.try_get::<Uuid, _>("tenant_id")?,
            "parent_id": r.try_get::<Option<Uuid>, _>("parent_id")?,
            "name": r.try_get::<String, _>("name")?,
            "slug": r.try_get::<Option<String>, _>("slug")?,
            "sort_order": r.try_get::<i32, _>("sort_order")?,
            "status": r.try_get::<String, _>("status")?,
        }),
        None,
    ))
}

pub async fn create_category(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreateCategoryRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.category.manage")?;

    let name = payload.name.trim();
    if name.is_empty() {
        return Err(AppError::validation_field(
            "name",
            "Category name is required.",
        ));
    }

    let id = Uuid::now_v7();
    let slug = format!(
        "{}-{}",
        name.to_lowercase().replace(' ', "-"),
        &id.to_string()[..6]
    );
    let status = payload.status.as_deref().unwrap_or("active");
    let sort_order = payload.sort_order.unwrap_or(0);

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        r#"
        INSERT INTO categories (id, tenant_id, parent_id, name, slug, sort_order, status, created_at, updated_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(payload.parent_id)
    .bind(name)
    .bind(&slug)
    .bind(sort_order)
    .bind(status)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::success(
        json!({
            "id": id,
            "tenant_id": ctx.tenant_id,
            "parent_id": payload.parent_id,
            "name": name,
            "slug": slug,
            "sort_order": sort_order,
            "status": status,
        }),
        Some("Category created successfully."),
        StatusCode::CREATED,
    ))
}

pub async fn update_category(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(category_id): Path<Uuid>,
    Json(payload): Json<UpdateCategoryRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.category.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let res = sqlx::query(
        r#"
        UPDATE categories SET
            name = COALESCE($1, name),
            sort_order = COALESCE($2, sort_order),
            status = COALESCE($3, status),
            updated_at = NOW()
        WHERE tenant_id = $4 AND id = $5
        RETURNING id, name, slug, sort_order, status
        "#,
    )
    .bind(payload.name.as_deref().map(str::trim))
    .bind(payload.sort_order)
    .bind(payload.status.as_deref())
    .bind(ctx.tenant_id)
    .bind(category_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Category not found.", "CATEGORY_NOT_FOUND"))?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": res.try_get::<Uuid, _>("id")?,
            "name": res.try_get::<String, _>("name")?,
            "slug": res.try_get::<Option<String>, _>("slug")?,
            "sort_order": res.try_get::<i32, _>("sort_order")?,
            "status": res.try_get::<String, _>("status")?,
        }),
        Some("Category updated successfully."),
    ))
}

async fn load_formatted_product(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: Uuid,
    product_id: Uuid,
    outlet_id: Option<Uuid>,
) -> Result<Value, AppError> {
    let row = sqlx::query(
        r#"
        SELECT p.id, p.tenant_id, p.category_id, c.name AS category_name, c.slug AS category_slug,
               c.status AS category_status, p.name, p.slug, p.sku, p.description, p.product_type,
               p.status, p.sort_order
        FROM products p
        LEFT JOIN categories c ON c.id = p.category_id AND c.tenant_id = p.tenant_id
        WHERE p.tenant_id = $1 AND p.id = $2
        LIMIT 1
        "#,
    )
    .bind(tenant_id)
    .bind(product_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| AppError::not_found("Product not found.", "PRODUCT_NOT_FOUND"))?;

    let avail_rows = sqlx::query(
        r#"
        SELECT id, tenant_id, product_id, outlet_id, is_available
        FROM product_outlet_availabilities
        WHERE tenant_id = $1 AND product_id = $2
        "#,
    )
    .bind(tenant_id)
    .bind(product_id)
    .fetch_all(&mut **tx)
    .await?;

    let mut is_available_for_outlet = true;
    let availabilities: Vec<Value> = avail_rows
        .into_iter()
        .map(|ar| {
            let oid: Uuid = ar.try_get("outlet_id").unwrap_or_default();
            let avail: bool = ar.try_get("is_available").unwrap_or(true);
            if outlet_id == Some(oid) {
                is_available_for_outlet = avail;
            }
            json!({
                "id": ar.try_get::<Uuid, _>("id").ok(),
                "tenant_id": ar.try_get::<Uuid, _>("tenant_id").ok(),
                "product_id": ar.try_get::<Uuid, _>("product_id").ok(),
                "outlet_id": oid,
                "is_available": avail,
            })
        })
        .collect();

    let variant_rows = sqlx::query(
        r#"
        SELECT id, tenant_id, product_id, name, sku, status, is_default, sort_order
        FROM product_variants
        WHERE tenant_id = $1 AND product_id = $2
        ORDER BY is_default DESC, sort_order ASC, name ASC
        "#,
    )
    .bind(tenant_id)
    .bind(product_id)
    .fetch_all(&mut **tx)
    .await?;

    let mut variants = Vec::with_capacity(variant_rows.len());
    let mut default_price_obj: Option<Value> = None;

    for vr in variant_rows {
        let vid: Uuid = vr.try_get("id")?;
        let is_default: bool = vr.try_get("is_default").unwrap_or(false);

        let price_rows = sqlx::query(
            r#"
            SELECT id, tenant_id, variant_id, outlet_id, amount, currency,
                   effective_from, effective_until, is_active
            FROM prices
            WHERE tenant_id = $1 AND variant_id = $2 AND is_active = true
            ORDER BY CASE WHEN ($3::uuid IS NOT NULL AND outlet_id = $3::uuid) THEN 0
                          WHEN outlet_id IS NULL THEN 1
                          ELSE 2 END,
                     effective_from DESC
            "#,
        )
        .bind(tenant_id)
        .bind(vid)
        .bind(outlet_id)
        .fetch_all(&mut **tx)
        .await?;

        let prices: Vec<Value> = price_rows
            .into_iter()
            .map(|pr| {
                let ef: Option<chrono::DateTime<chrono::Utc>> =
                    pr.try_get("effective_from").ok();
                let eu: Option<chrono::DateTime<chrono::Utc>> =
                    pr.try_get("effective_until").ok().flatten();
                json!({
                    "id": pr.try_get::<Uuid, _>("id").ok(),
                    "tenant_id": pr.try_get::<Uuid, _>("tenant_id").ok(),
                    "variant_id": pr.try_get::<Uuid, _>("variant_id").ok(),
                    "outlet_id": pr.try_get::<Option<Uuid>, _>("outlet_id").ok().flatten(),
                    "amount": pr.try_get::<i64, _>("amount").unwrap_or(0),
                    "currency": pr.try_get::<String, _>("currency").unwrap_or_else(|_| "IDR".to_string()),
                    "effective_from": ef.map(|d| d.to_rfc3339()),
                    "effective_until": eu.map(|d| d.to_rfc3339()),
                    "is_active": pr.try_get::<bool, _>("is_active").unwrap_or(true),
                })
            })
            .collect();

        let active_price = prices.first().cloned();
        if (is_default || default_price_obj.is_none()) && active_price.is_some() {
            default_price_obj = active_price.clone();
        }

        let barcode_rows = sqlx::query(
            "SELECT id, tenant_id, variant_id, barcode, type FROM product_barcodes WHERE tenant_id = $1 AND variant_id = $2",
        )
        .bind(tenant_id)
        .bind(vid)
        .fetch_all(&mut **tx)
        .await?;

        let barcodes: Vec<Value> = barcode_rows
            .into_iter()
            .map(|br| {
                json!({
                    "id": br.try_get::<Uuid, _>("id").ok(),
                    "tenant_id": br.try_get::<Uuid, _>("tenant_id").ok(),
                    "variant_id": br.try_get::<Uuid, _>("variant_id").ok(),
                    "barcode": br.try_get::<String, _>("barcode").ok(),
                    "type": br.try_get::<String, _>("type").unwrap_or_else(|_| "code128".to_string()),
                })
            })
            .collect();

        variants.push(json!({
            "id": vid,
            "tenant_id": tenant_id,
            "product_id": product_id,
            "name": vr.try_get::<String, _>("name").ok(),
            "sku": vr.try_get::<Option<String>, _>("sku").ok().flatten(),
            "status": vr.try_get::<String, _>("status").ok(),
            "is_default": is_default,
            "sort_order": vr.try_get::<i32, _>("sort_order").unwrap_or(0),
            "price": active_price,
            "prices": prices,
            "barcodes": barcodes,
        }));
    }

    let mg_rows = sqlx::query(
        r#"
        SELECT mg.id, mg.tenant_id, mg.name, mg.selection_mode, mg.min_selection,
               mg.max_selection, mg.is_required, mg.status
        FROM product_modifier_groups pmg
        INNER JOIN modifier_groups mg ON mg.id = pmg.modifier_group_id AND mg.tenant_id = pmg.tenant_id
        WHERE pmg.tenant_id = $1 AND pmg.product_id = $2
        ORDER BY pmg.sort_order ASC
        "#,
    )
    .bind(tenant_id)
    .bind(product_id)
    .fetch_all(&mut **tx)
    .await?;

    let modifier_groups: Vec<Value> = mg_rows
        .into_iter()
        .map(|mg| {
            json!({
                "id": mg.try_get::<Uuid, _>("id").ok(),
                "tenant_id": mg.try_get::<Uuid, _>("tenant_id").ok(),
                "name": mg.try_get::<String, _>("name").ok(),
                "selection_mode": mg.try_get::<String, _>("selection_mode").ok(),
                "min_selection": mg.try_get::<i32, _>("min_selection").unwrap_or(0),
                "max_selection": mg.try_get::<i32, _>("max_selection").unwrap_or(1),
                "is_required": mg.try_get::<bool, _>("is_required").unwrap_or(false),
                "status": mg.try_get::<String, _>("status").ok(),
            })
        })
        .collect();

    let cat_id: Option<Uuid> = row.try_get("category_id")?;
    let cat_name: Option<String> = row.try_get("category_name")?;
    let category_json = match (cat_id, cat_name.as_ref()) {
        (Some(cid), Some(cname)) => json!({
            "id": cid,
            "tenant_id": tenant_id,
            "name": cname,
            "slug": row.try_get::<Option<String>, _>("category_slug")?.unwrap_or_default(),
            "status": row.try_get::<Option<String>, _>("category_status")?.unwrap_or_else(|| "active".to_string()),
        }),
        _ => Value::Null,
    };

    Ok(json!({
        "id": product_id,
        "tenant_id": tenant_id,
        "category_id": cat_id,
        "category_name": cat_name,
        "category": category_json,
        "name": row.try_get::<String, _>("name")?,
        "slug": row.try_get::<Option<String>, _>("slug")?.unwrap_or_default(),
        "sku": row.try_get::<Option<String>, _>("sku")?,
        "description": row.try_get::<Option<String>, _>("description")?,
        "product_type": row.try_get::<String, _>("product_type")?,
        "status": row.try_get::<String, _>("status")?,
        "sort_order": row.try_get::<i32, _>("sort_order")?,
        "is_available": is_available_for_outlet,
        "price": default_price_obj,
        "variants": variants,
        "availabilities": availabilities,
        "modifier_groups": modifier_groups,
    }))
}

pub async fn list_products(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<ProductListQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.view")?;

    let limit = query.per_page.unwrap_or(50).clamp(1, 200);
    let page = query.page.unwrap_or(1).max(1);
    let offset = (page - 1) * limit;
    let search_pattern = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;

    let total: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)
        FROM products p
        WHERE p.tenant_id = $1
          AND ($2::uuid IS NULL OR p.category_id = $2::uuid)
          AND ($3::text IS NULL OR p.status = $3::text)
          AND ($4::text IS NULL OR LOWER(p.name) LIKE $4::text OR LOWER(COALESCE(p.sku, '')) LIKE $4::text)
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(query.category_id)
    .bind(query.status.as_deref())
    .bind(&search_pattern)
    .fetch_one(&mut *tx)
    .await?;

    let ids: Vec<Uuid> = sqlx::query_scalar(
        r#"
        SELECT p.id
        FROM products p
        WHERE p.tenant_id = $1
          AND ($2::uuid IS NULL OR p.category_id = $2::uuid)
          AND ($3::text IS NULL OR p.status = $3::text)
          AND ($4::text IS NULL OR LOWER(p.name) LIKE $4::text OR LOWER(COALESCE(p.sku, '')) LIKE $4::text)
        ORDER BY p.sort_order ASC, p.name ASC
        LIMIT $5 OFFSET $6
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(query.category_id)
    .bind(query.status.as_deref())
    .bind(&search_pattern)
    .bind(limit)
    .bind(offset)
    .fetch_all(&mut *tx)
    .await?;

    let mut products = Vec::with_capacity(ids.len());
    for pid in ids {
        products.push(load_formatted_product(&mut tx, ctx.tenant_id, pid, query.outlet_id).await?);
    }

    tx.commit().await?;

    let last_page = ((total + limit - 1) / limit).max(1);
    Ok(ApiResponse::ok(
        json!({
            "items": products,
            "pagination": {
                "total": total,
                "per_page": limit,
                "current_page": page,
                "last_page": last_page,
            },
        }),
        None,
    ))
}

pub async fn create_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreateProductRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.create")?;

    let name = payload.name.trim();
    if name.is_empty() {
        return Err(AppError::validation_field(
            "name",
            "Product name is required.",
        ));
    }

    let product_id = Uuid::now_v7();
    let slug = format!(
        "{}-{}",
        name.to_lowercase().replace(' ', "-"),
        &product_id.to_string()[..6]
    );
    let p_type = payload.product_type.as_deref().unwrap_or("product");
    let status = payload.status.as_deref().unwrap_or("active");
    let base_unit = payload.base_unit.as_deref().unwrap_or("piece");

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;

    sqlx::query(
        r#"
        INSERT INTO products (
            id, tenant_id, category_id, name, slug, sku, description, product_type, status, sort_order, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, NOW(), NOW())
        "#,
    )
    .bind(product_id)
    .bind(ctx.tenant_id)
    .bind(payload.category_id)
    .bind(name)
    .bind(&slug)
    .bind(&payload.sku)
    .bind(&payload.description)
    .bind(p_type)
    .bind(status)
    .bind(payload.sort_order.unwrap_or(0))
    .execute(&mut *tx)
    .await?;

    let variant_inputs = match payload.variants.as_ref() {
        Some(list) if !list.is_empty() => list
            .iter()
            .enumerate()
            .map(|(i, v)| {
                (
                    v.name.trim().to_string(),
                    v.sku.clone(),
                    v.barcode.clone(),
                    v.price.unwrap_or(0).max(0),
                    v.is_default.unwrap_or(i == 0),
                    i as i32,
                )
            })
            .collect::<Vec<_>>(),
        _ => vec![(
            "Standar".to_string(),
            payload.sku.clone(),
            payload.barcode.clone(),
            payload.price.unwrap_or(0).max(0),
            true,
            0,
        )],
    };

    for (vname, vsku, vbarcode, vprice, is_def, sort_idx) in variant_inputs {
        let vid = Uuid::now_v7();
        sqlx::query(
            r#"
            INSERT INTO product_variants (
                id, tenant_id, product_id, name, sku, status, is_default, sort_order, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, 'active', $6, $7, NOW(), NOW())
            "#,
        )
        .bind(vid)
        .bind(ctx.tenant_id)
        .bind(product_id)
        .bind(if vname.is_empty() { "Standar" } else { &vname })
        .bind(&vsku)
        .bind(is_def)
        .bind(sort_idx)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO prices (
                id, tenant_id, variant_id, outlet_id, amount, currency, effective_from, is_active, created_at, updated_at
            )
            VALUES ($1, $2, $3, NULL, $4, 'IDR', NOW(), true, NOW(), NOW())
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(ctx.tenant_id)
        .bind(vid)
        .bind(vprice)
        .execute(&mut *tx)
        .await?;

        if let Some(bc) = vbarcode.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            sqlx::query(
                "INSERT INTO product_barcodes (id, tenant_id, variant_id, barcode, type, created_at, updated_at) VALUES ($1, $2, $3, $4, 'code128', NOW(), NOW()) ON CONFLICT DO NOTHING",
            )
            .bind(Uuid::now_v7())
            .bind(ctx.tenant_id)
            .bind(vid)
            .bind(bc)
            .execute(&mut *tx)
            .await?;
        }

        if payload.track_inventory.unwrap_or(true) {
            let item_name = if sort_idx == 0 {
                name.to_string()
            } else {
                format!("{name} - {vname}")
            };
            sqlx::query(
                r#"
                INSERT INTO inventory_items (
                    id, tenant_id, product_variant_id, sku, name, item_type, production_mode, base_unit, status, allow_negative_stock, created_at, updated_at
                )
                VALUES ($1, $2, $3, $4, $5, 'sellable', 'stocked', $6, 'active', false, NOW(), NOW())
                "#,
            )
            .bind(Uuid::now_v7())
            .bind(ctx.tenant_id)
            .bind(vid)
            .bind(&vsku)
            .bind(&item_name)
            .bind(base_unit)
            .execute(&mut *tx)
            .await?;
        }
    }

    if let Some(mg_ids) = payload.modifier_group_ids.as_ref() {
        for (idx, mg_id) in mg_ids.iter().enumerate() {
            sqlx::query(
                r#"
                INSERT INTO product_modifier_groups (id, tenant_id, product_id, modifier_group_id, sort_order, created_at, updated_at)
                VALUES ($1, $2, $3, $4, $5, NOW(), NOW())
                ON CONFLICT DO NOTHING
                "#,
            )
            .bind(Uuid::now_v7())
            .bind(ctx.tenant_id)
            .bind(product_id)
            .bind(mg_id)
            .bind(idx as i32)
            .execute(&mut *tx)
            .await?;
        }
    }

    let formatted = load_formatted_product(&mut tx, ctx.tenant_id, product_id, None).await?;
    tx.commit().await?;

    Ok(ApiResponse::created(
        formatted,
        Some("Product created successfully."),
    ))
}

pub async fn show_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(product_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let formatted = load_formatted_product(&mut tx, ctx.tenant_id, product_id, None).await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(formatted, None))
}

pub async fn update_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(product_id): Path<Uuid>,
    Json(payload): Json<UpdateProductRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.update")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        r#"
        UPDATE products SET
            category_id = COALESCE($1, category_id),
            name = COALESCE($2, name),
            sku = COALESCE($3, sku),
            description = COALESCE($4, description),
            status = COALESCE($5, status),
            sort_order = COALESCE($6, sort_order),
            updated_at = NOW()
        WHERE tenant_id = $7 AND id = $8
        "#,
    )
    .bind(payload.category_id)
    .bind(payload.name.as_deref().map(str::trim))
    .bind(payload.sku.as_deref())
    .bind(payload.description.as_deref())
    .bind(payload.status.as_deref())
    .bind(payload.sort_order)
    .bind(ctx.tenant_id)
    .bind(product_id)
    .execute(&mut *tx)
    .await?;

    if let Some(mg_ids) = payload.modifier_group_ids.as_ref() {
        sqlx::query("DELETE FROM product_modifier_groups WHERE tenant_id = $1 AND product_id = $2")
            .bind(ctx.tenant_id)
            .bind(product_id)
            .execute(&mut *tx)
            .await?;
        for (idx, mg_id) in mg_ids.iter().enumerate() {
            sqlx::query(
                r#"
                INSERT INTO product_modifier_groups (id, tenant_id, product_id, modifier_group_id, sort_order, created_at, updated_at)
                VALUES ($1, $2, $3, $4, $5, NOW(), NOW())
                ON CONFLICT DO NOTHING
                "#,
            )
            .bind(Uuid::now_v7())
            .bind(ctx.tenant_id)
            .bind(product_id)
            .bind(mg_id)
            .bind(idx as i32)
            .execute(&mut *tx)
            .await?;
        }
    }

    let formatted = load_formatted_product(&mut tx, ctx.tenant_id, product_id, None).await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        formatted,
        Some("Product updated successfully."),
    ))
}

pub async fn set_product_availability(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(product_id): Path<Uuid>,
    Json(payload): Json<AvailabilityRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.update")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        r#"
        INSERT INTO product_outlet_availabilities (id, tenant_id, product_id, outlet_id, is_available, created_at, updated_at)
        VALUES ($1, $2, $3, $4, $5, NOW(), NOW())
        ON CONFLICT (tenant_id, product_id, outlet_id)
        DO UPDATE SET is_available = EXCLUDED.is_available, updated_at = NOW()
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(ctx.tenant_id)
    .bind(product_id)
    .bind(payload.outlet_id)
    .bind(payload.is_available)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "product_id": product_id,
            "outlet_id": payload.outlet_id,
            "is_available": payload.is_available,
        }),
        Some("Product availability updated."),
    ))
}

pub async fn list_variants(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(product_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT id, product_id, name, sku, status, is_default, sort_order
        FROM product_variants
        WHERE tenant_id = $1 AND product_id = $2
        ORDER BY sort_order ASC, name ASC
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(product_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "product_id": r.try_get::<Uuid, _>("product_id").ok(),
                "name": r.try_get::<String, _>("name").ok(),
                "sku": r.try_get::<Option<String>, _>("sku").ok().flatten(),
                "status": r.try_get::<String, _>("status").ok(),
                "is_default": r.try_get::<bool, _>("is_default").ok(),
                "sort_order": r.try_get::<i32, _>("sort_order").ok(),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn create_variant(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(product_id): Path<Uuid>,
    Json(payload): Json<CreateVariantRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.update")?;

    let id = Uuid::now_v7();
    let status = payload.status.as_deref().unwrap_or("active");
    let is_default = payload.is_default.unwrap_or(false);

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    if is_default {
        sqlx::query("UPDATE product_variants SET is_default = false WHERE tenant_id = $1 AND product_id = $2")
            .bind(ctx.tenant_id)
            .bind(product_id)
            .execute(&mut *tx)
            .await?;
    }

    sqlx::query(
        r#"
        INSERT INTO product_variants (id, tenant_id, product_id, name, sku, status, is_default, sort_order, created_at, updated_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, 0, NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(product_id)
    .bind(payload.name.trim())
    .bind(&payload.sku)
    .bind(status)
    .bind(is_default)
    .execute(&mut *tx)
    .await?;

    if let Some(amount) = payload.price {
        sqlx::query(
            "INSERT INTO prices (id, tenant_id, variant_id, outlet_id, amount, currency, effective_from, is_active, created_at, updated_at) VALUES ($1, $2, $3, NULL, $4, 'IDR', NOW(), true, NOW(), NOW())",
        )
        .bind(Uuid::now_v7())
        .bind(ctx.tenant_id)
        .bind(id)
        .bind(amount.max(0))
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    Ok(ApiResponse::created(
        json!({
            "id": id,
            "product_id": product_id,
            "name": payload.name.trim(),
            "sku": payload.sku,
            "status": status,
            "is_default": is_default,
        }),
        Some("Variant created."),
    ))
}

pub async fn update_variant(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path((product_id, variant_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<UpdateVariantRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.update")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let res = sqlx::query(
        r#"
        UPDATE product_variants SET
            name = COALESCE($1, name),
            sku = COALESCE($2, sku),
            status = COALESCE($3, status),
            updated_at = NOW()
        WHERE tenant_id = $4 AND product_id = $5 AND id = $6
        RETURNING id, name, sku, status, is_default
        "#,
    )
    .bind(payload.name.as_deref().map(str::trim))
    .bind(payload.sku.as_deref())
    .bind(payload.status.as_deref())
    .bind(ctx.tenant_id)
    .bind(product_id)
    .bind(variant_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Variant not found.", "VARIANT_NOT_FOUND"))?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": res.try_get::<Uuid, _>("id")?,
            "name": res.try_get::<String, _>("name")?,
            "sku": res.try_get::<Option<String>, _>("sku")?,
            "status": res.try_get::<String, _>("status")?,
            "is_default": res.try_get::<bool, _>("is_default")?,
        }),
        Some("Variant updated."),
    ))
}

pub async fn add_barcode(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path((_product_id, variant_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<AddBarcodeRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.update")?;

    let id = Uuid::now_v7();
    let b_type = payload.barcode_type.as_deref().unwrap_or("code128");
    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        "INSERT INTO product_barcodes (id, tenant_id, variant_id, barcode, type, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, NOW(), NOW())",
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(variant_id)
    .bind(payload.barcode.trim())
    .bind(b_type)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::created(
        json!({ "id": id, "variant_id": variant_id, "barcode": payload.barcode.trim(), "type": b_type }),
        Some("Barcode added."),
    ))
}

pub async fn remove_barcode(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path((_product_id, variant_id, barcode_id)): Path<(Uuid, Uuid, Uuid)>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.update")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        "DELETE FROM product_barcodes WHERE tenant_id = $1 AND variant_id = $2 AND id = $3",
    )
    .bind(ctx.tenant_id)
    .bind(variant_id)
    .bind(barcode_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(json!([]), Some("Barcode removed.")))
}

pub async fn list_prices(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<PriceListQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT id, variant_id, outlet_id, amount, currency, is_active
        FROM prices
        WHERE tenant_id = $1
          AND ($2::uuid IS NULL OR variant_id = $2::uuid)
          AND ($3::uuid IS NULL OR outlet_id = $3::uuid)
        ORDER BY effective_from DESC
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(query.variant_id)
    .bind(query.outlet_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "variant_id": r.try_get::<Uuid, _>("variant_id").ok(),
                "outlet_id": r.try_get::<Option<Uuid>, _>("outlet_id").ok().flatten(),
                "amount": r.try_get::<i64, _>("amount").ok(),
                "currency": r.try_get::<String, _>("currency").ok(),
                "is_active": r.try_get::<bool, _>("is_active").ok(),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn create_price(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreatePriceRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.price.update")?;

    if payload.amount < 0 {
        return Err(AppError::validation_field(
            "amount",
            "Price amount must be >= 0.",
        ));
    }

    let id = Uuid::now_v7();
    let currency = payload.currency.as_deref().unwrap_or("IDR");

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    // Close any active price for the same scope to satisfy PostgreSQL EXCLUDE USING gist constraint
    if let Some(oid) = payload.outlet_id {
        sqlx::query(
            "UPDATE prices SET is_active = false, effective_until = NOW(), updated_at = NOW() WHERE tenant_id = $1 AND variant_id = $2 AND outlet_id = $3 AND is_active = true",
        )
        .bind(ctx.tenant_id)
        .bind(payload.variant_id)
        .bind(oid)
        .execute(&mut *tx)
        .await?;
    } else {
        sqlx::query(
            "UPDATE prices SET is_active = false, effective_until = NOW(), updated_at = NOW() WHERE tenant_id = $1 AND variant_id = $2 AND outlet_id IS NULL AND is_active = true",
        )
        .bind(ctx.tenant_id)
        .bind(payload.variant_id)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query(
        r#"
        INSERT INTO prices (id, tenant_id, variant_id, outlet_id, amount, currency, effective_from, is_active, created_at, updated_at)
        VALUES ($1, $2, $3, $4, $5, $6, NOW(), true, NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(payload.variant_id)
    .bind(payload.outlet_id)
    .bind(payload.amount)
    .bind(currency)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::created(
        json!({
            "id": id,
            "variant_id": payload.variant_id,
            "outlet_id": payload.outlet_id,
            "amount": payload.amount,
            "currency": currency,
            "is_active": true,
        }),
        Some("Price created."),
    ))
}

pub async fn update_price(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(price_id): Path<Uuid>,
    Json(payload): Json<UpdatePriceRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.price.update")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let res = sqlx::query(
        r#"
        UPDATE prices SET
            amount = COALESCE($1, amount),
            is_active = COALESCE($2, is_active),
            updated_at = NOW()
        WHERE tenant_id = $3 AND id = $4
        RETURNING id, variant_id, outlet_id, amount, currency, is_active
        "#,
    )
    .bind(payload.amount)
    .bind(payload.is_active)
    .bind(ctx.tenant_id)
    .bind(price_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Price not found.", "PRICE_NOT_FOUND"))?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": res.try_get::<Uuid, _>("id")?,
            "variant_id": res.try_get::<Uuid, _>("variant_id")?,
            "outlet_id": res.try_get::<Option<Uuid>, _>("outlet_id")?,
            "amount": res.try_get::<i64, _>("amount")?,
            "currency": res.try_get::<String, _>("currency")?,
            "is_active": res.try_get::<bool, _>("is_active")?,
        }),
        Some("Price updated."),
    ))
}

pub async fn resolve_price(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<PriceResolveQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let row = sqlx::query(
        r#"
        SELECT id, variant_id, outlet_id, amount, currency
        FROM prices
        WHERE tenant_id = $1
          AND variant_id = $2
          AND is_active = true
          AND ($3::uuid IS NULL OR outlet_id = $3::uuid OR outlet_id IS NULL)
        ORDER BY CASE WHEN outlet_id = $3::uuid THEN 0 ELSE 1 END, effective_from DESC
        LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(query.variant_id)
    .bind(query.outlet_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Active price not found for variant.", "PRICE_NOT_FOUND"))?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": row.try_get::<Uuid, _>("id")?,
            "variant_id": row.try_get::<Uuid, _>("variant_id")?,
            "outlet_id": row.try_get::<Option<Uuid>, _>("outlet_id")?,
            "amount": row.try_get::<i64, _>("amount")?,
            "currency": row.try_get::<String, _>("currency")?,
        }),
        None,
    ))
}

pub async fn list_modifier_groups(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let groups = sqlx::query(
        "SELECT id, name, selection_mode, min_selection, max_selection, is_required, status, sort_order FROM modifier_groups WHERE tenant_id = $1 ORDER BY sort_order ASC, name ASC",
    )
    .bind(ctx.tenant_id)
    .fetch_all(&mut *tx)
    .await?;

    let mut result = Vec::with_capacity(groups.len());
    for g in groups {
        let gid: Uuid = g.try_get("id")?;
        let mods = sqlx::query(
            "SELECT id, name, price_delta, status, sort_order FROM modifiers WHERE tenant_id = $1 AND modifier_group_id = $2 ORDER BY sort_order ASC, name ASC",
        )
        .bind(ctx.tenant_id)
        .bind(gid)
        .fetch_all(&mut *tx)
        .await?;

        let mod_list: Vec<Value> = mods
            .into_iter()
            .map(|m| {
                json!({
                    "id": m.try_get::<Uuid, _>("id").ok(),
                    "name": m.try_get::<String, _>("name").ok(),
                    "price_delta": m.try_get::<i64, _>("price_delta").ok(),
                    "status": m.try_get::<String, _>("status").ok(),
                    "sort_order": m.try_get::<i32, _>("sort_order").ok(),
                })
            })
            .collect();

        result.push(json!({
            "id": gid,
            "name": g.try_get::<String, _>("name")?,
            "selection_mode": g.try_get::<String, _>("selection_mode")?,
            "min_selection": g.try_get::<i32, _>("min_selection")?,
            "max_selection": g.try_get::<i32, _>("max_selection")?,
            "is_required": g.try_get::<bool, _>("is_required")?,
            "status": g.try_get::<String, _>("status")?,
            "modifiers": mod_list,
        }));
    }
    tx.commit().await?;

    Ok(ApiResponse::ok(result, None))
}

pub async fn create_modifier_group(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreateModifierGroupRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.modifier.manage")?;

    let id = Uuid::now_v7();
    let mode = payload.selection_mode.as_deref().unwrap_or("single");
    let min_sel = payload.min_selection.unwrap_or(0).max(0);
    let max_sel = payload.max_selection.unwrap_or(1).max(min_sel);
    let is_req = payload.is_required.unwrap_or(false);
    let status = payload.status.as_deref().unwrap_or("active");

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        "INSERT INTO modifier_groups (id, tenant_id, name, selection_mode, min_selection, max_selection, is_required, status, sort_order, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 0, NOW(), NOW())",
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(payload.name.trim())
    .bind(mode)
    .bind(min_sel)
    .bind(max_sel)
    .bind(is_req)
    .bind(status)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::created(
        json!({ "id": id, "name": payload.name.trim(), "selection_mode": mode, "min_selection": min_sel, "max_selection": max_sel, "is_required": is_req, "status": status }),
        Some("Modifier group created."),
    ))
}

pub async fn update_modifier_group(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(group_id): Path<Uuid>,
    Json(payload): Json<UpdateModifierGroupRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.modifier.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let res = sqlx::query(
        r#"
        UPDATE modifier_groups SET
            name = COALESCE($1, name),
            selection_mode = COALESCE($2, selection_mode),
            min_selection = COALESCE($3, min_selection),
            max_selection = COALESCE($4, max_selection),
            is_required = COALESCE($5, is_required),
            status = COALESCE($6, status),
            updated_at = NOW()
        WHERE tenant_id = $7 AND id = $8
        RETURNING id, name, selection_mode, min_selection, max_selection, is_required, status
        "#,
    )
    .bind(payload.name.as_deref().map(str::trim))
    .bind(payload.selection_mode.as_deref())
    .bind(payload.min_selection)
    .bind(payload.max_selection)
    .bind(payload.is_required)
    .bind(payload.status.as_deref())
    .bind(ctx.tenant_id)
    .bind(group_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Modifier group not found.", "MODIFIER_GROUP_NOT_FOUND"))?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": res.try_get::<Uuid, _>("id")?,
            "name": res.try_get::<String, _>("name")?,
            "selection_mode": res.try_get::<String, _>("selection_mode")?,
            "min_selection": res.try_get::<i32, _>("min_selection")?,
            "max_selection": res.try_get::<i32, _>("max_selection")?,
            "is_required": res.try_get::<bool, _>("is_required")?,
            "status": res.try_get::<String, _>("status")?,
        }),
        Some("Modifier group updated."),
    ))
}

pub async fn add_modifier(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(group_id): Path<Uuid>,
    Json(payload): Json<CreateModifierRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.modifier.manage")?;

    let id = Uuid::now_v7();
    let delta = payload.price_delta.unwrap_or(0);
    let status = payload.status.as_deref().unwrap_or("active");
    let sort_order = payload.sort_order.unwrap_or(0);

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        "INSERT INTO modifiers (id, tenant_id, modifier_group_id, name, price_delta, status, sort_order, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7, NOW(), NOW())",
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(group_id)
    .bind(payload.name.trim())
    .bind(delta)
    .bind(status)
    .bind(sort_order)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::created(
        json!({ "id": id, "modifier_group_id": group_id, "name": payload.name.trim(), "price_delta": delta, "status": status }),
        Some("Modifier added."),
    ))
}

pub async fn update_modifier(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path((group_id, modifier_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<UpdateModifierRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.modifier.manage")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let res = sqlx::query(
        r#"
        UPDATE modifiers SET
            name = COALESCE($1, name),
            price_delta = COALESCE($2, price_delta),
            status = COALESCE($3, status),
            sort_order = COALESCE($4, sort_order),
            updated_at = NOW()
        WHERE tenant_id = $5 AND modifier_group_id = $6 AND id = $7
        RETURNING id, name, price_delta, status
        "#,
    )
    .bind(payload.name.as_deref().map(str::trim))
    .bind(payload.price_delta)
    .bind(payload.status.as_deref())
    .bind(payload.sort_order)
    .bind(ctx.tenant_id)
    .bind(group_id)
    .bind(modifier_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Modifier not found.", "MODIFIER_NOT_FOUND"))?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "id": res.try_get::<Uuid, _>("id")?,
            "name": res.try_get::<String, _>("name")?,
            "price_delta": res.try_get::<i64, _>("price_delta")?,
            "status": res.try_get::<String, _>("status")?,
        }),
        Some("Modifier updated."),
    ))
}
