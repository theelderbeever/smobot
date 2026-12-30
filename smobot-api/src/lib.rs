//! The `smobot` HTTP API.

mod config;
mod error;
pub mod extract;
pub mod middleware;
mod routes;
mod state;

use std::{io, net::SocketAddr};

use axum::Router;
pub use config::{ApiConfig, CorsConfig};
pub use error::ApiError;
pub use state::AppState;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tower_http::{
    compression::CompressionLayer,
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
};

/// The full application: routes plus the shared middleware stack.
pub fn router(state: AppState) -> Router {
    let cors = state.config.cors.layer();
    let app = routes::router(&state).with_state(state);
    app.layer(CompressionLayer::new())
        .layer(cors)
        .layer(tower_http::trace::TraceLayer::new_for_http())
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
}

/// Binds `state.config.bind` and serves in a background task until `shutdown` is cancelled.
///
/// Returns once the listener is bound, so callers (and tests binding `127.0.0.1:0`) can read
/// [`Server::local_addr`] before sending requests.
pub async fn serve(state: AppState, shutdown: CancellationToken) -> io::Result<Server> {
    let listener = tokio::net::TcpListener::bind(state.config.bind).await?;
    let local_addr = listener.local_addr()?;
    tracing::info!(address = %local_addr, "API listening");
    let tasks = state.tasks.clone();
    let app = router(state);
    let task = tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(shutdown.cancelled_owned())
            .await?;
        // Background work handlers spawned on `AppState::tasks` finishes before we return.
        tasks.close();
        tasks.wait().await;
        Ok(())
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

    /// Waits for shutdown to finish: in-flight requests, then tasks on [`AppState::tasks`].
    pub async fn wait(self) -> io::Result<()> {
        self.task.await.map_err(io::Error::other)?
    }
}
