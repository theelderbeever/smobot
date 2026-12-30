//! Top-level router. Each module defines its own sub-router.
mod api;
mod healthz;

use axum::{Router, http::StatusCode, middleware::from_fn};
use tower_http::timeout::TimeoutLayer;

use crate::{AppState, middleware::metrics};

pub fn router(state: &AppState) -> Router<AppState> {
    let router = Router::new()
        .merge(healthz::router())
        .nest("/api", api::router());
    // The timeout sits inside `track` so its `408` is recorded like any other response. gRPC
    // answers its own timeouts with `DEADLINE_EXCEEDED` (see `grpc::router`).
    router
        .route_layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            state.config.request_timeout.get(),
        ))
        .route_layer(from_fn(metrics::track))
}
