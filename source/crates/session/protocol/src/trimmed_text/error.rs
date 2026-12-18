use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Why a text is no `TrimmedText`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum TrimmedTextError {
    /// It holds nothing but whitespace.
    #[error("the text holds nothing but whitespace")]
    Empty,
    /// It holds more characters than its type's most.
    #[error("the text holds too many characters")]
    TooLong,
    /// It holds a control character.
    #[error("the text holds a control character")]
    Control,
}
