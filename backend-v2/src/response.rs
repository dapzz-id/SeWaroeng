use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Debug, Serialize)]
pub struct ApiEnvelope<T: Serialize> {
    pub data: T,
    pub meta: Value,
    pub message: Option<String>,
}

pub struct ApiResponse;

impl ApiResponse {
    pub fn success<T: Serialize>(
        data: T,
        message: Option<&str>,
        status: StatusCode,
    ) -> Response {
        let body = ApiEnvelope {
            data,
            meta: json!({}),
            message: message.map(str::to_string),
        };
        (status, Json(body)).into_response()
    }

    pub fn ok<T: Serialize>(data: T, message: Option<&str>) -> Response {
        Self::success(data, message, StatusCode::OK)
    }

    pub fn created<T: Serialize>(data: T, message: Option<&str>) -> Response {
        Self::success(data, message, StatusCode::CREATED)
    }

    pub fn success_with_meta<T: Serialize>(
        data: T,
        meta: Value,
        message: Option<&str>,
        status: StatusCode,
    ) -> Response {
        let body = ApiEnvelope {
            data,
            meta,
            message: message.map(str::to_string),
        };
        (status, Json(body)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;

    #[tokio::test]
    async fn envelope_matches_laravel_contract() {
        let resp = ApiResponse::ok(json!({"id": "123"}), Some("Loaded"));
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = to_bytes(resp.into_body(), 1024 * 64).await.unwrap();
        let parsed: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(parsed["data"]["id"], "123");
        assert!(parsed["meta"].is_object());
        assert_eq!(parsed["message"], "Loaded");
    }
}
