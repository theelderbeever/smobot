//! Base error for the core crate. Other library crates define their own `thiserror` enums and
//! wrap this one where they surface core failures.

/// Errors raised by the core building blocks.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to load settings: {0}")]
    Settings(#[from] Box<figment::Error>),
    #[error(transparent)]
    Override(#[from] crate::settings::OverrideError),
    #[error(transparent)]
    SettingsFile(#[from] crate::settings::SettingsFileError),
    #[error(transparent)]
    Metrics(#[from] crate::metrics::MetricsError),
    #[error(transparent)]
    Telemetry(#[from] crate::telemetry::TelemetryError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl From<figment::Error> for Error {
    fn from(error: figment::Error) -> Self {
        Self::Settings(Box::new(error))
    }
}

/// `Result` with the core [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;
