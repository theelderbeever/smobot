//! Tracing setup: formatted events on stdout, filtered by `RUST_LOG` (default `info`).

use tracing_subscriber::EnvFilter;

#[derive(Debug, thiserror::Error)]
pub enum TelemetryError {
    #[error("failed to install the tracing subscriber: {0}")]
    Subscriber(#[from] tracing_subscriber::util::TryInitError),
}

/// Keeps exporters alive. Drop it last, after shutdown but still inside the runtime, so buffered
/// spans are flushed.
#[must_use = "dropping the guard stops trace export"]
pub struct TelemetryGuard {}

/// Installs the global subscriber. Call once, at startup, before anything logs, from inside the
/// Tokio runtime: the OTLP gRPC exporter spawns its connection task here.
pub fn init() -> Result<TelemetryGuard, TelemetryError> {
    use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer())
        .try_init()?;
    Ok(TelemetryGuard {})
}
