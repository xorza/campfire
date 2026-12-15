use std::fmt::Display;

use serde::de::Error as DeError;
use serde::ser::Error as SerError;
use thiserror::Error;
use toml::{de, ser};

/// Why bytes are no postcard value of a type. Bytes from a file, a log or the network are
/// untrusted, so each is an expected failure.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BinaryError {
    /// They end inside the value.
    #[error("they end inside a value")]
    Truncated,
    #[error(transparent)]
    Malformed(Malformed),
    /// They decode, but are not the one encoding of the value: postcard's decoder takes an
    /// over-long integer, and a whole value ignores bytes past it.
    #[error("they are not the value's canonical encoding")]
    NotCanonical,
}

/// Bytes that are no value of the type, or one its checks refuse: the one case of a
/// `BinaryError` that a reader keeps whole, as it tells the others apart by their own cases.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("they are no value of the type")]
pub struct Malformed(#[source] pub(crate) postcard::Error);

impl From<postcard::Error> for BinaryError {
    fn from(error: postcard::Error) -> Self {
        match error {
            postcard::Error::DeserializeUnexpectedEnd => Self::Truncated,
            error => Self::Malformed(Malformed(error)),
        }
    }
}

/// Why a file's bytes are no tagged file of a value, as `Binary::encode_tagged` writes one.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TaggedError {
    /// They do not start with the file's tag: another kind of file, or another version of it.
    #[error("not this kind of file, or another version of it")]
    OtherTag,
    #[error(transparent)]
    Value(#[from] BinaryError),
}

/// Why a text is no TOML of the type asked for, as `Toml::parse` gives it: TOML's own error,
/// which names the place in the text.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error(transparent)]
pub struct TomlError(#[from] de::Error);

/// Why a value is none TOML holds, as `TomlValue::try_of` gives it: TOML's own error, which names
/// what it refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error(transparent)]
pub struct TomlWriteError(#[from] ser::Error);

/// Why a text is no JSON of the type asked for, as `Json::parse` gives it: JSON's own error,
/// which names the line and column.
#[derive(Debug, Error)]
#[error(transparent)]
pub struct JsonError(#[from] serde_json::Error);

impl TomlError {
    /// The error as another reader's of the format, written whole: TOML's error has no source.
    pub fn into_de<E: DeError>(self) -> E {
        E::custom(self.0.to_string().trim_end())
    }
}

/// The error of a read that a type's own code makes of a kept value, as a registry's read of the
/// value at a key.
impl DeError for TomlError {
    fn custom<T: Display>(message: T) -> Self {
        Self(de::Error::custom(message))
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::error::{BinaryError, Malformed, TomlError};

    impl BinaryError {
        /// The error of bytes of a value whose type's own check refuses it, as its `Deserialize`
        /// makes one: postcard keeps no message of it.
        pub const REFUSED: Self = Self::Malformed(Malformed(postcard::Error::SerdeDeCustom));
    }

    impl TomlError {
        /// What is wrong, without the place.
        pub fn message(&self) -> &str {
            self.0.message()
        }
    }
}

/// Why a text gives no bytes as base64.
#[derive(Debug, Error)]
#[error(transparent)]
pub struct Base64Error(#[from] base64::DecodeError);

/// Why a PNG file gives no image of 8-bit RGBA pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PngError {
    /// It does not start with PNG's signature.
    #[error("the file is no PNG")]
    NotPng,
    /// A chunk runs past the file's end, or the file ends before its `IEND`.
    #[error("the PNG ends inside a chunk or before its end")]
    Truncated,
    #[error("a chunk's CRC does not hold")]
    WrongCrc,
    /// Its first chunk is no header of 13 bytes, or it holds a critical chunk an RGBA image
    /// does not, as a palette.
    #[error("the PNG's chunks break its format")]
    Malformed,
    /// It holds pixels other than 8-bit RGBA, or interlaced.
    #[error("the PNG's pixels are not 8-bit RGBA of no interlace")]
    NotRgba,
    /// A side passes the most it reads.
    #[error("the PNG is larger than any texture")]
    TooLarge,
    /// Its pixels do not inflate to its rows, or a row names no filter.
    #[error("the PNG's pixels do not decode")]
    BadPixels,
    #[error(transparent)]
    Image(#[from] RgbaImageError),
}

/// Why an image of 8-bit RGBA pixels is refused: a size of no pixel, or pixels of another
/// length than four bytes of each of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RgbaImageError {
    #[error("an image of no pixel")]
    Empty,
    #[error("an image of {expected} bytes of pixels holds {found}")]
    Pixels { expected: u64, found: usize },
}

/// Why a value has no leaves, as `FlatFields::of` gives it.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FlattenError {
    /// The value's own `Serialize` failed, with its message.
    #[error("{0}")]
    Custom(String),
    /// A map's key is no one scalar, which a path names.
    #[error("a map's key is no scalar")]
    KeyNotScalar,
}

impl SerError for FlattenError {
    fn custom<T: Display>(message: T) -> Self {
        Self::Custom(message.to_string())
    }
}
