use serde::Deserialize;

use crate::mode_data::InputType;
use crate::mode_input::InputValue;

/// A mode input's value as data holds it, owned: an integer, a text or a list of texts, of the
/// input's declared type, as an order script writes it and a bot's `ctx.input` gives it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum InputData {
    Int(i64),
    Text(String),
    List(Vec<String>),
}

impl InputData {
    /// The type of input it is a value of.
    pub const fn input_type(&self) -> InputType {
        match self {
            Self::Int(_) => InputType::Int,
            Self::Text(_) => InputType::String,
            Self::List(_) => InputType::StringList,
        }
    }

    /// The value it holds, as an input carries it; a list of texts allocates the list of their
    /// slices.
    pub fn value(&self) -> InputValue<'_> {
        match self {
            Self::Int(int) => InputValue::Int(*int),
            Self::Text(text) => InputValue::String(text),
            Self::List(texts) => InputValue::StringList(texts.iter().map(String::as_str).collect()),
        }
    }
}
