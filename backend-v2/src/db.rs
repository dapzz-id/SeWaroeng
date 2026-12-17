use crate::error::AppError;
use serde_json::{json, Value};
use sqlx::{postgres::PgPoolOptions, PgPool, Postgres, Row, Transaction};
use std::collections::BTreeSet;
use std::time::Duration;
use uuid::Uuid;

pub async fn create_pg_pool(
    database_url: &str,
    max_connections: u32,
) -> Result<PgPool, sqlx::Error> {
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

/// Ensures new Rust v2.1+ tables (`tenant_divisions`, `membership_divisions`)
/// and RLS compatibility policies exist without requiring a separate PHP run.
pub async fn ensure_v2_schema(pool: &PgPool) -> Result<(), sqlx::Error> {
    let statements = [
        r#"
        CREATE TABLE IF NOT EXISTS tenant_divisions (
            id UUID PRIMARY KEY,
            tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
            name VARCHAR(100) NOT NULL,
            slug VARCHAR(100) NOT NULL,
            description TEXT NULL,
            permissions JSONB NOT NULL DEFAULT '[]'::jsonb,
            is_default BOOLEAN NOT NULL DEFAULT false,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            CONSTRAINT uq_tenant_divisions_slug UNIQUE (tenant_id, slug)
        )
        "#,
        "CREATE INDEX IF NOT EXISTS idx_tenant_divisions_tenant ON tenant_divisions(tenant_id)",
        r#"
        CREATE TABLE IF NOT EXISTS membership_divisions (
            membership_id UUID NOT NULL REFERENCES user_tenant_memberships(id) ON DELETE CASCADE,
            division_id UUID NOT NULL REFERENCES tenant_divisions(id) ON DELETE CASCADE,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            PRIMARY KEY (membership_id, division_id)
        )
        "#,
        "CREATE INDEX IF NOT EXISTS idx_membership_divisions_div ON membership_divisions(division_id)",
        "ALTER TABLE user_tenant_memberships ADD COLUMN IF NOT EXISTS custom_permissions JSONB NULL",
        "ALTER TABLE sales ADD COLUMN IF NOT EXISTS queue_number VARCHAR(20) NULL",
        r#"
        CREATE TABLE IF NOT EXISTS background_jobs (
            id UUID PRIMARY KEY,
            queue VARCHAR(50) NOT NULL DEFAULT 'default',
            job_type VARCHAR(100) NOT NULL,
            tenant_id UUID NULL REFERENCES tenants(id) ON DELETE CASCADE,
            payload JSONB NOT NULL DEFAULT '{}'::jsonb,
            status VARCHAR(20) NOT NULL DEFAULT 'pending',
            attempts INT NOT NULL DEFAULT 0,
            max_attempts INT NOT NULL DEFAULT 3,
            last_error TEXT NULL,
            run_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            locked_at TIMESTAMPTZ NULL,
            completed_at TIMESTAMPTZ NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
        "CREATE INDEX IF NOT EXISTS idx_background_jobs_pending ON background_jobs(status, queue, run_at)",
        r#"
        CREATE TABLE IF NOT EXISTS platform_settings (
            key VARCHAR(100) PRIMARY KEY,
            value JSONB NOT NULL DEFAULT '{}'::jsonb,
            updated_by UUID NULL REFERENCES users(id) ON DELETE SET NULL,
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
        r#"
        CREATE TABLE IF NOT EXISTS subscription_upgrade_transactions (
            id UUID PRIMARY KEY,
            reference_code VARCHAR(50) NOT NULL UNIQUE,
            tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
            requested_by_user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            target_plan_id UUID NOT NULL REFERENCES subscription_plans(id) ON DELETE RESTRICT,
            base_amount_minor BIGINT NOT NULL,
            unique_code INT NOT NULL,
            total_amount_minor BIGINT NOT NULL,
            static_qris_snapshot TEXT NOT NULL,
            dynamic_qris_payload TEXT NOT NULL,
            qr_png_base64 TEXT NULL,
            status VARCHAR(30) NOT NULL DEFAULT 'pending_payment',
            sender_name VARCHAR(120) NULL,
            payment_proof_note TEXT NULL,
            user_confirmed_at TIMESTAMPTZ NULL,
            verified_by UUID NULL REFERENCES users(id) ON DELETE SET NULL,
            verified_at TIMESTAMPTZ NULL,
            admin_notes TEXT NULL,
            expires_at TIMESTAMPTZ NOT NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
        "CREATE INDEX IF NOT EXISTS idx_sub_upgrade_tx_tenant ON subscription_upgrade_transactions(tenant_id, created_at DESC)",
        "CREATE INDEX IF NOT EXISTS idx_sub_upgrade_tx_status ON subscription_upgrade_transactions(status, created_at DESC)",
        r#"
        CREATE TABLE IF NOT EXISTS email_outbox (
            id UUID PRIMARY KEY,
            tenant_id UUID NULL REFERENCES tenants(id) ON DELETE CASCADE,
            recipient_email VARCHAR(255) NOT NULL,
            subject VARCHAR(255) NOT NULL,
            body_text TEXT NOT NULL,
            template_key VARCHAR(80) NOT NULL DEFAULT 'general',
            status VARCHAR(32) NOT NULL DEFAULT 'queued',
            provider VARCHAR(60) NOT NULL DEFAULT 'log',
            last_error TEXT NULL,
            sent_at TIMESTAMPTZ NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
        "CREATE INDEX IF NOT EXISTS idx_email_outbox_status_created ON email_outbox(status, created_at DESC)",
        "ALTER TABLE orders ADD COLUMN IF NOT EXISTS payment_method VARCHAR(20) NOT NULL DEFAULT 'cod'",
        "ALTER TABLE orders ADD COLUMN IF NOT EXISTS payment_status VARCHAR(30) NOT NULL DEFAULT 'unpaid'",
        "ALTER TABLE orders ADD COLUMN IF NOT EXISTS pickup_code VARCHAR(40) NULL",
        "ALTER TABLE orders ADD COLUMN IF NOT EXISTS pickup_qr_png_base64 TEXT NULL",
        "ALTER TABLE orders ADD COLUMN IF NOT EXISTS dynamic_qris_payload TEXT NULL",
        "ALTER TABLE orders ADD COLUMN IF NOT EXISTS payment_qr_png_base64 TEXT NULL",
        "ALTER TABLE orders ADD COLUMN IF NOT EXISTS paid_at TIMESTAMPTZ NULL",
        "ALTER TABLE orders ADD COLUMN IF NOT EXISTS completed_at TIMESTAMPTZ NULL",
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_orders_pickup_code_unique ON orders(pickup_code) WHERE pickup_code IS NOT NULL",
        r#"
        CREATE TABLE IF NOT EXISTS merchant_verification_submissions (
            id UUID PRIMARY KEY,
            tenant_id UUID NOT NULL UNIQUE REFERENCES tenants(id) ON DELETE CASCADE,
            submitted_by_user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            business_type VARCHAR(40) NOT NULL,
            owner_full_name VARCHAR(160) NOT NULL,
            nik_encrypted TEXT NOT NULL,
            nik_masked VARCHAR(24) NOT NULL,
            nik_blind_hash VARCHAR(64) NOT NULL,
            nib VARCHAR(30) NULL,
            full_address TEXT NOT NULL,
            business_description TEXT NOT NULL,
            location_photos JSONB NOT NULL DEFAULT '[]'::jsonb,
            qris_static_image TEXT NULL,
            pdp_consent_accepted BOOLEAN NOT NULL DEFAULT FALSE,
            pdp_consent_version VARCHAR(50) NOT NULL,
            pdp_consent_at TIMESTAMPTZ NOT NULL,
            pdp_consent_ip VARCHAR(64) NULL,
            pdp_consent_user_agent TEXT NULL,
            verification_status VARCHAR(32) NOT NULL DEFAULT 'pending_verification',
            reviewed_by UUID NULL REFERENCES users(id) ON DELETE SET NULL,
            reviewed_at TIMESTAMPTZ NULL,
            rejection_reason TEXT NULL,
            admin_notes TEXT NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
        "CREATE INDEX IF NOT EXISTS idx_merchant_verif_status ON merchant_verification_submissions(verification_status, created_at DESC)",
        "ALTER TABLE inventory_items ADD COLUMN IF NOT EXISTS bulk_unit VARCHAR(30) NULL",
        "ALTER TABLE inventory_items ADD COLUMN IF NOT EXISTS retail_conversion NUMERIC(15, 4) NOT NULL DEFAULT 1",
        "DROP POLICY IF EXISTS outlets_tenant_isolation_policy ON outlets",
        r#"
        CREATE POLICY outlets_tenant_isolation_policy ON outlets
            FOR ALL
            USING (
                tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
                OR NULLIF(current_setting('app.is_platform_context', true), '') = 'true'
            )
            WITH CHECK (
                tenant_id = NULLIF(current_setting('app.current_tenant_id', true), '')::uuid
                OR NULLIF(current_setting('app.is_platform_context', true), '') = 'true'
            )
        "#,
    ];

    for sql in statements {
        sqlx::query(sql).execute(pool).await?;
    }

    Ok(())
}

/// Seeds practical Indonesian default divisions for a tenant if none exist yet.
pub async fn ensure_default_divisions(pool: &PgPool, tenant_id: Uuid) -> Result<(), AppError> {
    let existing: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM tenant_divisions WHERE tenant_id = $1")
            .bind(tenant_id)
            .fetch_one(pool)
            .await?;

    if existing > 0 {
        return Ok(());
    }

    let defaults: [(&str, &str, &str, &[&str]); 6] = [
        (
            "Kasir",
            "kasir",
            "Transaksi penjualan kasir, pembayaran, cetak struk, dan buka/tutup kasir.",
            &[
                "pos.view",
                "pos.sell",
                "pos.create",
                "pos.finalize",
                "pos.history.view",
                "payment.view",
                "payment.create",
                "payment.process",
                "receipt.view",
                "receipt.reprint",
                "shift.view",
                "shift.open",
                "shift.close",
                "cash.view",
                "cash.in",
                "cash.out",
                "catalog.view",
                "customer.view",
                "customer.create",
                "loyalty.view",
                "loyalty.redeem",
            ],
        ),
        (
            "Dapur & Pesanan",
            "dapur",
            "Memantau pesanan masuk dari kasir/QR meja, memproses antrean, dan cek resep.",
            &[
                "order.view",
                "order.manage",
                "catalog.view",
                "recipe.view",
                "inventory.view",
                "notification.view",
                "notification.read",
            ],
        ),
        (
            "Gudang & Stok",
            "gudang",
            "Kelola stok barang, stock opname inti & eceran, transfer stok, dan belanja pemasok.",
            &[
                "inventory.view",
                "inventory.adjust",
                "inventory.opname.create",
                "inventory.opname.review",
                "inventory.transfer.create",
                "inventory.transfer.receive",
                "inventory.threshold.manage",
                "purchasing.view",
                "purchasing.create",
                "purchasing.update",
                "purchasing.submit",
                "purchasing.receive",
                "purchasing.supplier.manage",
                "catalog.view",
                "notification.view",
                "notification.read",
            ],
        ),
        (
            "Pelayan & Meja",
            "pelayan",
            "Mengatur daftar & denah meja, reservasi tamu, dan membuat pesanan meja.",
            &[
                "table.view",
                "table.manage",
                "booking.view",
                "booking.manage",
                "order.view",
                "order.manage",
                "catalog.view",
                "pos.view",
                "pos.create",
                "customer.view",
            ],
        ),
        (
            "Keuangan & Admin",
            "keuangan",
            "Mencatat pengeluaran, mencocokkan pembayaran, dan membaca laporan keuangan usaha.",
            &[
                "dashboard.view",
                "report.view",
                "finance.view",
                "finance.report.view",
                "finance.expense.view",
                "finance.expense.create",
                "finance.expense.update",
                "finance.expense.post",
                "payment.view",
                "payment.reconcile",
                "shift.view",
                "cash.view",
                "notification.view",
                "notification.read",
            ],
        ),
        (
            "Supervisor / Kepala Toko",
            "supervisor",
            "Pengawasan operasional harian, persetujuan opname & PO, retur/diskon, dan laporan.",
            &[
                "dashboard.view",
                "pos.view",
                "pos.sell",
                "pos.create",
                "pos.finalize",
                "pos.discount",
                "pos.cancel",
                "pos.refund",
                "pos.history.view",
                "order.view",
                "order.manage",
                "table.view",
                "table.manage",
                "booking.view",
                "booking.manage",
                "shift.view",
                "shift.open",
                "shift.close",
                "cash.view",
                "cash.in",
                "cash.out",
                "cash.adjust",
                "catalog.view",
                "catalog.create",
                "catalog.update",
                "catalog.category.manage",
                "catalog.modifier.manage",
                "inventory.view",
                "inventory.adjust",
                "inventory.opname.create",
                "inventory.opname.review",
                "inventory.opname.approve",
                "inventory.transfer.create",
                "inventory.transfer.approve",
                "inventory.transfer.receive",
                "purchasing.view",
                "purchasing.create",
                "purchasing.approve",
                "purchasing.receive",
                "purchasing.supplier.manage",
                "recipe.view",
                "recipe.create",
                "recipe.update",
                "customer.view",
                "customer.create",
                "customer.update",
                "customer.history.view",
                "loyalty.view",
                "loyalty.redeem",
                "payment.view",
                "payment.create",
                "payment.process",
                "payment.reconcile",
                "receipt.view",
                "receipt.reprint",
                "finance.expense.view",
                "finance.expense.create",
                "finance.report.view",
                "report.view",
                "employee.view",
                "outlet.view",
                "notification.view",
                "notification.read",
            ],
        ),
    ];

    for (name, slug, desc, perms) in defaults {
        let perm_json = json!(perms);
        sqlx::query(
            r#"
            INSERT INTO tenant_divisions (
                id, tenant_id, name, slug, description, permissions, is_default, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, true, NOW(), NOW())
            ON CONFLICT (tenant_id, slug) DO NOTHING
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(tenant_id)
        .bind(name)
        .bind(slug)
        .bind(desc)
        .bind(perm_json)
        .execute(pool)
        .await?;
    }

    Ok(())
}

/// Resolves a membership's assigned divisions (multi-division union), extra per-user
/// `custom_permissions`, and the resulting effective permissions set.
/// Falls back to `role_permissions` if the membership has no divisions assigned yet.
pub async fn resolve_membership_permissions(
    pool: &PgPool,
    membership_id: Uuid,
    role_id: Uuid,
    role_slug: &str,
    custom_permissions: Option<&Value>,
) -> Result<(Vec<Value>, Vec<String>, Vec<String>), AppError> {
    let div_rows = sqlx::query(
        r#"
        SELECT d.id, d.name, d.slug, d.description, d.permissions, d.is_default
        FROM tenant_divisions d
        INNER JOIN membership_divisions md ON md.division_id = d.id
        WHERE md.membership_id = $1
        ORDER BY d.name ASC
        "#,
    )
    .bind(membership_id)
    .fetch_all(pool)
    .await?;

    let mut effective_set: BTreeSet<String> = BTreeSet::new();
    let mut divisions = Vec::with_capacity(div_rows.len());

    for dr in &div_rows {
        let perms_val: Value = dr.try_get("permissions").unwrap_or_else(|_| json!([]));
        let perm_strings: Vec<String> = perms_val
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();

        for p in &perm_strings {
            effective_set.insert(p.clone());
        }

        divisions.push(json!({
            "id": dr.try_get::<Uuid, _>("id").ok(),
            "name": dr.try_get::<String, _>("name").ok(),
            "slug": dr.try_get::<String, _>("slug").ok(),
            "description": dr.try_get::<Option<String>, _>("description").ok().flatten(),
            "permissions": perm_strings,
            "is_default": dr.try_get::<bool, _>("is_default").unwrap_or(false),
        }));
    }

    if divisions.is_empty() || role_slug.eq_ignore_ascii_case("owner") {
        let role_perms = sqlx::query_scalar::<_, String>(
            "SELECT p.slug FROM permissions p INNER JOIN role_permissions rp ON rp.permission_id = p.id WHERE rp.role_id = $1",
        )
        .bind(role_id)
        .fetch_all(pool)
        .await?;

        for p in role_perms {
            effective_set.insert(p);
        }
    }

    let extra_perms: Vec<String> = custom_permissions
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();

    for p in &extra_perms {
        effective_set.insert(p.clone());
    }

    Ok((divisions, extra_perms, effective_set.into_iter().collect()))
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
