//! The one gateway of serialization (02-engine-core.md, Serialization): every serde encoding and
//! decoding of the engine, postcard's, TOML's and JSON's, passes through it, so each format has one
//! configuration, one canonical form and one error type. A proxy crate: the formats' calls, which
//! `clippy.toml` denies every other crate, are made here alone.

// A float's rounding and its NaNs differ by target and by a thread's flags, so the sim computes
// in none (07-determinism-core.md, One step: an `i128`, rounded once).
#![warn(clippy::float_arithmetic)]
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the one crate that calls the formats and holds their values, which clippy.toml denies the others"
)]

mod appended;
mod base64;
mod batch;
mod binary;
mod compare;
#[cfg(feature = "internals")]
mod drop_option;
mod error;
mod flat_fields;
mod json;
mod json_default;
mod json_value;
mod png;
mod rgba_image;
mod sink;
mod struct_fields;
mod toml;
#[cfg(feature = "internals")]
mod toml_document;
mod toml_table;
mod toml_value;

pub use crate::base64::Base64;
pub use crate::binary::{Binary, Decoded};
pub use crate::error::{
    Base64Error, BinaryError, FlattenError, JsonError, Malformed, PngError, RgbaImageError,
    TaggedError, TomlError, TomlWriteError,
};
pub use crate::flat_fields::{FlatField, FlatFields};
pub use crate::json::Json;
pub use crate::json_default::JsonDefault;
pub use crate::json_value::JsonValue;
pub use crate::png::Png;
pub use crate::rgba_image::RgbaImage;
pub use crate::sink::Sink;
pub use crate::struct_fields::StructFields;
pub use crate::toml::Toml;
pub use crate::toml_table::TomlTable;
pub use crate::toml_value::TomlValue;

/// What the tests of the engine's crates use of the formats: a TOML document they edit, and its
/// values.
#[cfg(feature = "internals")]
pub mod internals {
    pub use crate::toml_document::{TomlDocument, TomlNode};
}
