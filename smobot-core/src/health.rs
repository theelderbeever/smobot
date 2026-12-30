//! Process readiness over HTTP: `GET /healthz` answers 200 when ready and 503 otherwise. No
//! dependency probes per request; the process flips the flag as it starts and drains.

use std::{
    io,
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use axum::{Router, extract::State, http::StatusCode, routing::get};
use schemars::JsonSchema;
use serde::Deserialize;
use tokio_util::{sync::CancellationToken, task::AbortOnDropHandle};

/// The `[health]` table of a command without its own HTTP server.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct HealthConfig {
    pub bind: SocketAddr,
}

/// Shared readiness flag, starting not ready.
#[derive(Debug, Clone, Default)]
pub struct Health(Arc<AtomicBool>);

impl Health {
    pub fn set_ready(&self, ready: bool) {
        self.0.store(ready, Ordering::Release);
    }

    pub fn is_ready(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    /// A router serving `/healthz` from this flag.
    pub fn router(&self) -> Router {
        Router::new()
            .route("/healthz", get(healthz))
            .with_state(self.clone())
    }
}

async fn healthz(State(health): State<Health>) -> (StatusCode, &'static str) {
    if health.is_ready() {
        (StatusCode::OK, "ready")
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "not ready")
    }
}

/// A running `/healthz` server. It reports not ready until [`Health::set_ready`] and keeps
/// serving (503) while the process drains, until [`HealthServer::shutdown`].
pub struct HealthServer {
    health: Health,
    local_addr: SocketAddr,
    stop: CancellationToken,
    task: AbortOnDropHandle<io::Result<()>>,
}

impl HealthServer {
    pub async fn bind(config: &HealthConfig) -> io::Result<Self> {
        let listener = tokio::net::TcpListener::bind(config.bind).await?;
        let local_addr = listener.local_addr()?;
        tracing::info!(address = %local_addr, "health server listening");
        let health = Health::default();
        let stop = CancellationToken::new();
        let app = health.router();
        let shutdown = stop.clone().cancelled_owned();
        let task = AbortOnDropHandle::new(tokio::spawn(async move {
            axum::serve(listener, app)
                .with_graceful_shutdown(shutdown)
                .await
        }));
        Ok(Self {
            health,
            local_addr,
            stop,
            task,
        })
    }

    pub fn health(&self) -> &Health {
        &self.health
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// Stops serving. Call after the process has drained, so probes see 503 until then.
    pub async fn shutdown(self) -> io::Result<()> {
        self.health.set_ready(false);
        self.stop.cancel();
        self.task.await.map_err(io::Error::other)?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn reports_readiness_over_http() {
        crate::tls::install_default_provider();
        let config = HealthConfig {
            bind: "127.0.0.1:0".parse().unwrap(),
        };
        let server = HealthServer::bind(&config).await.unwrap();
        let url = format!("http://{}/healthz", server.local_addr());
        let client = crate::tls::http_client().unwrap();
        for (ready, expected) in [
            (false, StatusCode::SERVICE_UNAVAILABLE),
            (true, StatusCode::OK),
        ] {
            server.health().set_ready(ready);
            assert_eq!(client.get(&url).send().await.unwrap().status(), expected);
        }
        server.shutdown().await.unwrap();
    }
}
