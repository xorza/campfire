use std::fmt::Display;
use std::str::FromStr;

use campfire_codec::{Json, JsonError, JsonValue};
use serde::de::{DeserializeOwned, Error};
use serde::{Deserialize, Deserializer};

use crate::log_event::LogEvent;

/// One line of a JSON log: the event's level, the module it came from, its fields, with the
/// message among them, and the spans it was logged in, the root first, each with its name and
/// fields.
#[derive(Debug, Deserialize)]
pub struct LogLine {
    pub level: LogLevel,
    pub target: String,
    pub fields: JsonValue,
    #[serde(default)]
    pub spans: Vec<JsonValue>,
}

/// An event's level, as `tracing` names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLine {
    /// The line `text` holds; an error when it is not a JSON event.
    pub fn parse(text: &str) -> Result<Self, JsonError> {
        Json::parse(text)
    }

    /// The event of type `E`; none when the line has another message, or none, and an error
    /// when it has `E`'s and its fields do not read as `E`.
    pub fn read<E: LogEvent>(&self) -> Result<Option<E>, JsonError> {
        if self.fields.text("message") == Some(E::MESSAGE) {
            self.fields.read().map(Some)
        } else {
            Ok(None)
        }
    }

    /// The text of field `field` of the span named `span` the line was logged in; none when it
    /// was logged in no such span, or the span has no such text field.
    pub fn span_text(&self, span: &str, field: &str) -> Option<&str> {
        self.spans
            .iter()
            .find(|logged| logged.text("name") == Some(span))?
            .text(field)
    }

    /// Reads a field that an event logs with `%`, as its `Display` writes it, back through
    /// `FromStr`: for `#[serde(deserialize_with = "LogLine::text")]`.
    pub fn text<'de, D, T>(deserializer: D) -> Result<T, D::Error>
    where
        D: Deserializer<'de>,
        T: FromStr<Err: Display>,
    {
        String::deserialize(deserializer)?
            .parse()
            .map_err(D::Error::custom)
    }

    /// Reads a field that an event logs as `JsonText`, its JSON in a string, back as a `T`: for
    /// `#[serde(deserialize_with = "LogLine::json")]`.
    pub fn json<'de, D, T>(deserializer: D) -> Result<T, D::Error>
    where
        D: Deserializer<'de>,
        T: DeserializeOwned,
    {
        let text = String::deserialize(deserializer)?;
        Json::parse(&text).map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests;
