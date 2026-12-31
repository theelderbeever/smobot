//! `api`: installs metrics and serves the HTTP API.

use anyhow::{Context, Result};
use schemars::JsonSchema;
use serde::Deserialize;
use smobot::{api::ApiConfig, metrics::MetricsConfig};

/// Settings for `smobot api`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct ApiSettings {
    pub api: ApiConfig,
    /// Defaults to the built-in `config/base.toml` table.
    pub metrics: Option<MetricsConfig>,
}

pub async fn run(settings: ApiSettings) -> Result<()> {
    let shutdown = smobot::shutdown::on_signal();
    if let Some(metrics) = &settings.metrics {
        metrics.install(env!("CARGO_PKG_NAME"))?;
    }
    let server = smobot::api::serve(&settings.api, shutdown)
        .await
        .context("failed to start the API server")?;
    server.wait().await.context("API server failed")
}
