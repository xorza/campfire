use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::Without;
use bevy_ecs::system::{Query, Res};
use bevy_ecs::world::World;
use campfire_sim::{EntityIndex, SimComponent};
use campfire_states::{NotSent, Replication};
use campfire_stats::Hold;
use campfire_units::{Dead, UnitEntity};
use campfire_values::{ModifierId, TagSet, UnitTags, UnitType};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::fired_units::{FiredUnit, FiredUnits};
use crate::part_hold::PartHold;
use crate::target_modifier_book::TargetModifierBook;

/// The target modifiers a unit holds, a bit each by its place among the mode's, as the tags of the
/// target it fired at last chose them: each shot sets them again, as Zero Hour's
/// `FiringTracker::shotFired` sets and clears `TARGET_FAERIE_FIRE`
/// (projectiles-that-can-be-shot.md, An attacker may gain by its target's tags). Every unit with
/// slots holds it on a server's match, as Bevy's required component; a client never holds it, as
/// its modifiers come from the server.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TargetGains(u32);

impl TargetGains {
    /// Sets the gains of each unit this tick's strikes fired from by what it fired at, on the
    /// server, after the strikes and before their record takes them: each modifier of `book` whose
    /// `when` selects its target's tags; none of a shot at the ground or at a target gone, which
    /// holds no tags (projectiles-that-can-be-shot.md, An attacker may gain by its target's tags).
    pub(crate) fn gain(
        (book, index, fired): (
            Res<'_, TargetModifierBook>,
            Res<'_, EntityIndex>,
            Res<'_, FiredUnits>,
        ),
        targets: Query<'_, '_, Option<&UnitTags>, Without<Dead>>,
        mut units: Query<'_, '_, &mut Self>,
    ) {
        for &FiredUnit { unit, target, .. } in fired.iter() {
            let aimed = target.unit().and_then(|target| index.get(target));
            let tags = aimed.and_then(|target| targets.get(target).ok());
            let tags = tags.map(|tags| tags.map_or_else(TagSet::default, |tags| tags.tags));
            let gains = tags.map_or_else(Self::default, |tags| book.selecting(tags).collect());
            if let Ok(mut held) = units.get_mut(unit) {
                held.set_if_neq(gains);
            }
        }
    }
}

impl FromIterator<usize> for TargetGains {
    /// The gains of the modifiers at each place, each below `TargetModifierBook::MOST`.
    fn from_iter<I: IntoIterator<Item = usize>>(iter: I) -> Self {
        Self(iter.into_iter().fold(0, |bits, at| {
            assert!(
                at < TargetModifierBook::MOST,
                "a target modifier's place {at}"
            );
            bits | (1 << at)
        }))
    }
}

impl PartHold for TargetGains {
    const HOLD: Hold = Hold::Target;
    type Book = TargetModifierBook;

    fn wanted(&self, book: &TargetModifierBook, _: UnitType, wanted: &mut Vec<ModifierId>) {
        let places = (0..book.len()).filter(|&at| self.0 & (1 << at) != 0);
        wanted.extend(places.map(|at| book.modifier(at)));
    }
}

impl SimComponent for TargetGains {
    const NAME: &'static str = "combat.target_gains";
    type Host = UnitEntity;

    // It holds a bit only for a target modifier the mode lists.
    fn check(&self, world: &World, _: Entity) -> bool {
        let listed = world.resource::<TargetModifierBook>().len();
        u32::try_from(listed)
            .ok()
            .and_then(|listed| self.0.checked_shr(listed))
            .is_none_or(|past| past == 0)
    }
}

impl Replication for TargetGains {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
