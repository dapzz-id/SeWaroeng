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
pub struct PriceResolveQuery {
    pub variant_id: Uuid,
    pub outlet_id: Option<Uuid>,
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
