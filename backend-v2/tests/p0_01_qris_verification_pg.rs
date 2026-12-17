use serde_json::{json, Value};
use sewaroeng_backend_v2::{
    build_router,
    config::AppConfig,
    db::{begin_platform_tx, begin_tenant_tx, create_pg_pool, ensure_v2_schema},
    handlers::payments::{HISTORICAL_QRIS_AUDIT_SQL, QRIS_REVIEW_MESSAGE},
    security::{generate_sanctum_token, hash_password_argon2id, sha256_hex},
    AppState,
};
use sqlx::{PgPool, Row};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Barrier;
use uuid::Uuid;

async fn spawn_test_server(pool: PgPool, public_order_qris_enabled: bool) -> String {
    let _ = tracing_subscriber::fmt().with_test_writer().try_init();
    let config = AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        database_url: String::new(),
        db_max_connections: 30,
        cors_allowed_origins: vec!["http://localhost".to_string()],
        qris_service_url: "http://127.0.0.1:59999".to_string(),
        email_webhook_url: None,
        email_api_key: None,
        email_from: "SeWaroeng Test <noreply@sewaroeng.test>".to_string(),
        pii_encryption_key: "test-uupdp-key-for-pg-integration-32b".to_string(),
        public_order_qris_enabled,
    };

    let state = AppState::new(pool, config);
    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind ephemeral port");
    let addr = listener.local_addr().expect("local addr");
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    format!("http://{addr}")
}

struct SeedFixture {
    tenant_a_id: Uuid,
    outlet_a1_id: Uuid,
    outlet_a2_id: Uuid,
    table_a1_token: String,
    table_a2_token: String,
    table_b1_token: String,
    owner_a_token: String,
    user_b_token: String,
    variant_a_id: Uuid,
    ord_pending_id: Uuid,
    ord_pending_trk: String,
    ord_ver1_id: Uuid,
    ord_ver1_trk: String,
    ord_race_id: Uuid,
    ord_race_trk: String,
    ord_reuse_id: Uuid,
}

async fn ensure_role_and_permissions(pool: &PgPool) -> Uuid {
    let mut tx = begin_platform_tx(pool).await.expect("platform tx");

    let role_id: Uuid = if let Some(id) =
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM roles WHERE slug = 'owner' LIMIT 1")
            .fetch_optional(&mut *tx)
            .await
            .expect("query owner role")
    {
        id
    } else {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO roles (id, name, slug, is_system, created_at, updated_at) VALUES ($1, 'Owner', 'owner', true, NOW(), NOW())",
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .expect("insert owner role");
        id
    };

    for slug in [
        "pos.view",
        "pos.sell",
        "pos.finalize",
        "order.view",
        "order.manage",
        "payment.view",
        "payment.create",
        "payment.process",
        "payment.reconcile",
        "payment.refund",
        "receipt.view",
        "receipt.reprint",
    ] {
        let perm_id: Uuid = if let Some(pid) =
            sqlx::query_scalar::<_, Uuid>("SELECT id FROM permissions WHERE slug = $1 LIMIT 1")
                .bind(slug)
                .fetch_optional(&mut *tx)
                .await
                .expect("query perm")
        {
            pid
        } else {
            let pid = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO permissions (id, name, slug, \"group\", created_at, updated_at) VALUES ($1, $2, $2, 'pos', NOW(), NOW())",
            )
            .bind(pid)
            .bind(slug)
            .execute(&mut *tx)
            .await
            .expect("insert perm");
            pid
        };

        sqlx::query(
            "INSERT INTO role_permissions (role_id, permission_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(role_id)
        .bind(perm_id)
        .execute(&mut *tx)
        .await
        .expect("link role perm");
    }

    tx.commit().await.expect("commit role perms");
    role_id
}

struct OrderSeedScope {
    tenant_id: Uuid,
    outlet_id: Uuid,
    table_id: Uuid,
    session_id: Uuid,
    variant_id: Uuid,
}

async fn insert_qris_order(
    pool: &PgPool,
    scope: &OrderSeedScope,
    order_number: &str,
    pickup_code: &str,
    amount_minor: i64,
) -> (Uuid, String) {
    let mut tx = begin_tenant_tx(pool, scope.tenant_id)
        .await
        .expect("tx order");
    let order_id = Uuid::now_v7();
    let trk = format!("trk-{}", Uuid::now_v7().simple());
    let trk_hash = sha256_hex(&trk);

    sqlx::query(
        r#"
        INSERT INTO orders (
            id, tenant_id, outlet_id, table_id, table_session_id, order_number,
            customer_name_snapshot, status, subtotal_minor, discount_minor, tax_minor, total_minor,
            public_tracking_token_hash, source, payment_method, payment_status, pickup_code,
            created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, 'Tamu Uji', 'submitted', $7, 0, 0, $7, $8, 'qr_table', 'qris', 'pending_qris', $9, NOW(), NOW())
        "#,
    )
    .bind(order_id)
    .bind(scope.tenant_id)
    .bind(scope.outlet_id)
    .bind(scope.table_id)
    .bind(scope.session_id)
    .bind(order_number)
    .bind(amount_minor)
    .bind(&trk_hash)
    .bind(pickup_code)
    .execute(&mut *tx)
    .await
    .expect("insert order");

    sqlx::query(
        r#"
        INSERT INTO order_items (
            id, tenant_id, order_id, product_variant_id, product_name_snapshot,
            variant_name_snapshot, quantity, unit_price_minor, subtotal_minor, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, 'Kopi Susu', 'Reguler', 1, $5, $5, NOW(), NOW())
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(scope.tenant_id)
    .bind(order_id)
    .bind(scope.variant_id)
    .bind(amount_minor)
    .execute(&mut *tx)
    .await
    .expect("insert order item");

    tx.commit().await.expect("commit order");
    (order_id, trk)
}

async fn seed_fixture(pool: &PgPool) -> SeedFixture {
    let owner_role_id = ensure_role_and_permissions(pool).await;
    let pw_hash = hash_password_argon2id("SecretPass123!").expect("hash");

    let mut tx = begin_platform_tx(pool).await.expect("seed tx");

    let owner_a_id = Uuid::now_v7();
    let user_b_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO users (id, name, email, phone_number, password, is_active, is_superadmin, created_at, updated_at) VALUES ($1, 'Owner A', 'ownera@sewaroeng.test', '+6281111111111', $2, true, false, NOW(), NOW()), ($3, 'Owner B', 'ownerb@sewaroeng.test', '+6282222222222', $2, true, false, NOW(), NOW())",
    )
    .bind(owner_a_id)
    .bind(&pw_hash)
    .bind(user_b_id)
    .execute(&mut *tx)
    .await
    .expect("insert users");

    let (pat_a_id, owner_a_token, pat_a_hash) = generate_sanctum_token();
    let (pat_b_id, user_b_token, pat_b_hash) = generate_sanctum_token();
    sqlx::query(
        "INSERT INTO personal_access_tokens (id, tokenable_type, tokenable_id, name, token, abilities, created_at, updated_at) VALUES ($1, 'App\\Models\\User', $2, 'TestDevice', $3, '[\"*\"]', NOW(), NOW()), ($4, 'App\\Models\\User', $5, 'TestDevice', $6, '[\"*\"]', NOW(), NOW())",
    )
    .bind(pat_a_id)
    .bind(owner_a_id)
    .bind(&pat_a_hash)
    .bind(pat_b_id)
    .bind(user_b_id)
    .bind(&pat_b_hash)
    .execute(&mut *tx)
    .await
    .expect("insert tokens");

    let tenant_a_id = Uuid::now_v7();
    let tenant_b_id = Uuid::now_v7();
    sqlx::query(
        r#"
        INSERT INTO tenants (id, name, code, slug, status, business_type, owner_user_id, is_active, settings, created_at, updated_at)
        VALUES
          ($1, 'Warung A', 'WARUNG-A', 'warung-a', 'active', 'cafe_restaurant', $2, true, '{"merchant_qris_static":"00020101021126580014ID.CO.QRIS.WWW0215ID10200300400010303UMI51440014ID.CO.QRIS.WWW0215ID10200300400010303UMI5204581253033605802ID5908WARUNG A6007JAKARTA6105101106304ABCD"}'::jsonb, NOW(), NOW()),
          ($3, 'Warung B', 'WARUNG-B', 'warung-b', 'active', 'cafe_restaurant', $4, true, '{}'::jsonb, NOW(), NOW())
        "#,
    )
    .bind(tenant_a_id)
    .bind(owner_a_id)
    .bind(tenant_b_id)
    .bind(user_b_id)
    .execute(&mut *tx)
    .await
    .expect("insert tenants");

    sqlx::query(
        "INSERT INTO user_tenant_memberships (id, user_id, tenant_id, role_id, status, outlet_access, created_at, updated_at) VALUES ($1, $2, $3, $4, 'active', 'all', NOW(), NOW()), ($5, $6, $7, $4, 'active', 'all', NOW(), NOW())",
    )
    .bind(Uuid::now_v7())
    .bind(owner_a_id)
    .bind(tenant_a_id)
    .bind(owner_role_id)
    .bind(Uuid::now_v7())
    .bind(user_b_id)
    .bind(tenant_b_id)
    .execute(&mut *tx)
    .await
    .expect("insert memberships");

    let outlet_a1_id = Uuid::now_v7();
    let outlet_a2_id = Uuid::now_v7();
    let outlet_b1_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO outlets (id, tenant_id, name, code, is_active, created_at, updated_at) VALUES ($1, $2, 'Outlet A1', 'OUT-A1', true, NOW(), NOW()), ($3, $2, 'Outlet A2', 'OUT-A2', true, NOW(), NOW()), ($4, $5, 'Outlet B1', 'OUT-B1', true, NOW(), NOW())",
    )
    .bind(outlet_a1_id)
    .bind(tenant_a_id)
    .bind(outlet_a2_id)
    .bind(outlet_b1_id)
    .bind(tenant_b_id)
    .execute(&mut *tx)
    .await
    .expect("insert outlets");

    let table_a1_id = Uuid::now_v7();
    let table_a2_id = Uuid::now_v7();
    let table_b1_id = Uuid::now_v7();
    let table_a1_token = format!("tbl-a1-{}", Uuid::now_v7().simple());
    let table_a2_token = format!("tbl-a2-{}", Uuid::now_v7().simple());
    let table_b1_token = format!("tbl-b1-{}", Uuid::now_v7().simple());

    sqlx::query(
        "INSERT INTO tables (id, tenant_id, outlet_id, code, name, capacity, status, qr_token_hash, is_active, created_at, updated_at) VALUES ($1, $2, $3, 'M01', 'Meja 1', 4, 'available', $4, true, NOW(), NOW()), ($5, $2, $6, 'M02', 'Meja 2', 4, 'available', $7, true, NOW(), NOW()), ($8, $9, $10, 'MB1', 'Meja B1', 4, 'available', $11, true, NOW(), NOW())",
    )
    .bind(table_a1_id)
    .bind(tenant_a_id)
    .bind(outlet_a1_id)
    .bind(sha256_hex(&table_a1_token))
    .bind(table_a2_id)
    .bind(outlet_a2_id)
    .bind(sha256_hex(&table_a2_token))
    .bind(table_b1_id)
    .bind(tenant_b_id)
    .bind(outlet_b1_id)
    .bind(sha256_hex(&table_b1_token))
    .execute(&mut *tx)
    .await
    .expect("insert tables");
    tx.commit().await.expect("commit platform seed");

    let mut tx_a = begin_tenant_tx(pool, tenant_a_id)
        .await
        .expect("tenant A seed tx");
    let session_a1_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO table_sessions (id, tenant_id, outlet_id, table_id, session_code, status, guest_count, started_at, created_at, updated_at) VALUES ($1, $2, $3, $4, 'SES-A1', 'active', 2, NOW(), NOW(), NOW())",
    )
    .bind(session_a1_id)
    .bind(tenant_a_id)
    .bind(outlet_a1_id)
    .bind(table_a1_id)
    .execute(&mut *tx_a)
    .await
    .expect("insert table session");

    let cat_a_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO categories (id, tenant_id, name, slug, sort_order, status, created_at, updated_at) VALUES ($1, $2, 'Minuman', 'minuman', 1, 'active', NOW(), NOW())",
    )
    .bind(cat_a_id)
    .bind(tenant_a_id)
    .execute(&mut *tx_a)
    .await
    .expect("insert category");

    let prod_a_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO products (id, tenant_id, category_id, name, slug, status, sort_order, created_at, updated_at) VALUES ($1, $2, $3, 'Kopi Susu', 'kopi-susu', 'active', 1, NOW(), NOW())",
    )
    .bind(prod_a_id)
    .bind(tenant_a_id)
    .bind(cat_a_id)
    .execute(&mut *tx_a)
    .await
    .expect("insert product");

    let variant_a_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO product_variants (id, tenant_id, product_id, name, status, is_default, sort_order, created_at, updated_at) VALUES ($1, $2, $3, 'Reguler', 'active', true, 1, NOW(), NOW())",
    )
    .bind(variant_a_id)
    .bind(tenant_a_id)
    .bind(prod_a_id)
    .execute(&mut *tx_a)
    .await
    .expect("insert variant");

    sqlx::query(
        "INSERT INTO prices (id, tenant_id, variant_id, amount, currency, is_active, created_at, updated_at) VALUES ($1, $2, $3, 45000, 'IDR', true, NOW(), NOW())",
    )
    .bind(Uuid::now_v7())
    .bind(tenant_a_id)
    .bind(variant_a_id)
    .execute(&mut *tx_a)
    .await
    .expect("insert price");

    tx_a.commit().await.expect("commit tenant A seed");

    let scope = OrderSeedScope {
        tenant_id: tenant_a_id,
        outlet_id: outlet_a1_id,
        table_id: table_a1_id,
        session_id: session_a1_id,
        variant_id: variant_a_id,
    };

    let (ord_pending_id, ord_pending_trk) =
        insert_qris_order(pool, &scope, "ORD-PEND01", "PKP-PEND01", 45_000).await;
    let (ord_ver1_id, ord_ver1_trk) =
        insert_qris_order(pool, &scope, "ORD-VER01", "PKP-VER01", 45_000).await;
    let (ord_race_id, ord_race_trk) =
        insert_qris_order(pool, &scope, "ORD-RACE01", "PKP-RACE01", 45_000).await;
    let (ord_reuse_id, _ord_reuse_trk) =
        insert_qris_order(pool, &scope, "ORD-REUSE1", "PKP-REUSE1", 45_000).await;

    SeedFixture {
        tenant_a_id,
        outlet_a1_id,
        outlet_a2_id,
        table_a1_token,
        table_a2_token,
        table_b1_token,
        owner_a_token,
        user_b_token,
        variant_a_id,
        ord_pending_id,
        ord_pending_trk,
        ord_ver1_id,
        ord_ver1_trk,
        ord_race_id,
        ord_race_trk,
        ord_reuse_id,
    }
}

