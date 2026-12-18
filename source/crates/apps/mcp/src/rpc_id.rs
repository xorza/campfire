use std::fmt::{self, Display, Formatter};

use serde::{Deserialize, Serialize};

/// The id of a JSON-RPC request, which its response echoes: an integer or a string, as MCP allows.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum RpcId {
    Number(i64),
    Text(String),
}

impl Display for RpcId {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(number) => Display::fmt(number, formatter),
            Self::Text(text) => write!(formatter, "{text:?}"),
        }
    }
}
