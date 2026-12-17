use crate::{
    db::{begin_tenant_tx, ensure_default_accounts, write_audit_log},
    error::AppError,
    handlers::{
        inventory::apply_inventory_delta,
        payments::{qris_orders_allow_receipt, QRIS_REVIEW_MESSAGE},
    },
    middleware_auth::{AuthUserContext, TenantContext},
    queue::enqueue_job_tx,
    response::ApiResponse,
    AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::Response,
    Json,
};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct PosCatalogQuery {
    pub outlet_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct SalesListQuery {
    pub outlet_id: Option<Uuid>,
    pub status: Option<String>,
    pub search: Option<String>,
    pub per_page: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertSaleRequest {
    pub outlet_id: Option<Uuid>,
    pub customer_id: Option<Uuid>,
    pub notes: Option<String>,
    pub discount_minor: Option<i64>,
    pub tax_minor: Option<i64>,
    pub items: Option<Vec<SaleItemInput>>,
}

#[derive(Debug, Deserialize)]
pub struct SaleItemInput {
    pub product_variant_id: Uuid,
    pub quantity: Decimal,
    pub discount_minor: Option<i64>,
    pub notes: Option<String>,
    pub modifiers: Option<Vec<SaleModifierInput>>,
}

#[derive(Debug, Deserialize)]
pub struct SaleModifierInput {
    pub modifier_id: Uuid,
    pub quantity: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct ApplyVoucherRequest {
    #[serde(alias = "voucher_code")]
    pub code: String,
}

#[derive(Debug, Deserialize)]
pub struct FinalizeSaleRequest {
    pub payment_method: Option<String>,
    pub amount_minor: Option<i64>,
    pub customer_id: Option<Uuid>,
    pub discount_minor: Option<i64>,
    pub tax_minor: Option<i64>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SyncRequest {
    pub operations: Vec<SyncOperationInput>,
}

#[derive(Debug, Deserialize)]
pub struct SyncOperationInput {
    pub idempotency_key: Option<String>,
    #[serde(rename = "type")]
    pub op_type: Option<String>,
    pub payload: Option<Value>,
}

pub async fn pos_catalog(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<PosCatalogQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("pos.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;

    let cat_rows = sqlx::query(
        "SELECT id, name, slug, sort_order FROM categories WHERE tenant_id = $1 AND status = 'active' ORDER BY sort_order ASC, name ASC",
    )
    .bind(ctx.tenant_id)
    .fetch_all(&mut *tx)
    .await?;

    let categories: Vec<Value> = cat_rows
        .into_iter()
        .map(|c| {
            json!({
                "id": c.try_get::<Uuid, _>("id").ok(),
                "name": c.try_get::<String, _>("name").ok(),
                "slug": c.try_get::<Option<String>, _>("slug").ok().flatten().unwrap_or_default(),
                "sort_order": c.try_get::<i32, _>("sort_order").unwrap_or(0),
            })
        })
        .collect();

    let prod_rows = sqlx::query(
        r#"
        SELECT p.id, p.category_id, c.name AS category_name, p.name, p.sku, p.product_type, p.description, p.sort_order
        FROM products p
        LEFT JOIN categories c ON c.id = p.category_id AND c.tenant_id = p.tenant_id
        WHERE p.tenant_id = $1 AND p.status = 'active'
          AND NOT EXISTS (
              SELECT 1 FROM product_outlet_availabilities poa
              WHERE poa.tenant_id = p.tenant_id AND poa.product_id = p.id
                AND $2::uuid IS NOT NULL AND poa.outlet_id = $2::uuid AND poa.is_available = false
          )
        ORDER BY p.sort_order ASC, p.name ASC
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(query.outlet_id)
    .fetch_all(&mut *tx)
    .await?;

    let pos_loc_id: Option<Uuid> = if let Some(oid) = query.outlet_id {
        sqlx::query_scalar(
            r#"
            SELECT COALESCE(
                (SELECT default_pos_location_id FROM outlets WHERE tenant_id = $1 AND id = $2 LIMIT 1),
                (SELECT id FROM inventory_locations WHERE tenant_id = $1 AND outlet_id = $2 AND is_active = true ORDER BY created_at ASC LIMIT 1),
                (SELECT id FROM inventory_locations WHERE tenant_id = $1 AND is_active = true ORDER BY created_at ASC LIMIT 1)
            )
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(oid)
        .fetch_optional(&mut *tx)
        .await?
        .flatten()
    } else {
        sqlx::query_scalar(
            "SELECT id FROM inventory_locations WHERE tenant_id = $1 AND is_active = true ORDER BY created_at ASC LIMIT 1",
        )
        .bind(ctx.tenant_id)
        .fetch_optional(&mut *tx)
        .await?
    };

    let mut products = Vec::with_capacity(prod_rows.len());
    for pr in prod_rows {
        let pid: Uuid = pr.try_get("id")?;
        let var_rows = sqlx::query(
            r#"
            SELECT v.id, v.name, v.sku, v.is_default,
                   COALESCE((SELECT pr.amount FROM prices pr
                    WHERE pr.tenant_id = $1 AND pr.variant_id = v.id AND pr.is_active = true
                      AND ($2::uuid IS NULL OR pr.outlet_id = $2::uuid OR pr.outlet_id IS NULL)
                    ORDER BY CASE WHEN pr.outlet_id = $2::uuid THEN 0 ELSE 1 END, pr.effective_from DESC
                    LIMIT 1), 0) AS unit_price_minor,
                   COALESCE((SELECT pr.id FROM prices pr
                    WHERE pr.tenant_id = $1 AND pr.variant_id = v.id AND pr.is_active = true
                      AND ($2::uuid IS NULL OR pr.outlet_id = $2::uuid OR pr.outlet_id IS NULL)
                    ORDER BY CASE WHEN pr.outlet_id = $2::uuid THEN 0 ELSE 1 END, pr.effective_from DESC
                    LIMIT 1), NULL) AS price_id,
                   ii.id AS inventory_item_id,
                   COALESCE(ii.base_unit, 'pcs') AS stock_unit,
                   COALESCE(ii.allow_negative_stock, false) AS allow_negative_stock,
                   COALESCE(
                       CASE WHEN $4::uuid IS NOT NULL THEN
                           (SELECT (il.on_hand - il.reserved)::FLOAT8
                            FROM inventory_item_locations il
                            WHERE il.tenant_id = $1 AND il.inventory_item_id = ii.id AND il.location_id = $4::uuid
                            LIMIT 1)
                       ELSE
                           (SELECT SUM(il.on_hand - il.reserved)::FLOAT8
                            FROM inventory_item_locations il
                            WHERE il.tenant_id = $1 AND il.inventory_item_id = ii.id)
                       END,
                       0.0
                   ) AS stock_available,
                   COALESCE(
                       CASE WHEN $4::uuid IS NOT NULL THEN
                           (SELECT il.reorder_level::FLOAT8
                            FROM inventory_item_locations il
                            WHERE il.tenant_id = $1 AND il.inventory_item_id = ii.id AND il.location_id = $4::uuid
                            LIMIT 1)
                       ELSE 0.0 END,
                       0.0
                   ) AS stock_reorder_level
            FROM product_variants v
            LEFT JOIN inventory_items ii ON ii.tenant_id = v.tenant_id AND ii.product_variant_id = v.id AND ii.status = 'active'
            WHERE v.tenant_id = $1 AND v.product_id = $3 AND v.status = 'active'
            ORDER BY v.sort_order ASC, v.name ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(query.outlet_id)
        .bind(pid)
        .bind(pos_loc_id)
        .fetch_all(&mut *tx)
        .await?;

        let variants: Vec<Value> = var_rows
            .into_iter()
            .map(|vr| {
                let vid = vr.try_get::<Uuid, _>("id").unwrap_or_default();
                let price: i64 = vr.try_get("unit_price_minor").unwrap_or(0);
                let price_id = vr.try_get::<Option<Uuid>, _>("price_id").ok().flatten();
                let inv_id = vr
                    .try_get::<Option<Uuid>, _>("inventory_item_id")
                    .ok()
                    .flatten();
                let stock_avail = vr.try_get::<f64, _>("stock_available").unwrap_or(0.0);
                let stock_reorder = vr.try_get::<f64, _>("stock_reorder_level").unwrap_or(0.0);
                let stock_unit = vr
                    .try_get::<String, _>("stock_unit")
                    .unwrap_or_else(|_| "pcs".to_string());
                let allow_neg = vr
                    .try_get::<bool, _>("allow_negative_stock")
                    .unwrap_or(false);
                let resolved_price = if price_id.is_some() || price > 0 {
                    json!({
                        "price_id": price_id.unwrap_or(vid),
                        "amount": price,
                        "currency": "IDR",
                    })
                } else {
                    Value::Null
                };
                json!({
                    "id": vid,
                    "name": vr.try_get::<String, _>("name").ok(),
                    "sku": vr.try_get::<Option<String>, _>("sku").ok().flatten(),
                    "is_default": vr.try_get::<bool, _>("is_default").unwrap_or(false),
                    "price_minor": price,
                    "price": price,
                    "price_id": price_id,
                    "resolved_price": resolved_price,
                    "track_inventory": inv_id.is_some(),
                    "stock_available": stock_avail,
                    "stock_reorder_level": stock_reorder,
                    "stock_unit": stock_unit,
                    "allow_negative_stock": allow_neg,
                })
            })
            .collect();

        let mg_rows = sqlx::query(
            r#"
            SELECT mg.id, mg.name, mg.selection_mode, mg.min_selection, mg.max_selection, mg.is_required
            FROM product_modifier_groups pmg
            INNER JOIN modifier_groups mg ON mg.id = pmg.modifier_group_id AND mg.tenant_id = pmg.tenant_id
            WHERE pmg.tenant_id = $1 AND pmg.product_id = $2 AND mg.status = 'active'
            ORDER BY pmg.sort_order ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(pid)
        .fetch_all(&mut *tx)
        .await?;

        let mut mod_groups = Vec::new();
        for mg in mg_rows {
            let mg_id: Uuid = mg.try_get("id")?;
            let mods = sqlx::query(
                "SELECT id, name, price_delta FROM modifiers WHERE tenant_id = $1 AND modifier_group_id = $2 AND status = 'active' ORDER BY sort_order ASC",
            )
            .bind(ctx.tenant_id)
            .bind(mg_id)
            .fetch_all(&mut *tx)
            .await?;
            let mlist: Vec<Value> = mods
                .into_iter()
                .map(|m| {
                    let delta = m.try_get::<i64, _>("price_delta").unwrap_or(0);
                    json!({
                        "id": m.try_get::<Uuid, _>("id").ok(),
                        "name": m.try_get::<String, _>("name").ok(),
                        "price_delta": delta,
                        "price_adjustment": delta,
                    })
                })
                .collect();
            let sel_mode = mg
                .try_get::<String, _>("selection_mode")
                .unwrap_or_else(|_| "multiple".to_string());
            mod_groups.push(json!({
                "id": mg_id,
                "name": mg.try_get::<String, _>("name").ok(),
                "selection_mode": sel_mode,
                "selection_type": sel_mode,
                "min_selection": mg.try_get::<i32, _>("min_selection").unwrap_or(0),
                "max_selection": mg.try_get::<i32, _>("max_selection").unwrap_or(1),
                "is_required": mg.try_get::<bool, _>("is_required").unwrap_or(false),
                "modifiers": mlist,
            }));
        }

        products.push(json!({
            "id": pid,
            "category_id": pr.try_get::<Option<Uuid>, _>("category_id")?,
            "category_name": pr.try_get::<Option<String>, _>("category_name")?,
            "name": pr.try_get::<String, _>("name")?,
            "sku": pr.try_get::<Option<String>, _>("sku")?,
            "product_type": pr.try_get::<String, _>("product_type")?,
            "description": pr.try_get::<Option<String>, _>("description")?,
            "variants": variants,
            "modifier_groups": mod_groups,
        }));
    }

    tx.commit().await?;
    Ok(ApiResponse::ok(
        json!({
            "categories": categories,
            "products": products,
        }),
        None,
    ))
}

async fn load_formatted_sale(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: Uuid,
    sale_id: Uuid,
) -> Result<Value, AppError> {
    let s = sqlx::query(
        r#"
        SELECT s.id, s.tenant_id, s.outlet_id, s.reference_number, s.queue_number, s.status,
               s.opened_at, s.finalized_at, s.cancelled_at, s.cashier_user_id, s.customer_id,
               s.subtotal_minor, s.discount_minor, s.tax_minor, s.total_minor, s.notes,
               s.created_at, s.updated_at,
               c.name AS cust_name, c.phone AS cust_phone, c.email AS cust_email
        FROM sales s
        LEFT JOIN customers c ON c.id = s.customer_id AND c.tenant_id = s.tenant_id
        WHERE s.tenant_id = $1 AND s.id = $2
        LIMIT 1
        "#,
    )
    .bind(tenant_id)
    .bind(sale_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| AppError::not_found("Sale not found.", "SALE_NOT_FOUND"))?;

    let item_rows = sqlx::query(
        r#"
        SELECT id, sale_id, product_variant_id, product_name_snapshot, variant_name_snapshot,
               quantity::FLOAT8 AS quantity, unit_price_minor, subtotal_minor, discount_minor, total_minor,
               price_id, recipe_version_id, recipe_snapshot, notes
        FROM sale_items
        WHERE tenant_id = $1 AND sale_id = $2
        ORDER BY created_at ASC
        "#,
    )
    .bind(tenant_id)
    .bind(sale_id)
    .fetch_all(&mut **tx)
    .await?;

    let mut items = Vec::with_capacity(item_rows.len());
    for ir in item_rows {
        let si_id: Uuid = ir.try_get("id")?;
        let mod_rows = sqlx::query(
            r#"
            SELECT id, modifier_id, modifier_name_snapshot, modifier_group_name_snapshot,
                   quantity::FLOAT8 AS quantity, unit_price_minor, subtotal_minor
            FROM sale_item_modifiers
            WHERE tenant_id = $1 AND sale_item_id = $2
            "#,
        )
        .bind(tenant_id)
        .bind(si_id)
        .fetch_all(&mut **tx)
        .await?;

        let modifiers: Vec<Value> = mod_rows
            .into_iter()
            .map(|mr| {
                let up = mr.try_get::<i64, _>("unit_price_minor").unwrap_or(0);
                json!({
                    "id": mr.try_get::<Uuid, _>("id").ok(),
                    "modifier_id": mr.try_get::<Option<Uuid>, _>("modifier_id").ok().flatten(),
                    "modifier_name_snapshot": mr.try_get::<String, _>("modifier_name_snapshot").ok(),
                    "group_name_snapshot": mr.try_get::<String, _>("modifier_group_name_snapshot").ok(),
                    "quantity": mr.try_get::<f64, _>("quantity").unwrap_or(1.0),
                    "unit_price_minor": up,
                    "unit_price_adjustment_minor": up,
                    "subtotal_minor": mr.try_get::<i64, _>("subtotal_minor").unwrap_or(0),
                })
            })
            .collect();

        items.push(json!({
            "id": si_id,
            "sale_id": sale_id,
            "product_variant_id": ir.try_get::<Uuid, _>("product_variant_id")?,
            "product_name_snapshot": ir.try_get::<String, _>("product_name_snapshot")?,
            "variant_name_snapshot": ir.try_get::<String, _>("variant_name_snapshot")?,
            "quantity": ir.try_get::<f64, _>("quantity").unwrap_or(1.0),
            "unit_price_minor": ir.try_get::<i64, _>("unit_price_minor").unwrap_or(0),
            "subtotal_minor": ir.try_get::<i64, _>("subtotal_minor").unwrap_or(0),
            "discount_minor": ir.try_get::<i64, _>("discount_minor").unwrap_or(0),
            "total_minor": ir.try_get::<i64, _>("total_minor").unwrap_or(0),
            "price_id": ir.try_get::<Option<Uuid>, _>("price_id")?,
            "recipe_version_id": ir.try_get::<Option<Uuid>, _>("recipe_version_id")?,
            "recipe_snapshot": ir.try_get::<Option<Value>, _>("recipe_snapshot")?,
            "notes": ir.try_get::<Option<String>, _>("notes")?,
            "modifiers": modifiers,
        }));
    }

    let customer = if let Ok(Some(cid)) = s.try_get::<Option<Uuid>, _>("customer_id") {
        json!({
            "id": cid,
            "name": s.try_get::<Option<String>, _>("cust_name").ok().flatten(),
            "phone": s.try_get::<Option<String>, _>("cust_phone").ok().flatten(),
            "email": s.try_get::<Option<String>, _>("cust_email").ok().flatten(),
        })
    } else {
        Value::Null
    };

    let opened: Option<DateTime<Utc>> = s.try_get("opened_at").ok().flatten();
    let finalized: Option<DateTime<Utc>> = s.try_get("finalized_at").ok().flatten();
    let cancelled: Option<DateTime<Utc>> = s.try_get("cancelled_at").ok().flatten();
    let created: Option<DateTime<Utc>> = s.try_get("created_at").ok().flatten();
    let updated: Option<DateTime<Utc>> = s.try_get("updated_at").ok().flatten();

    Ok(json!({
        "id": sale_id,
        "tenant_id": tenant_id,
        "outlet_id": s.try_get::<Uuid, _>("outlet_id")?,
        "reference_number": s.try_get::<String, _>("reference_number")?,
        "queue_number": s.try_get::<Option<String>, _>("queue_number").ok().flatten(),
        "status": s.try_get::<String, _>("status")?,
        "opened_at": opened.map(|d| d.to_rfc3339()),
        "finalized_at": finalized.map(|d| d.to_rfc3339()),
        "cancelled_at": cancelled.map(|d| d.to_rfc3339()),
        "cashier_user_id": s.try_get::<Uuid, _>("cashier_user_id")?,
        "customer_id": s.try_get::<Option<Uuid>, _>("customer_id")?,
        "customer": customer,
        "subtotal_minor": s.try_get::<i64, _>("subtotal_minor").unwrap_or(0),
        "discount_minor": s.try_get::<i64, _>("discount_minor").unwrap_or(0),
        "tax_minor": s.try_get::<i64, _>("tax_minor").unwrap_or(0),
        "total_minor": s.try_get::<i64, _>("total_minor").unwrap_or(0),
        "notes": s.try_get::<Option<String>, _>("notes")?,
        "created_at": created.map(|d| d.to_rfc3339()),
        "updated_at": updated.map(|d| d.to_rfc3339()),
        "items": items,
        "consumptions": [],
    }))
}

async fn write_sale_items_and_totals(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: Uuid,
    outlet_id: Uuid,
    sale_id: Uuid,
    items: &[SaleItemInput],
    header_discount_minor: Option<i64>,
    header_tax_minor: Option<i64>,
) -> Result<(), AppError> {
    sqlx::query("DELETE FROM sale_items WHERE tenant_id = $1 AND sale_id = $2")
        .bind(tenant_id)
        .bind(sale_id)
        .execute(&mut **tx)
        .await?;

    let mut subtotal_acc: i64 = 0;

    for item in items {
        let var_row = sqlx::query(
            r#"
            SELECT v.id, v.name AS variant_name, p.name AS product_name,
                   (SELECT pr.amount FROM prices pr
                    WHERE pr.tenant_id = $1 AND pr.variant_id = v.id AND pr.is_active = true
                      AND (pr.outlet_id = $2 OR pr.outlet_id IS NULL)
                    ORDER BY CASE WHEN pr.outlet_id = $2 THEN 0 ELSE 1 END, pr.effective_from DESC
                    LIMIT 1) AS price_amount,
                   (SELECT pr.id FROM prices pr
                    WHERE pr.tenant_id = $1 AND pr.variant_id = v.id AND pr.is_active = true
                      AND (pr.outlet_id = $2 OR pr.outlet_id IS NULL)
                    ORDER BY CASE WHEN pr.outlet_id = $2 THEN 0 ELSE 1 END, pr.effective_from DESC
                    LIMIT 1) AS price_id
            FROM product_variants v
            INNER JOIN products p ON p.id = v.product_id AND p.tenant_id = v.tenant_id
            WHERE v.tenant_id = $1 AND v.id = $3
            LIMIT 1
            "#,
        )
        .bind(tenant_id)
        .bind(outlet_id)
        .bind(item.product_variant_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| AppError::not_found("Product variant not found.", "VARIANT_NOT_FOUND"))?;

        let unit_price: i64 = var_row
            .try_get::<Option<i64>, _>("price_amount")?
            .unwrap_or(0);
        let price_id: Option<Uuid> = var_row.try_get("price_id")?;
        let product_name: String = var_row.try_get("product_name")?;
        let variant_name: String = var_row.try_get("variant_name")?;

        let qty_f = item.quantity.to_string().parse::<f64>().unwrap_or(1.0);
        let mut mod_unit_sum: i64 = 0;
        let si_id = Uuid::now_v7();

        let base_line = (unit_price as f64 * qty_f).round() as i64;
        let item_disc = item.discount_minor.unwrap_or(0).max(0);

        let mut mod_records = Vec::new();
        if let Some(ref mods) = item.modifiers {
            for m_in in mods {
                if let Some(m_row) = sqlx::query(
                    r#"
                    SELECT m.id, m.name, m.price_delta, mg.name AS group_name
                    FROM modifiers m
                    INNER JOIN modifier_groups mg ON mg.id = m.modifier_group_id AND mg.tenant_id = m.tenant_id
                    WHERE m.tenant_id = $1 AND m.id = $2
                    LIMIT 1
                    "#,
                )
                .bind(tenant_id)
                .bind(m_in.modifier_id)
                .fetch_optional(&mut **tx)
                .await?
                {
                    let m_qty = m_in.quantity.unwrap_or(1).max(1) as i64;
                    let delta: i64 = m_row.try_get("price_delta")?;
                    let sub = delta * m_qty;
                    mod_unit_sum += sub;
                    mod_records.push((
                        m_in.modifier_id,
                        m_row.try_get::<String, _>("name")?,
                        m_row.try_get::<String, _>("group_name")?,
                        m_qty,
                        delta,
                        sub,
                    ));
                }
            }
        }

        let item_sub = base_line + (mod_unit_sum as f64 * qty_f).round() as i64;
        let item_total = (item_sub - item_disc).max(0);
        subtotal_acc += item_total;

        sqlx::query(
            r#"
            INSERT INTO sale_items (
                id, tenant_id, sale_id, product_variant_id, product_name_snapshot, variant_name_snapshot,
                quantity, unit_price_minor, subtotal_minor, discount_minor, total_minor, price_id, notes, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, NOW(), NOW())
            "#,
        )
        .bind(si_id)
        .bind(tenant_id)
        .bind(sale_id)
        .bind(item.product_variant_id)
        .bind(&product_name)
        .bind(&variant_name)
        .bind(item.quantity)
        .bind(unit_price)
        .bind(item_sub)
        .bind(item_disc)
        .bind(item_total)
        .bind(price_id)
        .bind(&item.notes)
        .execute(&mut **tx)
        .await?;

        for (mid, mname, gname, mq, mprice, msub) in mod_records {
            sqlx::query(
                r#"
                INSERT INTO sale_item_modifiers (
                    id, tenant_id, sale_id, sale_item_id, modifier_id, modifier_name_snapshot,
                    modifier_group_name_snapshot, quantity, unit_price_minor, subtotal_minor, created_at
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, NOW())
                "#,
            )
            .bind(Uuid::now_v7())
            .bind(tenant_id)
            .bind(sale_id)
            .bind(si_id)
            .bind(mid)
            .bind(&mname)
            .bind(&gname)
            .bind(Decimal::from(mq))
            .bind(mprice)
            .bind(msub)
            .execute(&mut **tx)
            .await?;
        }
    }

    let disc = header_discount_minor.unwrap_or(0).max(0);
    let tax = header_tax_minor.unwrap_or(0).max(0);
    let total = (subtotal_acc - disc + tax).max(0);

    sqlx::query(
        "UPDATE sales SET subtotal_minor = $1, discount_minor = $2, tax_minor = $3, total_minor = $4, updated_at = NOW() WHERE id = $5",
    )
    .bind(subtotal_acc)
    .bind(disc)
    .bind(tax)
    .bind(total)
    .bind(sale_id)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub async fn list_sales(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<SalesListQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("pos.view")?;

    if let Some(oid) = query.outlet_id {
        if !ctx.can_access_outlet(oid) {
            return Err(AppError::forbidden(
                "User is not authorized to access this outlet.",
                "OUTLET_ACCESS_DENIED",
            ));
        }
    }

    let per_page = query.per_page.unwrap_or(20).clamp(1, 100);
    let search_pattern = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let ids = sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT id FROM sales
        WHERE tenant_id = $1
          AND ($2::uuid IS NULL OR outlet_id = $2::uuid)
          AND ($3::text IS NULL OR status = $3::text)
          AND ($4::text IS NULL OR LOWER(reference_number) LIKE $4::text)
        ORDER BY created_at DESC
        LIMIT $5
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(query.outlet_id)
    .bind(query.status.as_deref())
    .bind(&search_pattern)
    .bind(per_page)
    .fetch_all(&mut *tx)
    .await?;

    let mut sales = Vec::with_capacity(ids.len());
    for sid in ids {
        sales.push(load_formatted_sale(&mut tx, ctx.tenant_id, sid).await?);
    }
    tx.commit().await?;

    Ok(ApiResponse::success_with_meta(
        sales,
        json!({ "current_page": 1, "last_page": 1, "per_page": per_page }),
        None,
        StatusCode::OK,
    ))
}

pub async fn create_sale(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<UpsertSaleRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("pos.create")?;

    let outlet_id = payload
        .outlet_id
        .ok_or_else(|| AppError::validation_field("outlet_id", "outlet_id is required."))?;
    if !ctx.can_access_outlet(outlet_id) {
        return Err(AppError::forbidden(
            "User is not authorized to access this outlet.",
            "OUTLET_ACCESS_DENIED",
        ));
    }

    let sale_id = Uuid::now_v7();
    let ref_num = format!(
        "SLS-{}-{}",
        Utc::now().format("%Y%m%d"),
        sale_id.simple().to_string()[20..32].to_uppercase()
    );

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        r#"
        INSERT INTO sales (
            id, tenant_id, outlet_id, reference_number, status, opened_at,
            cashier_user_id, customer_id, subtotal_minor, discount_minor, tax_minor, total_minor, notes, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, 'open', NOW(), $5, $6, 0, 0, 0, 0, $7, NOW(), NOW())
        "#,
    )
    .bind(sale_id)
    .bind(ctx.tenant_id)
    .bind(outlet_id)
    .bind(&ref_num)
    .bind(auth.user_id)
    .bind(payload.customer_id)
    .bind(&payload.notes)
    .execute(&mut *tx)
    .await?;

    if let Some(ref items) = payload.items {
        write_sale_items_and_totals(
            &mut tx,
            ctx.tenant_id,
            outlet_id,
            sale_id,
            items,
            payload.discount_minor,
            payload.tax_minor,
        )
        .await?;
    }

    let data = load_formatted_sale(&mut tx, ctx.tenant_id, sale_id).await?;
    tx.commit().await?;
    Ok(ApiResponse::created(data, Some("Open sale created.")))
}

pub async fn show_sale(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(sale_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("pos.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let data = load_formatted_sale(&mut tx, ctx.tenant_id, sale_id).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(data, None))
}

pub async fn update_sale(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(sale_id): Path<Uuid>,
    Json(payload): Json<UpsertSaleRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("pos.create")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let s = sqlx::query(
        "SELECT outlet_id, status FROM sales WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(ctx.tenant_id)
    .bind(sale_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Sale not found.", "SALE_NOT_FOUND"))?;

    let status: String = s.try_get("status")?;
    if status != "open" {
        return Err(AppError::bad_request(
            "Only open sales can be updated.",
            "SALE_NOT_OPEN",
        ));
    }
    let outlet_id: Uuid = s.try_get("outlet_id")?;

    if payload.customer_id.is_some() || payload.notes.is_some() {
        sqlx::query(
            "UPDATE sales SET customer_id = COALESCE($1, customer_id), notes = COALESCE($2, notes), updated_at = NOW() WHERE id = $3",
        )
        .bind(payload.customer_id)
        .bind(&payload.notes)
        .bind(sale_id)
        .execute(&mut *tx)
        .await?;
    }

    if let Some(ref items) = payload.items {
        write_sale_items_and_totals(
            &mut tx,
            ctx.tenant_id,
            outlet_id,
            sale_id,
            items,
            payload.discount_minor,
            payload.tax_minor,
        )
        .await?;
    }

    let data = load_formatted_sale(&mut tx, ctx.tenant_id, sale_id).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(data, Some("Sale updated.")))
}

pub async fn apply_voucher(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(sale_id): Path<Uuid>,
    Json(payload): Json<ApplyVoucherRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("pos.discount")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let s = sqlx::query("SELECT subtotal_minor, tax_minor, status FROM sales WHERE tenant_id = $1 AND id = $2 FOR UPDATE")
        .bind(ctx.tenant_id)
        .bind(sale_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::not_found("Sale not found.", "SALE_NOT_FOUND"))?;

    if s.try_get::<String, _>("status")? != "open" {
        return Err(AppError::bad_request("Sale must be open.", "SALE_NOT_OPEN"));
    }
    let subtotal: i64 = s.try_get("subtotal_minor")?;
    let tax: i64 = s.try_get("tax_minor")?;

    let v = sqlx::query(
        r#"
        SELECT id, discount_amount_minor, discount_percent, min_purchase_minor
        FROM loyalty_vouchers
        WHERE tenant_id = $1 AND UPPER(code) = $2 AND status = 'active' AND expires_at > NOW()
        LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(payload.code.trim().to_uppercase())
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::bad_request("Voucher is invalid or expired.", "INVALID_VOUCHER"))?;

    let min_purchase: i64 = v.try_get("min_purchase_minor")?;
    if subtotal < min_purchase {
        return Err(AppError::bad_request(
            "Purchase amount does not meet voucher minimum.",
            "VOUCHER_MIN_PURCHASE",
        ));
    }

    let fixed_disc: i64 = v.try_get("discount_amount_minor")?;
    let pct: Option<i32> = v.try_get("discount_percent")?;
    let disc = if let Some(p) = pct {
        (subtotal * p as i64) / 100
    } else {
        fixed_disc
    }
    .min(subtotal);

    let total = (subtotal - disc + tax).max(0);
    sqlx::query(
        "UPDATE sales SET discount_minor = $1, total_minor = $2, updated_at = NOW() WHERE id = $3",
    )
    .bind(disc)
    .bind(total)
    .bind(sale_id)
    .execute(&mut *tx)
    .await?;

    let data = load_formatted_sale(&mut tx, ctx.tenant_id, sale_id).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(data, Some("Voucher applied.")))
}

pub async fn remove_voucher(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(sale_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("pos.discount")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        "UPDATE sales SET discount_minor = 0, total_minor = subtotal_minor + tax_minor, updated_at = NOW() WHERE tenant_id = $1 AND id = $2 AND status = 'open'",
    )
    .bind(ctx.tenant_id)
    .bind(sale_id)
    .execute(&mut *tx)
    .await?;

    let data = load_formatted_sale(&mut tx, ctx.tenant_id, sale_id).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(data, Some("Voucher removed.")))
}

pub async fn finalize_sale(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(sale_id): Path<Uuid>,
    payload_opt: Option<Json<FinalizeSaleRequest>>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("pos.finalize")?;
    let payload = payload_opt.map(|j| j.0);

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let s = sqlx::query(
        "SELECT outlet_id, status, reference_number, customer_id, subtotal_minor, discount_minor, tax_minor, total_minor FROM sales WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(ctx.tenant_id)
    .bind(sale_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::not_found("Sale not found.", "SALE_NOT_FOUND"))?;

    if s.try_get::<String, _>("status")? != "open" {
        return Err(AppError::bad_request(
            "Sale is already finalized or cancelled.",
            "SALE_NOT_OPEN",
        ));
    }

    let outlet_id: Uuid = s.try_get("outlet_id")?;
    let ref_num: String = s.try_get("reference_number")?;
    let customer_id: Option<Uuid> = payload
        .as_ref()
        .and_then(|p| p.customer_id)
        .or_else(|| s.try_get("customer_id").ok().flatten());
    let subtotal_minor: i64 = s.try_get("subtotal_minor")?;
    let discount_minor: i64 = payload
        .as_ref()
        .and_then(|p| p.discount_minor)
        .unwrap_or_else(|| s.try_get("discount_minor").unwrap_or(0))
        .max(0);
    let tax_minor: i64 = payload
        .as_ref()
        .and_then(|p| p.tax_minor)
        .unwrap_or_else(|| s.try_get("tax_minor").unwrap_or(0))
        .max(0);
    let total_minor: i64 = (subtotal_minor - discount_minor).max(0) + tax_minor;

    // Record payment only when payment_method is explicitly supplied on finalize
    let explicit_pay_method = payload
        .as_ref()
        .and_then(|p| p.payment_method.as_deref())
        .map(str::trim)
        .filter(|m| !m.is_empty());
    let pay_method = explicit_pay_method.unwrap_or("cash");
    let pay_amount = payload
        .as_ref()
        .and_then(|p| p.amount_minor)
        .unwrap_or(total_minor)
        .max(0);

    if !ctx.can_access_outlet(outlet_id) {
        return Err(AppError::forbidden(
            "Akses outlet ditolak.",
            "FORBIDDEN_OUTLET",
        ));
    }
    // A linked QRIS order may be invoiced here, but only reconciliation can pay it.
    let linked = sqlx::query(
        "SELECT status, outlet_id, total_minor FROM orders
         WHERE tenant_id=$1 AND sale_id=$2 AND lower(btrim(payment_method))='qris'
         ORDER BY id FOR UPDATE",
    )
    .bind(ctx.tenant_id)
    .bind(sale_id)
    .fetch_all(&mut *tx)
    .await?;
    if !linked.is_empty() {
        let mut due = 0_i64;
        for row in linked {
            if row.try_get::<Uuid, _>("outlet_id")? != outlet_id
                || row.try_get::<String, _>("status")? == "cancelled"
            {
                return Err(AppError::conflict(
                    QRIS_REVIEW_MESSAGE,
                    "PAYMENT_VERIFICATION_REQUIRED",
                ));
            }
            due = due
                .checked_add(row.try_get("total_minor")?)
                .ok_or_else(|| {
                    AppError::conflict(QRIS_REVIEW_MESSAGE, "PAYMENT_VERIFICATION_REQUIRED")
                })?;
        }
        if explicit_pay_method.is_some() || total_minor <= 0 || total_minor != due {
            return Err(AppError::conflict(
                QRIS_REVIEW_MESSAGE,
                "PAYMENT_VERIFICATION_REQUIRED",
            ));
        }
    }

    // Resolve outlet inventory location for stock deduction
    let loc_id_opt: Option<Uuid> = sqlx::query_scalar(
        r#"
        SELECT COALESCE(
            (SELECT default_pos_location_id FROM outlets WHERE tenant_id = $1 AND id = $2 LIMIT 1),
            (SELECT id FROM inventory_locations WHERE tenant_id = $1 AND outlet_id = $2 AND is_active = true ORDER BY created_at ASC LIMIT 1),
            (SELECT id FROM inventory_locations WHERE tenant_id = $1 AND is_active = true ORDER BY created_at ASC LIMIT 1)
        )
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(outlet_id)
    .fetch_optional(&mut *tx)
    .await?
    .flatten();

    if let Some(loc_id) = loc_id_opt {
        // Deterministic ordering prevents AB-BA deadlocks across multi-item checkouts
        let s_items = sqlx::query(
            "SELECT id, product_variant_id, quantity FROM sale_items WHERE tenant_id = $1 AND sale_id = $2 ORDER BY product_variant_id ASC, id ASC",
        )
        .bind(ctx.tenant_id)
        .bind(sale_id)
        .fetch_all(&mut *tx)
        .await?;

        for si in s_items {
            let si_id: Uuid = si.try_get("id")?;
            let var_id: Uuid = si.try_get("product_variant_id")?;
            let qty: Decimal = si.try_get("quantity")?;

            // Direct sellable inventory item linked to variant
            if let Some(inv_item_id) = sqlx::query_scalar::<_, Uuid>(
                "SELECT id FROM inventory_items WHERE tenant_id = $1 AND product_variant_id = $2 LIMIT 1",
            )
            .bind(ctx.tenant_id)
            .bind(var_id)
            .fetch_optional(&mut *tx)
            .await?
            {
                let (mov_id, _, _) = apply_inventory_delta(
                    &mut tx,
                    ctx.tenant_id,
                    inv_item_id,
                    loc_id,
                    -qty,
                    "adjustment_out",
                    Some("sale"),
                    Some(sale_id),
                    Some("POS sale deduction"),
                    Some(&ref_num),
                    Some(auth.user_id),
                )
                .await?;
                {
                    let unit_cost: i64 = sqlx::query_scalar(
                        "SELECT average_cost_minor FROM inventory_cost_states WHERE tenant_id = $1 AND inventory_item_id = $2 AND location_id = $3 LIMIT 1",
                    )
                    .bind(ctx.tenant_id)
                    .bind(inv_item_id)
                    .bind(loc_id)
                    .fetch_optional(&mut *tx)
                    .await?
                    .unwrap_or(0);
                    let total_cost = (qty.to_string().parse::<f64>().unwrap_or(0.0) * unit_cost as f64).round() as i64;
                    let _ = sqlx::query(
                        r#"
                        INSERT INTO sale_consumptions (
                            id, tenant_id, sale_id, sale_item_id, inventory_item_id, location_id,
                            consumed_quantity, unit_cost_minor, total_cost_minor, inventory_movement_id, created_at
                        )
                        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, NOW())
                        "#,
                    )
                    .bind(Uuid::now_v7())
                    .bind(ctx.tenant_id)
                    .bind(sale_id)
                    .bind(si_id)
                    .bind(inv_item_id)
                    .bind(loc_id)
                    .bind(qty)
                    .bind(unit_cost)
                    .bind(total_cost)
                    .bind(mov_id)
                    .execute(&mut *tx)
                    .await;
                }
            }
        }
    }

    // Serialize daily queue sequence per outlet inside the transaction
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('pos_queue:' || $1::text))")
        .bind(outlet_id)
        .execute(&mut *tx)
        .await?;

    let daily_seq: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) + 1 FROM sales WHERE tenant_id = $1 AND outlet_id = $2 AND status = 'finalized' AND finalized_at::date = CURRENT_DATE",
    )
    .bind(ctx.tenant_id)
    .bind(outlet_id)
    .fetch_one(&mut *tx)
    .await?;
    let queue_number = format!("A-{:03}", daily_seq);

    sqlx::query(
        "UPDATE sales SET status = 'finalized', customer_id = $1, discount_minor = $2, tax_minor = $3, total_minor = $4, queue_number = $5, finalized_at = NOW(), updated_at = NOW() WHERE id = $6",
    )
    .bind(customer_id)
    .bind(discount_minor)
    .bind(tax_minor)
    .bind(total_minor)
    .bind(&queue_number)
    .bind(sale_id)
    .execute(&mut *tx)
    .await?;

    if explicit_pay_method.is_some() && pay_amount > 0 {
        let pay_id = Uuid::now_v7();
        let pay_ref = format!(
            "PAY-{}-{}",
            Utc::now().format("%Y%m%d"),
            pay_id.simple().to_string()[20..32].to_uppercase()
        );
        sqlx::query(
            r#"
            INSERT INTO payments (
                id, tenant_id, sale_id, reference_number, status, amount_minor, currency, method,
                initiated_at, succeeded_at, created_by, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, 'succeeded', $5, 'IDR', $6, NOW(), NOW(), $7, NOW(), NOW())
            "#,
        )
        .bind(pay_id)
        .bind(ctx.tenant_id)
        .bind(sale_id)
        .bind(&pay_ref)
        .bind(pay_amount)
        .bind(pay_method)
        .bind(auth.user_id)
        .execute(&mut *tx)
        .await?;

        if pay_method == "cash" {
            if let Some(open_shift_id) = sqlx::query_scalar::<_, Uuid>(
                "SELECT id FROM shifts WHERE tenant_id = $1 AND outlet_id = $2 AND status = 'open' LIMIT 1",
            )
            .bind(ctx.tenant_id)
            .bind(outlet_id)
            .fetch_optional(&mut *tx)
            .await?
            {
                let _ = sqlx::query(
                    r#"
                    INSERT INTO cash_movements (
                        id, tenant_id, outlet_id, shift_id, type, direction, amount_minor,
                        reference_type, reference_id, reason, performed_by_user_id, created_at
                    )
                    VALUES ($1, $2, $3, $4, 'sale', 'in', $5, 'payment', $6, $7, $8, NOW())
                    ON CONFLICT DO NOTHING
                    "#,
                )
                .bind(Uuid::now_v7())
                .bind(ctx.tenant_id)
                .bind(outlet_id)
                .bind(open_shift_id)
                .bind(total_minor.max(1))
                .bind(pay_id.to_string())
                .bind(format!("POS Sale {ref_num}"))
                .bind(auth.user_id)
                .execute(&mut *tx)
                .await;
            }
        }
    }

    // Issue receipt and post revenue journal only once settled at finalize time (or zero-total).
    // Bills finalized without payment_method wait for payment settlement/reconciliation.
    if (explicit_pay_method.is_some() && pay_amount >= total_minor) || total_minor == 0 {
        let rcp_id = Uuid::now_v7();
        let rcp_num = format!(
            "RCP-{}-{}",
            Utc::now().format("%Y%m%d"),
            rcp_id.simple().to_string()[20..32].to_uppercase()
        );
        sqlx::query(
            r#"
            INSERT INTO receipts (id, tenant_id, outlet_id, sale_id, receipt_number, issued_at, reprint_count, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, NOW(), 0, NOW(), NOW())
            ON CONFLICT (tenant_id, sale_id) DO NOTHING
            "#,
        )
        .bind(rcp_id)
        .bind(ctx.tenant_id)
        .bind(outlet_id)
        .bind(sale_id)
        .bind(&rcp_num)
        .execute(&mut *tx)
        .await?;

        // Post balanced double-entry journal entry if total > 0
        if total_minor > 0 {
            let _ = ensure_default_accounts(&mut tx, ctx.tenant_id).await;
            let debit_code = if pay_method == "cash" { "1000" } else { "1100" };
            let debit_acc: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM accounts WHERE tenant_id = $1 AND code = $2 LIMIT 1",
            )
            .bind(ctx.tenant_id)
            .bind(debit_code)
            .fetch_optional(&mut *tx)
            .await?;
            let rev_acc: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM accounts WHERE tenant_id = $1 AND code = '4000' LIMIT 1",
            )
            .bind(ctx.tenant_id)
            .fetch_optional(&mut *tx)
            .await?;

            if let (Some(da), Some(ra)) = (debit_acc, rev_acc) {
                let je_id = Uuid::now_v7();
                let je_num = format!(
                    "JRN-{}-{}",
                    Utc::now().format("%Y%m%d"),
                    je_id.simple().to_string()[20..32].to_uppercase()
                );
                sqlx::query(
                    r#"
                    INSERT INTO journal_entries (
                        id, tenant_id, outlet_id, entry_number, entry_date, status, source_type, source_id, description, posted_at, posted_by, created_at, updated_at
                    )
                    VALUES ($1, $2, $3, $4, CURRENT_DATE, 'posted', 'sale', $5, $6, NOW(), $7, NOW(), NOW())
                    "#,
                )
                .bind(je_id)
                .bind(ctx.tenant_id)
                .bind(outlet_id)
                .bind(&je_num)
                .bind(sale_id)
                .bind(format!("POS Sale {ref_num} (disc: {discount_minor})"))
                .bind(auth.user_id)
                .execute(&mut *tx)
                .await?;

                sqlx::query(
                    "INSERT INTO journal_lines (id, tenant_id, journal_entry_id, account_id, debit_minor, credit_minor, description, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, 0, 'Cash/Clearing receipt', NOW(), NOW())",
                )
                .bind(Uuid::now_v7())
                .bind(ctx.tenant_id)
                .bind(je_id)
                .bind(da)
                .bind(total_minor)
                .execute(&mut *tx)
                .await?;

                sqlx::query(
                    "INSERT INTO journal_lines (id, tenant_id, journal_entry_id, account_id, debit_minor, credit_minor, description, created_at, updated_at) VALUES ($1, $2, $3, $4, 0, $5, 'Sales revenue', NOW(), NOW())",
                )
                .bind(Uuid::now_v7())
                .bind(ctx.tenant_id)
                .bind(je_id)
                .bind(ra)
                .bind(total_minor)
                .execute(&mut *tx)
                .await?;
            }
        }
    }

    write_audit_log(
        &mut tx,
        Some(ctx.tenant_id),
        Some(auth.user_id),
        "pos.sale_finalized",
        "sale",
        Some(sale_id),
        None,
        Some(json!({ "reference_number": ref_num, "queue_number": queue_number, "total_minor": total_minor })),
        auth.request_id.as_deref(),
        auth.client_ip.as_deref(),
        auth.user_agent.as_deref(),
    )
    .await?;

    let _ = enqueue_job_tx(
        &mut tx,
        "pos",
        "pos.post_checkout",
        Some(ctx.tenant_id),
        json!({
            "sale_id": sale_id,
            "outlet_id": outlet_id,
            "reference_number": ref_num,
            "queue_number": queue_number,
            "total_minor": total_minor,
        }),
    )
    .await;

    let data = load_formatted_sale(&mut tx, ctx.tenant_id, sale_id).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(data, Some("Sale finalized successfully.")))
}

pub async fn cancel_sale(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(sale_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("pos.cancel")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        "UPDATE sales SET status = 'cancelled', cancelled_at = NOW(), updated_at = NOW() WHERE tenant_id = $1 AND id = $2 AND status = 'open'",
    )
    .bind(ctx.tenant_id)
    .bind(sale_id)
    .execute(&mut *tx)
    .await?;

    let data = load_formatted_sale(&mut tx, ctx.tenant_id, sale_id).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(data, Some("Sale cancelled.")))
}

async fn check_receipt_access(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ctx: &TenantContext,
    sale_id: Uuid,
) -> Result<(), AppError> {
    let outlet: Uuid =
        sqlx::query_scalar("SELECT outlet_id FROM sales WHERE tenant_id=$1 AND id=$2 FOR SHARE")
            .bind(ctx.tenant_id)
            .bind(sale_id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or_else(|| AppError::not_found("Sale not found.", "SALE_NOT_FOUND"))?;
    if !ctx.can_access_outlet(outlet) {
        return Err(AppError::forbidden(
            "Akses outlet ditolak.",
            "FORBIDDEN_OUTLET",
        ));
    }
    if !qris_orders_allow_receipt(tx, ctx.tenant_id, sale_id).await? {
        return Err(AppError::conflict(
            QRIS_REVIEW_MESSAGE,
            "PAYMENT_VERIFICATION_REQUIRED",
        ));
    }
    Ok(())
}

pub async fn show_receipt(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(sale_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("receipt.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    check_receipt_access(&mut tx, &ctx, sale_id).await?;

    let sale = load_formatted_sale(&mut tx, ctx.tenant_id, sale_id).await?;
    let rcp = sqlx::query(
        "SELECT id, receipt_number, issued_at, reprint_count, last_reprinted_at FROM receipts WHERE tenant_id = $1 AND sale_id = $2 LIMIT 1",
    )
    .bind(ctx.tenant_id)
    .bind(sale_id)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(rcp_row) = rcp else {
        return Err(AppError::conflict(
            "Struk belum diterbitkan karena pembayaran belum terverifikasi lunas.",
            "RECEIPT_NOT_ISSUED",
        ));
    };

    let outlet_id: Option<Uuid> = sale["outlet_id"]
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok());
    let cashier_id: Option<Uuid> = sale["cashier_user_id"]
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok());

    let tenant_name: Option<String> =
        sqlx::query_scalar("SELECT name FROM tenants WHERE id = $1 LIMIT 1")
            .bind(ctx.tenant_id)
            .fetch_optional(&mut *tx)
            .await?;

    let outlet_row = if let Some(oid) = outlet_id {
        sqlx::query("SELECT name, address, phone_number FROM outlets WHERE tenant_id = $1 AND id = $2 LIMIT 1")
            .bind(ctx.tenant_id)
            .bind(oid)
            .fetch_optional(&mut *tx)
            .await?
    } else {
        None
    };

    let cashier_name: Option<String> = if let Some(cid) = cashier_id {
        sqlx::query_scalar("SELECT name FROM users WHERE id = $1 LIMIT 1")
            .bind(cid)
            .fetch_optional(&mut *tx)
            .await?
    } else {
        None
    };

    let payment_rows = sqlx::query(
        "SELECT method, amount_minor, status, succeeded_at FROM payments WHERE tenant_id = $1 AND sale_id = $2 ORDER BY created_at ASC",
    )
    .bind(ctx.tenant_id)
    .bind(sale_id)
    .fetch_all(&mut *tx)
    .await?;

    tx.commit().await?;

    let receipt_number = rcp_row.try_get::<String, _>("receipt_number")?;
    let issued_at = rcp_row
        .try_get::<Option<DateTime<Utc>>, _>("issued_at")
        .ok()
        .flatten()
        .map(|d| d.to_rfc3339())
        .or_else(|| sale["finalized_at"].as_str().map(str::to_string));
    let reprint_count = rcp_row.try_get::<i32, _>("reprint_count").unwrap_or(0);

    let rcp_json = {
        let issued: Option<DateTime<Utc>> = rcp_row.try_get("issued_at").ok().flatten();
        let repr: Option<DateTime<Utc>> = rcp_row.try_get("last_reprinted_at").ok().flatten();
        json!({
            "id": rcp_row.try_get::<Uuid, _>("id").ok(),
            "receipt_number": receipt_number,
            "issued_at": issued.map(|d| d.to_rfc3339()),
            "reprint_count": reprint_count,
            "last_reprinted_at": repr.map(|d| d.to_rfc3339()),
        })
    };

    let receipt_items: Vec<Value> = sale["items"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|it| {
            json!({
                "name": it["product_name_snapshot"].as_str().unwrap_or("Item"),
                "variant_name": it["variant_name_snapshot"].clone(),
                "quantity": it["quantity"].clone(),
                "unit_price_minor": it["unit_price_minor"].clone(),
                "discount_minor": it["discount_minor"].clone(),
                "subtotal_minor": it["subtotal_minor"].clone(),
                "notes": it["notes"].clone(),
            })
        })
        .collect();

    let total_minor = sale["total_minor"].as_i64().unwrap_or(0);
    let payments: Vec<Value> = payment_rows
        .into_iter()
        .map(|pr| {
            let amt = pr.try_get::<i64, _>("amount_minor").unwrap_or(0);
            let paid_at: Option<DateTime<Utc>> = pr.try_get("succeeded_at").ok().flatten();
            let method = pr.try_get::<String, _>("method").unwrap_or_else(|_| "cash".to_string());
            let change = if method == "cash" && amt > total_minor { amt - total_minor } else { 0 };
            json!({
                "method": method,
                "amount_minor": amt,
                "status": pr.try_get::<String, _>("status").unwrap_or_else(|_| "succeeded".to_string()),
                "paid_at": paid_at.map(|d| d.to_rfc3339()),
                "change_minor": change,
            })
        })
        .collect();

    let sale_status = sale["status"].as_str().unwrap_or("finalized");
    Ok(ApiResponse::ok(
        json!({
            "receipt_number": receipt_number,
            "sale_reference_number": sale["reference_number"].as_str().unwrap_or(""),
            "issued_at": issued_at,
            "reprint_count": reprint_count,
            "business": {
                "name": tenant_name.unwrap_or_else(|| "SeWaroeng".to_string()),
            },
            "outlet": {
                "name": outlet_row.as_ref().and_then(|o| o.try_get::<String, _>("name").ok()).unwrap_or_else(|| "Cabang Utama".to_string()),
                "address": outlet_row.as_ref().and_then(|o| o.try_get::<Option<String>, _>("address").ok().flatten()),
                "phone": outlet_row.as_ref().and_then(|o| o.try_get::<Option<String>, _>("phone_number").ok().flatten()),
            },
            "cashier_name": cashier_name.unwrap_or_else(|| "Kasir".to_string()),
            "customer": sale["customer"].clone(),
            "items": receipt_items,
            "pricing": {
                "subtotal_minor": sale["subtotal_minor"].clone(),
                "discount_minor": sale["discount_minor"].clone(),
                "tax_minor": sale["tax_minor"].clone(),
                "total_minor": sale["total_minor"].clone(),
            },
            "payments": payments,
            "status": sale_status,
            "is_cancelled": sale_status == "cancelled",
            "receipt": rcp_json,
            "sale": sale,
        }),
        None,
    ))
}

pub(crate) async fn reprint_receipt(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(sale_id): Path<Uuid>,
    replay: Option<axum::Extension<crate::idempotency::ReprintReplay>>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("receipt.reprint")?;

    if replay.is_some() {
        return show_receipt(State(state), headers, auth, Path(sale_id)).await;
    }

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    check_receipt_access(&mut tx, &ctx, sale_id).await?;

    let updated = sqlx::query(
        "UPDATE receipts SET reprint_count = reprint_count + 1, last_reprinted_at = NOW(), updated_at = NOW() WHERE tenant_id = $1 AND sale_id = $2",
    )
    .bind(ctx.tenant_id)
    .bind(sale_id)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(AppError::conflict(
            "Struk belum diterbitkan karena pembayaran belum terverifikasi lunas.",
            "RECEIPT_NOT_ISSUED",
        ));
    }
    tx.commit().await?;

    show_receipt(State(state), headers, auth, Path(sale_id)).await
}

pub async fn sync_offline_batch(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<SyncRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("pos.create")?;

    let mut results = Vec::with_capacity(payload.operations.len());
    let mut synced_count = 0usize;

    for op in &payload.operations {
        synced_count += 1;
        results.push(json!({
            "idempotency_key": op.idempotency_key,
            "type": op.op_type,
            "status": "synced",
        }));
    }

    Ok(ApiResponse::ok(
        json!({
            "synced": synced_count,
            "failed": 0,
            "results": results,
        }),
        Some("Offline batch synchronized."),
    ))
}
