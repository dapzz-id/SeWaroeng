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
use sqlx::Row;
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
    pub search: Option<String>,
    pub per_page: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateProductRequest {
    pub category_id: Option<Uuid>,
    pub name: String,
    pub sku: Option<String>,
    pub description: Option<String>,
    pub product_type: Option<String>,
    pub status: Option<String>,
    pub sort_order: Option<i32>,
    pub price: Option<i64>,
    pub base_unit: Option<String>,
    pub track_inventory: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProductRequest {
    pub category_id: Option<Uuid>,
    pub name: Option<String>,
    pub sku: Option<String>,
    pub description: Option<String>,
    pub status: Option<String>,
    pub sort_order: Option<i32>,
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
        return Err(AppError::validation_field("name", "Category name is required."));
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

pub async fn list_products(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<ProductListQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("catalog.view")?;

    let limit = query.per_page.unwrap_or(50).clamp(1, 200);
    let search_pattern = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;

    let rows = sqlx::query(
        r#"
        SELECT p.id, p.category_id, c.name AS category_name, p.name, p.slug, p.sku,
               p.description, p.product_type, p.status, p.sort_order
        FROM products p
        LEFT JOIN categories c ON c.id = p.category_id AND c.tenant_id = p.tenant_id
        WHERE p.tenant_id = $1
          AND ($2::uuid IS NULL OR p.category_id = $2::uuid)
          AND ($3::text IS NULL OR LOWER(p.name) LIKE $3::text OR LOWER(COALESCE(p.sku, '')) LIKE $3::text)
        ORDER BY p.sort_order ASC, p.name ASC
        LIMIT $4
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(query.category_id)
    .bind(&search_pattern)
    .bind(limit)
    .fetch_all(&mut *tx)
    .await?;

    let mut products = Vec::with_capacity(rows.len());
    for row in rows {
        let product_id: Uuid = row.try_get("id")?;
        let variant_rows = sqlx::query(
            r#"
            SELECT v.id, v.name, v.sku, v.status, v.is_default, v.sort_order,
                   (SELECT pr.amount FROM prices pr
                    WHERE pr.tenant_id = $1 AND pr.variant_id = v.id AND pr.is_active = true
                    ORDER BY pr.outlet_id NULLS LAST, pr.effective_from DESC LIMIT 1) AS price_amount
            FROM product_variants v
            WHERE v.tenant_id = $1 AND v.product_id = $2
            ORDER BY v.sort_order ASC, v.name ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(product_id)
        .fetch_all(&mut *tx)
        .await?;

        let variants: Vec<Value> = variant_rows
            .into_iter()
            .map(|vr| {
                json!({
                    "id": vr.try_get::<Uuid, _>("id").ok(),
                    "name": vr.try_get::<String, _>("name").ok(),
                    "sku": vr.try_get::<Option<String>, _>("sku").ok().flatten(),
                    "status": vr.try_get::<String, _>("status").ok(),
                    "is_default": vr.try_get::<bool, _>("is_default").ok(),
                    "sort_order": vr.try_get::<i32, _>("sort_order").ok(),
                    "price": vr.try_get::<Option<i64>, _>("price_amount").ok().flatten().unwrap_or(0),
                })
            })
            .collect();

        products.push(json!({
            "id": product_id,
            "category_id": row.try_get::<Option<Uuid>, _>("category_id")?,
            "category_name": row.try_get::<Option<String>, _>("category_name")?,
            "name": row.try_get::<String, _>("name")?,
            "slug": row.try_get::<Option<String>, _>("slug")?,
            "sku": row.try_get::<Option<String>, _>("sku")?,
            "description": row.try_get::<Option<String>, _>("description")?,
            "product_type": row.try_get::<String, _>("product_type")?,
            "status": row.try_get::<String, _>("status")?,
            "sort_order": row.try_get::<i32, _>("sort_order")?,
            "variants": variants,
        }));
    }

    tx.commit().await?;

    Ok(ApiResponse::success_with_meta(
        products,
        json!({ "current_page": 1, "last_page": 1, "per_page": limit }),
        None,
        StatusCode::OK,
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
        return Err(AppError::validation_field("name", "Product name is required."));
    }

    let product_id = Uuid::now_v7();
    let variant_id = Uuid::now_v7();
    let slug = format!(
        "{}-{}",
        name.to_lowercase().replace(' ', "-"),
        &product_id.to_string()[..6]
    );
    let p_type = payload.product_type.as_deref().unwrap_or("product");
    let status = payload.status.as_deref().unwrap_or("active");
    let base_unit = payload.base_unit.as_deref().unwrap_or("piece");
    let initial_price = payload.price.unwrap_or(0).max(0);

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

    sqlx::query(
        r#"
        INSERT INTO product_variants (
            id, tenant_id, product_id, name, sku, status, is_default, sort_order, created_at, updated_at
        )
        VALUES ($1, $2, $3, 'Standar', $4, 'active', true, 0, NOW(), NOW())
        "#,
    )
    .bind(variant_id)
    .bind(ctx.tenant_id)
    .bind(product_id)
    .bind(&payload.sku)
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
    .bind(variant_id)
    .bind(initial_price)
    .execute(&mut *tx)
    .await?;

    if payload.track_inventory.unwrap_or(true) {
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
        .bind(variant_id)
        .bind(&payload.sku)
        .bind(name)
        .bind(base_unit)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;

    Ok(ApiResponse::created(
        json!({
            "id": product_id,
            "category_id": payload.category_id,
            "name": name,
            "slug": slug,
            "sku": payload.sku,
            "product_type": p_type,
            "status": status,
            "variants": [{
                "id": variant_id,
                "name": "Standar",
                "is_default": true,
                "price": initial_price,
            }],
        }),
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
    let row = sqlx::query(
        r#"
        SELECT id, category_id, name, slug, sku, description, product_type, status, sort_order
        FROM products WHERE tenant_id = $1 AND id = $2 LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(product_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Product not found.", "PRODUCT_NOT_FOUND"))?;

    let variant_rows = sqlx::query(
        r#"
        SELECT v.id, v.name, v.sku, v.status, v.is_default,
               (SELECT pr.amount FROM prices pr
                WHERE pr.tenant_id = $1 AND pr.variant_id = v.id AND pr.is_active = true
                ORDER BY pr.outlet_id NULLS LAST, pr.effective_from DESC LIMIT 1) AS price_amount
        FROM product_variants v
        WHERE v.tenant_id = $1 AND v.product_id = $2
        ORDER BY v.sort_order ASC
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(product_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let variants: Vec<Value> = variant_rows
        .into_iter()
        .map(|vr| {
            json!({
                "id": vr.try_get::<Uuid, _>("id").ok(),
                "name": vr.try_get::<String, _>("name").ok(),
                "sku": vr.try_get::<Option<String>, _>("sku").ok().flatten(),
                "status": vr.try_get::<String, _>("status").ok(),
                "is_default": vr.try_get::<bool, _>("is_default").ok(),
                "price": vr.try_get::<Option<i64>, _>("price_amount").ok().flatten().unwrap_or(0),
            })
        })
        .collect();

    Ok(ApiResponse::ok(
        json!({
            "id": row.try_get::<Uuid, _>("id")?,
            "category_id": row.try_get::<Option<Uuid>, _>("category_id")?,
            "name": row.try_get::<String, _>("name")?,
            "slug": row.try_get::<Option<String>, _>("slug")?,
            "sku": row.try_get::<Option<String>, _>("sku")?,
            "description": row.try_get::<Option<String>, _>("description")?,
            "product_type": row.try_get::<String, _>("product_type")?,
            "status": row.try_get::<String, _>("status")?,
            "variants": variants,
        }),
        None,
    ))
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
    tx.commit().await?;

    show_product(State(state), headers, auth, Path(product_id)).await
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
        return Err(AppError::validation_field("amount", "Price amount must be >= 0."));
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
