use crate::{response::ApiResponse, AppState};
use axum::{
    extract::State,
    http::StatusCode,
    response::Response,
};
use chrono::Utc;
use serde_json::json;

pub async fn root_status() -> Response {
    ApiResponse::ok(
        json!({
            "service": "SeWaroeng",
            "engine": "rust-axum-v2-standalone",
            "status": "running",
        }),
        Some("SeWaroeng Rust API v2 is online."),
    )
}

pub async fn health_check(State(state): State<AppState>) -> Response {
    let db_ok = sqlx::query("SELECT 1")
        .execute(&state.pool)
        .await
        .is_ok();

    let status_code = if db_ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };

    ApiResponse::success(
        json!({
            "status": if db_ok { "ok" } else { "degraded" },
            "engine": "rust-axum-v2-standalone",
            "database": if db_ok { "ok" } else { "unavailable" },
            "timestamp": Utc::now().to_rfc3339(),
        }),
        None,
        status_code,
    )
}
