use std::num::NonZeroU8;

use bevy_ecs::world::World;
use campfire_actions::{
    ActionBook, ActionSlots, AttackAim, AttackTarget, ProgressDues, ShotDamage, SlotTimes,
};
use campfire_common::Ticks;
use campfire_declarations::ById;
use campfire_geometry::Shape;
use campfire_math::{Num, Vec3};
use campfire_script::{Effect, EffectKind, Frame};
use campfire_sim::{EntityIndex, Position, SimTick, SimWorld, StableId};
use campfire_stats::{Applier, UnitStats};
use campfire_units::{Body, Dead, Owner, Stuck, UnitsWorld};
use campfire_values::{
    ActionId, Allegiance, DamageKind, DeathKind, ModifierId, Rank, TagSet, Team, UnitTags, UnitType,
};

use crate::armed::Armed;
use crate::armor_book::ArmorBook;
use crate::damage::{Damage, DamageCause};
use crate::damage_pass::DamagePass;
use crate::heal::{Heal, HealCause};
use crate::held_hits::{HeldHits, HeldStrike};
use crate::mines::Mines;
use crate::pass_queue::PassEntry;
use crate::respawn::Respawn;
use crate::response_limits::ResponseLimits;
use crate::splash_shot::SplashShot;
use crate::swell::SwellShare;
use crate::weapon::Weapon;

/// A change to units' pools that a call queued, from its acting unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CombatEffect {
    /// The splash of `weapon` about a unit's place or at a point, from the acting unit, of the
    /// roll `roll`, held to go off at the next hits (04-capabilities/combat.md, A detonation is an
    /// effect).
    Detonate {
        about: Detonated,
        weapon: ActionId,
        roll: Num,
        past_host: bool,
    },
    /// `amount` of `kind` damage to `unit` from `source`, else from the acting unit, which joins
    /// the damage pass and kills of the death kind `death`.
    Damage {
        unit: StableId,
        amount: Num,
        kind: DamageKind,
        death: DeathKind,
        source: Option<StableId>,
    },
    /// A heal of `amount` to `unit`'s life pool, times one plus its `heal_scale` stat.
    Heal { unit: StableId, amount: Num },
    /// An extra attack of the acting unit on `unit`, with the weapon it would choose against
    /// `unit` (04-capabilities/combat.md, Combat chooses the weapon).
    AttackHit { unit: StableId },
    /// `unit`'s life taken whole, so it dies as the next Die stage finds it, with no killer.
    Kill { unit: StableId },
    /// `unit` disarmed: of a mine, its mines gone with no detonation, its life down to its least,
    /// or leaving with no death for none; any other leaving with no death
    /// (04-capabilities/combat.md, A disarm is an effect).
    Disarm { unit: StableId },
    /// `unit`'s responses of `kind` set off, as their limits were spent
    /// (04-capabilities/combat.md, A response may be set off).
    Respond { unit: StableId, kind: DamageKind },
    /// `aim`, a unit or the ground, the acting unit's attack target, held while the acting unit
    /// holds `modifier`, for `shots` shots when given (04-capabilities/combat.md, An ability may
    /// give its unit a target).
    Attack {
        aim: AttackAim,
        modifier: ModifierId,
        shots: Option<NonZeroU8>,
    },
    /// `unit`, dead and of a type that stays, back `ticks` after the call's tick starts.
    Respawn { unit: StableId, ticks: Ticks },
}

/// Where a detonation goes off: about a unit's place, or at a point, as an end reached
/// (04-capabilities/combat.md, A detonation may go off at a point).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Detonated {
    Unit(StableId),
    Point(Vec3),
}

/// From the call's acting unit and its ability, at its depth of the chain of combat events.
impl Effect for CombatEffect {
    const KIND: EffectKind = EffectKind::Change;

