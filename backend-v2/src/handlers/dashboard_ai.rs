use crate::{
    db::begin_tenant_tx,
    error::AppError,
    middleware_auth::{AuthUserContext, TenantContext},
    response::ApiResponse,
    AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    response::Response,
    Json,
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct DashboardQuery {
    pub period: Option<String>,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub outlet_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct CopilotRequest {
    pub prompt: Option<String>,
    pub question: Option<String>,
    pub query: Option<String>,
    pub outlet_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct NotificationQuery {
    pub unread_only: Option<bool>,
    pub per_page: Option<i64>,
}

fn resolve_period_bounds(query: &DashboardQuery) -> (String, NaiveDate, NaiveDate) {
    let today = Utc::now().date_naive();
    if let (Some(s), Some(e)) = (query.start_date, query.end_date) {
        return ("custom".to_string(), s, e);
    }
    let name = query.period.as_deref().unwrap_or("today").to_lowercase();
    let start = match name.as_str() {
        "7d" | "week" | "this_week" => today - chrono::Duration::days(6),
        "30d" | "month" | "this_month" => today - chrono::Duration::days(29),
        _ => today,
    };
    (name, start, today)
}

pub async fn dashboard_index(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<DashboardQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("dashboard.view")?;

    let (period_name, start, end) = resolve_period_bounds(&query);
    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;

    let sales_kpi = sqlx::query(
        r#"
        SELECT COUNT(*) AS tx_count,
               COALESCE(SUM(total_minor), 0)::BIGINT AS gross_sales_minor
        FROM sales
        WHERE tenant_id = $1 AND status = 'finalized'
          AND finalized_at::date BETWEEN $2 AND $3
          AND ($4::uuid IS NULL OR outlet_id = $4::uuid)
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(start)
    .bind(end)
    .bind(query.outlet_id)
    .fetch_one(&mut *tx)
    .await?;

    let tx_count: i64 = sales_kpi.try_get("tx_count").unwrap_or(0);
    let gross_sales: i64 = sales_kpi.try_get("gross_sales_minor").unwrap_or(0);

    let refunds_minor: i64 = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(r.amount_minor), 0)::BIGINT
        FROM payment_refunds r
        INNER JOIN payments p ON p.id = r.payment_id AND p.tenant_id = r.tenant_id
        INNER JOIN sales s ON s.id = p.sale_id AND s.tenant_id = p.tenant_id
        WHERE r.tenant_id = $1 AND r.status = 'succeeded'
          AND r.created_at::date BETWEEN $2 AND $3
          AND ($4::uuid IS NULL OR s.outlet_id = $4::uuid)
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(start)
    .bind(end)
    .bind(query.outlet_id)
    .fetch_one(&mut *tx)
    .await?;

    let cogs_minor: i64 = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(sc.total_cost_minor), 0)::BIGINT
        FROM sale_consumptions sc
        INNER JOIN sales s ON s.id = sc.sale_id AND s.tenant_id = sc.tenant_id
        WHERE sc.tenant_id = $1 AND s.status = 'finalized'
          AND s.finalized_at::date BETWEEN $2 AND $3
          AND ($4::uuid IS NULL OR s.outlet_id = $4::uuid)
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(start)
    .bind(end)
    .bind(query.outlet_id)
    .fetch_one(&mut *tx)
    .await?;

    let posted_expenses: i64 = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(amount_minor), 0)::BIGINT
        FROM expenses
        WHERE tenant_id = $1 AND status = 'posted'
          AND expense_date BETWEEN $2 AND $3
          AND ($4::uuid IS NULL OR outlet_id = $4::uuid)
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(start)
    .bind(end)
    .bind(query.outlet_id)
    .fetch_one(&mut *tx)
    .await?;

    let net_sales = gross_sales - refunds_minor;
    let aov = if tx_count > 0 {
        net_sales / tx_count
    } else {
        0
    };
    let gross_profit = net_sales - cogs_minor;

    let top_prod_rows = sqlx::query(
        r#"
        SELECT si.product_name_snapshot AS product_name,
               COALESCE(SUM(si.quantity)::FLOAT8, 0) AS units_sold,
               COALESCE(SUM(si.total_minor), 0)::BIGINT AS revenue_minor
        FROM sale_items si
        INNER JOIN sales s ON s.id = si.sale_id AND s.tenant_id = si.tenant_id
        WHERE si.tenant_id = $1 AND s.status = 'finalized'
          AND s.finalized_at::date BETWEEN $2 AND $3
          AND ($4::uuid IS NULL OR s.outlet_id = $4::uuid)
        GROUP BY si.product_name_snapshot
        ORDER BY revenue_minor DESC
        LIMIT 10
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(start)
    .bind(end)
    .bind(query.outlet_id)
    .fetch_all(&mut *tx)
    .await?;

    let top_products: Vec<Value> = top_prod_rows
        .into_iter()
        .map(|r| {
            json!({
                "product_name": r.try_get::<String, _>("product_name").unwrap_or_default(),
                "units_sold": r.try_get::<f64, _>("units_sold").unwrap_or(0.0),
                "revenue_minor": r.try_get::<i64, _>("revenue_minor").unwrap_or(0),
            })
        })
        .collect();

    let low_stock_rows = sqlx::query(
        r#"
        SELECT i.id AS item_id, i.name AS item_name, i.sku,
               (il.on_hand - il.reserved)::FLOAT8 AS available,
               il.reorder_level::FLOAT8 AS reorder_level,
               l.name AS location_name, l.outlet_id
        FROM inventory_item_locations il
        INNER JOIN inventory_items i ON i.id = il.inventory_item_id AND i.tenant_id = il.tenant_id
        INNER JOIN inventory_locations l ON l.id = il.location_id AND l.tenant_id = il.tenant_id
        WHERE il.tenant_id = $1
          AND il.reorder_level > 0
          AND (il.on_hand - il.reserved) <= il.reorder_level
          AND ($2::uuid IS NULL OR l.outlet_id = $2::uuid)
        ORDER BY (il.on_hand - il.reserved) ASC
        LIMIT 15
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(query.outlet_id)
    .fetch_all(&mut *tx)
    .await?;

    let low_stock: Vec<Value> = low_stock_rows
        .into_iter()
        .map(|r| {
            json!({
                "item_id": r.try_get::<Uuid, _>("item_id").ok(),
                "item_name": r.try_get::<String, _>("item_name").ok(),
                "sku": r.try_get::<Option<String>, _>("sku").ok().flatten(),
                "available": r.try_get::<f64, _>("available").unwrap_or(0.0),
                "reorder_level": r.try_get::<f64, _>("reorder_level").unwrap_or(0.0),
                "location_name": r.try_get::<String, _>("location_name").ok(),
                "outlet_id": r.try_get::<Option<Uuid>, _>("outlet_id").ok().flatten(),
            })
        })
        .collect();

    let top_cust_rows = sqlx::query(
        r#"
        SELECT c.id AS customer_id, c.name AS customer_name,
               COUNT(s.id) AS transaction_count,
               COALESCE(SUM(s.total_minor), 0)::BIGINT AS total_spend_minor
        FROM sales s
        INNER JOIN customers c ON c.id = s.customer_id AND c.tenant_id = s.tenant_id
        WHERE s.tenant_id = $1 AND s.status = 'finalized'
          AND s.finalized_at::date BETWEEN $2 AND $3
          AND ($4::uuid IS NULL OR s.outlet_id = $4::uuid)
        GROUP BY c.id, c.name
        ORDER BY total_spend_minor DESC
        LIMIT 5
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(start)
    .bind(end)
    .bind(query.outlet_id)
    .fetch_all(&mut *tx)
    .await?;

    let top_customers: Vec<Value> = top_cust_rows
        .into_iter()
        .map(|r| {
            json!({
                "customer_id": r.try_get::<Uuid, _>("customer_id").ok(),
                "customer_name": r.try_get::<String, _>("customer_name").ok(),
                "transaction_count": r.try_get::<i64, _>("transaction_count").unwrap_or(0),
                "total_spend_minor": r.try_get::<i64, _>("total_spend_minor").unwrap_or(0),
            })
        })
        .collect();

    let pay_rows = sqlx::query(
        r#"
        SELECT p.method, COALESCE(SUM(p.amount_minor), 0)::BIGINT AS total_minor
        FROM payments p
        INNER JOIN sales s ON s.id = p.sale_id AND s.tenant_id = p.tenant_id
        WHERE p.tenant_id = $1 AND p.status IN ('succeeded', 'partially_refunded')
          AND p.created_at::date BETWEEN $2 AND $3
          AND ($4::uuid IS NULL OR s.outlet_id = $4::uuid)
        GROUP BY p.method
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(start)
    .bind(end)
    .bind(query.outlet_id)
    .fetch_all(&mut *tx)
    .await?;

    let mut cash_minor = 0_i64;
    let mut non_cash_minor = 0_i64;
    let mut by_method = Vec::new();
    for r in pay_rows {
        let method: String = r.try_get("method").unwrap_or_default();
        let total: i64 = r.try_get("total_minor").unwrap_or(0);
        if method == "cash" {
            cash_minor += total;
        } else {
            non_cash_minor += total;
        }
        by_method.push(json!({ "method": method, "total_minor": total }));
    }
    let total_payments = cash_minor + non_cash_minor;
    let net_cashflow = total_payments - refunds_minor - posted_expenses;

    let outlet_rows = sqlx::query(
        r#"
        SELECT o.id AS outlet_id, o.name AS outlet_name,
               COUNT(s.id) AS transaction_count,
               COALESCE(SUM(s.total_minor), 0)::BIGINT AS gross_sales_minor
        FROM outlets o
        LEFT JOIN sales s ON s.outlet_id = o.id AND s.tenant_id = o.tenant_id
                         AND s.status = 'finalized'
                         AND s.finalized_at::date BETWEEN $2 AND $3
        WHERE o.tenant_id = $1 AND o.is_active = true
        GROUP BY o.id, o.name
        ORDER BY gross_sales_minor DESC
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(start)
    .bind(end)
    .fetch_all(&mut *tx)
    .await?;

    let outlet_summary: Vec<Value> = outlet_rows
        .into_iter()
        .map(|r| {
            let cnt = r.try_get::<i64, _>("transaction_count").unwrap_or(0);
            let gs = r.try_get::<i64, _>("gross_sales_minor").unwrap_or(0);
            json!({
                "outlet_id": r.try_get::<Uuid, _>("outlet_id").ok(),
                "outlet_name": r.try_get::<String, _>("outlet_name").ok(),
                "transaction_count": cnt,
                "gross_sales_minor": gs,
                "aov_minor": if cnt > 0 { gs / cnt } else { 0 },
            })
        })
        .collect();

    let latest_shift = sqlx::query(
        r#"
        SELECT id, status, opening_cash_minor, expected_cash_minor, closing_cash_minor, variance_minor
        FROM shifts
        WHERE tenant_id = $1
          AND ($2::uuid IS NULL OR outlet_id = $2::uuid)
        ORDER BY opened_at DESC
        LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(query.outlet_id)
    .fetch_optional(&mut *tx)
    .await?;

    let shift_summary = latest_shift.map(|s| {
        json!({
            "shift_id": s.try_get::<Uuid, _>("id").ok(),
            "status": s.try_get::<String, _>("status").ok(),
            "opening_cash": s.try_get::<i64, _>("opening_cash_minor").unwrap_or(0),
            "expected_closing_cash": s.try_get::<Option<i64>, _>("expected_cash_minor").ok().flatten(),
            "actual_closing_cash": s.try_get::<Option<i64>, _>("closing_cash_minor").ok().flatten(),
            "variance": s.try_get::<Option<i64>, _>("variance_minor").ok().flatten(),
        })
    });

    let unread_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE tenant_id = $1 AND read_at IS NULL",
    )
    .bind(ctx.tenant_id)
    .fetch_one(&mut *tx)
    .await?;

    let has_critical: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM notifications WHERE tenant_id = $1 AND read_at IS NULL AND severity IN ('critical', 'high'))",
    )
    .bind(ctx.tenant_id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({
            "period": {
                "name": period_name,
                "start_date": start.to_string(),
                "end_date": end.to_string(),
                "timezone": "Asia/Jakarta",
            },
            "kpi": {
                "gross_sales_minor": gross_sales,
                "refunds_minor": refunds_minor,
                "net_sales_minor": net_sales,
                "transaction_count": tx_count,
                "average_order_value_minor": aov,
                "gross_profit_minor": gross_profit,
                "cogs_minor": cogs_minor,
                "net_cashflow_minor": net_cashflow,
            },
            "top_products": top_products,
            "low_stock": low_stock,
            "top_customers": top_customers,
            "payment_summary": {
                "cash_minor": cash_minor,
                "non_cash_minor": non_cash_minor,
                "total_minor": total_payments,
                "by_method": by_method,
            },
            "outlet_summary": outlet_summary,
            "shift_summary": shift_summary,
            "alerts": {
                "unread_count": unread_count,
                "has_critical": has_critical,
            },
        }),
        None,
    ))
}

pub async fn ai_copilot_query(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Json(payload): Json<CopilotRequest>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("dashboard.view")?;

    let question = payload
        .prompt
        .as_deref()
        .or(payload.question.as_deref())
        .or(payload.query.as_deref())
        .unwrap_or("ringkasan hari ini")
        .trim()
        .to_string();

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let today_sales: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(total_minor), 0)::BIGINT FROM sales WHERE tenant_id = $1 AND status = 'finalized' AND finalized_at::date = CURRENT_DATE",
    )
    .bind(ctx.tenant_id)
    .fetch_one(&mut *tx)
    .await?;

    let today_tx: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sales WHERE tenant_id = $1 AND status = 'finalized' AND finalized_at::date = CURRENT_DATE",
    )
    .bind(ctx.tenant_id)
    .fetch_one(&mut *tx)
    .await?;

    let low_stock_cnt: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM inventory_item_locations WHERE tenant_id = $1 AND reorder_level > 0 AND (on_hand - reserved) <= reorder_level",
    )
    .bind(ctx.tenant_id)
    .fetch_one(&mut *tx)
    .await?;

    let top_item: Option<String> = sqlx::query_scalar(
        r#"
        SELECT si.product_name_snapshot
        FROM sale_items si
        INNER JOIN sales s ON s.id = si.sale_id AND s.tenant_id = si.tenant_id
        WHERE si.tenant_id = $1 AND s.status = 'finalized'
          AND s.finalized_at >= NOW() - INTERVAL '30 days'
        GROUP BY si.product_name_snapshot
        ORDER BY SUM(si.total_minor) DESC
        LIMIT 1
        "#,
    )
    .bind(ctx.tenant_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;

    let q_lower = question.to_lowercase();
    let answer = if q_lower.contains("stok")
        || q_lower.contains("habis")
        || q_lower.contains("opname")
    {
        format!(
            "Saat ini terdapat {} item stok di bawah batas reorder. Disarankan melakukan stock opname atau membuat Purchase Order restock hari ini.",
            low_stock_cnt
        )
    } else if q_lower.contains("laris") || q_lower.contains("produk") || q_lower.contains("menu") {
        let best = top_item.as_deref().unwrap_or("Belum ada penjualan teratas");
        format!(
            "Produk dengan omzet tertinggi dalam 30 hari terakhir adalah '{}'. Pastikan stok bahan bakunya mencukupi.",
            best
        )
    } else {
        format!(
            "Ringkasan operasional hari ini: {} transaksi dengan total omzet Rp {}. Item stok menipis: {}. Produk unggulan 30 hari: {}.",
            today_tx,
            today_sales / 100,
            low_stock_cnt,
            top_item.as_deref().unwrap_or("-")
        )
    };

    let intent = if q_lower.contains("stok")
        || q_lower.contains("habis")
        || q_lower.contains("opname")
    {
        "inventory_low_stock"
    } else if q_lower.contains("laris") || q_lower.contains("produk") || q_lower.contains("menu") {
        "top_products"
    } else {
        "daily_summary"
    };

    let metrics = json!({
        "today_sales_minor": today_sales,
        "today_transactions": today_tx,
        "low_stock_count": low_stock_cnt,
        "top_product_30d": top_item,
    });

    Ok(ApiResponse::ok(
        json!({
            "intent": intent,
            "success": true,
            "reply_text": answer,
            "period": "Hari ini",
            "source": "Data Operasional SeWaroeng",
            "question": question,
            "answer": answer,
            "data": metrics,
            "metrics": metrics,
        }),
        None,
    ))
}

