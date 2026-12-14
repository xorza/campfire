use campfire_math::Num;
use campfire_values::{AnyOf, FilterData};
use serde::Serialize;

/// An area type's section as the import writes it: its radius, how long after it lands it
/// reaches, how long it lasts, and the units it reaches, its enemies when none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct AreaWrite {
    pub(crate) radius: Num,
    #[serde(skip_serializing_if = "is_zero")]
    pub(crate) delay_ms: u64,
    #[serde(skip_serializing_if = "is_zero")]
    pub(crate) duration_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) affects: Option<AnyOf<FilterData>>,
}

/// Whether `ms` is 0, which data leaves out.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's test of a field to skip takes it by reference"
)]
const fn is_zero(ms: &u64) -> bool {
    *ms == 0
}
