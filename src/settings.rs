//! Layered settings: the built-in defaults (`config/*.toml`), then files in order, then `SMOBOT__`-prefixed environment variables, then
//! `--set key=value` overrides. Files may be TOML (`.toml`), YAML (`.yaml`/`.yml`) or JSON
//! (`.json`), picked by extension, and can be mixed. Nested keys use `__` in environment variables
//! (`SMOBOT__API__BIND`) and `.` in overrides (`api.bind`).

mod types;

use std::path::{Path, PathBuf};

use figment::{
    Figment,
    providers::{Env, Format, Json, Toml, Yaml},
    value::Value,
};
use serde::de::DeserializeOwned;

pub use types::{EmptyStringError, NonEmptyString, NonZeroDuration, ZeroDurationError};

/// Prefix for environment variable overrides.
pub const ENV_PREFIX: &str = "SMOBOT__";

/// The repo's own config files, compiled in so the binary runs without any `-f`.
const DEFAULTS: [&str; 2] = [
    include_str!("../config/base.toml"),
    include_str!("../config/api.toml"),
];

/// A `--set` value without `=`.
#[derive(Debug, thiserror::Error)]
#[error("--set {0:?} is missing '='")]
pub struct OverrideError(String);

/// A settings file that can't be used.
#[derive(Debug, thiserror::Error)]
pub enum SettingsFileError {
    #[error("settings file {0} does not exist")]
    Missing(PathBuf),
    #[error("unsupported settings file {0}: use .toml, .yaml, .yml or .json")]
    UnsupportedFormat(PathBuf),
}

/// Why settings failed to load.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("failed to load settings: {0}")]
    Extract(#[from] Box<figment::Error>),
    #[error(transparent)]
    Override(#[from] OverrideError),
    #[error(transparent)]
    File(#[from] SettingsFileError),
}

/// The file and environment layers, without `--set` overrides. Every file must exist; its
/// format comes from its extension.
fn figment<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Result<Figment, SettingsFileError> {
    Ok(files(paths)?.merge(Env::prefixed(ENV_PREFIX).split("__")))
}

/// The built-in defaults, then the file layers in order.
fn files<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Result<Figment, SettingsFileError> {
    let defaults = DEFAULTS.iter().fold(Figment::new(), |figment, toml| {
        figment.merge(Toml::string(toml))
    });
    paths.into_iter().try_fold(defaults, |figment, path| {
        if !path.is_file() {
            return Err(SettingsFileError::Missing(path.to_owned()));
        }
        let extension = path.extension().and_then(|extension| extension.to_str());
        Ok(match extension {
            Some("toml") => figment.merge(Toml::file_exact(path)),
            Some("yaml" | "yml") => figment.merge(Yaml::file_exact(path)),
            Some("json") => figment.merge(Json::file_exact(path)),
            _ => return Err(SettingsFileError::UnsupportedFormat(path.to_owned())),
        })
    })
}

/// Splits `key=value` and parses the value the way figment parses environment variables, so
/// `port=8080` is a number and `name=api` is a string.
///
/// ```
/// use smobot::settings::parse_override;
///
/// let (key, value) = parse_override("api.bind=0.0.0.0:8080").unwrap();
/// assert_eq!(key, "api.bind");
/// assert_eq!(value.as_str(), Some("0.0.0.0:8080"));
/// assert!(parse_override("missing-equals").is_err());
/// ```
pub fn parse_override(value: &str) -> Result<(&str, Value), OverrideError> {
    let (key, raw) = value
        .split_once('=')
        .ok_or_else(|| OverrideError(value.to_owned()))?;
    let value = match raw.parse::<Value>() {
        Ok(value) => value,
        Err(never) => match never {},
    };
    Ok((key, value))
}

/// Loads `T` from the built-in defaults, `paths`, the environment and `overrides`, in increasing precedence.
pub fn load<T: DeserializeOwned>(
    paths: &[PathBuf],
    overrides: &[String],
) -> Result<T, SettingsError> {
    let mut figment = figment(paths.iter().map(PathBuf::as_path))?;
    for value in overrides {
        let (key, value) = parse_override(value)?;
        figment = figment.merge((key, value));
    }
    Ok(figment.extract().map_err(Box::new)?)
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    #[derive(Debug, Deserialize)]
    struct Settings {
        port: u16,
        name: String,
    }

    #[test]
    #[allow(clippy::result_large_err)]
    fn formats_mix_by_extension() {
        figment::Jail::expect_with(|jail| {
            jail.create_file("base.toml", "port = 1\nname = \"toml\"")?;
            jail.create_file("override.yaml", "name: yaml")?;
            jail.create_file("final.json", r#"{ "port": 3 }"#)?;
            let settings: Settings = load(
                &["base.toml", "override.yaml", "final.json"].map(PathBuf::from),
                &[],
            )
            .map_err(|error| error.to_string())?;
            assert_eq!(settings.port, 3);
            assert_eq!(settings.name, "yaml");
            jail.create_file("settings.ini", "port = 4")?;
            assert!(load::<Settings>(&[PathBuf::from("settings.ini")], &[]).is_err());
            assert!(load::<Settings>(&[PathBuf::from("missing.toml")], &[]).is_err());
            Ok(())
        });
    }

    #[test]
    #[allow(clippy::result_large_err)]
    fn overrides_take_precedence_and_keep_their_type() {
        figment::Jail::expect_with(|jail| {
            jail.create_file("base.toml", "port = 1\nname = \"base\"")?;
            jail.set_env(format!("{ENV_PREFIX}NAME"), "env");
            let settings: Settings = load(&[PathBuf::from("base.toml")], &["port=8080".to_owned()])
                .map_err(|error| error.to_string())?;
            assert_eq!(settings.port, 8080);
            assert_eq!(settings.name, "env");
            Ok(())
        });
    }
}
