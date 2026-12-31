//! `smobot` entry point. Every command loads settings with the same precedence:
//! built-in defaults, then `-f` settings files in order (TOML, YAML or JSON), then `--env-file`, then `SMOBOT__` environment variables,
//! then `--set` overrides.

mod cli;
mod commands;

use anyhow::{Context, Result};
use clap::Parser;

use crate::cli::Cli;

fn main() -> Result<()> {
    let cli = Cli::parse();
    if let Some(path) = &cli.env_file {
        dotenvy::from_path(path).with_context(|| format!("failed to load {}", path.display()))?;
    }
    smobot::telemetry::init()?;

    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(cli.run())
}