pub async fn list_notifications(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Query(query): Query<NotificationQuery>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("notification.view")?;

    let limit = query.per_page.unwrap_or(50).clamp(1, 200);
    let unread_only = query.unread_only.unwrap_or(false);

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let rows = sqlx::query(
        r#"
        SELECT id, recipient_user_id, type, title, message, severity, data, read_at, resolved_at, created_at
        FROM notifications
        WHERE tenant_id = $1
          AND (recipient_user_id IS NULL OR recipient_user_id = $2)
          AND ($3 = false OR read_at IS NULL)
        ORDER BY created_at DESC
        LIMIT $4
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(auth.user_id)
    .bind(unread_only)
    .bind(limit)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let read_at: Option<DateTime<Utc>> = r.try_get("read_at").ok().flatten();
            let resolved_at: Option<DateTime<Utc>> = r.try_get("resolved_at").ok().flatten();
            let created: Option<DateTime<Utc>> = r.try_get("created_at").ok();
            json!({
                "id": r.try_get::<Uuid, _>("id").ok(),
                "type": r.try_get::<String, _>("type").ok(),
                "title": r.try_get::<String, _>("title").ok(),
                "message": r.try_get::<String, _>("message").ok(),
                "severity": r.try_get::<String, _>("severity").ok(),
                "data": r.try_get::<Option<Value>, _>("data").ok().flatten(),
                "read_at": read_at.map(|d| d.to_rfc3339()),
                "resolved_at": resolved_at.map(|d| d.to_rfc3339()),
                "created_at": created.map(|d| d.to_rfc3339()),
            })
        })
        .collect();

    Ok(ApiResponse::ok(list, None))
}

