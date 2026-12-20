use campfire_common::DeclaredName;
use serde::Serialize;

use crate::zero_hour::stages::production_import::script_button::ButtonGives;

/// What a map's script has a unit use: a button of `CommandButton.ini` its panel holds, or a special
/// power of `SpecialPower.ini` (campaign.md, A press is its unit's order).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ScriptPress {
    Button(String),
    Power(String),
}

/// What a script's press orders, of each unit type that takes it; none for one the package makes
/// nothing of.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct PressedOrders {
    pub(crate) orders: Vec<PressedOrder>,
}

/// What a press orders a unit of a type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct PressedOrder {
    pub(crate) unit_type: DeclaredName,
    #[serde(flatten)]
    pub(crate) gives: ButtonGives,
    pub(crate) takes: PressTakes,
    /// How a press of a special power fires it; none for another action.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) power: Option<PressedPower>,
}

/// What an order takes: nothing, a unit or a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PressTakes {
    None,
    Unit,
    Point,
}

/// A special power a script fires, whether it is ready and its science held or not (campaign.md, A
/// script's power fires at once).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct PressedPower {
    /// Whether it goes off at once, as a power with no windup that reaches the whole map does;
    /// another is its unit's ability, which the unit is ordered, as it walks up and winds up.
    pub(crate) at_once: bool,
    /// Whether its unit keeps its cooldown, as a script sets the countdown of such a power alone.
    pub(crate) own: bool,
}
