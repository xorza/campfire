use campfire_math::Num;
use campfire_values::{EngineEnum, NameKind};
use rhai::Dynamic;

use crate::script_host::num_api;
use crate::scripts::arg_ctx::ArgCtx;
use crate::scripts::error::Checked;
use crate::scripts::script_arg::ScriptArg;

/// A `Num` of a call beside another of it, each a `Num` or an integer on its own, as a vector's
/// coordinates are: a member's integer form takes its one `Num` argument as an integer, and this
/// one is told apart as it is taken. Any other value fails the call.
#[derive(Debug, Clone, Copy)]
pub struct ScriptNum(Num);

impl ScriptNum {
    pub const fn get(self) -> Num {
        self.0
    }
}

impl ScriptArg for ScriptNum {
    type Raw = Dynamic;
    type Int = Dynamic;
    const NAME_KIND: Option<NameKind> = None;
    const ENUM: Option<EngineEnum> = None;
    const NUMBER: bool = false;
    const TYPE: &'static str = Num::TYPE;

    fn take(raw: Dynamic, _: &ArgCtx<'_>) -> Checked<Self> {
        num_api::number(raw).map(Self)
    }

    fn take_int(raw: Dynamic, ctx: &ArgCtx<'_>) -> Checked<Self> {
        Self::take(raw, ctx)
    }
}
