use std::{net::SocketAddr, str::FromStr};

use axum::http::{HeaderName, HeaderValue, Method};
use schemars::JsonSchema;
use serde::Deserialize;
use smobot_core::settings::NonZeroDuration;
use tower_http::cors::{AllowOrigin, CorsLayer};

/// The `[api]` table.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct ApiConfig {
    pub bind: SocketAddr,
    /// Requests running longer than this get `408`.
    pub request_timeout: NonZeroDuration,
    #[serde(default)]
    pub cors: CorsConfig,
}

/// Cross-origin access. Empty `allowed_origins` allows none. The method and header defaults
/// cover the routes the template ships with (JSON bodies, `Authorization`, `DELETE`).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct CorsConfig {
    /// Exact origins, e.g. `https://app.example.com`.
    #[serde(default)]
    pub allowed_origins: Vec<String>,
    /// Methods a cross-origin request may use.
    #[serde(default = "default_allowed_methods")]
    pub allowed_methods: Vec<String>,
    /// Request headers a cross-origin request may send.
    #[serde(default = "default_allowed_headers")]
    pub allowed_headers: Vec<String>,
}

impl Default for CorsConfig {
    fn default() -> Self {
        Self {
            allowed_origins: Vec::new(),
            allowed_methods: default_allowed_methods(),
            allowed_headers: default_allowed_headers(),
        }
    }
}

fn default_allowed_methods() -> Vec<String> {
    ["GET", "POST", "PUT", "PATCH", "DELETE"]
        .map(str::to_owned)
        .to_vec()
}

fn default_allowed_headers() -> Vec<String> {
    ["authorization", "content-type"]
        .map(str::to_owned)
        .to_vec()
}

impl CorsConfig {
    pub fn layer(&self) -> CorsLayer {
        CorsLayer::new()
            .allow_origin(AllowOrigin::list(parse_all::<HeaderValue>(
                "origin",
                &self.allowed_origins,
            )))
            .allow_methods(parse_all::<Method>("method", &self.allowed_methods))
            .allow_headers(parse_all::<HeaderName>("header", &self.allowed_headers))
            // Lets browser code read the request id for support tickets and log searches.
            .expose_headers([HeaderName::from_static("x-request-id")])
    }
}

/// Parses each value, logging and skipping the invalid ones.
fn parse_all<T: FromStr>(kind: &str, values: &[String]) -> Vec<T> {
    values
        .iter()
        .filter_map(|value| match value.parse() {
            Ok(parsed) => Some(parsed),
            Err(_) => {
                tracing::warn!(kind, value, "ignoring invalid CORS value");
                None
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use axum::{
        Router,
        body::Body,
        http::{Request, StatusCode, header},
        routing::post,
    };
    use tower::ServiceExt;

    use super::*;

    #[tokio::test]
    async fn preflight_allows_authenticated_json() {
        let config = CorsConfig {
            allowed_origins: vec!["https://app.example.com".to_owned()],
            ..CorsConfig::default()
        };
        let app = Router::new()
            .route("/x", post(|| async {}))
            .layer(config.layer());
        let response = app
            .oneshot(
                Request::options("/x")
                    .header(header::ORIGIN, "https://app.example.com")
                    .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                    .header(
                        header::ACCESS_CONTROL_REQUEST_HEADERS,
                        "authorization,content-type",
                    )
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let headers = response.headers();
        assert_eq!(
            headers[header::ACCESS_CONTROL_ALLOW_ORIGIN],
            "https://app.example.com"
        );
        let methods = headers[header::ACCESS_CONTROL_ALLOW_METHODS]
            .to_str()
            .unwrap();
        assert!(methods.contains("POST") && methods.contains("DELETE"));
        let allowed = headers[header::ACCESS_CONTROL_ALLOW_HEADERS]
            .to_str()
            .unwrap();
        assert!(allowed.contains("authorization") && allowed.contains("content-type"));
    }
}
