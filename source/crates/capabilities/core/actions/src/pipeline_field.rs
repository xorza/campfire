use campfire_common::NamedEnum;

/// A field of an action's data that the pipeline runs for every kind that takes it, beside the
/// name and the targeting every action gives, and the kind's own section: each key of
/// `ActionKeys` but those two, its delivery and its lists, by the name data writes it by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, NamedEnum)]
pub enum PipelineField {
    Script,
    Range,
    MinRange,
    ClearLine,
    CooldownMs,
    Cost,
    WindupMs,
    ClampToRange,
    Trips,
    Toggle,
    Channel,
    Hold,
    Charges,
    Charging,
    Passive,
    CooldownHolder,
    CooldownOf,
    StartsCooling,
    CooldownWaits,
    Public,
    Delivery,
    Params,
    OnResolve,
    OnHit,
    OnEnd,
    OnChannelTick,
}

impl PipelineField {
    /// Whether another field's take decides it: a minimum range and a clear line a range's.
    pub(crate) const fn follows(self) -> bool {
        matches!(self, Self::MinRange | Self::ClearLine)
    }
}
