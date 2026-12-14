use campfire_codec::TomlValue;
use campfire_common::DeclaredName;
use serde::Serialize;

use crate::zero_hour::stages::production_import::power_level::{self, PowerLevel};

/// A cast that takes the player resource `resource` from the player of the unit it is cast at
/// and gives it to its own: its own amount, or the first of `levels` whose tag its caster holds,
/// or all that player holds when it holds less (other-powers.md, A cash hack is a steal).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PowerSteal {
    pub(crate) resource: DeclaredName,
    pub(crate) own: u32,
    pub(crate) levels: Vec<PowerLevel<u32>>,
}

impl PowerSteal {
    /// Its `on_resolve`: the steal of its own amount, or of its levels' first its caster holds.
    pub(crate) fn on_resolve(&self) -> TomlValue {
        let levels: Vec<_> = (self.levels.iter())
            .map(|level| (&level.tag, self.list(level.then)))
            .collect();
        power_level::on_resolve(&self.list(self.own), &levels)
    }

    /// The list of a steal of `amount`, `[{ steal = { name, amount } }]`.
    fn list(&self, amount: u32) -> TomlValue {
        #[derive(Debug, Serialize)]
        struct Listed<'a> {
            steal: Steal<'a>,
        }
        #[derive(Debug, Serialize)]
        struct Steal<'a> {
            name: &'a DeclaredName,
            amount: u32,
        }
        TomlValue::of(&[Listed {
            steal: Steal {
                name: &self.resource,
                amount,
            },
        }])
    }
}
