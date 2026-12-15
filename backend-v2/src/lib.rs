pub mod config;
pub mod db;
pub mod error;
pub mod handlers;
pub mod middleware_auth;
pub mod response;
pub mod security;

use crate::{config::AppConfig, security::LoginRateLimiter};
use axum::{
    extract::DefaultBodyLimit,
    http::{header, HeaderValue, Method},
    middleware,
    routing::{delete, get, patch, post},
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
        .route("/auth/sessions/{id}", delete(handlers::auth::revoke_session))
        .route("/me", get(handlers::auth::me_with_memberships))
        // Business / Tenants & Outlets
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
            "/outlets/{id}",
            get(handlers::tenants::show_outlet).patch(handlers::tenants::update_outlet),
        )
        // Platform Superadmin
        .route("/platform/tenants", get(handlers::platform::list_tenants))
        .route(
            "/platform/subscription-plans",
            get(handlers::platform::list_subscription_plans),
        )
        .route(
            "/platform/tenants/{tenant_id}/subscription/assign",
            post(handlers::platform::assign_plan),
        )
        // Catalog hot-path
        .route(
            "/categories",
            get(handlers::catalog::list_categories).post(handlers::catalog::create_category),
        )
        .route(
            "/categories/{id}",
            patch(handlers::catalog::update_category),
        )
        .route("/products", get(handlers::catalog::list_products))
        .route("/products/{id}", get(handlers::catalog::show_product))
        .route("/prices/resolve", get(handlers::catalog::resolve_price))
        // Inventory & Stock Opname (Inti & Eceran)
        .route(
            "/inventory/locations",
            get(handlers::inventory::list_locations).post(handlers::inventory::create_location),
        )
        .route("/inventory/items", get(handlers::inventory::list_items))
        .route(
            "/inventory/opnames",
            get(handlers::inventory::list_opnames).post(handlers::inventory::create_opname),
        )
        .route(
            "/inventory/opnames/{id}",
            get(handlers::inventory::show_opname),
        )
        .route(
            "/inventory/opnames/{id}/approve",
            post(handlers::inventory::approve_opname),
        );

    Router::new()
        .nest("/api/v1", api_v1)
        .fallback(handlers::proxy::proxy_to_laravel)
        .layer(middleware::from_fn(security::security_headers_middleware))
        .layer(DefaultBodyLimit::max(16 * 1024 * 1024))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
