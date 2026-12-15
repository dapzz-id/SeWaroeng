use crate::{error::AppError, AppState};
use axum::{
    body::{to_bytes, Body},
    extract::State,
    http::{HeaderName, HeaderValue, Request, StatusCode},
    response::Response,
};

/// Hybrid Rust + Laravel bridge:
/// Forwards any route not handled natively by Rust `backend-v2` to Laravel (`LARAVEL_UPSTREAM_URL`).
pub async fn proxy_to_laravel(
    State(state): State<AppState>,
    req: Request<Body>,
) -> Result<Response, AppError> {
    let Some(ref base_url) = state.config.laravel_upstream_url else {
        return Err(AppError::not_found(
            "Endpoint not found in Rust backend-v2 and LARAVEL_UPSTREAM_URL is not configured.",
            "ROUTE_NOT_FOUND",
        ));
    };

    let (parts, body) = req.into_parts();
    let path_and_query = parts
        .uri
        .path_and_query()
        .map(|pq| pq.as_str())
        .unwrap_or("/");

    let target_url = format!("{base_url}{path_and_query}");
    let body_bytes = to_bytes(body, 16 * 1024 * 1024)
        .await
        .map_err(|e| AppError::BadGateway(format!("Failed reading request body: {e}")))?;

    let mut upstream_req = state.http_client.request(parts.method.clone(), &target_url);

    for (name, value) in &parts.headers {
        let lower = name.as_str().to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "host" | "connection" | "content-length" | "transfer-encoding"
        ) {
            continue;
        }
        if let Ok(v) = value.to_str() {
            upstream_req = upstream_req.header(name.as_str(), v);
        }
    }

    let upstream_resp = upstream_req
        .body(body_bytes)
        .send()
        .await
        .map_err(|e| AppError::BadGateway(format!("Laravel upstream request failed: {e}")))?;

    let status = StatusCode::from_u16(upstream_resp.status().as_u16())
        .unwrap_or(StatusCode::BAD_GATEWAY);

    let upstream_headers = upstream_resp.headers().clone();
    let resp_bytes = upstream_resp
        .bytes()
        .await
        .map_err(|e| AppError::BadGateway(format!("Failed reading upstream response: {e}")))?;

    let mut builder = Response::builder().status(status);
    if let Some(headers_mut) = builder.headers_mut() {
        for (name, value) in &upstream_headers {
            let lower = name.as_str().to_ascii_lowercase();
            if matches!(
                lower.as_str(),
                "connection" | "content-length" | "transfer-encoding"
            ) {
                continue;
            }
            if let (Ok(hn), Ok(hv)) = (
                HeaderName::from_bytes(name.as_str().as_bytes()),
                HeaderValue::from_bytes(value.as_bytes()),
            ) {
                headers_mut.insert(hn, hv);
            }
        }
    }

    builder
        .body(Body::from(resp_bytes))
        .map_err(|e| AppError::Internal(format!("Failed building proxy response: {e}")))
}
