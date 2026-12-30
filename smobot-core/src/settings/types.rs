//! Settings value types that reject meaningless values at load time, so "absent" is always
//! `None` rather than `""` or a zero interval.

use std::{borrow::Cow, fmt, str::FromStr, time::Duration};

use duration_string::DurationString;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("value must not be empty")]
pub struct EmptyStringError;

/// An owned, non-empty string.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(try_from = "String")]
pub struct NonEmptyString(String);

impl NonEmptyString {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn as_non_empty_str(&self) -> NonEmptyStr<'_> {
        NonEmptyStr(&self.0)
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

impl TryFrom<String> for NonEmptyString {
    type Error = EmptyStringError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value.is_empty() {
            return Err(EmptyStringError);
        }
        Ok(Self(value))
    }
}

impl FromStr for NonEmptyString {
    type Err = EmptyStringError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        NonEmptyStr::try_from(value).map(NonEmptyStr::to_owned)
    }
}

impl AsRef<str> for NonEmptyString {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Serialize for NonEmptyString {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl fmt::Display for NonEmptyString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl JsonSchema for NonEmptyString {
    fn schema_name() -> Cow<'static, str> {
        "NonEmptyString".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "type": "string", "minLength": 1 })
    }
}

/// A borrowed, non-empty string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NonEmptyStr<'a>(&'a str);

impl<'a> NonEmptyStr<'a> {
    pub const fn new(value: &'a str) -> Option<Self> {
        if value.is_empty() {
            None
        } else {
            Some(Self(value))
        }
    }

    pub const fn as_str(self) -> &'a str {
        self.0
    }

    pub fn to_owned(self) -> NonEmptyString {
        NonEmptyString(self.0.to_owned())
    }
}

impl<'a> TryFrom<&'a str> for NonEmptyStr<'a> {
    type Error = EmptyStringError;

    fn try_from(value: &'a str) -> Result<Self, Self::Error> {
        Self::new(value).ok_or(EmptyStringError)
    }
}

impl AsRef<str> for NonEmptyStr<'_> {
    fn as_ref(&self) -> &str {
        self.0
    }
}

impl fmt::Display for NonEmptyStr<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// A non-empty secret. `Debug` is redacted.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "SecretString")]
pub struct NonEmptySecretString(SecretString);

impl NonEmptySecretString {
    /// # Security Note
    /// This exposes the secret. Only use it to authenticate.
    pub fn expose_secret(&self) -> NonEmptyStr<'_> {
        NonEmptyStr(self.0.expose_secret())
    }
}

impl TryFrom<SecretString> for NonEmptySecretString {
    type Error = EmptyStringError;

    fn try_from(value: SecretString) -> Result<Self, Self::Error> {
        if value.expose_secret().is_empty() {
            return Err(EmptyStringError);
        }
        Ok(Self(value))
    }
}

impl JsonSchema for NonEmptySecretString {
    fn schema_name() -> Cow<'static, str> {
        "NonEmptySecretString".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "type": "string", "minLength": 1, "writeOnly": true })
    }
}

#[derive(Debug, thiserror::Error)]
#[error("duration must be greater than zero")]
pub struct ZeroDurationError;

/// A [`Duration`] greater than zero, configured like [`DurationString`] (e.g. `"30s"`). Use it
/// for intervals, where zero is meaningless and `tokio::time::interval` panics.
///
/// ```
/// use std::time::Duration;
/// use smobot_core::settings::NonZeroDuration;
///
/// assert!(NonZeroDuration::new(Duration::ZERO).is_none());
/// let interval = NonZeroDuration::new(Duration::from_secs(30)).unwrap();
/// assert_eq!(interval.to_string(), "30s");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(try_from = "DurationString")]
pub struct NonZeroDuration(Duration);

impl NonZeroDuration {
    pub const fn new(duration: Duration) -> Option<Self> {
        if duration.is_zero() {
            None
        } else {
            Some(Self(duration))
        }
    }

    pub const fn get(self) -> Duration {
        self.0
    }
}

impl TryFrom<Duration> for NonZeroDuration {
    type Error = ZeroDurationError;

    fn try_from(duration: Duration) -> Result<Self, Self::Error> {
        Self::new(duration).ok_or(ZeroDurationError)
    }
}

impl TryFrom<DurationString> for NonZeroDuration {
    type Error = ZeroDurationError;

    fn try_from(duration: DurationString) -> Result<Self, Self::Error> {
        Duration::from(duration).try_into()
    }
}

impl From<NonZeroDuration> for Duration {
    fn from(duration: NonZeroDuration) -> Self {
        duration.0
    }
}

impl fmt::Display for NonZeroDuration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        DurationString::new(self.0).fmt(f)
    }
}

impl JsonSchema for NonZeroDuration {
    fn schema_name() -> Cow<'static, str> {
        "NonZeroDuration".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "description": "A positive duration such as \"30s\", \"5m\" or \"250ms\".",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_strings_are_rejected() {
        assert!("".parse::<NonEmptyString>().is_err());
        assert!(NonEmptyStr::new("").is_none());
        assert!(serde_json::from_str::<NonEmptyString>(r#""""#).is_err());
        assert!(serde_json::from_str::<NonEmptySecretString>(r#""""#).is_err());
    }

    #[test]
    fn secrets_are_redacted() {
        let secret: NonEmptySecretString = serde_json::from_str(r#""hunter2""#).unwrap();
        assert_eq!(secret.expose_secret().as_str(), "hunter2");
        assert!(!format!("{secret:?}").contains("hunter2"));
    }

    #[test]
    fn zero_durations_are_rejected() {
        assert!(serde_json::from_str::<NonZeroDuration>(r#""0s""#).is_err());
        let interval: NonZeroDuration = serde_json::from_str(r#""30s""#).unwrap();
        assert_eq!(interval.get(), Duration::from_secs(30));
    }
}
