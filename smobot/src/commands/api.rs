//! `api`: connects the selected stores and serves the HTTP API.

use std::sync::Arc;

use anyhow::{Context, Result};
use schemars::JsonSchema;
use serde::Deserialize;
use smobot_api::{ApiConfig, AppState};
use smobot_core::metrics::MetricsConfig;
use tokio_util::task::TaskTracker;

/// Settings for `smobot api`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ApiSettings {
    pub api: ApiConfig,
    /// Omit to install no metrics recorder.
    pub metrics: Option<MetricsConfig>,
}

pub async fn run(settings: ApiSettings) -> Result<()> {
    let shutdown = smobot_core::shutdown::on_signal();
    let metrics = settings
        .metrics
        .as_ref()
        .map(|metrics| metrics.install(env!("CARGO_PKG_NAME")))
        .transpose()?;
    let state = AppState {
        config: Arc::new(settings.api),
        tasks: TaskTracker::new(),
    };
    let server = smobot_api::serve(state, shutdown)
        .await
        .context("failed to start the API server")?;
    let result = server.wait().await.context("API server failed");
    // After draining, so the final push includes the in-flight requests.
    if let Some(metrics) = metrics {
        metrics.shutdown().await;
    }
    result
}
