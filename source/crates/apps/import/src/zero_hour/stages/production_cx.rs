use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::import_names::ProductionNames;
use crate::zero_hour::types::stores::Stores;

/// What a production's conversion reads and gives as it runs: the install's rules, the names of
/// the unit types it makes, and the stores, of the additions it gives them and of what it drops.
#[derive(Debug)]
pub(crate) struct ProductionCx<'r, 'a> {
    pub(crate) rules: &'r ZeroHourRules,
    pub(crate) names: &'a mut ProductionNames<'r>,
    pub(crate) stores: &'a mut Stores,
}
