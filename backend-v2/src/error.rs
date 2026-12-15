use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use thiserror::Error;

#[derive(Debug, Serialize)]
struct ErrorBody {
    message: String,
    errors: Value,
    code: String,
}

#[derive(Debug, Error)]
pub enum AppError {
    #[error("{message}")]
    Unauthorized { message: String, code: &'static str },

    #[error("{message}")]
    Forbidden { message: String, code: &'static str },

    #[error("{message}")]
    NotFound { message: String, code: &'static str },

    #[error("Validation failed")]
    Validation {
        message: String,
        errors: BTreeMap<String, Vec<String>>,
    },

    #[error("Rate limit exceeded")]
    RateLimited { retry_after_seconds: u64 },

    #[error("{message}")]
    Conflict { message: String, code: &'static str },

    #[error("{message}")]
    BadRequest { message: String, code: &'static str },

    #[error("Upstream proxy error")]
    BadGateway(String),

    #[error("Database error")]
    Database(#[from] sqlx::Error),

    #[error("Internal server error")]
    Internal(String),
}

impl AppError {
    pub fn unauthorized(message: impl Into<String>, code: &'static str) -> Self {
        Self::Unauthorized {
            message: message.into(),
            code,
        }
    }

    pub fn forbidden(message: impl Into<String>, code: &'static str) -> Self {
        Self::Forbidden {
            message: message.into(),
            code,
        }
    }

    pub fn not_found(message: impl Into<String>, code: &'static str) -> Self {
        Self::NotFound {
            message: message.into(),
            code,
        }
    }

    pub fn bad_request(message: impl Into<String>, code: &'static str) -> Self {
        Self::BadRequest {
            message: message.into(),
            code,
        }
    }

    pub fn conflict(message: impl Into<String>, code: &'static str) -> Self {
        Self::Conflict {
            message: message.into(),
            code,
        }
    }

    pub fn validation_field(field: &str, message: impl Into<String>) -> Self {
        let msg = message.into();
        let mut errors = BTreeMap::new();
        errors.insert(field.to_string(), vec![msg.clone()]);
        Self::Validation {
            message: msg,
            errors,
        }
    }

    pub fn validation_map(errors: BTreeMap<String, Vec<String>>) -> Self {
        let first_msg = errors
            .values()
            .next()
            .and_then(|v| v.first())
            .cloned()
            .unwrap_or_else(|| "The given data was invalid.".to_string());
        Self::Validation {
            message: first_msg,
            errors,
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            AppError::Unauthorized { message, code } => (
                StatusCode::UNAUTHORIZED,
                Json(ErrorBody {
                    message,
                    errors: json!({}),
                    code: code.to_string(),
                }),
            )
                .into_response(),
            AppError::Forbidden { message, code } => (
                StatusCode::FORBIDDEN,
                Json(ErrorBody {
                    message,
                    errors: json!({}),
                    code: code.to_string(),
                }),
            )
                .into_response(),
            AppError::NotFound { message, code } => (
                StatusCode::NOT_FOUND,
                Json(ErrorBody {
                    message,
                    errors: json!({}),
                    code: code.to_string(),
                }),
            )
                .into_response(),
            AppError::Validation { message, errors } => (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(ErrorBody {
                    message,
                    errors: serde_json::to_value(errors).unwrap_or_else(|_| json!({})),
                    code: "VALIDATION_ERROR".to_string(),
                }),
            )
                .into_response(),
            AppError::RateLimited {
                retry_after_seconds,
            } => (
                StatusCode::TOO_MANY_REQUESTS,
                Json(ErrorBody {
                    message: format!(
                        "Too many login attempts. Please try again in {} seconds.",
                        retry_after_seconds
                    ),
                    errors: json!({}),
                    code: "RATE_LIMIT_EXCEEDED".to_string(),
                }),
            )
                .into_response(),
            AppError::Conflict { message, code } => (
                StatusCode::CONFLICT,
                Json(ErrorBody {
                    message,
                    errors: json!({}),
                    code: code.to_string(),
                }),
            )
                .into_response(),
            AppError::BadRequest { message, code } => (
                StatusCode::BAD_REQUEST,
                Json(ErrorBody {
                    message,
                    errors: json!({}),
                    code: code.to_string(),
                }),
            )
                .into_response(),
            AppError::BadGateway(detail) => {
                tracing::error!(error = %detail, "Upstream Laravel proxy failure");
                (
                    StatusCode::BAD_GATEWAY,
                    Json(ErrorBody {
                        message: "Upstream service is unavailable.".to_string(),
                        errors: json!({}),
                        code: "UPSTREAM_UNAVAILABLE".to_string(),
                    }),
                )
                    .into_response()
            }
            AppError::Database(err) => {
                // OWASP: never leak raw PostgreSQL messages or SQL to clients.
                tracing::error!(error = ?err, "PostgreSQL query failure");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ErrorBody {
                        message: "A database error occurred.".to_string(),
                        errors: json!({}),
                        code: "DATABASE_ERROR".to_string(),
                    }),
                )
                    .into_response()
            }
            AppError::Internal(detail) => {
                tracing::error!(error = %detail, "Internal server error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ErrorBody {
                        message: "An unexpected server error occurred.".to_string(),
                        errors: json!({}),
                        code: "INTERNAL_ERROR".to_string(),
                    }),
                )
                    .into_response()
            }
        }
    }
}
