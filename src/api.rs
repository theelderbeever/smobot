//! The HTTP API the Smobot posts to.

mod config;
mod datapoint;
mod error;
mod extract;
mod request_metrics;

use std::{io, net::SocketAddr};

use axum::{Router, http::StatusCode, middleware::from_fn, routing::get};
pub use config::ApiConfig;
pub use error::ApiError;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tower_http::{
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    timeout::TimeoutLayer,
    trace::TraceLayer,
};

/// The full application: routes plus the shared middleware stack.
pub fn router(config: &ApiConfig) -> Router {
    Router::new()
        .route("/healthz", get(|| async { "ready" }))
        // The `/api` paths are fixed by the Smobot firmware.
        .nest("/api", datapoint::router())
        // The timeout sits inside `track` so its `408` is recorded like any other response.
        .route_layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            config.request_timeout.get(),
        ))
        .route_layer(from_fn(request_metrics::track))
        .layer(TraceLayer::new_for_http())
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
}

/// Binds `config.bind` and serves in a background task until `shutdown` is cancelled.
///
/// Returns once the listener is bound, so callers (and tests binding `127.0.0.1:0`) can read
/// [`Server::local_addr`] before sending requests.
pub async fn serve(config: &ApiConfig, shutdown: CancellationToken) -> io::Result<Server> {
    let listener = tokio::net::TcpListener::bind(config.bind).await?;
    let local_addr = listener.local_addr()?;
    tracing::info!(address = %local_addr, "API listening");
    let app = router(config);
    let task = tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(shutdown.cancelled_owned())
            .await
    });
    Ok(Server { local_addr, task })
}

/// A running API server.
#[must_use = "dropping the server detaches it; call `wait`"]
pub struct Server {
    local_addr: SocketAddr,
    task: JoinHandle<io::Result<()>>,
}

impl Server {
    /// The bound address, with the real port when `bind` used port 0.
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// Waits for in-flight requests to finish after shutdown.
    pub async fn wait(self) -> io::Result<()> {
        self.task.await.map_err(io::Error::other)?
    }
}
