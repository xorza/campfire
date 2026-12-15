#![expect(
    clippy::disallowed_methods,
    reason = "a derive of JsonSchema calls serde_json::to_value"
)]

use core::num::NonZeroU32;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A table of the app's last `seconds` samples of its vitals, at most the minute its ring holds
/// (02-engine-core.md, The console asks for vitals).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VitalsAsk {
    pub seconds: NonZeroU32,
}
