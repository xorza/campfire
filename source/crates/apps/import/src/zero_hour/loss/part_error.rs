use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::loss::bone_drop_cause::BoneDropCause;
use crate::zero_hour::loss::effect_drop_cause::EffectDropCause;
use crate::zero_hour::loss::state_drop_cause::StateDropCause;

/// Why the conversion of a part of one object ends early (09-zero-hour.md, A fault of one object
/// drops its part): a fault of the object's own data, of the cause `C`, which drops the part alone
/// and which the part's owner counts, or an error that stops the import. No `ZeroHourError` is made
/// of one, so `?` carries it up to the function that owns the part and no further.
#[derive(Debug)]
pub(crate) enum PartError<C> {
    Dropped(C),
    Stopped(ZeroHourError),
}

impl<C, E: Into<ZeroHourError>> From<E> for PartError<C> {
    fn from(error: E) -> Self {
        Self::Stopped(error.into())
    }
}

impl From<StateDropCause> for PartError<StateDropCause> {
    fn from(cause: StateDropCause) -> Self {
        Self::Dropped(cause)
    }
}

impl From<BoneDropCause> for PartError<BoneDropCause> {
    fn from(cause: BoneDropCause) -> Self {
        Self::Dropped(cause)
    }
}

impl From<EffectDropCause> for PartError<EffectDropCause> {
    fn from(cause: EffectDropCause) -> Self {
        Self::Dropped(cause)
    }
}
