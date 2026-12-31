//! Prometheus metrics. Code records through the `metrics` facade; the binary installs the recorder
//! once with [`MetricsConfig::install`].

use std::{collections::BTreeMap, net::SocketAddr};

use metrics_exporter_prometheus::{BuildError, PrometheusBuilder};
use metrics_util::{
    MetricKindMask,
    layers::{Layer, PrefixLayer},
};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::settings::{NonEmptyString, NonZeroDuration};

#[derive(Debug, thiserror::Error)]
pub enum MetricsError {
    #[error("failed to build the Prometheus recorder: {0}")]
    Build(#[from] BuildError),
    #[error("a metrics recorder is already installed")]
    AlreadyInstalled,
}

/// The `[metrics]` table.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct MetricsConfig {
    /// Where to serve `/metrics` for Prometheus to scrape.
    pub bind: SocketAddr,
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
    /// again. Counters and histograms are kept. Built-in default: `"5m"`.
    pub gauge_idle_timeout: Option<NonZeroDuration>,
}

impl MetricsConfig {
    /// Installs the global recorder, labelling every metric `service = <service>` (pass the
    /// binary name), and spawns the scrape listener, so this must run inside a Tokio runtime.
    pub fn install(&self, service: &str) -> Result<(), MetricsError> {
        let (recorder, exporter) = self
            .builder(service)
            .with_http_listener(self.bind)
            .build()?;
        tokio::spawn(async move {
            if let Err(error) = exporter.await {
                tracing::error!(?error, "metrics listener failed");
            }
        });
        tracing::info!(address = %self.bind, "metrics listening");
        let installed = match &self.prefix {
            Some(prefix) => {
                metrics::set_global_recorder(PrefixLayer::new(prefix.as_str()).layer(recorder))
                    .is_ok()
            }
            None => metrics::set_global_recorder(recorder).is_ok(),
        };
        if installed {
            Ok(())
        } else {
            Err(MetricsError::AlreadyInstalled)
        }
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

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn idle_gauges_are_dropped_until_set_again() {
        let config: MetricsConfig =
            serde_json::from_str(r#"{ "bind": "127.0.0.1:0", "gauge_idle_timeout": "50ms" }"#)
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
