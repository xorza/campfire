use std::num::NonZeroU32;

use campfire_actions::ActionKeys;
use campfire_codec::{TomlTable, TomlValue};
use campfire_combat::AttackData;
use campfire_projectiles::ProjectileDeliveryData;
use campfire_values::TagFilterData;
use serde::Serialize;

/// An attack as the mode's data writes it, `[actions.weapon_<name>]` (09-zero-hour.md, A weapon
/// converts when it hits one target at once): its numbers, its clip, the projectile it fires,
/// the damage of its radius, its scatter, the pitches it reaches, and the speed of a weapon of
/// no projectile whose damage lands after its shot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImportedWeapon {
    pub(crate) keys: ActionKeys,
    pub(crate) attack: AttackData,
    /// The projectile it fires, when it fires one.
    pub(crate) delivery: Option<ProjectileDeliveryData>,
    /// The riders its hit kills in a garrison, when its projectile kills any.
    pub(crate) clear: Option<GarrisonClear>,
}

/// The riders a weapon's hit kills in a unit of `garrison`'s tags: up to `count` that `riders`
/// selects, as Zero Hour's `GarrisonHitKillCount` kills them (streams-fire-and-poison.md, A hit
/// may clear a container).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GarrisonClear {
    pub(crate) garrison: TagFilterData,
    pub(crate) count: NonZeroU32,
    pub(crate) riders: TagFilterData,
}

impl ImportedWeapon {
    /// Its table under `[actions]`, with its `on_hit` of its clear: the clear, of a unit its
    /// clear's garrison filter selects.
    pub(crate) fn table(&self) -> TomlTable {
        #[derive(Debug, Serialize)]
        struct First<'a> {
            first: [Case<'a>; 1],
        }
        #[derive(Debug, Serialize)]
        struct Case<'a> {
            when: &'a TagFilterData,
            then: [Then<'a>; 1],
        }
        #[derive(Debug, Serialize)]
        struct Then<'a> {
            clear: Clear<'a>,
        }
        #[derive(Debug, Serialize)]
        struct Clear<'a> {
            count: u32,
            riders: &'a TagFilterData,
        }
        let mut table = match &self.delivery {
            Some(delivery) => self.keys.table_delivering(&self.attack, delivery),
            None => self.keys.table(&self.attack),
        };
        if let Some(clear) = &self.clear {
            let on_hit = [First {
                first: [Case {
                    when: &clear.garrison,
                    then: [Then {
                        clear: Clear {
                            count: clear.count.get(),
                            riders: &clear.riders,
                        },
                    }],
                }],
            }];
            table.insert("on_hit".to_owned(), TomlValue::of(&on_hit));
        }
        table
    }
}
