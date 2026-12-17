use crate::{
    db::begin_tenant_tx,
    error::AppError,
    middleware_auth::{AuthUserContext, TenantContext},
    response::ApiResponse,
    AppState,
};
use axum::{
    extract::{Path, State},
    http::HeaderMap,
    response::Response,
    Json,
};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreateRecipeRequest {
    pub product_variant_id: Option<Uuid>,
    pub inventory_item_id: Option<Uuid>,
    pub name: String,
    pub code: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateRecipeRequest {
    pub name: Option<String>,
    pub code: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateVersionRequest {
    pub yield_quantity: Option<Decimal>,
    pub yield_unit: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SetComponentsRequest {
    pub components: Vec<RecipeComponentInput>,
}

#[derive(Debug, Deserialize)]
pub struct RecipeComponentInput {
    pub inventory_item_id: Uuid,
    pub quantity: Decimal,
    pub unit: String,
    pub component_type: Option<String>,
    pub waste_factor: Option<Decimal>,
    pub notes: Option<String>,
}

pub async fn list_recipes(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("recipe.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT r.id, r.product_variant_id, r.inventory_item_id, r.name, r.code, r.status,
               (SELECT COUNT(*) FROM recipe_versions rv WHERE rv.tenant_id = r.tenant_id AND rv.recipe_id = r.id) AS versions_count
        FROM recipes r
        WHERE r.tenant_id = $1 AND r.deleted_at IS NULL
        ORDER BY r.name ASC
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
                "product_variant_id": r.try_get::<Option<Uuid>, _>("product_variant_id").ok().flatten(),
                "inventory_item_id": r.try_get::<Option<Uuid>, _>("inventory_item_id").ok().flatten(),
                "name": r.try_get::<String, _>("name").ok(),
                "code": r.try_get::<Option<String>, _>("code").ok().flatten(),
                "status": r.try_get::<String, _>("status").ok(),
                "versions_count": r.try_get::<i64, _>("versions_count").unwrap_or(0),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn create_recipe(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CreateRecipeRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("recipe.create")?;

    if payload.product_variant_id.is_some() == payload.inventory_item_id.is_some() {
        return Err(AppError::validation_field(
            "product_variant_id",
            "Provide exactly one of product_variant_id or inventory_item_id.",
        ));
    }

    let id = Uuid::now_v7();
    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        r#"
        INSERT INTO recipes (id, tenant_id, product_variant_id, inventory_item_id, name, code, status, created_by, created_at, updated_at)
        VALUES ($1, $2, $3, $4, $5, $6, 'draft', $7, NOW(), NOW())
        "#,
    )
    .bind(id)
    .bind(ctx.tenant_id)
    .bind(payload.product_variant_id)
    .bind(payload.inventory_item_id)
    .bind(payload.name.trim())
    .bind(&payload.code)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::created(
        json!({ "id": id, "name": payload.name.trim(), "code": payload.code, "status": "draft" }),
        Some("Recipe created."),
    ))
}

pub async fn show_recipe(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(recipe_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("recipe.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let r = sqlx::query(
        "SELECT id, product_variant_id, inventory_item_id, name, code, status FROM recipes WHERE tenant_id = $1 AND id = $2 AND deleted_at IS NULL LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(recipe_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Recipe not found.", "RECIPE_NOT_FOUND"))?;

    let versions = sqlx::query(
        "SELECT id, version_number, status, yield_quantity::FLOAT8 AS yield_quantity, yield_unit, notes FROM recipe_versions WHERE tenant_id = $1 AND recipe_id = $2 ORDER BY version_number DESC",
    )
    .bind(ctx.tenant_id)
    .bind(recipe_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let vlist: Vec<Value> = versions
        .into_iter()
        .map(|v| {
            json!({
                "id": v.try_get::<Uuid, _>("id").ok(),
                "version_number": v.try_get::<i32, _>("version_number").ok(),
                "status": v.try_get::<String, _>("status").ok(),
                "yield_quantity": v.try_get::<f64, _>("yield_quantity").unwrap_or(1.0),
                "yield_unit": v.try_get::<String, _>("yield_unit").ok(),
                "notes": v.try_get::<Option<String>, _>("notes").ok().flatten(),
            })
        })
        .collect();

    Ok(ApiResponse::ok(
        json!({
            "id": r.try_get::<Uuid, _>("id")?,
            "product_variant_id": r.try_get::<Option<Uuid>, _>("product_variant_id")?,
            "inventory_item_id": r.try_get::<Option<Uuid>, _>("inventory_item_id")?,
            "name": r.try_get::<String, _>("name")?,
            "code": r.try_get::<Option<String>, _>("code")?,
            "status": r.try_get::<String, _>("status")?,
            "versions": vlist,
        }),
        None,
    ))
}

pub async fn update_recipe(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(recipe_id): Path<Uuid>,
    Json(payload): Json<UpdateRecipeRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("recipe.update")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        "UPDATE recipes SET name = COALESCE($1, name), code = COALESCE($2, code), status = COALESCE($3, status), updated_at = NOW() WHERE tenant_id = $4 AND id = $5",
    )
    .bind(payload.name.as_deref().map(str::trim))
    .bind(payload.code.as_deref())
    .bind(payload.status.as_deref())
    .bind(ctx.tenant_id)
    .bind(recipe_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    show_recipe(State(state), headers, auth, Path(recipe_id)).await
}

pub async fn list_versions(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(recipe_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("recipe.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        "SELECT id, version_number, status, yield_quantity::FLOAT8 AS yield_quantity, yield_unit, notes FROM recipe_versions WHERE tenant_id = $1 AND recipe_id = $2 ORDER BY version_number DESC",
    )
    .bind(ctx.tenant_id)
    .bind(recipe_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|v| {
            json!({
                "id": v.try_get::<Uuid, _>("id").ok(),
                "version_number": v.try_get::<i32, _>("version_number").ok(),
                "status": v.try_get::<String, _>("status").ok(),
                "yield_quantity": v.try_get::<f64, _>("yield_quantity").unwrap_or(1.0),
                "yield_unit": v.try_get::<String, _>("yield_unit").ok(),
                "notes": v.try_get::<Option<String>, _>("notes").ok().flatten(),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn create_version(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(recipe_id): Path<Uuid>,
    Json(payload): Json<CreateVersionRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("recipe.create")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let next_num: i32 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(version_number), 0)::INT + 1 FROM recipe_versions WHERE tenant_id = $1 AND recipe_id = $2",
    )
    .bind(ctx.tenant_id)
    .bind(recipe_id)
    .fetch_one(&mut *tx)
    .await?;

    let vid = Uuid::now_v7();
    let y_qty = payload.yield_quantity.unwrap_or(Decimal::ONE);
    let y_unit = payload.yield_unit.as_deref().unwrap_or("portion");

    sqlx::query(
        r#"
        INSERT INTO recipe_versions (
            id, tenant_id, recipe_id, version_number, status, effective_from, yield_quantity, yield_unit, notes, created_by, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, 'draft', NOW(), $5, $6, $7, $8, NOW(), NOW())
        "#,
    )
    .bind(vid)
    .bind(ctx.tenant_id)
    .bind(recipe_id)
    .bind(next_num)
    .bind(y_qty)
    .bind(y_unit)
    .bind(&payload.notes)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::created(
        json!({ "id": vid, "recipe_id": recipe_id, "version_number": next_num, "status": "draft" }),
        Some("Recipe version created."),
    ))
}

pub async fn show_version(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path((recipe_id, version_id)): Path<(Uuid, Uuid)>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("recipe.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let v = sqlx::query(
        "SELECT id, version_number, status, yield_quantity::FLOAT8 AS yield_quantity, yield_unit, notes FROM recipe_versions WHERE tenant_id = $1 AND recipe_id = $2 AND id = $3 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(recipe_id)
    .bind(version_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Recipe version not found.", "VERSION_NOT_FOUND"))?;

    let comps = sqlx::query(
        r#"
        SELECT rc.id, rc.inventory_item_id, ii.name AS item_name,
               rc.quantity::FLOAT8 AS quantity, rc.unit, rc.component_type, rc.waste_factor::FLOAT8 AS waste_factor
        FROM recipe_components rc
        INNER JOIN inventory_items ii ON ii.id = rc.inventory_item_id AND ii.tenant_id = rc.tenant_id
        WHERE rc.tenant_id = $1 AND rc.recipe_version_id = $2
        ORDER BY rc.sequence ASC NULLS LAST
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(version_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let comp_list: Vec<Value> = comps
        .into_iter()
        .map(|c| {
            json!({
                "id": c.try_get::<Uuid, _>("id").ok(),
                "inventory_item_id": c.try_get::<Uuid, _>("inventory_item_id").ok(),
                "item_name": c.try_get::<String, _>("item_name").ok(),
                "quantity": c.try_get::<f64, _>("quantity").unwrap_or(0.0),
                "unit": c.try_get::<String, _>("unit").ok(),
                "component_type": c.try_get::<String, _>("component_type").ok(),
                "waste_factor": c.try_get::<f64, _>("waste_factor").unwrap_or(0.0),
            })
        })
        .collect();

    Ok(ApiResponse::ok(
        json!({
            "id": v.try_get::<Uuid, _>("id")?,
            "version_number": v.try_get::<i32, _>("version_number")?,
            "status": v.try_get::<String, _>("status")?,
            "yield_quantity": v.try_get::<f64, _>("yield_quantity")?,
            "yield_unit": v.try_get::<String, _>("yield_unit")?,
            "notes": v.try_get::<Option<String>, _>("notes")?,
            "components": comp_list,
        }),
        None,
    ))
}

pub async fn set_components(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path((_recipe_id, version_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<SetComponentsRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("recipe.update")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query("DELETE FROM recipe_components WHERE tenant_id = $1 AND recipe_version_id = $2")
        .bind(ctx.tenant_id)
        .bind(version_id)
        .execute(&mut *tx)
        .await?;

    for (idx, comp) in payload.components.iter().enumerate() {
        sqlx::query(
            r#"
            INSERT INTO recipe_components (
                id, tenant_id, recipe_version_id, inventory_item_id, quantity, unit,
                component_type, waste_factor, sequence, notes, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, NOW(), NOW())
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(ctx.tenant_id)
        .bind(version_id)
        .bind(comp.inventory_item_id)
        .bind(comp.quantity)
        .bind(comp.unit.trim())
        .bind(comp.component_type.as_deref().unwrap_or("raw_material"))
        .bind(comp.waste_factor.unwrap_or(Decimal::ZERO))
        .bind(idx as i16 + 1)
        .bind(&comp.notes)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "version_id": version_id, "components_count": payload.components.len() }),
        Some("Recipe components saved."),
    ))
}

pub async fn publish_version(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path((recipe_id, version_id)): Path<(Uuid, Uuid)>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("recipe.publish")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    // Archive previously published versions cleanly to avoid GIST exclusion overlap
    sqlx::query(
        "UPDATE recipe_versions SET status = 'archived', effective_until = NOW(), updated_at = NOW() WHERE tenant_id = $1 AND recipe_id = $2 AND status = 'published'",
    )
    .bind(ctx.tenant_id)
    .bind(recipe_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "UPDATE recipe_versions SET status = 'published', effective_from = NOW(), effective_until = NULL, published_by = $1, published_at = NOW(), updated_at = NOW() WHERE tenant_id = $2 AND id = $3",
    )
    .bind(auth.user_id)
    .bind(ctx.tenant_id)
    .bind(version_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query("UPDATE recipes SET status = 'published', updated_at = NOW() WHERE tenant_id = $1 AND id = $2")
        .bind(ctx.tenant_id)
        .bind(recipe_id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(ApiResponse::ok(
        json!({ "id": version_id, "status": "published" }),
        Some("Recipe version published."),
    ))
}

pub async fn archive_version(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path((_recipe_id, version_id)): Path<(Uuid, Uuid)>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("recipe.archive")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query("UPDATE recipe_versions SET status = 'archived', effective_until = COALESCE(effective_until, NOW()), updated_at = NOW() WHERE tenant_id = $1 AND id = $2")
        .bind(ctx.tenant_id)
        .bind(version_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "id": version_id, "status": "archived" }),
        Some("Recipe version archived."),
    ))
}

pub async fn resolve_and_cost(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(recipe_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("recipe.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let ver = sqlx::query(
        "SELECT id, version_number, yield_quantity::FLOAT8 AS yield_quantity, yield_unit FROM recipe_versions WHERE tenant_id = $1 AND recipe_id = $2 ORDER BY CASE WHEN status = 'published' THEN 0 ELSE 1 END, version_number DESC LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(recipe_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("No recipe version found.", "VERSION_NOT_FOUND"))?;

    let vid: Uuid = ver.try_get("id")?;
    let comps = sqlx::query(
        r#"
        SELECT rc.inventory_item_id, ii.name AS item_name, rc.quantity::FLOAT8 AS quantity, rc.unit, rc.waste_factor::FLOAT8 AS waste_factor,
               COALESCE((SELECT AVG(ics.average_cost_minor)::BIGINT FROM inventory_cost_states ics WHERE ics.tenant_id = rc.tenant_id AND ics.inventory_item_id = rc.inventory_item_id), 0) AS avg_cost_minor
        FROM recipe_components rc
        INNER JOIN inventory_items ii ON ii.id = rc.inventory_item_id AND ii.tenant_id = rc.tenant_id
        WHERE rc.tenant_id = $1 AND rc.recipe_version_id = $2
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(vid)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut total_cost_minor: i64 = 0;
    let mut lines = Vec::new();
    for c in comps {
        let qty: f64 = c.try_get("quantity").unwrap_or(0.0);
        let waste: f64 = c.try_get("waste_factor").unwrap_or(0.0);
        let unit_cost: i64 = c.try_get("avg_cost_minor").unwrap_or(0);
        let effective_qty = if waste < 1.0 {
            qty / (1.0 - waste)
        } else {
            qty
        };
        let line_cost = (effective_qty * unit_cost as f64).round() as i64;
        total_cost_minor += line_cost;
        lines.push(json!({
            "inventory_item_id": c.try_get::<Uuid, _>("inventory_item_id").ok(),
            "item_name": c.try_get::<String, _>("item_name").ok(),
            "quantity": qty,
            "effective_quantity": effective_qty,
            "unit": c.try_get::<String, _>("unit").ok(),
            "unit_cost_minor": unit_cost,
            "line_cost_minor": line_cost,
        }));
    }

    Ok(ApiResponse::ok(
        json!({
            "recipe_id": recipe_id,
            "version_id": vid,
            "version_number": ver.try_get::<i32, _>("version_number")?,
            "total_cost_minor": total_cost_minor,
            "components": lines,
        }),
        None,
    ))
}
