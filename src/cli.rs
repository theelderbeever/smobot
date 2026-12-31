use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use serde::de::DeserializeOwned;

use crate::commands;

#[derive(Parser)]
#[command(version, about)]
pub struct Cli {
    /// Settings files (`.toml`, `.yaml`/`.yml`, `.json`). Repeat to layer them; later files
    /// override earlier ones.
    #[arg(short = 'f', long = "config", global = true)]
    pub config: Vec<PathBuf>,
    /// `.env`-style file loaded before anything else runs.
    #[arg(long, global = true)]
    pub env_file: Option<PathBuf>,
    /// Override a settings field, e.g. `--set api.bind=0.0.0.0:8080`. Repeatable; wins over
    /// files and `SMOBOT__` environment variables.
    #[arg(long = "set", value_name = "KEY=VALUE", global = true)]
    pub set: Vec<String>,
    /// Defaults to `api`.
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand)]
pub enum Command {
    /// Run the HTTP API until a signal arrives (the default).
    Api,
    /// Inspect settings.
    Config {
        #[command(subcommand)]
        command: commands::config::ConfigCommand,
    },
}

impl Cli {
    pub async fn run(self) -> Result<()> {
        match &self.command {
            None | Some(Command::Api) => commands::api::run(self.load()?).await,
            Some(Command::Config { command }) => command.run(&self),
        }
    }

    /// Loads the settings for a command from the files, environment and overrides.
    pub fn load<T: DeserializeOwned>(&self) -> Result<T> {
        Ok(smobot::settings::load(&self.config, &self.set)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_is_well_formed() {
        use clap::CommandFactory;
        Cli::command().debug_assert();
    }

    #[test]
    fn no_arguments_runs_the_api_with_built_in_settings() {
        let cli = Cli::try_parse_from(["smobot"]).unwrap();
        assert!(cli.command.is_none());
        let settings: commands::api::ApiSettings = cli.load().unwrap();
        assert!(settings.metrics.is_some());
    }
}
