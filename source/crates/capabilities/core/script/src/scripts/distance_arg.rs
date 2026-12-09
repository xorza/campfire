use campfire_math::{Distance, Num};
use campfire_values::EngineEnum;
use campfire_values::NameKind;

use crate::scripts::arg_ctx::ArgCtx;
use crate::scripts::error::{ApiError, Checked};
use crate::scripts::script_arg::ScriptArg;

/// `meters`, a number a script gives, as a distance, or the refusal of one below 0.
fn checked(meters: Num) -> Checked<Distance> {
    Distance::new(meters).ok_or_else(|| ApiError::NegativeRadius.fail().into())
}

/// A radius a script gives a query, a reveal or a reach; a number below 0 fails the call.
impl ScriptArg for Distance {
    type Raw = Num;
    type Int = i64;
    const NAME_KIND: Option<NameKind> = None;
    const ENUM: Option<EngineEnum> = None;
    const NUMBER: bool = true;
    const TYPE: &'static str = "Num";

    fn take(raw: Num, ctx: &ArgCtx<'_>) -> Checked<Self> {
        checked(Num::take(raw, ctx)?)
    }

    fn take_int(raw: i64, ctx: &ArgCtx<'_>) -> Checked<Self> {
        checked(Num::take_int(raw, ctx)?)
    }
}
