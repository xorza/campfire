use campfire_values::ResourceId;
use serde::{Deserialize, Serialize};

/// An amount of one player resource, as an action's cost names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceAmount {
    pub resource: ResourceId,
    pub amount: i64,
}

impl ResourceAmount {
    /// Whether `paid` is what a price may make of `cost`: its resources, in their order, each of
    /// an amount of none or more, as a price scales the amounts alone, by a scale never below 0.
    pub fn priced(cost: &[Self], paid: &[Self]) -> bool {
        let resource = |amount: &Self| amount.resource;
        let same = cost.iter().map(resource).eq(paid.iter().map(resource));
        same && paid.iter().all(|paid| paid.amount >= 0)
    }
}
