use crate::error::AppError;
use serde_json::Value;
use sqlx::{postgres::PgPoolOptions, PgPool, Postgres, Transaction};
use std::time::Duration;
use uuid::Uuid;

pub async fn create_pg_pool(database_url: &str, max_connections: u32) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(max_connections)
        .acquire_timeout(Duration::from_secs(8))
        .connect(database_url)
        .await
}

/// Begins a PostgreSQL transaction scoped to a tenant (`app.current_tenant_id`)
/// so `FORCE ROW LEVEL SECURITY` policies authorize only that tenant's rows.
pub async fn begin_tenant_tx<'a>(
    pool: &'a PgPool,
    tenant_id: Uuid,
) -> Result<Transaction<'a, Postgres>, AppError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT set_config('app.current_tenant_id', $1, true)")
        .bind(tenant_id.to_string())
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

/// Begins a PostgreSQL transaction with `app.is_platform_context = 'true'` for
/// Superadmin cross-tenant subscription management queries.
pub async fn begin_platform_tx<'a>(
    pool: &'a PgPool,
) -> Result<Transaction<'a, Postgres>, AppError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT set_config('app.is_platform_context', 'true', true)")
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

pub async fn write_audit_log(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: Option<Uuid>,
    actor_user_id: Option<Uuid>,
    action: &str,
    entity_type: &str,
    entity_id: Option<Uuid>,
    before: Option<Value>,
    after: Option<Value>,
    request_id: Option<&str>,
    ip_address: Option<&str>,
    user_agent: Option<&str>,
) -> Result<(), AppError> {
    sqlx::query(
        r#"
        INSERT INTO audit_logs (
            id, tenant_id, actor_user_id, action, entity_type, entity_id,
            before, after, request_id, ip_address, user_agent, created_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, NOW())
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(tenant_id)
    .bind(actor_user_id)
    .bind(action)
    .bind(entity_type)
    .bind(entity_id)
    .bind(before)
    .bind(after)
    .bind(request_id)
    .bind(ip_address)
    .bind(user_agent)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

/// Ensures the standard Indonesian double-entry Chart of Accounts exists for a tenant.
/// Must be called inside a tenant-scoped transaction (`begin_tenant_tx`).
pub async fn ensure_default_accounts(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: Uuid,
) -> Result<(), AppError> {
    let existing_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM accounts WHERE tenant_id = $1")
            .bind(tenant_id)
            .fetch_one(&mut **tx)
            .await?;

    if existing_count > 0 {
        return Ok(());
    }

    let defaults = [
        ("1000", "Kas Tunai", "asset"),
        ("1100", "Bank & Kliring Non-Tunai", "asset"),
        ("1200", "Persediaan Barang", "asset"),
        ("3000", "Modal Pemilik", "equity"),
        ("4000", "Pendapatan Penjualan", "revenue"),
        ("4100", "Diskon & Retur Penjualan", "revenue"),
        ("5000", "Harga Pokok Penjualan (HPP)", "expense"),
        ("6000", "Beban Operasional", "expense"),
    ];

    for (code, name, acc_type) in defaults {
        sqlx::query(
            r#"
            INSERT INTO accounts (id, tenant_id, code, name, type, is_system, is_active, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, true, true, NOW(), NOW())
            ON CONFLICT (tenant_id, code) DO NOTHING
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(tenant_id)
        .bind(code)
        .bind(name)
        .bind(acc_type)
        .execute(&mut **tx)
        .await?;
    }

    Ok(())
}
