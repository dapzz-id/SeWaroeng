pub mod config;
pub mod db;
pub mod error;
pub mod handlers;
pub mod idempotency;
pub mod middleware_auth;
pub mod queue;
pub mod response;
pub mod security;

use crate::{config::AppConfig, error::AppError, security::LoginRateLimiter};
use axum::{
    extract::DefaultBodyLimit,
    http::{header, HeaderValue, Method, Uri},
    middleware,
    routing::{delete, get, patch, post, put},
    Router,
};
use reqwest::Client;
use sqlx::PgPool;
use std::time::Duration;
use tower_http::{cors::CorsLayer, trace::TraceLayer};

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: AppConfig,
    pub http_client: Client,
    pub login_rate_limiter: LoginRateLimiter,
}

impl AppState {
    pub fn new(pool: PgPool, config: AppConfig) -> Self {
        let http_client = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .expect("Failed to initialize HTTP client");

        Self {
            pool,
            config,
            http_client,
            login_rate_limiter: LoginRateLimiter::new(5, 60),
        }
    }
}

async fn not_found_handler(uri: Uri) -> AppError {
    AppError::not_found(
        format!("Endpoint '{}' not found.", uri.path()),
        "ROUTE_NOT_FOUND",
    )
}

pub fn build_router(state: AppState) -> Router {
    let origins: Vec<HeaderValue> = state
        .config
        .cors_allowed_origins
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();

    let cors = if origins.is_empty() {
        CorsLayer::permissive()
    } else {
        CorsLayer::new()
            .allow_origin(origins)
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PUT,
                Method::PATCH,
                Method::DELETE,
                Method::OPTIONS,
            ])
            .allow_headers([
                header::AUTHORIZATION,
                header::CONTENT_TYPE,
                header::ACCEPT,
                header::HeaderName::from_static("x-tenant-id"),
                header::HeaderName::from_static("idempotency-key"),
                header::HeaderName::from_static("x-request-id"),
                header::HeaderName::from_static("x-correlation-id"),
            ])
            .allow_credentials(true)
    };

    let api_v1 = Router::new()
        // Health probe
        .route("/health", get(handlers::health::health_check))
        // Authentication & sessions
        .route("/auth/register", post(handlers::auth::register))
        .route("/auth/login", post(handlers::auth::login))
        .route("/auth/logout", post(handlers::auth::logout))
        .route("/auth/me", get(handlers::auth::auth_me))
        .route("/auth/sessions", get(handlers::auth::sessions))
        .route(
            "/auth/sessions/{id}",
            delete(handlers::auth::revoke_session),
        )
        .route("/me", get(handlers::auth::me_with_memberships))
        // Public QR Table Ordering API
        .route(
            "/public/tables/{token}",
            get(handlers::tables_orders::public_table_show),
        )
        .route(
            "/public/tables/{token}/menu",
            get(handlers::tables_orders::public_table_menu),
        )
        .route(
            "/public/tables/{token}/orders",
            post(handlers::tables_orders::public_table_submit_order),
        )
        .route(
            "/public/tables/{token}/orders/{tracking_token}",
            get(handlers::tables_orders::public_table_order_status),
        )
        .route(
            "/public/tables/{token}/orders/{tracking_token}/confirm-qris",
            post(handlers::tables_orders::public_table_confirm_qris),
        )
        // Business / Tenants & Outlets & Shifts
        .route(
            "/tenants",
            get(handlers::tenants::list_tenants).post(handlers::tenants::create_tenant),
        )
        .route(
            "/tenants/{id}",
            get(handlers::tenants::show_tenant).patch(handlers::tenants::update_tenant),
        )
        .route(
            "/outlets",
            get(handlers::tenants::list_outlets).post(handlers::tenants::create_outlet),
        )
        .route(
            "/outlets/{outlet_id}",
            get(handlers::tenants::show_outlet).patch(handlers::tenants::update_outlet),
        )
        .route(
            "/outlets/{outlet_id}/shifts",
            get(handlers::shifts::list_shifts),
        )
        .route(
            "/outlets/{outlet_id}/shifts/open",
            post(handlers::shifts::open_shift),
        )
        .route(
            "/outlets/{outlet_id}/shifts/current",
            get(handlers::shifts::current_shift),
        )
        .route(
            "/shifts/{shift_id}/summary",
            get(handlers::shifts::shift_summary),
        )
        .route(
            "/shifts/{shift_id}/cash-in",
            post(handlers::shifts::cash_in),
        )
        .route(
            "/shifts/{shift_id}/cash-out",
            post(handlers::shifts::cash_out),
        )
        .route(
            "/shifts/{shift_id}/adjust",
            post(handlers::shifts::cash_adjust),
        )
        .route(
            "/shifts/{shift_id}/close",
            post(handlers::shifts::close_shift),
        )
        // Tenant context & verification routes
        .route(
            "/tenant/context",
            get(handlers::tenants::tenant_context_info),
        )
        .route(
            "/tenant/test-records",
            get(handlers::tenants::list_test_records).post(handlers::tenants::create_test_record),
        )
        .route(
            "/tenant/outlets/{outlet_id}/verify",
            get(handlers::tenants::verify_outlet_access),
        )
        .route(
            "/tenant/owner-only-action",
            post(handlers::tenants::owner_only_action),
        )
        .route(
            "/tenant/pos-sell-action",
            post(handlers::tenants::pos_sell_action),
        )
        .route(
            "/tenant/finance-action",
            post(handlers::tenants::finance_action),
        )
        // Employees, Divisions & Staff Access Management
        .route("/employees/roles", get(handlers::employees::list_roles))
        .route(
            "/employees/permissions-catalog",
            get(handlers::employees::permissions_catalog),
        )
        .route(
            "/divisions",
            get(handlers::employees::list_divisions).post(handlers::employees::create_division),
        )
        .route(
            "/divisions/{division_id}",
            patch(handlers::employees::update_division)
                .put(handlers::employees::update_division)
                .delete(handlers::employees::delete_division),
        )
        .route(
            "/employees",
            get(handlers::employees::list_employees).post(handlers::employees::create_employee),
        )
        .route(
            "/employees/{id}",
            get(handlers::employees::show_employee)
                .patch(handlers::employees::update_employee)
                .put(handlers::employees::update_employee)
                .delete(handlers::employees::delete_employee),
        )
        // Catalog & Pricing & Modifiers
        .route(
            "/categories",
            get(handlers::catalog::list_categories).post(handlers::catalog::create_category),
        )
        .route(
            "/categories/{id}",
            get(handlers::catalog::show_category).patch(handlers::catalog::update_category),
        )
        .route(
            "/products",
            get(handlers::catalog::list_products).post(handlers::catalog::create_product),
        )
        .route(
            "/products/{product_id}",
            get(handlers::catalog::show_product).patch(handlers::catalog::update_product),
        )
        .route(
            "/products/{product_id}/availability",
            patch(handlers::catalog::set_product_availability)
                .post(handlers::catalog::set_product_availability),
        )
        .route(
            "/products/{product_id}/variants",
            get(handlers::catalog::list_variants).post(handlers::catalog::create_variant),
        )
        .route(
            "/products/{product_id}/variants/{variant_id}",
            patch(handlers::catalog::update_variant),
        )
        .route(
            "/products/{product_id}/variants/{variant_id}/barcodes",
            post(handlers::catalog::add_barcode),
        )
        .route(
            "/products/{product_id}/variants/{variant_id}/barcodes/{barcode_id}",
            delete(handlers::catalog::remove_barcode),
        )
        .route(
            "/prices",
            get(handlers::catalog::list_prices).post(handlers::catalog::create_price),
        )
        .route("/prices/resolve", get(handlers::catalog::resolve_price))
        .route("/prices/{id}", patch(handlers::catalog::update_price))
        .route(
            "/modifier-groups",
            get(handlers::catalog::list_modifier_groups)
                .post(handlers::catalog::create_modifier_group),
        )
        .route(
            "/modifier-groups/{group_id}",
            patch(handlers::catalog::update_modifier_group),
        )
        .route(
            "/modifier-groups/{group_id}/modifiers",
            post(handlers::catalog::add_modifier),
        )
        .route(
            "/modifier-groups/{group_id}/modifiers/{modifier_id}",
            patch(handlers::catalog::update_modifier),
        )
        // Inventory & Stock Opname & Transfers
        .route(
            "/inventory/locations",
            get(handlers::inventory::list_locations).post(handlers::inventory::create_location),
        )
        .route(
            "/inventory/locations/{id}",
            get(handlers::inventory::show_location),
        )
        .route(
            "/inventory/items",
            get(handlers::inventory::list_items).post(handlers::inventory::create_item),
        )
        .route(
            "/inventory/items/{item_id}",
            get(handlers::inventory::show_item),
        )
        .route(
            "/inventory/items/{item_id}/movements",
            get(handlers::inventory::item_movements),
        )
        .route(
            "/inventory/items/{item_id}/threshold",
            patch(handlers::inventory::update_threshold),
        )
        .route(
            "/inventory/availability",
            get(handlers::inventory::availability),
        )
        .route(
            "/inventory/opening-balances",
            post(handlers::inventory::store_opening_balance),
        )
        .route(
            "/inventory/adjustments",
            post(handlers::inventory::store_adjustment),
        )
        .route(
            "/inventory/opnames",
            get(handlers::inventory::list_opnames).post(handlers::inventory::create_opname),
        )
        .route(
            "/inventory/opnames/{opname_id}",
            get(handlers::inventory::show_opname),
        )
        .route(
            "/inventory/opnames/{opname_id}/approve",
            post(handlers::inventory::approve_opname),
        )
        .route(
            "/inventory/transfers",
            get(handlers::inventory::list_transfers).post(handlers::inventory::create_transfer),
        )
        .route(
            "/inventory/transfers/{transfer_id}",
            get(handlers::inventory::show_transfer),
        )
        .route(
            "/inventory/transfers/{transfer_id}/dispatch",
            post(handlers::inventory::dispatch_transfer),
        )
        .route(
            "/inventory/transfers/{transfer_id}/receive",
            post(handlers::inventory::receive_transfer),
        )
        // Purchasing (Suppliers, Purchase Orders, Goods Receipt Notes)
        .route(
            "/purchasing/suppliers",
            get(handlers::purchasing::list_suppliers).post(handlers::purchasing::create_supplier),
        )
        .route(
            "/purchasing/suppliers/{id}",
            get(handlers::purchasing::show_supplier)
                .patch(handlers::purchasing::update_supplier)
                .put(handlers::purchasing::update_supplier),
        )
        .route(
            "/purchasing/smart-reorder",
            get(handlers::purchasing::smart_reorder),
        )
        .route(
            "/purchasing/orders",
            get(handlers::purchasing::list_orders).post(handlers::purchasing::create_order),
        )
        .route(
            "/purchasing/orders/{order_id}",
            get(handlers::purchasing::show_order),
        )
        .route(
            "/purchasing/orders/{order_id}/submit",
            post(handlers::purchasing::submit_order),
        )
        .route(
            "/purchasing/orders/{order_id}/approve",
            post(handlers::purchasing::approve_order),
        )
        .route(
            "/purchasing/orders/{order_id}/cancel",
            post(handlers::purchasing::cancel_order),
        )
        .route(
            "/purchasing/receipts",
            get(handlers::purchasing::list_receipts).post(handlers::purchasing::create_receipt),
        )
        .route(
            "/purchasing/receipts/{receipt_id}",
            get(handlers::purchasing::show_receipt),
        )
        .route(
            "/purchasing/receipts/{receipt_id}/post",
            post(handlers::purchasing::post_receipt),
        )
        .route(
            "/purchasing/receipts/{receipt_id}/cancel",
            post(handlers::purchasing::cancel_receipt),
        )
        // Recipes & Costing
        .route(
            "/recipes",
            get(handlers::recipes::list_recipes).post(handlers::recipes::create_recipe),
        )
        .route("/recipes/resolve", get(handlers::recipes::resolve_and_cost))
        .route(
            "/recipes/{recipe_id}",
            get(handlers::recipes::show_recipe).patch(handlers::recipes::update_recipe),
        )
        .route(
            "/recipes/{recipe_id}/cost",
            get(handlers::recipes::resolve_and_cost),
        )
        .route(
            "/recipes/{recipe_id}/versions",
            get(handlers::recipes::list_versions).post(handlers::recipes::create_version),
        )
        .route(
            "/recipes/{recipe_id}/versions/{version_id}",
            get(handlers::recipes::show_version),
        )
        .route(
            "/recipes/{recipe_id}/versions/{version_id}/components",
            put(handlers::recipes::set_components),
        )
        .route(
            "/recipes/{recipe_id}/versions/{version_id}/publish",
            post(handlers::recipes::publish_version),
        )
        .route(
            "/recipes/{recipe_id}/versions/{version_id}/archive",
            post(handlers::recipes::archive_version),
        )
        // POS / Sales & Offline Sync
        .route("/pos/catalog", get(handlers::pos::pos_catalog))
        .route(
            "/pos/sales",
            get(handlers::pos::list_sales).post(handlers::pos::create_sale),
        )
        .route(
            "/pos/sales/{sale_id}",
            get(handlers::pos::show_sale).put(handlers::pos::update_sale),
        )
        .route(
            "/pos/sales/{sale_id}/finalize",
            post(handlers::pos::finalize_sale),
        )
        .route(
            "/pos/sales/{sale_id}/apply-voucher",
            post(handlers::pos::apply_voucher),
        )
        .route(
            "/pos/sales/{sale_id}/voucher",
            delete(handlers::pos::remove_voucher),
        )
        .route(
            "/pos/sales/{sale_id}/remove-voucher",
            post(handlers::pos::remove_voucher),
        )
        .route(
            "/pos/sales/{sale_id}/cancel",
            post(handlers::pos::cancel_sale),
        )
        .route(
            "/pos/sales/{sale_id}/receipt",
            get(handlers::pos::show_receipt),
        )
        .route(
            "/pos/sales/{sale_id}/receipt/reprint",
            post(handlers::pos::reprint_receipt),
        )
        .route(
            "/pos/sales/{sale_id}/payments",
            get(handlers::payments::sale_payments),
        )
        .route("/sync", post(handlers::pos::sync_offline_batch))
        // Customers & CRM
        .route(
            "/customers",
            get(handlers::customers_loyalty::list_customers)
                .post(handlers::customers_loyalty::create_customer),
        )
        .route(
            "/customers/{customer_id}",
            get(handlers::customers_loyalty::show_customer)
                .put(handlers::customers_loyalty::update_customer)
                .patch(handlers::customers_loyalty::update_customer),
        )
        .route(
            "/customers/{customer_id}/history",
            get(handlers::customers_loyalty::customer_history),
        )
        .route(
            "/customers/{customer_id}/summary",
            get(handlers::customers_loyalty::customer_summary),
        )
        // Payments, Refunds, Webhooks & Reconciliation
        .route(
            "/payments",
            get(handlers::payments::list_payments).post(handlers::payments::create_payment),
        )
        .route(
            "/payments/webhooks/{provider}",
            post(handlers::payments::handle_webhook),
        )
        .route(
            "/payments/{payment_id}",
            get(handlers::payments::show_payment),
        )
        .route(
            "/payments/{payment_id}/process",
            post(handlers::payments::process_payment),
        )
        .route(
            "/payments/{payment_id}/sync",
            post(handlers::payments::sync_payment_status),
        )
        .route(
            "/payments/{payment_id}/sync-status",
            post(handlers::payments::sync_payment_status),
        )
        .route(
            "/sales/{sale_id}/payments",
            get(handlers::payments::sale_payments),
        )
        .route(
            "/payments/{payment_id}/cancel",
            post(handlers::payments::cancel_payment),
        )
        .route(
            "/payments/{payment_id}/refunds",
            post(handlers::payments::refund_payment),
        )
        .route(
            "/payment-reconciliation",
            get(handlers::payments::list_reconciliations),
        )
        .route(
            "/payment-reconciliation/summary",
            get(handlers::payments::reconciliation_summary),
        )
        .route(
            "/payment-reconciliation/reconcile",
            post(handlers::payments::reconcile_payment),
        )
        .route(
            "/payment-reconciliation/import",
            post(handlers::payments::import_reconciliation_batch),
        )
        .route(
            "/payment-reconciliation/{rec_id}",
            get(handlers::payments::show_reconciliation),
        )
        .route(
            "/payment-reconciliation/{rec_id}/resolve",
            post(handlers::payments::resolve_discrepancy),
        )
        // Finance, Accounting, Expenses, Reports & Native Exports (CSV + PDF)
        .route("/finance/accounts", get(handlers::finance::list_accounts))
        .route(
            "/finance/expenses",
            get(handlers::finance::list_expenses).post(handlers::finance::create_expense),
        )
        .route(
            "/finance/expenses/{expense_id}",
            get(handlers::finance::show_expense),
        )
        .route(
            "/finance/expenses/{expense_id}/post",
            post(handlers::finance::post_expense),
        )
        .route(
            "/finance/expenses/{expense_id}/reverse",
            post(handlers::finance::reverse_expense),
        )
        .route(
            "/finance/profit-loss",
            get(handlers::finance::profit_and_loss),
        )
        .route(
            "/finance/profit-loss/export",
            get(handlers::finance::export_profit_and_loss),
        )
        .route("/finance/cash-flow", get(handlers::finance::cash_flow))
        .route(
            "/finance/cash-flow/export",
            get(handlers::finance::export_cash_flow),
        )
        .route(
            "/finance/balance-sheet",
            get(handlers::finance::balance_sheet),
        )
        .route(
            "/finance/balance-sheet/export",
            get(handlers::finance::export_balance_sheet),
        )
        .route(
            "/finance/trial-balance",
            get(handlers::finance::trial_balance),
        )
        .route(
            "/finance/trial-balance/export",
            get(handlers::finance::export_trial_balance),
        )
        .route(
            "/finance/account-ledger",
            get(handlers::finance::account_ledger),
        )
        .route(
            "/finance/account-ledger/export",
            get(handlers::finance::export_account_ledger),
        )
        .route(
            "/finance/clearing-summary",
            get(handlers::finance::clearing_summary),
        )
        .route(
            "/finance/clearing-summary/export",
            get(handlers::finance::export_clearing_summary),
        )
        .route(
            "/finance/journal-entries",
            get(handlers::finance::list_journal_entries),
        )
        .route(
            "/finance/journal-entries/export",
            get(handlers::finance::export_journal_entries),
        )
        .route(
            "/finance/reports/profit-and-loss",
            get(handlers::finance::profit_and_loss),
        )
        .route(
            "/finance/reports/profit-and-loss/export",
            get(handlers::finance::export_profit_and_loss),
        )
        .route(
            "/finance/reports/cash-flow",
            get(handlers::finance::cash_flow),
        )
        .route(
            "/finance/reports/cash-flow/export",
            get(handlers::finance::export_cash_flow),
        )
        .route(
            "/finance/reports/balance-sheet",
            get(handlers::finance::balance_sheet),
        )
        .route(
            "/finance/reports/balance-sheet/export",
            get(handlers::finance::export_balance_sheet),
        )
        .route(
            "/finance/reports/trial-balance",
            get(handlers::finance::trial_balance),
        )
        .route(
            "/finance/reports/trial-balance/export",
            get(handlers::finance::export_trial_balance),
        )
        .route(
            "/finance/reports/account-ledger",
            get(handlers::finance::account_ledger),
        )
        .route(
            "/finance/reports/account-ledger/export",
            get(handlers::finance::export_account_ledger),
        )
        .route(
            "/finance/reports/clearing-summary",
            get(handlers::finance::clearing_summary),
        )
        .route(
            "/finance/reports/clearing-summary/export",
            get(handlers::finance::export_clearing_summary),
        )
        .route(
            "/finance/reports/journal-entries/export",
            get(handlers::finance::export_journal_entries),
        )
        .route(
            "/finance/reports/{report}/export",
            get(handlers::finance::export_generic_report),
        )
        // Notifications & Alerts
        .route(
            "/notifications",
            get(handlers::dashboard_ai::list_notifications),
        )
        .route(
            "/notifications/unread-count",
            get(handlers::dashboard_ai::unread_count),
        )
        .route(
            "/notifications/read-all",
            post(handlers::dashboard_ai::mark_all_read),
        )
        .route(
            "/notifications/{id}/read",
            post(handlers::dashboard_ai::mark_read),
        )
        // Dashboard & AI Copilot
        .route("/dashboard", get(handlers::dashboard_ai::dashboard_index))
        .route(
            "/ai/copilot",
            post(handlers::dashboard_ai::ai_copilot_query),
        )
        // Tables, Bookings, Orders & Table Sessions
        .route(
            "/tables/floor-plan",
            get(handlers::tables_orders::get_floor_plan)
                .post(handlers::tables_orders::save_floor_plan),
        )
        .route(
            "/tables",
            get(handlers::tables_orders::list_tables).post(handlers::tables_orders::create_table),
        )
        .route(
            "/tables/{table_id}",
            get(handlers::tables_orders::show_table).patch(handlers::tables_orders::update_table),
        )
        .route(
            "/tables/{table_id}/rotate-qr",
            post(handlers::tables_orders::rotate_qr),
        )
        .route(
            "/tables/{table_id}/revoke-qr",
            post(handlers::tables_orders::revoke_qr),
        )
        .route(
            "/tables/{table_id}/check-in",
            post(handlers::tables_orders::check_in_table),
        )
        .route(
            "/tables/{table_id}/release",
            post(handlers::tables_orders::release_table),
        )
        .route(
            "/bookings",
            get(handlers::tables_orders::list_bookings)
                .post(handlers::tables_orders::create_booking),
        )
        .route(
            "/bookings/{booking_id}",
            get(handlers::tables_orders::show_booking)
                .patch(handlers::tables_orders::update_booking),
        )
        .route(
            "/bookings/{booking_id}/check-in",
            post(handlers::tables_orders::check_in_booking),
        )
        .route(
            "/bookings/{booking_id}/cancel",
            post(handlers::tables_orders::cancel_booking),
        )
        .route("/orders", get(handlers::tables_orders::list_orders))
        .route(
            "/orders/pickup/{code}",
            get(handlers::tables_orders::lookup_pickup_order),
        )
        .route(
            "/orders/convert-to-sale",
            post(handlers::tables_orders::convert_order_to_sale),
        )
        .route(
            "/orders/{order_id}",
            get(handlers::tables_orders::show_order),
        )
        .route(
            "/orders/{order_id}/complete-pickup",
            post(handlers::tables_orders::complete_pickup_order),
        )
        .route(
            "/orders/{order_id}/status",
            patch(handlers::tables_orders::update_order_status),
        )
        .route(
            "/table-sessions",
            get(handlers::tables_orders::list_table_sessions)
                .post(handlers::tables_orders::create_table_session),
        )
        .route(
            "/table-sessions/{id}/checkout",
            post(handlers::tables_orders::checkout_table_session),
        )
        // Loyalty Program & Points
        .route(
            "/loyalty/program",
            get(handlers::customers_loyalty::show_program)
                .post(handlers::customers_loyalty::update_program)
                .put(handlers::customers_loyalty::update_program),
        )
        .route(
            "/loyalty/tiers",
            get(handlers::customers_loyalty::list_tiers)
                .post(handlers::customers_loyalty::create_tier),
        )
        .route(
            "/loyalty/tiers/{id}",
            put(handlers::customers_loyalty::update_tier),
        )
        .route(
            "/loyalty/rewards",
            get(handlers::customers_loyalty::list_rewards)
                .post(handlers::customers_loyalty::create_reward),
        )
        .route(
            "/loyalty/rewards/{id}",
            put(handlers::customers_loyalty::update_reward),
        )
        .route(
            "/loyalty/customers/{customer_id}/account",
            get(handlers::customers_loyalty::show_customer_account),
        )
        .route(
            "/loyalty/customers/{customer_id}/ledger",
            get(handlers::customers_loyalty::list_customer_ledger),
        )
        .route(
            "/loyalty/customers/{customer_id}/adjust",
            post(handlers::customers_loyalty::adjust_customer_points),
        )
        .route(
            "/loyalty/customers/{customer_id}/redeem",
            post(handlers::customers_loyalty::redeem_reward),
        )
        .route(
            "/loyalty/customers/{customer_id}/vouchers",
            get(handlers::customers_loyalty::list_customer_vouchers),
        )
        .route(
            "/loyalty/vouchers/validate",
            post(handlers::customers_loyalty::validate_voucher),
        )
        .route(
            "/loyalty/reconcile/{id}",
            get(handlers::customers_loyalty::reconcile_account),
        )
        // Platform Superadmin Administration
        .route(
            "/platform/payment-providers",
            get(handlers::platform::list_payment_providers),
        )
        .route(
            "/platform/payment-providers/{provider}",
            get(handlers::platform::show_payment_provider),
        )
        .route(
            "/platform/payment-providers/{provider}/enable",
            post(handlers::platform::enable_payment_provider),
        )
        .route(
            "/platform/payment-providers/{provider}/disable",
            post(handlers::platform::disable_payment_provider),
        )
        .route(
            "/platform/tenants/{tenant_id}/payment-connections",
            get(handlers::platform::list_tenant_payment_connections),
        )
        .route(
            "/platform/tenants/{tenant_id}/payment-connections/{provider}",
            put(handlers::platform::upsert_tenant_payment_connection),
        )
        .route(
            "/platform/tenants/{tenant_id}/payment-connections/{provider}/verify",
            post(handlers::platform::verify_tenant_payment_connection),
        )
        .route("/platform/tenants", get(handlers::platform::list_tenants))
        .route(
            "/platform/subscription-plans",
            get(handlers::platform::list_subscription_plans)
                .post(handlers::platform::create_subscription_plan),
        )
        .route(
            "/platform/subscription-plans/{id}",
            patch(handlers::platform::update_subscription_plan),
        )
        .route(
            "/platform/subscriptions",
            get(handlers::platform::list_platform_subscriptions),
        )
        .route(
            "/platform/tenants/{tenant_id}/subscription/assign",
            post(handlers::platform::assign_plan),
        )
        .route(
            "/platform/qris-settings",
            get(handlers::platform::get_qris_settings)
                .put(handlers::platform::update_qris_settings),
        )
        .route(
            "/platform/subscription-upgrades",
            get(handlers::platform::list_platform_subscription_upgrades),
        )
        .route(
            "/platform/subscription-upgrades/{id}/verify",
            post(handlers::platform::verify_platform_subscription_upgrade),
        )
        .route(
            "/platform/queues",
            get(handlers::platform::list_platform_queues),
        )
        .route(
            "/platform/merchant-verifications",
            get(handlers::platform::list_merchant_verifications),
        )
        .route(
            "/platform/merchant-verifications/{id}",
            get(handlers::platform::show_merchant_verification_detail),
        )
        .route(
            "/platform/merchant-verifications/{id}/review",
            post(handlers::platform::review_merchant_verification),
        )
        // Tenant Subscription Self-Service & QRIS Dinamis Upgrades
        .route(
            "/subscription",
            get(handlers::platform::tenant_subscription_show),
        )
        .route(
            "/subscription/plans",
            get(handlers::platform::tenant_list_subscription_plans),
        )
        .route(
            "/subscription/upgrades",
            get(handlers::platform::tenant_list_subscription_upgrades)
                .post(handlers::platform::tenant_create_subscription_upgrade),
        )
        .route(
            "/subscription/upgrades/{id}/confirm",
            post(handlers::platform::tenant_confirm_subscription_upgrade),
        )
        .route(
            "/subscription/usage",
            get(handlers::platform::tenant_subscription_usage),
        )
        .route(
            "/subscription/entitlements",
            get(handlers::platform::tenant_subscription_entitlements),
        )
        .route(
            "/subscription/cancel",
            post(handlers::platform::tenant_subscription_cancel),
        )
        // WhatsApp Integration & Webhooks
        .route(
            "/whatsapp/connection",
            get(handlers::platform::whatsapp_show_connection)
                .post(handlers::platform::whatsapp_update_connection)
                .put(handlers::platform::whatsapp_update_connection),
        )
        .route(
            "/whatsapp/connection/verify",
            post(handlers::platform::whatsapp_verify_connection),
        )
        .route(
            "/whatsapp/connection/test",
            post(handlers::platform::whatsapp_record_outbound),
        )
        .route(
            "/whatsapp/messages",
            get(handlers::platform::whatsapp_list_messages),
        )
        .route(
            "/whatsapp/messages/{msg_id}",
            get(handlers::platform::whatsapp_show_message),
        )
        .route(
            "/whatsapp/messages/{msg_id}/resend",
            post(handlers::platform::whatsapp_record_outbound),
        )
        .route(
            "/whatsapp/preferences",
            get(handlers::platform::whatsapp_get_preferences)
                .post(handlers::platform::whatsapp_update_preferences)
                .put(handlers::platform::whatsapp_update_preferences),
        )
        .route("/whatsapp/query", post(handlers::platform::whatsapp_query))
        .route(
            "/whatsapp/daily-summary",
            post(handlers::platform::whatsapp_record_outbound),
        )
        .route(
            "/whatsapp/order/{order_id}/confirmation",
            post(handlers::platform::whatsapp_record_outbound),
        )
        .route(
            "/whatsapp/booking/{booking_id}/confirmation",
            post(handlers::platform::whatsapp_record_outbound),
        )
        .route(
            "/whatsapp/booking/{booking_id}/reminder",
            post(handlers::platform::whatsapp_record_outbound),
        )
        .route(
            "/whatsapp/promotions/send",
            post(handlers::platform::whatsapp_record_outbound),
        )
        .route(
            "/whatsapp/receipt/{sale_id}/send",
            post(handlers::platform::whatsapp_record_outbound),
        )
        .route(
            "/webhooks/whatsapp/{provider}",
            get(handlers::platform::whatsapp_verify_webhook)
                .post(handlers::platform::whatsapp_handle_webhook),
        )
        .route(
            "/webhooks/whatsapp/{tenant_id}/{provider}",
            get(handlers::platform::whatsapp_verify_webhook)
                .post(handlers::platform::whatsapp_handle_webhook),
        )
        .layer(middleware::from_fn_with_state(
            state.clone(),
            idempotency::idempotency_middleware,
        ));

    Router::new()
        .route("/", get(handlers::health::root_status))
        .route(
            "/order/{token}",
            get(handlers::tables_orders::public_order_html_page),
        )
        .nest("/api/v1", api_v1)
        .fallback(not_found_handler)
        .layer(middleware::from_fn(security::security_headers_middleware))
        .layer(DefaultBodyLimit::max(16 * 1024 * 1024))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::postgres::PgPoolOptions;

    #[tokio::test]
    async fn build_router_registers_all_routes_without_conflict() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://postgres:postgres@127.0.0.1:5432/sewaroeng")
            .expect("lazy pool");
        let config = AppConfig {
            host: "127.0.0.1".to_string(),
            port: 8090,
            database_url: "postgres://postgres:postgres@127.0.0.1:5432/sewaroeng".to_string(),
            db_max_connections: 2,
            cors_allowed_origins: vec!["https://sewaroeng.neuracakrawira.asia".to_string()],
            qris_service_url: "http://127.0.0.1:8091".to_string(),
            email_webhook_url: None,
            email_api_key: None,
            email_from: "SeWaroeng <noreply@sewaroeng.id>".to_string(),
            pii_encryption_key: "test-uupdp-key-for-router-build-only".to_string(),
            public_order_qris_enabled: false,
        };
        let state = AppState::new(pool, config);
        let _router = build_router(state);
    }
}
