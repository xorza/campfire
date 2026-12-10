use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::modifiers::mode_modifiers::ModeModifiers;
use crate::zero_hour::types::additions::Additions;

/// What every stage of the import writes beside its own result, lent to one stage at a time: what
/// the stages give each unit type, the modifiers of the mode's data, and what the import does
/// not hold of the install (09-zero-hour.md, The stages give a type's sections to one store).
#[derive(Debug, Default)]
pub(crate) struct Stores {
    pub(crate) additions: Additions,
    pub(crate) modifiers: ModeModifiers,
    pub(crate) losses: LossLog,
}