async fn post_json(req: reqwest::RequestBuilder, body: &Value) -> reqwest::Response {
    req.header("Content-Type", "application/json")
        .body(body.to_string())
        .send()
        .await
        .expect("send http request")
}

async fn resp_json(res: reqwest::Response) -> Value {
    let bytes = res.bytes().await.expect("read body bytes");
    serde_json::from_slice(&bytes).expect("parse json response")
}

async fn convert_and_create_qris_payment(
    client: &reqwest::Client,
    pool: &PgPool,
    base: &str,
    fixture: &SeedFixture,
    order_id: Uuid,
    amount_minor: i64,
) -> (Uuid, Uuid) {
    let conv_res = post_json(
        client
            .post(format!("{base}/api/v1/orders/convert-to-sale"))
            .bearer_auth(&fixture.owner_a_token)
            .header("X-Tenant-ID", fixture.tenant_a_id.to_string())
            .header("Idempotency-Key", Uuid::now_v7().to_string()),
        &json!({
            "outlet_id": fixture.outlet_a1_id,
            "order_ids": [order_id],
        }),
    )
    .await;
    let conv_status = conv_res.status();
    let conv_json = resp_json(conv_res).await;
    assert_eq!(conv_status, 201, "convert-to-sale failed: {conv_json}");
    let sale_id = Uuid::parse_str(conv_json["data"]["sale_id"].as_str().unwrap()).unwrap();

    // Finalize without payment_method so bill transitions to 'finalized' without minting fake receipt/journal
    let fin_res = post_json(
        client
            .post(format!("{base}/api/v1/pos/sales/{sale_id}/finalize"))
            .bearer_auth(&fixture.owner_a_token)
            .header("X-Tenant-ID", fixture.tenant_a_id.to_string())
            .header("Idempotency-Key", Uuid::now_v7().to_string()),
        &json!({}),
    )
    .await;
    let fin_status = fin_res.status();
    let fin_json = resp_json(fin_res).await;
    assert_eq!(fin_status, 200, "finalize failed: {fin_json}");

    let mut ptx = begin_tenant_tx(pool, fixture.tenant_a_id).await.unwrap();
    let rcp_before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM receipts WHERE sale_id = $1")
        .bind(sale_id)
        .fetch_one(&mut *ptx)
        .await
        .unwrap();
    let je_before: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM journal_entries WHERE source_type = 'sale' AND source_id = $1",
    )
    .bind(sale_id)
    .fetch_one(&mut *ptx)
    .await
    .unwrap();
    ptx.commit().await.unwrap();
    assert_eq!(rcp_before, 0, "unpaid finalized sale must not mint receipt");
    assert_eq!(
        je_before, 0,
        "unpaid finalized sale must not mint revenue journal"
    );

    let pay_res = post_json(
        client
            .post(format!("{base}/api/v1/payments"))
            .bearer_auth(&fixture.owner_a_token)
            .header("X-Tenant-ID", fixture.tenant_a_id.to_string())
            .header("Idempotency-Key", Uuid::now_v7().to_string()),
        &json!({
            "sale_id": sale_id,
            "amount_minor": amount_minor,
            "method": "qris",
            "provider": "bri_qris",
        }),
    )
    .await;
    let pay_status = pay_res.status();
    let pay_json = resp_json(pay_res).await;
    assert_eq!(pay_status, 201, "create payment failed: {pay_json}");
    assert_eq!(pay_json["data"]["status"], "pending");
    let pay_id = Uuid::parse_str(pay_json["data"]["id"].as_str().unwrap()).unwrap();

    // Staff cannot bypass provider reconciliation via administrative /process endpoint
    let bypass_res = client
        .post(format!("{base}/api/v1/payments/{pay_id}/process"))
        .bearer_auth(&fixture.owner_a_token)
        .header("X-Tenant-ID", fixture.tenant_a_id.to_string())
        .send()
        .await
        .unwrap();
    assert_eq!(bypass_res.status(), 409);
    let bypass_json = resp_json(bypass_res).await;
    assert_eq!(bypass_json["code"], "PAYMENT_VERIFICATION_REQUIRED");

    (sale_id, pay_id)
}