pub async fn unread_count(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("notification.view")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE tenant_id = $1 AND (recipient_user_id IS NULL OR recipient_user_id = $2) AND read_at IS NULL",
    )
    .bind(ctx.tenant_id)
    .bind(auth.user_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(json!({ "unread_count": count }), None))
}

pub async fn mark_read(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
    Path(notification_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("notification.read")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    sqlx::query(
        "UPDATE notifications SET read_at = COALESCE(read_at, NOW()), updated_at = NOW() WHERE tenant_id = $1 AND id = $2",
    )
    .bind(ctx.tenant_id)
    .bind(notification_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "id": notification_id, "read": true }),
        None,
    ))
}

pub async fn mark_all_read(
    State(state): State<AppState>,
    headers: HeaderMap,
    auth: AuthUserContext,
) -> Result<Response, AppError> {
    let ctx = TenantContext::from_headers(&headers, &state, auth.user_id).await?;
    ctx.require_permission("notification.read")?;

    let mut tx = begin_tenant_tx(&state.pool, ctx.tenant_id).await?;
    let updated = sqlx::query(
        "UPDATE notifications SET read_at = NOW(), updated_at = NOW() WHERE tenant_id = $1 AND (recipient_user_id IS NULL OR recipient_user_id = $2) AND read_at IS NULL",
    )
    .bind(ctx.tenant_id)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(
        json!({ "marked_count": updated.rows_affected() }),
        Some("All notifications marked as read."),
    ))
}
