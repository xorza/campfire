use bevy_ecs::change_detection::Mut;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_declarations::ById;
use campfire_math::Num;
use campfire_sim::{SimComponent, SimWorld, StableId};
use campfire_states::{NotSent, Replication};
use campfire_stats::{Applier, Modifiers, Stats};
use campfire_units::{Dead, UnitEntity};
use campfire_values::{DamageKind, UnitType};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::responses::{Response, Responses};

/// What is left of each response's limit of its unit's type, in its type's order, and when a
/// damage of its kinds last reached the unit (04-capabilities/combat.md, A type answers the
/// damage it takes). It comes with its unit's spawn, each limit whole. State of the server alone,
/// as damage is.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ResponseLimits(Vec<ResponseLimit>);

/// A response's limit left, and the tick a damage of its kinds last reached its unit, none before
/// the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct ResponseLimit {
    left: Num,
    last: Option<Tick>,
}

/// A damage a response hears: its kind, the life it took, above 0, and its source, if the match
/// still holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HeardDamage {
    pub(crate) kind: DamageKind,
    pub(crate) taken: Num,
    pub(crate) from: Applier,
}

impl ResponseLimits {
    /// The limits of a unit of `responses` as it spawns: each whole.
    pub fn start(responses: &Responses) -> Self {
        let limits = responses.iter().map(|response| ResponseLimit {
            left: response.limit,
            last: None,
        });
        Self(limits.collect())
    }

    /// Answers `heard`, a damage that took life of `entity`, of `target`, and left it living, at
    /// `now`, by each response of its type of the damage's kind, in order: the limit is whole
    /// again when more than its window passed since the last such damage, which is now; then,
    /// unless the unit holds one of the response's modifiers or of those that spend it, as a
    /// burned object answers flame no more (04-capabilities/combat.md, A response may be spent for
    /// good), the damage takes its life from the limit, and at none or below the response applies
    /// its modifiers from the damage's source, the limit left as it is, as Zero Hour's
    /// `FlammableUpdate::onDamage` ignites an object neither aflame nor burned at its limit and
    /// refills it only past its expiration. A unit of no responses does nothing.
    pub(crate) fn answer(
        world: &mut World,
        entity: Entity,
        target: StableId,
        heard: HeardDamage,
        now: Tick,
    ) {
        let Some(&unit_type) = world.get::<UnitType>(entity) else {
            return;
        };
        let book = world.get_resource::<ById<UnitType, Responses>>();
        if book.is_none_or(|book| book.get(unit_type).is_none()) {
            return;
        }
        world.resource_scope(|world, book: Mut<'_, ById<UnitType, Responses>>| {
            let responses = book.get(unit_type).expect("a type of responses");
            for (at, response) in responses.iter().enumerate() {
                if !response.kinds.contains(&heard.kind) {
                    continue;
                }
                let held = Self::held(world, entity, response);
                let mut limits = world
                    .get_mut::<Self>(entity)
                    .expect("a unit of a type of responses holds their limits");
                let limit = &mut limits.0[at];
                let lapsed = limit.last.is_none_or(|last| {
                    now.since(last).is_some_and(|since| since > response.window)
                });
                if lapsed {
                    limit.left = response.limit;
                }
                limit.last = Some(now);
                if held {
                    continue;
                }
                limit.left = limit.left.checked_sub(heard.taken).unwrap_or(Num::MIN);
                if limit.left > Num::ZERO {
                    continue;
                }
                for &modifier in &response.modifiers {
                    Stats::apply_by(world, target, modifier, heard.from);
                }
            }
        });
    }

    /// Sets off each response of the type of `unit` that answers `kind` as its
    /// limit were spent, its limit left as it is: its modifiers apply by `from` unless the unit holds one
    /// of them or of those that spend it, as Zero Hour's `FlammableUpdate::tryToIgnite` sets
    /// aflame only an object neither aflame nor burned (04-capabilities/combat.md, A response may
    /// be set off). A unit gone or dead, or of no responses, does nothing.
    pub(crate) fn set_off(world: &mut World, unit: StableId, kind: DamageKind, from: Applier) {
        let Some(entity) = world.entity_of(unit) else {
            return;
        };
        if world.get::<Dead>(entity).is_some() {
            return;
        }
        let Some(&unit_type) = world.get::<UnitType>(entity) else {
            return;
        };
        let book = world.get_resource::<ById<UnitType, Responses>>();
        if book.is_none_or(|book| book.get(unit_type).is_none()) {
            return;
        }
        world.resource_scope(|world, book: Mut<'_, ById<UnitType, Responses>>| {
            let responses = book.get(unit_type).expect("a type of responses");
            for response in responses {
                if !response.kinds.contains(&kind) || Self::held(world, entity, response) {
                    continue;
                }
                for &modifier in &response.modifiers {
                    Stats::apply_by(world, unit, modifier, from);
                }
            }
        });
    }

    /// Whether `entity` holds one of `response`'s modifiers, or of those that spend it, which
    /// stop it (04-capabilities/combat.md, A response may be spent for good).
    fn held(world: &World, entity: Entity, response: &Response) -> bool {
        world.get::<Modifiers>(entity).is_some_and(|modifiers| {
            modifiers
                .stacked()
                .any(|id| response.modifiers.contains(&id) || response.spent_by.contains(&id))
        })
    }
}

impl SimComponent for ResponseLimits {
    const NAME: &'static str = "combat.response_limits";
    type Host = UnitEntity;

    // A unit's limits are its type's responses', one each, none above its response's limit; its
    // decode keeps each tick within the limit.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let responses = world.get::<UnitType>(entity).and_then(|&unit_type| {
            world
                .get_resource::<ById<UnitType, Responses>>()?
                .get(unit_type)
        });
        responses.is_some_and(|responses| {
            responses.len() == self.0.len()
                && responses
                    .iter()
                    .zip(&self.0)
                    .all(|(response, limit)| limit.left <= response.limit)
        })
    }
}

impl Replication for ResponseLimits {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