#[tokio::test]
async fn p0_01_acceptance_and_concurrency_with_20_pg_connections() {
    let Ok(db_url) = std::env::var("TEST_DATABASE_URL") else {
        eprintln!(
            "SKIPPED: Set TEST_DATABASE_URL to run PostgreSQL 20-connection integration tests."
        );
        return;
    };

    let pool = create_pg_pool(&db_url, 30)
        .await
        .expect("connect to isolated test PostgreSQL");

    match std::env::var("TEST_ADMIN_DATABASE_URL") {
        Ok(ref admin_url) if admin_url != &db_url => {
            let admin_pool = create_pg_pool(admin_url, 10)
                .await
                .expect("connect admin test PostgreSQL");
            ensure_v2_schema(&admin_pool)
                .await
                .expect("ensure v2 schema as admin");
            let app_user: String = sqlx::query_scalar("SELECT CURRENT_USER")
                .fetch_one(&pool)
                .await
                .expect("query app db role");
            if app_user
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                sqlx::query(&format!("GRANT USAGE ON SCHEMA public TO {app_user}"))
                    .execute(&admin_pool)
                    .await
                    .expect("grant schema usage");
                sqlx::query(&format!(
                    "GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO {app_user}"
                ))
                .execute(&admin_pool)
                .await
                .expect("grant table privileges");
                sqlx::query(&format!(
                    "GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO {app_user}"
                ))
                .execute(&admin_pool)
                .await
                .expect("grant sequence privileges");
            }
            admin_pool.close().await;
        }
        _ => {
            ensure_v2_schema(&pool).await.expect("ensure v2 schema");
        }
    }

    let (version,restricted,protected):(String,bool,i64)=sqlx::query_as(
        "SELECT current_setting('server_version'),
            (SELECT NOT rolsuper AND NOT rolbypassrls FROM pg_roles WHERE rolname=current_user),
            (SELECT count(*) FROM pg_class WHERE relnamespace='public'::regnamespace
             AND relname IN ('orders','sales','payments','payment_reconciliations','receipts','journal_entries')
             AND row_security_active(oid))").fetch_one(&pool).await.unwrap();
    assert!(
        restricted && protected == 6,
        "Use the non-owner application role with RLS active"
    );
    eprintln!("PostgreSQL {version}: RLS active on {protected}/6 tables");
    // Hold each session until all 20 backend PIDs have been observed.
    let mut sessions = Vec::new();
    let mut pids = std::collections::HashSet::new();
    for _ in 0..20 {
        let mut session = pool.acquire().await.unwrap();
        let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *session)
            .await
            .unwrap();
        assert!(pids.insert(pid));
        sessions.push(session);
    }
    drop(sessions);
    eprintln!("{} distinct PostgreSQL sessions available", pids.len());

    let f = seed_fixture(&pool).await;
    let base = spawn_test_server(pool.clone(), false).await;
    let client = reqwest::Client::new();

    // =========================================================================
    // CASE 1: 20 independent connections concurrently click confirm-qris
    //         without independent verification -> NEVER marks paid or fulfills.
    // =========================================================================
    let barrier_c1 = Arc::new(Barrier::new(20));
    let mut handles_c1 = Vec::with_capacity(20);
    for i in 0..20 {
        let b = barrier_c1.clone();
        let url = format!(
            "{base}/api/v1/public/tables/{}/orders/{}/confirm-qris",
            f.table_a1_token, f.ord_pending_trk
        );
        handles_c1.push(tokio::spawn(async move {
            let cli = reqwest::Client::new();
            b.wait().await;
            let res = cli
                .post(&url)
                .header("Idempotency-Key", format!("c1-key-{i}-{}", Uuid::now_v7()))
                .header("Content-Type", "application/json")
                .body("{}")
                .send()
                .await
                .expect("confirm-qris request");
            let status = res.status().as_u16();
            let body = resp_json(res).await;
            (status, body)
        }));
    }
    for h in handles_c1 {
        let (status, body) = h.await.expect("join c1");
        assert_eq!(status, 409, "must reject unverified confirm-qris: {body}");
        assert_eq!(body["code"], "PAYMENT_VERIFICATION_REQUIRED");
    }

    let mut ptx = begin_tenant_tx(&pool, f.tenant_a_id)
        .await
        .expect("inspect tx");
    let ord_row = sqlx::query("SELECT payment_status, paid_at, metadata FROM orders WHERE id = $1")
        .bind(f.ord_pending_id)
        .fetch_one(&mut *ptx)
        .await
        .expect("fetch pending order");
    assert_eq!(
        ord_row.try_get::<String, _>("payment_status").unwrap(),
        "pending_qris"
    );
    assert!(ord_row
        .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("paid_at")
        .unwrap()
        .is_none());
    let meta: Value = ord_row
        .try_get::<Option<Value>, _>("metadata")
        .unwrap()
        .unwrap();
    assert_eq!(meta["customer_check_requested"], true);

    let pay_cnt: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM payments WHERE tenant_id = $1")
        .bind(f.tenant_a_id)
        .fetch_one(&mut *ptx)
        .await
        .unwrap();
    let sale_cnt: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sales WHERE tenant_id = $1")
        .bind(f.tenant_a_id)
        .fetch_one(&mut *ptx)
        .await
        .unwrap();
    let rcp_cnt: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM receipts WHERE tenant_id = $1")
        .bind(f.tenant_a_id)
        .fetch_one(&mut *ptx)
        .await
        .unwrap();
    let fake_paid_notif: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM background_jobs WHERE tenant_id = $1 AND payload->>'type' = 'order_qris_paid'",
    )
    .bind(f.tenant_a_id)
    .fetch_one(&mut *ptx)
    .await
    .unwrap();
    ptx.commit().await.unwrap();

    assert_eq!(pay_cnt, 0);
    assert_eq!(sale_cnt, 0);
    assert_eq!(rcp_cnt, 0);
    assert_eq!(fake_paid_notif, 0);

    // Merchant cannot complete QRIS pickup without independent evidence
    let pickup_reject = client
        .post(format!(
            "{base}/api/v1/orders/{}/complete-pickup",
            f.ord_pending_id
        ))
        .bearer_auth(&f.owner_a_token)
        .header("X-Tenant-ID", f.tenant_a_id.to_string())
        .send()
        .await
        .unwrap();
    assert_eq!(pickup_reject.status(), 409);

    // =========================================================================
    // CASE 2: Repeat same/different Idempotency-Key + block legacy "paid" cache
    // =========================================================================
    let confirm_url = format!(
        "{base}/api/v1/public/tables/{}/orders/{}/confirm-qris",
        f.table_a1_token, f.ord_pending_trk
    );
    let legacy_key = format!("legacy-paid-{}", Uuid::now_v7());
    let path_only = format!(
        "/public/tables/{}/orders/{}/confirm-qris",
        f.table_a1_token, f.ord_pending_trk
    );
    let fp = sewaroeng_backend_v2::idempotency::compute_request_fingerprint(
        &axum::http::Method::POST,
        &path_only,
        b"{}",
    );
    let mut ptx = begin_platform_tx(&pool).await.unwrap();
    sqlx::query(
        r#"
        INSERT INTO idempotency_records (
            id, tenant_id, idempotency_key, request_fingerprint, status, response_status, response_body, expires_at, created_at, updated_at
        )
        VALUES ($1, NULL, $2, $3, 'completed', 200, '{"data":{"payment_status":"paid","pickup_code":"PKP-FAKE"}}', NOW() + INTERVAL '1 hour', NOW(), NOW())
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(&legacy_key)
    .bind(&fp)
    .execute(&mut *ptx)
    .await
    .unwrap();
    ptx.commit().await.unwrap();

    let res_legacy_replay = client
        .post(&confirm_url)
        .header("Idempotency-Key", &legacy_key)
        .header("Content-Type", "application/json")
        .body("{}")
        .send()
        .await
        .unwrap();
    assert_eq!(res_legacy_replay.status(), 409);
    let legacy_json = resp_json(res_legacy_replay).await;
    assert_eq!(legacy_json["code"], "PAYMENT_VERIFICATION_REQUIRED");
    assert!(legacy_json.get("data").is_none());

    let res_tamper = client
        .post(&confirm_url)
        .header("Idempotency-Key", &legacy_key)
        .header("Content-Type", "application/json")
        .body("{\"tamper\":1}")
        .send()
        .await
        .unwrap();
    assert_eq!(res_tamper.status(), 409);
    let tamper_json = resp_json(res_tamper).await;
    assert_eq!(tamper_json["code"], "IDEMPOTENCY_CONFLICT");

    // =========================================================================
    // CASE 3: Mismatched outlet/tenant/tracking context & cross-actor replay
    // =========================================================================
    let mismatch_outlet = client
        .post(format!(
            "{base}/api/v1/public/tables/{}/orders/{}/confirm-qris",
            f.table_a2_token, f.ord_pending_trk
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(mismatch_outlet.status(), 404);
    let mismatch_body = mismatch_outlet.text().await.unwrap();
    assert!(!mismatch_body.contains("ORD-PEND01"));
    assert!(!mismatch_body.contains("Warung A"));

    let mismatch_tenant = client
        .post(format!(
            "{base}/api/v1/public/tables/{}/orders/{}/confirm-qris",
            f.table_b1_token, f.ord_pending_trk
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(mismatch_tenant.status(), 404);

    // Cross-actor Idempotency-Key replay guard on authenticated route
    let auth_idem = format!("auth-conv-{}", Uuid::now_v7());
    let (sale_ver1, pay_ver1) =
        convert_and_create_qris_payment(&client, &pool, &base, &f, f.ord_ver1_id, 45_000).await;

    let recon_key = format!("recon-ver1-{}", Uuid::now_v7());
    let rec_res = post_json(
        client
            .post(format!("{base}/api/v1/payment-reconciliation/reconcile"))
            .bearer_auth(&f.owner_a_token)
            .header("X-Tenant-ID", f.tenant_a_id.to_string())
            .header("Idempotency-Key", &recon_key),
        &json!({
            "payment_id": pay_ver1,
            "provider": "bri_qris",
            "provider_reference": "BRI-REF-001",
            "provider_amount_minor": 45000,
            "channel": "qris",
            "outlet_id": f.outlet_a1_id,
        }),
    )
    .await;
    assert_eq!(rec_res.status(), 200);
    let rec_json = resp_json(rec_res).await;
    assert_eq!(rec_json["data"]["reconciliation_status"], "matched");

    // User B tries to replay Owner A's Idempotency-Key against Tenant A -> must be rejected 403!
    let cross_actor_replay = post_json(
        client
            .post(format!("{base}/api/v1/payment-reconciliation/reconcile"))
            .bearer_auth(&f.user_b_token)
            .header("X-Tenant-ID", f.tenant_a_id.to_string())
            .header("Idempotency-Key", &recon_key),
        &json!({
            "payment_id": pay_ver1,
            "provider": "bri_qris",
            "provider_reference": "BRI-REF-001",
            "provider_amount_minor": 45000,
            "channel": "qris",
            "outlet_id": f.outlet_a1_id,
        }),
    )
    .await;
    assert_eq!(cross_actor_replay.status(), 403);
    assert!(cross_actor_replay
        .headers()
        .get("x-idempotency-replayed")
        .is_none());

    // Mismatched outlet_id passed to reconcile_payment must be rejected 422 without leaking data
    let wrong_outlet_recon = post_json(
        client
            .post(format!("{base}/api/v1/payment-reconciliation/reconcile"))
            .bearer_auth(&f.owner_a_token)
            .header("X-Tenant-ID", f.tenant_a_id.to_string()),
        &json!({
            "payment_id": pay_ver1,
            "provider": "bri_qris",
            "provider_reference": "BRI-REF-WRONG-OUTLET",
            "provider_amount_minor": 45000,
            "channel": "qris",
            "outlet_id": f.outlet_a2_id,
        }),
    )
    .await;
    assert_eq!(wrong_outlet_recon.status(), 422);

    let _ = auth_idem;

    // =========================================================================
    // CASE 4: Legitimate verification done BEFORE customer clicks confirm-qris
    //         -> remains paid, receipts/payments count unchanged, pickup works.
    // =========================================================================
    let mut ptx = begin_tenant_tx(&pool, f.tenant_a_id).await.unwrap();
    let paid_at_before: chrono::DateTime<chrono::Utc> =
        sqlx::query_scalar("SELECT paid_at FROM orders WHERE id = $1")
            .bind(f.ord_ver1_id)
            .fetch_one(&mut *ptx)
            .await
            .unwrap();
    ptx.commit().await.unwrap();

    let conf_after_ver = client
        .post(format!(
            "{base}/api/v1/public/tables/{}/orders/{}/confirm-qris",
            f.table_a1_token, f.ord_ver1_trk
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(conf_after_ver.status(), 200);
    let cav_json = resp_json(conf_after_ver).await;
    assert_eq!(cav_json["data"]["payment_status"], "paid");
    assert_eq!(cav_json["data"]["verified"], true);

    let mut ptx = begin_tenant_tx(&pool, f.tenant_a_id).await.unwrap();
    let paid_at_after: chrono::DateTime<chrono::Utc> =
        sqlx::query_scalar("SELECT paid_at FROM orders WHERE id = $1")
            .bind(f.ord_ver1_id)
            .fetch_one(&mut *ptx)
            .await
            .unwrap();
    let p_cnt: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM payments WHERE sale_id = $1")
        .bind(sale_ver1)
        .fetch_one(&mut *ptx)
        .await
        .unwrap();
    let pr_cnt: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM payment_reconciliations WHERE payment_id = $1")
            .bind(pay_ver1)
            .fetch_one(&mut *ptx)
            .await
            .unwrap();
    let rcp_ver1: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM receipts WHERE sale_id = $1")
        .bind(sale_ver1)
        .fetch_one(&mut *ptx)
        .await
        .unwrap();
    let je_ver1: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM journal_entries WHERE source_type = 'sale' AND source_id = $1",
    )
    .bind(sale_ver1)
    .fetch_one(&mut *ptx)
    .await
    .unwrap();
    ptx.commit().await.unwrap();
    assert_eq!(paid_at_before, paid_at_after);
    assert_eq!(p_cnt, 1);
    assert_eq!(pr_cnt, 1);
    assert_eq!(rcp_ver1, 1);
    assert_eq!(je_ver1, 1);

    let pickup_ok = client
        .post(format!(
            "{base}/api/v1/orders/{}/complete-pickup",
            f.ord_ver1_id
        ))
        .bearer_auth(&f.owner_a_token)
        .header("X-Tenant-ID", f.tenant_a_id.to_string())
        .send()
        .await
        .unwrap();
    assert_eq!(pickup_ok.status(), 200);
    let pickup_json = resp_json(pickup_ok).await;
    assert_eq!(pickup_json["data"]["status"], "completed");

    // =========================================================================
    // CASE 5: 20-connection simultaneous race: 10 confirm-qris + 10 reconcile
    //         on ORD-RACE, plus evidence reuse rejection on ORD-REUSE.
    // =========================================================================
    let (sale_race, pay_race) =
        convert_and_create_qris_payment(&client, &pool, &base, &f, f.ord_race_id, 45_000).await;

    let barrier_c5 = Arc::new(Barrier::new(20));
    let mut handles_c5 = Vec::with_capacity(20);
    for i in 0..20 {
        let b = barrier_c5.clone();
        let base_c = base.clone();
        let tok_tbl = f.table_a1_token.clone();
        let trk = f.ord_race_trk.clone();
        let tok_own = f.owner_a_token.clone();
        let tid = f.tenant_a_id.to_string();
        let oid = f.outlet_a1_id;
        handles_c5.push(tokio::spawn(async move {
            let cli = reqwest::Client::new();
            b.wait().await;
            if i < 10 {
                let res = cli
                    .post(format!(
                        "{base_c}/api/v1/public/tables/{tok_tbl}/orders/{trk}/confirm-qris"
                    ))
                    .send()
                    .await
                    .expect("race confirm");
                (true, res.status().as_u16())
            } else {
                let res = post_json(
                    cli.post(format!("{base_c}/api/v1/payment-reconciliation/reconcile"))
                        .bearer_auth(&tok_own)
                        .header("X-Tenant-ID", &tid),
                    &json!({
                        "payment_id": pay_race,
                        "provider": "bri_qris",
                        "provider_reference": "BRI-REF-RACE",
                        "provider_amount_minor": 45000,
                        "channel": "qris",
                        "outlet_id": oid,
                    }),
                )
                .await;
                (false, res.status().as_u16())
            }
        }));
    }

    for h in handles_c5 {
        let (is_conf, status) = h.await.expect("join c5");
        if is_conf {
            assert!(
                status == 200 || status == 409,
                "confirm-qris must return 200 or 409, got {status}"
            );
        } else {
            assert_eq!(status, 200, "reconcile must succeed cleanly, got {status}");
        }
    }

    let mut ptx = begin_tenant_tx(&pool, f.tenant_a_id).await.unwrap();
    let final_race_status: String =
        sqlx::query_scalar("SELECT payment_status FROM orders WHERE id = $1")
            .bind(f.ord_race_id)
            .fetch_one(&mut *ptx)
            .await
            .unwrap();
    let race_pay_cnt: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM payments WHERE sale_id = $1 AND status = 'succeeded'",
    )
    .bind(sale_race)
    .fetch_one(&mut *ptx)
    .await
    .unwrap();
    let race_att_cnt: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM payment_attempts WHERE payment_id = $1 AND status = 'succeeded'",
    )
    .bind(pay_race)
    .fetch_one(&mut *ptx)
    .await
    .unwrap();
    let race_rec_cnt: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM payment_reconciliations WHERE payment_id = $1 AND reconciliation_status = 'matched'",
    )
    .bind(pay_race)
    .fetch_one(&mut *ptx)
    .await
    .unwrap();
    let race_rcp_cnt: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM receipts WHERE sale_id = $1")
        .bind(sale_race)
        .fetch_one(&mut *ptx)
        .await
        .unwrap();
    let race_je_cnt: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM journal_entries WHERE source_type = 'sale' AND source_id = $1",
    )
    .bind(sale_race)
    .fetch_one(&mut *ptx)
    .await
    .unwrap();
    ptx.commit().await.unwrap();

    assert_eq!(final_race_status, "paid");
    assert_eq!(race_pay_cnt, 1);
    assert_eq!(race_att_cnt, 1);
    assert_eq!(race_rec_cnt, 1);
    assert_eq!(race_rcp_cnt, 1);
    assert_eq!(race_je_cnt, 1);

    // Reusing the same provider_reference on another order must be rejected 409 EVIDENCE_ALREADY_USED
    let (_sale_reuse, pay_reuse) =
        convert_and_create_qris_payment(&client, &pool, &base, &f, f.ord_reuse_id, 45_000).await;
    let reuse_res = post_json(
        client
            .post(format!("{base}/api/v1/payment-reconciliation/reconcile"))
            .bearer_auth(&f.owner_a_token)
            .header("X-Tenant-ID", f.tenant_a_id.to_string()),
        &json!({
            "payment_id": pay_reuse,
            "provider": "bri_qris",
            "provider_reference": "BRI-REF-RACE",
            "provider_amount_minor": 45000,
            "channel": "qris",
            "outlet_id": f.outlet_a1_id,
        }),
    )
    .await;
    assert_eq!(reuse_res.status(), 409);
    let reuse_json = resp_json(reuse_res).await;
    assert_eq!(reuse_json["code"], "EVIDENCE_ALREADY_USED");

    // =========================================================================
    // CASE 6: Safe default (public_order_qris_enabled = false) hides QRIS for
    //         new orders while keeping honest status/help on running orders.
    // =========================================================================
    let menu_res = client
        .get(format!(
            "{base}/api/v1/public/tables/{}/menu",
            f.table_a1_token
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(menu_res.status(), 200);
    let menu_json = resp_json(menu_res).await;
    assert_eq!(menu_json["data"]["merchant_qris_enabled"], false);
    assert_eq!(menu_json["data"]["qris_verification_available"], false);
    assert_eq!(menu_json["data"]["payment_methods"], json!(["cod"]));

    let new_qris_reject = post_json(
        client.post(format!(
            "{base}/api/v1/public/tables/{}/orders",
            f.table_a1_token
        )),
        &json!({
            "customer_name": "Budi",
            "payment_method": "qris",
            "items": [{ "product_variant_id": f.variant_a_id, "quantity": 1 }]
        }),
    )
    .await;
    assert_eq!(new_qris_reject.status(), 409);
    let nqr_json = resp_json(new_qris_reject).await;
    assert_eq!(nqr_json["code"], "PUBLIC_QRIS_VERIFICATION_UNAVAILABLE");

    let new_cod_ok = post_json(
        client.post(format!(
            "{base}/api/v1/public/tables/{}/orders",
            f.table_a1_token
        )),
        &json!({
            "customer_name": "Budi COD",
            "payment_method": "cod",
            "items": [{ "product_variant_id": f.variant_a_id, "quantity": 1 }]
        }),
    )
    .await;
    assert_eq!(new_cod_ok.status(), 201);
    let cod_json = resp_json(new_cod_ok).await;
    assert_eq!(cod_json["data"]["payment_method"], "cod");
    assert_eq!(cod_json["data"]["payment_status"], "unpaid");
    assert!(cod_json["data"]["pickup_code"].as_str().is_some());

    // Running QRIS order remains readable without exposing pickup_code while unpaid
    let status_running = client
        .get(format!(
            "{base}/api/v1/public/tables/{}/orders/{}",
            f.table_a1_token, f.ord_pending_trk
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(status_running.status(), 200);
    let sr_json = resp_json(status_running).await;
    assert_eq!(sr_json["data"]["payment_status"], "pending_qris");
    assert_eq!(sr_json["data"]["verified"], false);
    assert!(sr_json["data"]["pickup_code"].is_null());

    // Public HTML page uses honest button label & guards renderPickupQr on payment_status === "paid"
    let html_res = client
        .get(format!("{base}/order/{}", f.table_a1_token))
        .send()
        .await
        .unwrap();
    assert_eq!(html_res.status(), 200);
    let html_text = html_res.text().await.unwrap();
    assert!(html_text.contains("Cek Status Pembayaran QRIS"));
    assert!(html_text.contains(r#"cJson?.data?.verified === true"#));
    assert!(html_text.contains(r#"cJson?.data?.payment_status === "paid""#));
    assert!(!html_text.contains("Saya Sudah Bayar QRIS"));

    // =========================================================================
    // CASE 7: P0-01A Historical QRIS orders ("paid" and "completed") WITHOUT
    //         independent evidence must NEVER report verified or expose pickup_code
    //         across confirm-qris, order status, list/show/lookup, complete-pickup,
    //         or receipt, while preserving historical DB rows cleanly.
    // =========================================================================
    let hist_scope = OrderSeedScope {
        tenant_id: f.tenant_a_id,
        outlet_id: f.outlet_a1_id,
        table_id: Uuid::now_v7(), // resolve table_a1 below
        session_id: Uuid::now_v7(),
        variant_id: f.variant_a_id,
    };
    let mut htx = begin_tenant_tx(&pool, f.tenant_a_id).await.unwrap();
    let table_a1_id: Uuid = sqlx::query_scalar(
        "SELECT id FROM tables WHERE tenant_id = $1 AND qr_token_hash = $2 LIMIT 1",
    )
    .bind(f.tenant_a_id)
    .bind(sha256_hex(&f.table_a1_token))
    .fetch_one(&mut *htx)
    .await
    .unwrap();
    let sess_a1_id: Uuid = sqlx::query_scalar(
        "SELECT id FROM table_sessions WHERE tenant_id = $1 AND table_id = $2 LIMIT 1",
    )
    .bind(f.tenant_a_id)
    .bind(table_a1_id)
    .fetch_one(&mut *htx)
    .await
    .unwrap();

    // 7a: Historical paid order without sale/reconciliation
    let ord_hist_paid_id = Uuid::now_v7();
    let ord_hist_paid_trk = format!("trk-{}", Uuid::now_v7().simple());
    sqlx::query(
        r#"
        INSERT INTO orders (
            id, tenant_id, outlet_id, table_id, table_session_id, order_number,
            customer_name_snapshot, status, subtotal_minor, discount_minor, tax_minor, total_minor,
            public_tracking_token_hash, source, payment_method, payment_status,
            pickup_code, pickup_qr_png_base64, paid_at, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, 'ORD-HISTPAID', 'Pelanggan Historis', 'ready', 45000, 0, 0, 45000,
                $6, 'qr_table', 'qris', 'paid', 'PKP-HISTPAID', 'iVBORw0KGgo=', NOW(), NOW(), NOW())
        "#,
    )
    .bind(ord_hist_paid_id)
    .bind(f.tenant_a_id)
    .bind(f.outlet_a1_id)
    .bind(table_a1_id)
    .bind(sess_a1_id)
    .bind(sha256_hex(&ord_hist_paid_trk))
    .execute(&mut *htx)
    .await
    .unwrap();

    // 7b: Historical completed order + sale + manual succeeded payment + receipt, WITHOUT reconciliation
    let sale_hist_done_id = Uuid::now_v7();
    let owner_a_uid: Uuid =
        sqlx::query_scalar("SELECT owner_user_id FROM tenants WHERE id = $1 LIMIT 1")
            .bind(f.tenant_a_id)
            .fetch_one(&mut *htx)
            .await
            .unwrap();
    sqlx::query(
        r#"
        INSERT INTO sales (
            id, tenant_id, outlet_id, reference_number, status, opened_at, finalized_at,
            cashier_user_id, subtotal_minor, discount_minor, tax_minor, total_minor, created_at, updated_at
        )
        VALUES ($1, $2, $3, 'SALE-HISTDONE1', 'finalized', NOW(), NOW(), $4, 45000, 0, 0, 45000, NOW(), NOW())
        "#,
    )
    .bind(sale_hist_done_id)
    .bind(f.tenant_a_id)
    .bind(f.outlet_a1_id)
    .bind(owner_a_uid)
    .execute(&mut *htx)
    .await
    .unwrap();
    sqlx::query(
        r#"
        INSERT INTO payments (
            id, tenant_id, sale_id, reference_number, status, amount_minor, currency, method,
            provider, initiated_at, succeeded_at, created_by, created_at, updated_at
        )
        VALUES ($1, $2, $3, 'PAY-HISTDONE1', 'succeeded', 45000, 'IDR', 'qris', 'manual', NOW(), NOW(), $4, NOW(), NOW())
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(f.tenant_a_id)
    .bind(sale_hist_done_id)
    .bind(owner_a_uid)
    .execute(&mut *htx)
    .await
    .unwrap();
    sqlx::query(
        r#"
        INSERT INTO receipts (
            id, tenant_id, outlet_id, sale_id, receipt_number, issued_at, reprint_count, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, 'RCP-HISTDONE1', NOW(), 0, NOW(), NOW())
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(f.tenant_a_id)
    .bind(f.outlet_a1_id)
    .bind(sale_hist_done_id)
    .execute(&mut *htx)
    .await
    .unwrap();

    let ord_hist_done_id = Uuid::now_v7();
    let ord_hist_done_trk = format!("trk-{}", Uuid::now_v7().simple());
    sqlx::query(
        r#"
        INSERT INTO orders (
            id, tenant_id, outlet_id, table_id, table_session_id, sale_id, order_number,
            customer_name_snapshot, status, subtotal_minor, discount_minor, tax_minor, total_minor,
            public_tracking_token_hash, source, payment_method, payment_status,
            pickup_code, pickup_qr_png_base64, paid_at, completed_at, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, 'ORD-HISTDONE', 'Pelanggan Selesai Historis', 'completed', 45000, 0, 0, 45000,
                $7, 'qr_table', 'qris', 'paid', 'PKP-HISTDONE', 'iVBORw0KGgo=', NOW(), NOW(), NOW(), NOW())
        "#,
    )
    .bind(ord_hist_done_id)
    .bind(f.tenant_a_id)
    .bind(f.outlet_a1_id)
    .bind(table_a1_id)
    .bind(sess_a1_id)
    .bind(sale_hist_done_id)
    .bind(sha256_hex(&ord_hist_done_trk))
    .execute(&mut *htx)
    .await
    .unwrap();
    htx.commit().await.unwrap();
    let _ = hist_scope;

    for (hid, htrk, hcode) in [
        (ord_hist_paid_id, &ord_hist_paid_trk, "PKP-HISTPAID"),
        (ord_hist_done_id, &ord_hist_done_trk, "PKP-HISTDONE"),
    ] {
        // Public confirm-qris must return 409 (protecting HTTP 2xx legacy tabs) and omit pickup_code
        let c_res = client
            .post(format!(
                "{base}/api/v1/public/tables/{}/orders/{htrk}/confirm-qris",
                f.table_a1_token
            ))
            .send()
            .await
            .unwrap();
        assert_eq!(c_res.status(), 409);
        let c_json = resp_json(c_res).await;
        assert_eq!(c_json["code"], "PAYMENT_VERIFICATION_REQUIRED");
        assert_eq!(c_json["message"], QRIS_REVIEW_MESSAGE);
        assert!(c_json.get("data").is_none());

        // Public order status masks payment_status to needs_review & hides pickup_code
        let s_res = client
            .get(format!(
                "{base}/api/v1/public/tables/{}/orders/{htrk}",
                f.table_a1_token
            ))
            .send()
            .await
            .unwrap();
        assert_eq!(s_res.status(), 200);
        let s_json = resp_json(s_res).await;
        assert_eq!(s_json["data"]["verified"], false);
        assert_eq!(s_json["data"]["payment_status"], "needs_review");
        assert!(s_json["data"]["pickup_code"].is_null());
        assert_eq!(s_json["data"]["verification_message"], QRIS_REVIEW_MESSAGE);

        // Staff endpoints: show_order + lookup_pickup_order + complete_pickup_order
        let show_res = client
            .get(format!("{base}/api/v1/orders/{hid}"))
            .bearer_auth(&f.owner_a_token)
            .header("X-Tenant-ID", f.tenant_a_id.to_string())
            .send()
            .await
            .unwrap();
        assert_eq!(show_res.status(), 200);
        let show_json = resp_json(show_res).await;
        assert_eq!(show_json["data"]["verified"], false);
        assert_eq!(show_json["data"]["payment_status"], "needs_review");
        assert!(show_json["data"]["pickup_code"].is_null());

        let look_res = client
            .get(format!("{base}/api/v1/orders/pickup/{hcode}"))
            .bearer_auth(&f.owner_a_token)
            .header("X-Tenant-ID", f.tenant_a_id.to_string())
            .send()
            .await
            .unwrap();
        assert_eq!(look_res.status(), 200);
        let look_json = resp_json(look_res).await;
        assert_eq!(look_json["data"]["verified"], false);
        assert_eq!(look_json["data"]["payment_status"], "needs_review");
        assert!(look_json["data"]["pickup_code"].is_null());

        let pick_res = client
            .post(format!("{base}/api/v1/orders/{hid}/complete-pickup"))
            .bearer_auth(&f.owner_a_token)
            .header("X-Tenant-ID", f.tenant_a_id.to_string())
            .send()
            .await
            .unwrap();
        assert_eq!(pick_res.status(), 409);
        let pick_json = resp_json(pick_res).await;
        assert_eq!(pick_json["code"], "PAYMENT_VERIFICATION_REQUIRED");
    }

    // Historical completed sale without reconciled evidence must NOT open receipt or allow reprint
    let rcp_hist_res = client
        .get(format!(
            "{base}/api/v1/pos/sales/{sale_hist_done_id}/receipt"
        ))
        .bearer_auth(&f.owner_a_token)
        .header("X-Tenant-ID", f.tenant_a_id.to_string())
        .send()
        .await
        .unwrap();
    assert_eq!(rcp_hist_res.status(), 409);
    let rcp_hist_json = resp_json(rcp_hist_res).await;
    assert_eq!(rcp_hist_json["code"], "PAYMENT_VERIFICATION_REQUIRED");

    let rep_hist_res = client
        .post(format!(
            "{base}/api/v1/pos/sales/{sale_hist_done_id}/receipt/reprint"
        ))
        .bearer_auth(&f.owner_a_token)
        .header("X-Tenant-ID", f.tenant_a_id.to_string())
        .send()
        .await
        .unwrap();
    assert_eq!(rep_hist_res.status(), 409);

    // Confirm historical DB columns were NOT wiped/mutated
    let mut chk_htx = begin_tenant_tx(&pool, f.tenant_a_id).await.unwrap();
    let (db_hp_st, db_hp_pk): (String, Option<String>) = sqlx::query_as(
        "SELECT payment_status, pickup_code FROM orders WHERE tenant_id = $1 AND id = $2",
    )
    .bind(f.tenant_a_id)
    .bind(ord_hist_paid_id)
    .fetch_one(&mut *chk_htx)
    .await
    .unwrap();
    assert_eq!(db_hp_st, "paid");
    assert_eq!(db_hp_pk.as_deref(), Some("PKP-HISTPAID"));
    let (db_hd_st, db_hd_ord_st): (String, String) = sqlx::query_as(
        "SELECT payment_status, status FROM orders WHERE tenant_id = $1 AND id = $2",
    )
    .bind(f.tenant_a_id)
    .bind(ord_hist_done_id)
    .fetch_one(&mut *chk_htx)
    .await
    .unwrap();
    assert_eq!(db_hd_st, "paid");
    assert_eq!(db_hd_ord_st, "completed");
    chk_htx.commit().await.unwrap();

    // =========================================================================
    // CASE 8: Cancelled order late proof, overpayment, underpayment, pending
    //         settlement, POS finalize bypass block, multi-attempt + refund.
    // =========================================================================
    let p01a_scope = OrderSeedScope {
        tenant_id: f.tenant_a_id,
        outlet_id: f.outlet_a1_id,
        table_id: table_a1_id,
        session_id: sess_a1_id,
        variant_id: f.variant_a_id,
    };

    // 8a: Cancelled order + late matching reconciliation -> stays cancelled/needs_review
    let (ord_canc_id, ord_canc_trk) =
        insert_qris_order(&pool, &p01a_scope, "ORD-CANC01", "PKP-CANC01", 45_000).await;
    let (sale_canc_id, pay_canc_id) =
        convert_and_create_qris_payment(&client, &pool, &base, &f, ord_canc_id, 45_000).await;

    // Staff tries POS finalize with payment_method = "qris" on a QRIS order sale -> rejected 409!
    let ord_fin_blk =
        insert_qris_order(&pool, &p01a_scope, "ORD-FINBLK", "PKP-FINBLK", 45_000).await;
    let conv_blk = post_json(
        client
            .post(format!("{base}/api/v1/orders/convert-to-sale"))
            .bearer_auth(&f.owner_a_token)
            .header("X-Tenant-ID", f.tenant_a_id.to_string()),
        &json!({ "outlet_id": f.outlet_a1_id, "order_ids": [ord_fin_blk.0] }),
    )
    .await;
    assert_eq!(conv_blk.status(), 201);
    let conv_blk_json = resp_json(conv_blk).await;
    let sale_fin_blk = Uuid::parse_str(conv_blk_json["data"]["sale_id"].as_str().unwrap()).unwrap();
    let fin_blk_res = post_json(
        client
            .post(format!("{base}/api/v1/pos/sales/{sale_fin_blk}/finalize"))
            .bearer_auth(&f.owner_a_token)
            .header("X-Tenant-ID", f.tenant_a_id.to_string()),
        &json!({ "payment_method": "qris" }),
    )
    .await;
    assert_eq!(fin_blk_res.status(), 409);
    assert_eq!(
        resp_json(fin_blk_res).await["code"],
        "PAYMENT_VERIFICATION_REQUIRED"
    );

    // Cancel ord_canc_id then attempt late reconciliation
    let canc_upd = post_json(
        client
            .patch(format!("{base}/api/v1/orders/{ord_canc_id}/status"))
            .bearer_auth(&f.owner_a_token)
            .header("X-Tenant-ID", f.tenant_a_id.to_string()),
        &json!({ "status": "cancelled" }),
    )
    .await;
    assert_eq!(canc_upd.status(), 200);

    let late_rec = post_json(
        client
            .post(format!("{base}/api/v1/payment-reconciliation/reconcile"))
            .bearer_auth(&f.owner_a_token)
            .header("X-Tenant-ID", f.tenant_a_id.to_string()),
        &json!({
            "payment_id": pay_canc_id,
            "provider": "bri_qris",
            "provider_reference": "BRI-LATE-CANC-1",
            "provider_amount_minor": 45000,
            "channel": "qris",
            "outlet_id": f.outlet_a1_id,
        }),
    )
    .await;
    assert_eq!(late_rec.status(), 200);
    let late_json = resp_json(late_rec).await;
    assert_eq!(late_json["data"]["reconciliation_status"], "needs_review");

    let canc_conf = client
        .post(format!(
            "{base}/api/v1/public/tables/{}/orders/{ord_canc_trk}/confirm-qris",
            f.table_a1_token
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(canc_conf.status(), 409);
    let mut t8 = begin_tenant_tx(&pool, f.tenant_a_id).await.unwrap();
    let canc_rcp: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM receipts WHERE sale_id = $1")
        .bind(sale_canc_id)
        .fetch_one(&mut *t8)
        .await
        .unwrap();
    let (canc_ord_st, canc_pay_st): (String, String) =
        sqlx::query_as("SELECT status, payment_status FROM orders WHERE id = $1")
            .bind(ord_canc_id)
            .fetch_one(&mut *t8)
            .await
            .unwrap();
    t8.commit().await.unwrap();
    assert_eq!(canc_rcp, 0);
    assert_eq!(canc_ord_st, "cancelled");
    assert_ne!(canc_pay_st, "paid");

    // 8b: Overpayment (50,000 for 45,000 order) -> needs_review, NOT auto-paid
    let (ord_over_id, ord_over_trk) =
        insert_qris_order(&pool, &p01a_scope, "ORD-OVER01", "PKP-OVER01", 45_000).await;
    let (_sale_over_id, pay_over_id) =
        convert_and_create_qris_payment(&client, &pool, &base, &f, ord_over_id, 45_000).await;
    let over_rec = post_json(
        client
            .post(format!("{base}/api/v1/payment-reconciliation/reconcile"))
            .bearer_auth(&f.owner_a_token)
            .header("X-Tenant-ID", f.tenant_a_id.to_string()),
        &json!({
            "payment_id": pay_over_id,
            "provider": "bri_qris",
            "provider_reference": "BRI-OVER-50K",
            "provider_amount_minor": 50000,
            "channel": "qris",
            "outlet_id": f.outlet_a1_id,
        }),
    )
    .await;
    assert_eq!(over_rec.status(), 200);
    assert_eq!(
        resp_json(over_rec).await["data"]["reconciliation_status"],
        "needs_review"
    );
    let over_st = resp_json(
        client
            .get(format!(
                "{base}/api/v1/public/tables/{}/orders/{ord_over_trk}",
                f.table_a1_token
            ))
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(over_st["data"]["verified"], false);
    assert_eq!(over_st["data"]["verification_status"], "overpaid");
    assert_eq!(over_st["data"]["payment_status"], "needs_review");

    // 8c: Underpayment (40,000 for 45,000 order) -> mismatched / underpaid
    let (ord_under_id, ord_under_trk) =
        insert_qris_order(&pool, &p01a_scope, "ORD-UNDER1", "PKP-UNDER1", 45_000).await;
    let (_sale_under_id, pay_under_id) =
        convert_and_create_qris_payment(&client, &pool, &base, &f, ord_under_id, 45_000).await;
    let under_rec = post_json(
        client
            .post(format!("{base}/api/v1/payment-reconciliation/reconcile"))
            .bearer_auth(&f.owner_a_token)
            .header("X-Tenant-ID", f.tenant_a_id.to_string()),
        &json!({
            "payment_id": pay_under_id,
            "provider": "bri_qris",
            "provider_reference": "BRI-UNDER-40K",
            "provider_amount_minor": 40000,
            "channel": "qris",
            "outlet_id": f.outlet_a1_id,
        }),
    )
    .await;
    assert_eq!(under_rec.status(), 200);
    assert_eq!(
        resp_json(under_rec).await["data"]["reconciliation_status"],
        "mismatched"
    );
    let under_st = resp_json(
        client
            .get(format!(
                "{base}/api/v1/public/tables/{}/orders/{ord_under_trk}",
                f.table_a1_token
            ))
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(under_st["data"]["verified"], false);
    assert_eq!(under_st["data"]["verification_status"], "underpaid");

    // 8d: Provider payment succeeded (matched) vs settlement_status = 'pending' -> awaiting_settlement
    let (ord_pend_stl_id, ord_pend_stl_trk) =
        insert_qris_order(&pool, &p01a_scope, "ORD-STL01", "PKP-STL01", 45_000).await;
    let (_sale_stl_id, pay_stl_id) =
        convert_and_create_qris_payment(&client, &pool, &base, &f, ord_pend_stl_id, 45_000).await;
    let mut t_stl = begin_tenant_tx(&pool, f.tenant_a_id).await.unwrap();
    sqlx::query("UPDATE payments SET status = 'succeeded', succeeded_at = NOW() WHERE id = $1")
        .bind(pay_stl_id)
        .execute(&mut *t_stl)
        .await
        .unwrap();
    sqlx::query(
        r#"
        INSERT INTO payment_reconciliations (
            id, tenant_id, outlet_id, payment_id, provider, provider_reference, channel,
            expected_amount_minor, provider_amount_minor, fee_amount_minor, net_amount_minor,
            currency, payment_status, settlement_status, reconciliation_status, reconciled_at, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, 'bri_qris', 'BRI-PENDING-STL-1', 'qris', 45000, 45000, 0, 45000, 'IDR', 'succeeded', 'pending', 'matched', NOW(), NOW(), NOW())
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(f.tenant_a_id)
    .bind(f.outlet_a1_id)
    .bind(pay_stl_id)
    .execute(&mut *t_stl)
    .await
    .unwrap();
    t_stl.commit().await.unwrap();

    let stl_st = resp_json(
        client
            .get(format!(
                "{base}/api/v1/public/tables/{}/orders/{ord_pend_stl_trk}",
                f.table_a1_token
            ))
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(stl_st["data"]["verified"], false);
    assert_eq!(stl_st["data"]["verification_status"], "awaiting_settlement");
    assert_eq!(stl_st["data"]["payment_status"], "needs_review");

    // 8e: Multi-attempt history (1 stale pending attempt + 1 cleanly verified attempt)
    //     remains Verified, then transitions to Reversed once refunded.
    let (ord_multi_id, ord_multi_trk) =
        insert_qris_order(&pool, &p01a_scope, "ORD-MULTI1", "PKP-MULTI1", 45_000).await;
    let (sale_multi_id, pay_multi_ok_id) =
        convert_and_create_qris_payment(&client, &pool, &base, &f, ord_multi_id, 45_000).await;
    let mut t_mul = begin_tenant_tx(&pool, f.tenant_a_id).await.unwrap();
    sqlx::query(
        r#"
        INSERT INTO payments (
            id, tenant_id, sale_id, reference_number, status, amount_minor, currency, method,
            provider, initiated_at, created_by, created_at, updated_at
        )
        VALUES ($1, $2, $3, 'PAY-STALE-PEND', 'pending', 45000, 'IDR', 'qris', 'bri_qris', NOW(), $4, NOW(), NOW())
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(f.tenant_a_id)
    .bind(sale_multi_id)
    .bind(owner_a_uid)
    .execute(&mut *t_mul)
    .await
    .unwrap();
    t_mul.commit().await.unwrap();

    let mul_rec = post_json(
        client
            .post(format!("{base}/api/v1/payment-reconciliation/reconcile"))
            .bearer_auth(&f.owner_a_token)
            .header("X-Tenant-ID", f.tenant_a_id.to_string()),
        &json!({
            "payment_id": pay_multi_ok_id,
            "provider": "bri_qris",
            "provider_reference": "BRI-MULTI-OK-1",
            "provider_amount_minor": 45000,
            "channel": "qris",
            "outlet_id": f.outlet_a1_id,
        }),
    )
    .await;
    assert_eq!(mul_rec.status(), 200);
    assert_eq!(
        resp_json(mul_rec).await["data"]["reconciliation_status"],
        "matched"
    );

    let mul_conf_ok = client
        .post(format!(
            "{base}/api/v1/public/tables/{}/orders/{ord_multi_trk}/confirm-qris",
            f.table_a1_token
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(mul_conf_ok.status(), 200);
    assert_eq!(resp_json(mul_conf_ok).await["data"]["verified"], true);

    // Refund the payment -> verification status becomes Reversed (409 on confirm-qris)
    let rfd_res = post_json(
        client
            .post(format!("{base}/api/v1/payments/{pay_multi_ok_id}/refunds"))
            .bearer_auth(&f.owner_a_token)
            .header("X-Tenant-ID", f.tenant_a_id.to_string()),
        &json!({ "amount_minor": 45000, "reason": "Test P0-01A refund reversal" }),
    )
    .await;
    assert_eq!(rfd_res.status(), 200);
    let mul_after_rfd = resp_json(
        client
            .get(format!(
                "{base}/api/v1/public/tables/{}/orders/{ord_multi_trk}",
                f.table_a1_token
            ))
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(mul_after_rfd["data"]["verified"], false);
    assert_eq!(mul_after_rfd["data"]["verification_status"], "reversed");

    // =========================================================================
    // CASE 9: 20-connection concurrent race where TWO DIFFERENT BILLS compete for
    //         THE SAME provider_reference on the same recipient account ->
    //         AT MOST ONE allocation succeeds; the other gets 409 EVIDENCE_ALREADY_USED.
    // =========================================================================
    let (ord_dual_a_id, ord_dual_a_trk) =
        insert_qris_order(&pool, &p01a_scope, "ORD-DUAL-A", "PKP-DUAL-A", 45_000).await;
    let (ord_dual_b_id, ord_dual_b_trk) =
        insert_qris_order(&pool, &p01a_scope, "ORD-DUAL-B", "PKP-DUAL-B", 45_000).await;
    let (sale_dual_a_id, pay_dual_a_id) =
        convert_and_create_qris_payment(&client, &pool, &base, &f, ord_dual_a_id, 45_000).await;
    let (sale_dual_b_id, pay_dual_b_id) =
        convert_and_create_qris_payment(&client, &pool, &base, &f, ord_dual_b_id, 45_000).await;

    let barrier_c9 = Arc::new(Barrier::new(20));
    let mut handles_c9 = Vec::with_capacity(20);
    for i in 0..20 {
        let b = barrier_c9.clone();
        let base_c = base.clone();
        let tok_own = f.owner_a_token.clone();
        let tid = f.tenant_a_id.to_string();
        let oid = f.outlet_a1_id;
        let target_pid = if i % 2 == 0 {
            pay_dual_a_id
        } else {
            pay_dual_b_id
        };
        let is_a = i % 2 == 0;
        handles_c9.push(tokio::spawn(async move {
            let cli = reqwest::Client::new();
            b.wait().await;
            let res = post_json(
                cli.post(format!("{base_c}/api/v1/payment-reconciliation/reconcile"))
                    .bearer_auth(&tok_own)
                    .header("X-Tenant-ID", &tid),
                &json!({
                    "payment_id": target_pid,
                    "provider": "BRI_QRIS",
                    "provider_reference": "BRI-SINGLE-PROOF-999",
                    "provider_amount_minor": 45000,
                    "channel": "qris",
                    "outlet_id": oid,
                }),
            )
            .await;
            let status = res.status().as_u16();
            let body = resp_json(res).await;
            (is_a, status, body)
        }));
    }

    let mut a_ok = 0usize;
    let mut b_ok = 0usize;
    let mut a_conflict = 0usize;
    let mut b_conflict = 0usize;
    for h in handles_c9 {
        let (is_a, status, body) = h.await.expect("join c9");
        if status == 200 {
            assert_eq!(body["data"]["reconciliation_status"], "matched");
            if is_a {
                a_ok += 1;
            } else {
                b_ok += 1;
            }
        } else {
            assert_eq!(status, 409, "unexpected dual-bill race response: {body}");
            assert_eq!(body["code"], "EVIDENCE_ALREADY_USED");
            if is_a {
                a_conflict += 1;
            } else {
                b_conflict += 1;
            }
        }
    }

    assert!(
        (a_ok == 10 && a_conflict == 0 && b_ok == 0 && b_conflict == 10)
            || (b_ok == 10 && b_conflict == 0 && a_ok == 0 && a_conflict == 10),
        "exactly ONE bill must win all idempotent replays while the competing bill gets 10 conflicts: a=({a_ok}/{a_conflict}), b=({b_ok}/{b_conflict})"
    );

    let (winner_ord, winner_trk, winner_sale, loser_ord, loser_trk, loser_sale) = if a_ok > 0 {
        (
            ord_dual_a_id,
            ord_dual_a_trk,
            sale_dual_a_id,
            ord_dual_b_id,
            ord_dual_b_trk,
            sale_dual_b_id,
        )
    } else {
        (
            ord_dual_b_id,
            ord_dual_b_trk,
            sale_dual_b_id,
            ord_dual_a_id,
            ord_dual_a_trk,
            sale_dual_a_id,
        )
    };

    let mut t9 = begin_tenant_tx(&pool, f.tenant_a_id).await.unwrap();
    let proof_rows: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM payment_reconciliations WHERE tenant_id = $1 AND BTRIM(provider_reference) = 'BRI-SINGLE-PROOF-999'",
    )
    .bind(f.tenant_a_id)
    .fetch_one(&mut *t9)
    .await
    .unwrap();
    let win_pay_st: String = sqlx::query_scalar("SELECT payment_status FROM orders WHERE id = $1")
        .bind(winner_ord)
        .fetch_one(&mut *t9)
        .await
        .unwrap();
    let lose_pay_st: String = sqlx::query_scalar("SELECT payment_status FROM orders WHERE id = $1")
        .bind(loser_ord)
        .fetch_one(&mut *t9)
        .await
        .unwrap();
    let win_rcp: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM receipts WHERE sale_id = $1")
        .bind(winner_sale)
        .fetch_one(&mut *t9)
        .await
        .unwrap();
    let win_je: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM journal_entries WHERE source_type='sale' AND source_id=$1",
    )
    .bind(winner_sale)
    .fetch_one(&mut *t9)
    .await
    .unwrap();
    assert_eq!(win_je, 1);
    let lose_rcp: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM receipts WHERE sale_id = $1")
        .bind(loser_sale)
        .fetch_one(&mut *t9)
        .await
        .unwrap();
    let lose_je: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM journal_entries WHERE source_type = 'sale' AND source_id = $1",
    )
    .bind(loser_sale)
    .fetch_one(&mut *t9)
    .await
    .unwrap();
    t9.commit().await.unwrap();

    assert_eq!(proof_rows, 1);
    assert_eq!(win_pay_st, "paid");
    assert_eq!(lose_pay_st, "pending_qris");
    assert_eq!(win_rcp, 1);
    assert_eq!(lose_rcp, 0);
    assert_eq!(lose_je, 0);

    let win_conf = client
        .post(format!(
            "{base}/api/v1/public/tables/{}/orders/{winner_trk}/confirm-qris",
            f.table_a1_token
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(win_conf.status(), 200);
    let lose_conf = client
        .post(format!(
            "{base}/api/v1/public/tables/{}/orders/{loser_trk}/confirm-qris",
            f.table_a1_token
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(lose_conf.status(), 409);

    // =========================================================================
    // CASE 10: Historical Read-Only Audit SQL verification on real PostgreSQL:
    //          - 1 row per order (zero JOIN row fan-out)
    //          - NULL-safe handling (incl. pr.payment_status IS NULL & pr.outlet_id IS NULL)
    //          - Zero false positives for clean verified multi-attempt orders
    //          - All 6 audit categories detected accurately
    // =========================================================================
    // Clean verified order with optional NULLs on reconciliation (outlet_id NULL, expected_amount_minor NULL)
    // plus an extra unlinked pending payment attempt -> must NOT be flagged by audit SQL.
    let (ord_clean_nulls_id, ord_clean_nulls_trk) =
        insert_qris_order(&pool, &p01a_scope, "ORD-CLEAN-N", "PKP-CLEAN-N", 45_000).await;
    let (sale_clean_n, pay_clean_n) =
        convert_and_create_qris_payment(&client, &pool, &base, &f, ord_clean_nulls_id, 45_000)
            .await;
    let mut t_cn = begin_tenant_tx(&pool, f.tenant_a_id).await.unwrap();
    sqlx::query(
        r#"
        INSERT INTO payments (
            id, tenant_id, sale_id, reference_number, status, amount_minor, currency, method,
            provider, initiated_at, created_by, created_at, updated_at
        )
        VALUES ($1, $2, $3, 'PAY-PEND-EXTRA', 'pending', 45000, 'IDR', 'qris', 'bri_qris', NOW(), $4, NOW(), NOW())
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(f.tenant_a_id)
    .bind(sale_clean_n)
    .bind(owner_a_uid)
    .execute(&mut *t_cn)
    .await
    .unwrap();
    sqlx::query("UPDATE payments SET status = 'succeeded', succeeded_at = NOW() WHERE id = $1")
        .bind(pay_clean_n)
        .execute(&mut *t_cn)
        .await
        .unwrap();
    sqlx::query(
        r#"
        INSERT INTO payment_reconciliations (
            id, tenant_id, outlet_id, payment_id, provider, provider_reference, channel,
            expected_amount_minor, provider_amount_minor, fee_amount_minor, net_amount_minor,
            currency, payment_status, settlement_status, reconciliation_status, reconciled_at, created_at, updated_at
        )
        VALUES ($1, $2, NULL, $3, 'bri_qris', 'BRI-CLEAN-NULLS-1', 'qris', NULL, 45000, 0, 45000, 'IDR', 'succeeded', 'settled', 'matched', NOW(), NOW(), NOW())
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(f.tenant_a_id)
    .bind(pay_clean_n)
    .execute(&mut *t_cn)
    .await
    .unwrap();
    t_cn.commit().await.unwrap();
    let cn_conf = client
        .post(format!(
            "{base}/api/v1/public/tables/{}/orders/{ord_clean_nulls_trk}/confirm-qris",
            f.table_a1_token
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(cn_conf.status(), 200);

    // Order with pr.payment_status IS NULL -> must be flagged as BUKTI_BELUM_LENGKAP
    let (ord_null_ps_id, _ord_null_ps_trk) =
        insert_qris_order(&pool, &p01a_scope, "ORD-NULLPS", "PKP-NULLPS", 45_000).await;
    let (_sale_nps, pay_nps) =
        convert_and_create_qris_payment(&client, &pool, &base, &f, ord_null_ps_id, 45_000).await;
    let mut t_nps = begin_tenant_tx(&pool, f.tenant_a_id).await.unwrap();
    sqlx::query("UPDATE payments SET status = 'succeeded', succeeded_at = NOW() WHERE id = $1")
        .bind(pay_nps)
        .execute(&mut *t_nps)
        .await
        .unwrap();
    sqlx::query(
        r#"
        INSERT INTO payment_reconciliations (
            id, tenant_id, outlet_id, payment_id, provider, provider_reference, channel,
            expected_amount_minor, provider_amount_minor, fee_amount_minor, net_amount_minor,
            currency, payment_status, settlement_status, reconciliation_status, reconciled_at, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, 'bri_qris', 'BRI-NULL-PS-1', 'qris', 45000, 45000, 0, 45000, 'IDR', NULL, 'settled', 'matched', NOW(), NOW(), NOW())
        "#,
    )
    .bind(Uuid::now_v7())
    .bind(f.tenant_a_id)
    .bind(f.outlet_a1_id)
    .bind(pay_nps)
    .execute(&mut *t_nps)
    .await
    .unwrap();
    t_nps.commit().await.unwrap();

    // Order with duplicate reconciliation evidence (2 reconciliation rows on 1 payment) -> BUKTI_GANDA
    let (ord_dup_rec_id, _ord_dup_rec_trk) =
        insert_qris_order(&pool, &p01a_scope, "ORD-DUPREC", "PKP-DUPREC", 45_000).await;
    let (_sale_dup, pay_dup) =
        convert_and_create_qris_payment(&client, &pool, &base, &f, ord_dup_rec_id, 45_000).await;
    let mut t_dup = begin_tenant_tx(&pool, f.tenant_a_id).await.unwrap();
    sqlx::query("UPDATE payments SET status = 'succeeded', succeeded_at = NOW() WHERE id = $1")
        .bind(pay_dup)
        .execute(&mut *t_dup)
        .await
        .unwrap();
    for suffix in ["1", "2"] {
        sqlx::query(
            r#"
            INSERT INTO payment_reconciliations (
                id, tenant_id, outlet_id, payment_id, provider, provider_reference, channel,
                expected_amount_minor, provider_amount_minor, fee_amount_minor, net_amount_minor,
                currency, payment_status, settlement_status, reconciliation_status, reconciled_at, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, 'bri_qris', $5, 'qris', 45000, 45000, 0, 45000, 'IDR', 'succeeded', 'settled', 'matched', NOW(), NOW(), NOW())
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(f.tenant_a_id)
        .bind(f.outlet_a1_id)
        .bind(pay_dup)
        .bind(format!("BRI-DUP-REC-{suffix}"))
        .execute(&mut *t_dup)
        .await
        .unwrap();
    }
    t_dup.commit().await.unwrap();

    // Execute HISTORICAL_QRIS_AUDIT_SQL inside tenant_a tx (respects RLS)
    let mut t_aud = begin_tenant_tx(&pool, f.tenant_a_id).await.unwrap();
    let audit_rows = sqlx::query(HISTORICAL_QRIS_AUDIT_SQL)
        .fetch_all(&mut *t_aud)
        .await
        .expect("execute HISTORICAL_QRIS_AUDIT_SQL");
    t_aud.commit().await.unwrap();

    let mut by_order: HashMap<Uuid, String> = HashMap::new();
    for row in &audit_rows {
        let oid: Uuid = row.try_get("order_id").unwrap();
        let cat: String = row.try_get("audit_category").unwrap();
        let prev = by_order.insert(oid, cat);
        assert!(
            prev.is_none(),
            "audit SQL returned duplicate row for order_id {oid}"
        );
    }

    // Verified clean orders (incl. NULL outlet_id/expected_amount + extra pending row & race winner) MUST NOT be flagged
    assert!(!by_order.contains_key(&ord_clean_nulls_id));
    assert!(!by_order.contains_key(&winner_ord));
    assert!(!by_order.contains_key(&f.ord_ver1_id));

    // All 6 audit categories verified
    assert_eq!(
        by_order.get(&ord_hist_paid_id).map(String::as_str),
        Some("TANPA_BUKTI")
    );
    assert_eq!(
        by_order.get(&ord_hist_done_id).map(String::as_str),
        Some("TANPA_BUKTI")
    );
    assert_eq!(
        by_order.get(&ord_pend_stl_id).map(String::as_str),
        Some("BUKTI_BELUM_LENGKAP")
    );
    assert_eq!(
        by_order.get(&ord_null_ps_id).map(String::as_str),
        Some("BUKTI_BELUM_LENGKAP")
    );
    assert_eq!(
        by_order.get(&ord_canc_id).map(String::as_str),
        Some("BUKTI_BELUM_LENGKAP")
    );
    assert_eq!(
        by_order.get(&ord_under_id).map(String::as_str),
        Some("KEKURANGAN")
    );
    assert_eq!(
        by_order.get(&ord_over_id).map(String::as_str),
        Some("KELEBIHAN")
    );
    assert_eq!(
        by_order.get(&ord_multi_id).map(String::as_str),
        Some("PEMBALIKAN")
    );
    assert_eq!(
        by_order.get(&ord_dup_rec_id).map(String::as_str),
        Some("BUKTI_GANDA")
    );

    // CASE 11: other handlers must enforce the same decision, including POS overrides.
    let staff = |request: reqwest::RequestBuilder| {
        request
            .bearer_auth(&f.owner_a_token)
            .header("X-Tenant-ID", f.tenant_a_id.to_string())
    };
    let reconcile = |payment: Uuid, reference: &str, amount: i64| {
        json!({"payment_id": payment, "provider": "bri_qris", "provider_reference": reference,
            "provider_amount_minor": amount, "outlet_id": f.outlet_a1_id, "channel": "qris"})
    };
    let recon_url = format!("{base}/api/v1/payment-reconciliation/reconcile");
    let patch = post_json(
        staff(client.patch(format!("{base}/api/v1/orders/{ord_hist_paid_id}/status"))),
        &json!({"status": "completed"}),
    )
    .await;
    let alternate = post_json(
        staff(client.post(format!("{base}/api/v1/pos/sales/{sale_fin_blk}/finalize"))),
        &json!({"payment_method": "cash","amount_minor":45000}),
    )
    .await;
    let changed_amount = post_json(
        staff(client.post(&recon_url)),
        &reconcile(pay_ver1, "BRI-REF-001", 50_000),
    )
    .await;
    let (split_order, split_tracking) =
        insert_qris_order(&pool, &p01a_scope, "ORD-SPLIT-A", "PKP-SPLIT-A", 45_000).await;
    let (split_sale, first_part) =
        convert_and_create_qris_payment(&client, &pool, &base, &f, split_order, 15_000).await;
    let part = reconcile(first_part, "PART-A", 15_000);
    for _ in 0..2 {
        assert_eq!(
            post_json(staff(client.post(&recon_url)), &part)
                .await
                .status(),
            200
        );
    }
    let mut tx = begin_tenant_tx(&pool, f.tenant_a_id).await.unwrap();
    let partial: (String, bool, i64, i64) = sqlx::query_as(
        "SELECT payment_status,paid_at IS NULL,
        (SELECT COUNT(*) FROM receipts WHERE sale_id=$2),
        (SELECT COUNT(*) FROM journal_entries WHERE source_type='sale' AND source_id=$2)
        FROM orders WHERE id=$1",
    )
    .bind(split_order)
    .bind(split_sale)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(
        (
            patch.status().as_u16(),
            alternate.status().as_u16(),
            changed_amount.status().as_u16(),
            partial
        ),
        (409, 409, 409, ("pending_qris".to_string(), true, 0, 0))
    );
    let second = post_json(
        staff(client.post(format!("{base}/api/v1/payments"))),
        &json!({"sale_id":split_sale,"method":"qris","amount_minor":30000,"provider":"bri_qris"}),
    )
    .await;
    assert_eq!(second.status(), 201);
    let pid = Uuid::parse_str(resp_json(second).await["data"]["id"].as_str().unwrap()).unwrap();
    let mut wrong_provider = reconcile(pid, "PART-B", 30_000);
    wrong_provider["provider"] = json!("different_provider");
    assert_eq!(
        post_json(staff(client.post(&recon_url)), &wrong_provider)
            .await
            .status(),
        409
    );
    let mut wrong_channel = reconcile(pid, "PART-B", 30_000);
    wrong_channel["channel"] = json!("card");
    assert_eq!(
        post_json(staff(client.post(&recon_url)), &wrong_channel)
            .await
            .status(),
        409
    );
    let split_url = format!(
        "{base}/api/v1/public/tables/{}/orders/{split_tracking}",
        f.table_a1_token
    );
    assert_eq!(
        resp_json(client.get(&split_url).send().await.unwrap()).await["data"]["verified"],
        false
    );
    let second_part = reconcile(pid, "PART-B", 30_000);
    assert_eq!(
        post_json(staff(client.post(&recon_url)), &second_part)
            .await
            .status(),
        200
    );
    assert_eq!(
        resp_json(client.get(&split_url).send().await.unwrap()).await["data"]["verified"],
        true
    );
    let mut tx = begin_tenant_tx(&pool, f.tenant_a_id).await.unwrap();
    let effects: (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM receipts WHERE sale_id=$1),
          (SELECT COUNT(*) FROM journal_entries WHERE source_type='sale' AND source_id=$1),
          (SELECT COUNT(*) FROM receipts WHERE sale_id=$2),
          (SELECT COUNT(*) FROM journal_entries WHERE source_type='sale' AND source_id=$2)",
    )
    .bind(split_sale)
    .bind(sale_fin_blk)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert_eq!(effects, (1, 1, 0, 0));
    assert_ne!(
        sqlx::query_scalar::<_, String>("SELECT status FROM orders WHERE id=$1")
            .bind(ord_hist_paid_id)
            .fetch_one(&mut *tx)
            .await
            .unwrap(),
        "completed"
    );
    tx.commit().await.unwrap();

    // CASE 12: a pre-imported reference cannot move across outlets or change amount.
    let import_url = format!("{base}/api/v1/payment-reconciliation/import");
    let imported = json!({"outlet_id":f.outlet_a2_id, "items":[{
        "provider":"BRI_QRIS", "provider_reference":"OTHER-OUTLET",
        "provider_amount_minor":45000, "channel":"qris"
    }]});
    assert_eq!(
        post_json(staff(client.post(&import_url)), &imported)
            .await
            .status(),
        200
    );
    let (order_x, _) =
        insert_qris_order(&pool, &p01a_scope, "ORD-SCOPE-X", "PKP-SCOPE-X", 45_000).await;
    let (sale_x, pay_x) =
        convert_and_create_qris_payment(&client, &pool, &base, &f, order_x, 45_000).await;
    assert_eq!(
        post_json(
            staff(client.post(&recon_url)),
            &reconcile(pay_x, "OTHER-OUTLET", 45_000)
        )
        .await
        .status(),
        409
    );
    let mut foreign = reconcile(pay_x, "OTHER-CURRENCY", 45_000);
    foreign["currency"] = json!("USD");
    assert_eq!(
        post_json(staff(client.post(&recon_url)), &foreign)
            .await
            .status(),
        409
    );
    let mut unsettled = reconcile(pay_x, "UNSETTLED", 45_000);
    unsettled["settlement_status"] = json!("pending");
    assert_eq!(
        post_json(staff(client.post(&recon_url)), &unsettled)
            .await
            .status(),
        409
    );
    let mut tx = begin_tenant_tx(&pool, f.tenant_a_id).await.unwrap();
    let imported_scope:(Uuid, Option<Uuid>, i64)=sqlx::query_as("SELECT outlet_id,payment_id,provider_amount_minor FROM payment_reconciliations WHERE provider_reference='OTHER-OUTLET'").fetch_one(&mut *tx).await.unwrap();
    assert_eq!(imported_scope, (f.outlet_a2_id, None, 45_000));
    // Mimic a legacy provider/reference spelling and a committed reference mismatch.
    sqlx::query("UPDATE payments SET provider_payment_id='WRONG-REF' WHERE id=$1")
        .bind(pay_clean_n)
        .execute(&mut *tx)
        .await
        .unwrap();
    let flagged: Vec<_> = sqlx::query(HISTORICAL_QRIS_AUDIT_SQL)
        .fetch_all(&mut *tx)
        .await
        .unwrap();
    assert!(flagged
        .iter()
        .any(|r| r.get::<Uuid, _>("order_id") == ord_clean_nulls_id
            && r.get::<String, _>("audit_category") == "BUKTI_BELUM_LENGKAP"));
    tx.commit().await.unwrap();
    let legacy = resp_json(
        client
            .get(format!(
                "{base}/api/v1/public/tables/{}/orders/{ord_clean_nulls_trk}",
                f.table_a1_token
            ))
            .send()
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(legacy["data"]["verified"], false);
    assert!(legacy["data"]["pickup_code"].is_null());

    // CASE 13: overlapping imports (opposite order) race two invoices.
    let (order_y, _) =
        insert_qris_order(&pool, &p01a_scope, "ORD-SCOPE-Y", "PKP-SCOPE-Y", 45_000).await;
    let (sale_y, pay_y) =
        convert_and_create_qris_payment(&client, &pool, &base, &f, order_y, 45_000).await;
    let mut tx = begin_tenant_tx(&pool, f.tenant_a_id).await.unwrap();
    sqlx::query("INSERT INTO payment_reconciliations
        (id,tenant_id,outlet_id,provider,provider_reference,provider_amount_minor,currency,settlement_status,reconciliation_status)
        VALUES ($1,$2,$3,' BRI_QRIS ',' LEGACY-BATCH ',45000,'IDR','settled','unmatched')")
        .bind(Uuid::now_v7()).bind(f.tenant_a_id).bind(f.outlet_a1_id).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    let barrier = Arc::new(Barrier::new(20));
    let mut jobs = Vec::new();
    for i in 0..20 {
        let wait = barrier.clone();
        let importing = i < 10;
        let request = staff(client.post(if importing { &import_url } else { &recon_url }))
            .header("Idempotency-Key", Uuid::now_v7().to_string());
        let body = if importing {
            let mut items = vec!["RACE-BATCH", "LEGACY-BATCH"];
            if i % 2 == 1 {
                items.reverse();
            }
            let entries:Vec<_>=items.into_iter().map(|reference|json!({
                "provider":"BRI_QRIS","provider_reference":reference,"provider_amount_minor":45000,"channel":"qris"
            })).collect();
            json!({"outlet_id":f.outlet_a1_id,"items":entries})
        } else {
            reconcile(if i % 2 == 0 { pay_x } else { pay_y }, "RACE-BATCH", 45000)
        };
        jobs.push(tokio::spawn(async move {
            wait.wait().await;
            let res = post_json(request, &body).await;
            (i, res.status().as_u16(), resp_json(res).await)
        }));
    }
    let mut winners = [0, 0];
    for job in jobs {
        let (i, code, body) = tokio::time::timeout(std::time::Duration::from_secs(20), job)
            .await
            .unwrap()
            .unwrap();
        if i < 10 {
            assert_eq!(code, 200, "batch {body}");
        } else if code == 200 {
            winners[i % 2] += 1;
            assert_eq!(body["data"]["reconciliation_status"], "matched");
        } else {
            assert_eq!(code, 409, "direct {body}");
            assert_eq!(body["code"], "EVIDENCE_ALREADY_USED");
        }
    }
    assert!(matches!(winners, [5, 0] | [0, 5]), "{winners:?}");
    let mut tx = begin_tenant_tx(&pool, f.tenant_a_id).await.unwrap();
    let counts:(i64,i64,i64,i64,i64)=sqlx::query_as(
        "SELECT
         (SELECT count(*) FROM payment_reconciliations WHERE btrim(provider_reference)='RACE-BATCH'),
         (SELECT count(*) FROM payment_reconciliations WHERE btrim(provider_reference)='LEGACY-BATCH'),
         (SELECT count(*) FROM orders WHERE sale_id IN ($1,$2) AND payment_status='paid'),
         (SELECT count(*) FROM receipts WHERE sale_id IN ($1,$2)),
         (SELECT count(*) FROM journal_entries WHERE source_type='sale' AND source_id IN ($1,$2))")
        .bind(sale_x).bind(sale_y).fetch_one(&mut *tx).await.unwrap();
    assert_eq!(counts, (1, 1, 1, 1, 1));
    tx.commit().await.unwrap();
    let remaining = if winners[0] == 0 { pay_x } else { pay_y };
    assert_eq!(
        post_json(
            staff(client.post(&recon_url)),
            &reconcile(remaining, "LEGACY-BATCH", 45_000)
        )
        .await
        .status(),
        200
    );

    // CASE 14: replay after reversal must never return a stale receipt or pickup authorization.
    let pickup_key = Uuid::now_v7().to_string();
    let print_key = Uuid::now_v7().to_string();
    let pickup_request = || {
        staff(client.post(format!(
            "{base}/api/v1/orders/{split_order}/complete-pickup"
        )))
        .header("Idempotency-Key", &pickup_key)
    };
    let print_request = || {
        staff(client.post(format!(
            "{base}/api/v1/pos/sales/{split_sale}/receipt/reprint"
        )))
        .header("Idempotency-Key", &print_key)
    };
    for _ in 0..2 {
        let r = print_request().send().await.unwrap();
        assert_eq!(r.status(), 200, "reprint {:?}", resp_json(r).await);
        assert_eq!(pickup_request().send().await.unwrap().status(), 200);
    }
    let refunded = post_json(
        staff(client.post(format!("{base}/api/v1/payments/{pid}/refunds"))),
        &json!({"amount_minor":30000,"reason":"test reversal"}),
    )
    .await;
    assert!(refunded.status().is_success());
    assert_eq!(pickup_request().send().await.unwrap().status(), 409);
    assert_eq!(print_request().send().await.unwrap().status(), 409);
    assert_eq!(
        post_json(staff(client.post(&recon_url)), &second_part)
            .await
            .status(),
        409
    );
    let mut tx = begin_tenant_tx(&pool, f.tenant_a_id).await.unwrap();
    let effects: (i64, i64, i64) = sqlx::query_as(
        "SELECT
        (SELECT SUM(reprint_count)::bigint FROM receipts WHERE sale_id=$1),
        (SELECT COUNT(*) FROM receipts WHERE sale_id=$1),
        (SELECT COUNT(*) FROM journal_entries WHERE source_type='sale' AND source_id=$1)",
    )
    .bind(split_sale)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert_eq!(effects, (1, 1, 1));
    tx.commit().await.unwrap();
    eprintln!("Cases 1-14 passed, including concurrent confirmation, shared proof and overlapping imports");
}