    /// Applies the effect, which the call in `frame` queued: from its acting unit, by its ability,
    /// at its chain depth, delivered by its hit. Damage and a heal join the pass's queue, and an
    /// extra attack queues the damage of the weapon the source would choose against its target,
    /// when it still has one.
    fn apply(self, world: &mut World, frame: &mut Frame) {
        let (source, action, depth) = (
            frame.running().acting(),
            frame.running().action(),
            frame.running().depth(),
        );
        let damage = |target, amount, kind, cause| Damage {
            source,
            target,
            amount,
            kind,
            cause,
            action,
            depth,
            hit: frame.running().hit(),
        };
        match self {
            Self::Damage {
                unit,
                amount,
                kind,
                death,
                source: named,
            } => {
                let allegiance = match named {
                    Some(named) => world.allegiance_of(named),
                    None => source.and_then(|_| frame.running().allegiance()),
                };
                let cause = DamageCause::Effect { death, allegiance };
                let damage = Damage {
                    source: named.or(source),
                    ..damage(unit, amount, kind, cause)
                };
                DamagePass::queue(world, PassEntry::Damage(damage));
            }
            Self::Heal { unit, amount } => {
                let heal = Heal {
                    source,
                    target: unit,
                    amount,
                    cause: HealCause::Effect,
                    action,
                    depth,
                };
                DamagePass::queue(world, PassEntry::Heal(heal));
            }
            Self::Kill { unit } => world.drain_life(unit),
            Self::Disarm { unit } => Mines::disarm(world, unit, frame.running().now),
            Self::Respond { unit, kind } => {
                let side = source.and_then(|_| frame.running().allegiance());
                ResponseLimits::set_off(world, unit, kind, Applier::own(source, side));
            }
            Self::Attack {
                aim,
                modifier,
                shots,
            } => {
                // A unit that died since its call, or a target that did, takes no target.
                let index = world.resource::<EntityIndex>();
                let living = |id| {
                    index
                        .get(id)
                        .filter(|&entity| !world.entity(entity).contains::<Dead>())
                };
                let source = source.expect("an ability's attack is its acting unit's");
                let Some(attacker) = living(source) else {
                    return;
                };
                if aim.unit().is_some_and(|unit| living(unit).is_none()) {
                    return;
                }
                let target = Some(AttackTarget::given(aim, modifier, shots));
                ProgressDues::change(world, source, attacker, |progress, dues| {
                    progress.set_attack_target(target, dues);
                });
            }
            Self::Respawn { unit, ticks } => {
                let entity = world.entity_of(unit);
                let entity = entity.expect("a dead unit that stays is in the world");
                let at = frame.running().now.after(ticks);
                world.entity_mut(entity).insert(Respawn { at });
            }
            Self::Detonate {
                about,
                weapon,
                roll,
                past_host,
            } => {
                let source = source.expect("an action's list runs for its acting unit");
                let allegiance = frame.running().allegiance();
                let allegiance =
                    allegiance.expect("an action's list runs for its caster's allegiance");
                let index = world.resource::<EntityIndex>();
                let acting = index.get(source);
                let weapons = world.resource::<ById<ActionId, Weapon>>();
                let shot = weapons
                    .get(weapon)
                    .expect("a detonation's weapon is an attack");
                // A splash at its source goes off about the acting unit, while it stands. One at a
                // point goes off there whether its source stands, as an attack's shot ends at its
                // point; one about a unit, while both stand, about the unit's host's body past its
                // host, while that stands.
                let place = |entity| {
                    let position = world.get::<Position>(entity);
                    position.expect("a unit has a position").get()
                };
                let at_source = shot.splash().is_some_and(|splash| splash.at_source);
                let (position, shape) = match about {
                    _ if at_source => {
                        let Some(acting) = acting else {
                            return;
                        };
                        (place(acting), Shape::POINT)
                    }
                    Detonated::Point(point) => (point, Shape::POINT),
                    Detonated::Unit(unit) => {
                        let (Some(entity), Some(_)) = (index.get(unit), acting) else {
                            return;
                        };
                        let host = past_host
                            .then(|| world.get::<Stuck>(entity))
                            .flatten()
                            .and_then(|stuck| index.get(stuck.host()));
                        match host {
                            Some(host) => (place(host), Body::shape_of(world.get::<Body>(host))),
                            None => (place(entity), Shape::POINT),
                        }
                    }
                };
                let stats = acting
                    .and_then(|acting| world.get::<UnitStats>(acting))
                    .map_or(&[][..], UnitStats::values);
                // A detonation fires its weapon at its first rank, as a pulse does.
                let rank = Rank::FIRST;
                let splash = SplashShot {
                    source,
                    allegiance,
                    damage: ShotDamage {
                        action: weapon,
                        rank,
                        amount: shot.damage(stats, rank),
                        outer: shot.outer_amount(stats, rank),
                        kind: shot.kind,
                        roll,
                    },
                    position,
                    shape,
                    kin: shot.kin(acting.and_then(|acting| world.get::<UnitType>(acting).copied())),
                    swell: SwellShare::WHOLE,
                };
                let cause = DamageCause::Attack {
                    roll,
                    rank,
                    allegiance,
                };
                let suicide = Damage::suicide(shot, source, weapon, cause);
                let now = world.resource::<SimTick>().start();
                let mut held = world.resource_mut::<HeldHits>();
                held.hold(now, HeldStrike::Splash(splash));
                if let Some(suicide) = suicide {
                    held.hold(now, HeldStrike::Unit(suicide));
                }
            }
            Self::AttackHit { unit: target } => {
                let index = world.resource::<EntityIndex>();
                let (Some(unit), Some(aimed)) = (
                    source.and_then(|source| index.get(source)),
                    index.get(target),
                ) else {
                    return;
                };
                let (Some(&team), Some(&aimed_team)) =
                    (world.get::<Team>(unit), world.get::<Team>(aimed))
                else {
                    return;
                };
                let tags = world
                    .get::<UnitTags>(aimed)
                    .map_or(TagSet::NONE, |tags| tags.tags);
                let selected = (world.relations().between(team, aimed_team), tags);
                let armor = ArmorBook::of_unit(world, aimed);
                let now = world.resource::<SimTick>().start();
                let unit = world.entity(unit);
                let book = world.resource::<ActionBook>();
                let weapons = world.resource::<ById<ActionId, Weapon>>();
                let stats = unit.get::<UnitStats>().map_or(&[][..], UnitStats::values);
                let chosen = unit.get::<ActionSlots>().and_then(|slots| {
                    let armed = Armed {
                        slots,
                        times: unit.get::<SlotTimes>(),
                        book,
                        weapons,
                        holder: unit
                            .get::<UnitTags>()
                            .map_or(TagSet::NONE, |tags| tags.tags),
                        stats,
                        now,
                    };
                    // An extra attack strikes at once, at any distance.
                    let slot = slots.slot(armed.choose(selected, armor, |_| true)?)?;
                    Some((slot, slot.rank?, weapons.get(slot.action?)?))
                });
                let Some((slot, rank, weapon)) = chosen else {
                    return;
                };
                let allegiance = Allegiance {
                    team,
                    owner: unit.get::<Owner>().map(|owner| owner.player_slot()),
                };
                let hit = Damage {
                    action: slot.action,
                    ..damage(
                        target,
                        weapon.damage(stats, rank),
                        weapon.kind,
                        DamageCause::ExtraAttack { rank, allegiance },
                    )
                };
                DamagePass::queue(world, PassEntry::Damage(hit));
            }
        }
    }
}
