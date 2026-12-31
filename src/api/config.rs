use std::net::SocketAddr;

use schemars::JsonSchema;
use serde::Deserialize;

use crate::settings::NonZeroDuration;

/// The `[api]` table.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct ApiConfig {
    pub bind: SocketAddr,
    /// Requests running longer than this get `408`.
    pub request_timeout: NonZeroDuration,
}
