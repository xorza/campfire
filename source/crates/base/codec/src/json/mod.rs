use std::{fmt, io, str};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::JsonError;
use crate::json_default::JsonDefault;

/// JSON, the format of the values an event logs as text, the log's lines read back, and a glTF
/// model's JSON.
#[derive(Debug)]
pub struct Json;

impl Json {
    /// The value `text` holds.
    pub fn parse<T: DeserializeOwned>(text: &str) -> Result<T, JsonError> {
        Ok(serde_json::from_str(text)?)
    }

    /// `value` as JSON text, with no space between its tokens. A type JSON cannot hold, as a map
    /// keyed by other than text, is a caller's error, and panics.
    pub fn write<T: Serialize + ?Sized>(value: &T) -> String {
        serde_json::to_string(value).expect("a caller writes only a type JSON holds")
    }

    /// `value` as a `U`, moved through JSON's data model with no text between: as a value a schema
    /// keeps as JSON, an accessor's bounds in a glTF document among them. An error when the JSON
    /// of `value` is no `U`; a type JSON cannot hold is a caller's error, and panics.
    pub fn convert<T: Serialize + ?Sized, U: DeserializeOwned>(value: &T) -> Result<U, JsonError> {
        let value = serde_json::to_value(value).expect("a caller writes only a type JSON holds");
        Ok(U::deserialize(value)?)
    }

    /// `value` as `write` gives it, less each member of `defaults` that holds the value its
    /// schema gives it when absent: as a glTF document leaves out what the specification
    /// defaults. Its text is read back to be pruned, not its data moved as `convert` moves it,
    /// so an `f32` keeps its own shortest text, which a value would write as its `f64`'s.
    pub fn write_pruned<T: Serialize + ?Sized>(value: &T, defaults: &[JsonDefault]) -> String {
        let mut document: serde_json::Value =
            Self::parse(&Self::write(value)).expect("JSON's own text reads back");
        JsonDefault::prune(&mut document, defaults);
        Self::write(&document)
    }

    /// `values` as a JSON array of numbers moved into a `U`, each the shortest text that reads
    /// back to its `f32`'s bits through an `f64`, as a JSON reader takes a number: the `f32`'s
    /// own shortest text, or its `f64`'s where the two roundings of a reader would move it, where
    /// `convert` writes each as its `f64`'s, some twice as long. A value JSON cannot hold, an
    /// infinity or a NaN, is a caller's error, and panics.
    pub fn f32s<U: DeserializeOwned>(values: &[f32]) -> Result<U, JsonError> {
        let numbers = values
            .iter()
            .map(|&value| {
                assert!(value.is_finite(), "JSON holds no {value}");
                let short: f64 = format!("{value:?}")
                    .parse()
                    .expect("an f32's text is a number");
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a JSON reader rounds the f64 it read to the f32 it keeps"
                )]
                let read = short as f32;
                let exact = if read.to_bits() == value.to_bits() {
                    short
                } else {
                    f64::from(value)
                };
                serde_json::Number::from_f64(exact).expect("a finite number")
            })
            .map(serde_json::Value::Number)
            .collect();
        Ok(U::deserialize(serde_json::Value::Array(numbers))?)
    }

    /// Writes `value` as `write` gives it into `out`, with no text between: an error only for
    /// `out`'s own.
    pub fn write_into<T: Serialize + ?Sized>(value: &T, out: &mut dyn fmt::Write) -> fmt::Result {
        let mut adapter = FmtWriter { out, failed: false };
        let written = serde_json::to_writer(&mut adapter, value);
        if adapter.failed {
            return Err(fmt::Error);
        }
        written.expect("a caller writes only a type JSON holds");
        Ok(())
    }
}

/// A text sink as the bytes JSON writes go into: each piece JSON writes is whole UTF-8, as it
/// cuts a string only at an escape, which is ASCII.
struct FmtWriter<'a> {
    out: &'a mut dyn fmt::Write,
    /// Whether `out` refused a piece.
    failed: bool,
}

impl io::Write for FmtWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let text = str::from_utf8(bytes).expect("JSON writes whole UTF-8 pieces");
        self.out.write_str(text).map_err(|fmt::Error| {
            self.failed = true;
            io::Error::other("the text sink refused a piece")
        })?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl fmt::Debug for FmtWriter<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FmtWriter")
            .field("failed", &self.failed)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
