use thiserror::Error;

/// Why a window layout is none the game reads, each with its line from 1.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum WndError {
    /// An `END` closes no window.
    #[error("line {line}: an END closes no window")]
    StrayEnd { line: usize },
    /// The file ends inside a window, or inside a field.
    #[error("it ends inside a window")]
    Unclosed,
    /// A line inside a window is no field and no keyword.
    #[error("line {line}: no field and no keyword")]
    NotField { line: usize },
    /// A field the import reads lacks a part of its value, or a number of it is none or past what
    /// the game holds.
    #[error("line {line}: a field's value is none the game reads")]
    Value { line: usize },
    /// A window's `WINDOWTYPE` names no kind of the game's.
    #[error("line {line}: no kind of window")]
    Kind { line: usize },
    /// A window was made at another resolution than the file's first.
    #[error("line {line}: a window of another resolution than the first")]
    Resolution { line: usize },
    /// The file holds no window.
    #[error("it holds no window")]
    NoWindow,
}
