//! `config schema <target>` prints the JSON Schema for a command's settings; `config show
//! <target>` prints the settings that command would run with, after every layer is applied.

use std::{io::Write, path::PathBuf};

use anyhow::Result;
use clap::{Subcommand, ValueEnum};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;

use crate::cli::Cli;

#[derive(Subcommand)]
pub enum ConfigCommand {
    /// Print the JSON Schema for a command's settings.
    Schema {
        #[arg(value_enum)]
        target: Target,
        /// Write the schema to this path instead of stdout.
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Load a command's settings and print them. Secrets are redacted.
    Show {
        #[arg(value_enum)]
        target: Target,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Target {
    Api,
}

impl Target {
    /// Every target, for the schema check.
    #[cfg(test)]
    const ALL: &[Self] = &[Self::Api];

    /// The committed schema file: `schemas/<target>.schema.json` (written by `just schema`).
    #[cfg(test)]
    fn schema_file(self) -> PathBuf {
        let name = match self {
            Self::Api => "api",
        };
        PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../schemas"))
            .join(format!("{name}.schema.json"))
    }

    /// The JSON Schema of this target's settings, with a trailing newline.
    fn schema(self) -> Result<Vec<u8>> {
        let mut schema = match self {
            Self::Api => schema::<super::api::ApiSettings>()?,
        };
        schema.push(b'\n');
        Ok(schema)
    }
}

impl ConfigCommand {
    pub fn run(&self, cli: &Cli) -> Result<()> {
        match self {
            Self::Schema { target, out } => {
                let schema = target.schema()?;
                match out {
                    Some(path) => std::fs::write(path, schema)?,
                    None => std::io::stdout().write_all(&schema)?,
                }
            }
            Self::Show { target } => {
                let shown = match target {
                    Target::Api => show::<super::api::ApiSettings>(cli)?,
                };
                writeln!(std::io::stdout(), "{shown}")?;
            }
        }
        Ok(())
    }
}

fn schema<T: JsonSchema>() -> Result<Vec<u8>> {
    Ok(serde_json::to_vec_pretty(&schemars::schema_for!(T))?)
}

/// Settings types derive `Debug` (which redacts secrets) rather than `Serialize`, so `show`
/// prints the pretty `Debug` form.
fn show<T: DeserializeOwned + std::fmt::Debug>(cli: &Cli) -> Result<String> {
    let settings: T = cli.load()?;
    Ok(format!("{settings:#?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The committed schemas (editor and tombi validation) match the settings types.
    #[test]
    fn schemas_are_current() {
        for target in Target::ALL {
            let path = target.schema_file();
            let committed = std::fs::read(&path).unwrap_or_default();
            assert!(
                committed == target.schema().unwrap(),
                "{} is missing or stale: run `just schema` and commit it",
                path.display()
            );
        }
    }
}
