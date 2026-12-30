//! Prometheus metrics. Library crates record through the `metrics` facade; the binary installs
//! the recorder once with [`MetricsConfig::install`] and calls [`Metrics::shutdown`] after it has
//! drained.

use std::{collections::BTreeMap, net::SocketAddr, time::Duration};

use metrics_exporter_prometheus::{BuildError, PrometheusBuilder, PrometheusHandle};
use metrics_util::{
    MetricKindMask,
    layers::{Layer, PrefixLayer},
};
use schemars::JsonSchema;
use serde::Deserialize;
use tokio::{task::JoinHandle, time::MissedTickBehavior};
use tokio_util::sync::CancellationToken;
use url::Url;

use crate::settings::{NonEmptyString, NonZeroDuration};

#[derive(Debug, thiserror::Error)]
pub enum MetricsError {
    #[error("failed to build the Prometheus recorder: {0}")]
    Build(#[from] BuildError),
    #[error("failed to build the push client: {0}")]
    Client(#[from] reqwest::Error),
    #[error("a metrics recorder is already installed")]
    AlreadyInstalled,
}

/// The `[metrics]` table.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct MetricsConfig {
    #[serde(flatten)]
    pub mode: MetricsMode,
    /// Labels added to every metric, e.g. `{ env = "prod" }`. A `service` label naming the
    /// binary is added unless one is set here.
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    /// Optional prefix for every metric name: `prefix = "smobot"` turns
    /// `http_requests_total` into `smobot_http_requests_total`. Off by default: prefer
    /// filtering on the `service` label, which keeps metric names (and dashboards) shared across
    /// services.
    pub prefix: Option<NonEmptyString>,
    /// Stop exporting a gauge that hasn't been set for this long, e.g. `"5m"`, until it is set
    /// again. Counters and histograms are kept. Omit to export the last value forever.
    pub gauge_idle_timeout: Option<NonZeroDuration>,
}

/// How metrics leave the process.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum MetricsMode {
    /// Serve `/metrics` for Prometheus to scrape.
    Scrape { bind: SocketAddr },
    /// Push to a Prometheus push gateway on an interval.
    Push {
        /// Full push URL, e.g. `http://pushgateway:9091/metrics/job/smobot`.
        endpoint: Url,
        interval: NonZeroDuration,
    },
}

impl MetricsConfig {
    /// Installs the global recorder, labelling every metric `service = <service>` (pass the
    /// binary name). Scrape mode spawns the listener and push mode spawns a task that pushes
    /// on an interval, so this must run inside a Tokio runtime. Call [`Metrics::shutdown`] once
    /// the process has drained so push mode sends a final push with everything recorded.
    pub fn install(&self, service: &str) -> Result<Metrics, MetricsError> {
        let builder = self.builder(service);
        let mut push_task = None;
        let recorder = match &self.mode {
            MetricsMode::Scrape { bind } => {
                let (recorder, exporter) = builder.with_http_listener(*bind).build()?;
                tokio::spawn(async move {
                    if let Err(error) = exporter.await {
                        tracing::error!(?error, "metrics listener failed");
                    }
                });
                tracing::info!(address = %bind, "metrics listening");
                recorder
            }
            MetricsMode::Push { endpoint, interval } => {
                let recorder = builder.build_recorder();
                let client = crate::tls::http_client()?;
                let stop = CancellationToken::new();
                let task = tokio::spawn(push(
                    recorder.handle(),
                    client,
                    endpoint.clone(),
                    *interval,
                    stop.clone(),
                ));
                push_task = Some((stop, task));
                recorder
            }
        };
        let installed = match &self.prefix {
            Some(prefix) => {
                metrics::set_global_recorder(PrefixLayer::new(prefix.as_str()).layer(recorder))
                    .is_ok()
            }
            None => metrics::set_global_recorder(recorder).is_ok(),
        };
        if !installed {
            if let Some((stop, _)) = push_task {
                stop.cancel();
            }
            return Err(MetricsError::AlreadyInstalled);
        }
        Ok(Metrics { push: push_task })
    }

    fn builder(&self, service: &str) -> PrometheusBuilder {
        let mut builder = self
            .labels
            .iter()
            .fold(PrometheusBuilder::new(), |builder, (key, value)| {
                builder.add_global_label(key, value)
            });
        if !self.labels.contains_key("service") {
            builder = builder.add_global_label("service", service);
        }
        builder.idle_timeout(
            MetricKindMask::GAUGE,
            self.gauge_idle_timeout.map(NonZeroDuration::get),
        )
    }
}

/// The installed recorder. Call [`Metrics::shutdown`] after the server or pipeline has drained.
#[must_use = "call `shutdown` after draining so push mode sends its final push"]
pub struct Metrics {
    push: Option<(CancellationToken, JoinHandle<()>)>,
}

impl Metrics {
    /// In push mode, sends a final push and waits for it (at most twice [`PUSH_TIMEOUT`] if a
    /// push is already in flight). A no-op in scrape mode.
    pub async fn shutdown(self) {
        if let Some((stop, task)) = self.push {
            stop.cancel();
            if let Err(error) = task.await {
                tracing::warn!(%error, "metrics push task failed");
            }
        }
    }
}

/// Bounds each push, so a push gateway that never answers can't stall the loop or
/// [`Metrics::shutdown`].
const PUSH_TIMEOUT: Duration = Duration::from_secs(10);

async fn push(
    handle: PrometheusHandle,
    client: reqwest::Client,
    endpoint: Url,
    interval: NonZeroDuration,
    shutdown: CancellationToken,
) {
    let mut ticker = tokio::time::interval(interval.get());
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        let stopping = tokio::select! {
            _ = ticker.tick() => false,
            () = shutdown.cancelled() => true,
        };
        handle.run_upkeep();
        let result = client
            .put(endpoint.clone())
            .timeout(PUSH_TIMEOUT)
            .body(handle.render())
            .send()
            .await
            .and_then(reqwest::Response::error_for_status);
        if let Err(error) = result {
            tracing::warn!(%error, "failed to push metrics");
        }
        if stopping {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_gauges_are_dropped_until_set_again() {
        let config: MetricsConfig = serde_json::from_str(
            r#"{ "mode": "scrape", "bind": "127.0.0.1:0", "gauge_idle_timeout": "50ms" }"#,
        )
        .unwrap();
        let recorder = config.builder("test").build_recorder();
        let handle = recorder.handle();
        let record = || {
            metrics::with_local_recorder(&recorder, || {
                metrics::gauge!("temperature").set(350.0);
                metrics::counter!("readings_total").increment(1);
            });
        };

        record();
        assert!(handle.render().contains("temperature{"));

        std::thread::sleep(Duration::from_millis(100));
        let idle = handle.render();
        assert!(!idle.contains("temperature{"));
        assert!(idle.contains("readings_total{"));

        // The same value counts as an update.
        record();
        assert!(handle.render().contains("temperature{"));
    }
}
