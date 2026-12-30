//! Shared building blocks for every `smobot` crate: layered settings, telemetry,
//! metrics, health, shutdown and TLS setup.

pub mod error;
pub mod health;
pub mod metrics;
pub mod settings;
pub mod shutdown;
pub mod telemetry;
pub mod tls;

pub use error::{Error, Result};
