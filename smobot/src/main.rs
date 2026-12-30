//! `smobot` entry point. Every command loads settings with the same precedence:
//! `-f` settings files in order (TOML, YAML or JSON), then `--env-file`, then `SMOBOT__` environment variables,
//! then `--set` overrides.

mod cli;
mod commands;

use anyhow::{Context, Result};
use clap::Parser;

use crate::cli::Cli;

// jemalloc for the Rust side of the process; the crate's `override_allocator_on_supported_platforms`
// feature points the C allocator at it as well. See the workspace manifest for why.
#[cfg(not(target_env = "msvc"))]
#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

fn main() -> Result<()> {
    smobot_core::tls::install_default_provider();
    let cli = Cli::parse();
    if let Some(path) = &cli.env_file {
        dotenvy::from_path(path).with_context(|| format!("failed to load {}", path.display()))?;
    }

    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(async {
            // Inside the runtime: the OTLP gRPC exporter spawns its connection task on init,
            // and the final span flush when the guard drops needs the runtime too.
            let _telemetry = smobot_core::telemetry::init()?;
            cli.run().await
        })
}
