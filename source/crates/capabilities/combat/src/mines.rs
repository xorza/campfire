use core::num::NonZeroI64;
use core::ops::ControlFlow;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Changed, With, Without};
use bevy_ecs::system::{Local, Query, Res, ResMut};
use bevy_ecs::world::World;
use campfire_actions::{ActionBook, Targets};
use campfire_common::Tick;
use campfire_declarations::ById;
use campfire_geometry::Placed;
use campfire_math::{Distance, Num, RngStream, Rounding, Vec3};
use campfire_script::LivingUnit;
use campfire_sim::{
    Keyed, MatchRate, Ordered, Position, SimComponent, SimRng, SimWorld, StableId, TickClock,
};
use campfire_states::{NotSent, Replication};
use campfire_stats::UnitStats;
use campfire_units::{
    Acting, Body, Dead, Due, Layer, Life, Orphaned, Owner, Unfinished, UnitEntity, UnitsNear,
    UnitsWorld,
};
use campfire_values::{ActionId, Allegiance, TagSet, Team, UnitTags, UnitType};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::damage::{Damage, DamageCause};
use crate::damage_pass::DamagePass;
use crate::held_hits::{HeldHits, HeldStrike};
use crate::mine_spec::MineSpec;
use crate::own_shot::{OwnShot, ShotAt};
use crate::pass_queue::{PassEntry, PassQueue};
use crate::shot_end::ShotEnd;
use crate::splash_shot::SplashShot;
use crate::swell::SwellShare;
use crate::weapon::Weapon;

/// The random stream the shots its touchers set off draw their rolls from, for its mine in its
/// tick.
const TOUCH_STREAM: RngStream = RngStream::new("combat.mine_touch");

/// The random stream the shots a fall of its life sets off draw their rolls from, for its mine in
/// its tick.
const FALL_STREAM: RngStream = RngStream::new("combat.mine_fall");

/// The mines a unit of a type of `combat.mine` holds, and where each unit that touches it stood
/// as it last set one off, by stable id, as `MinefieldBehavior` keeps its `m_detonators`; a unit
/// that no longer touches it leaves the list, so it holds at most the units that touch it
/// (04-capabilities/combat.md, A mine is a unit its toucher sets off). It comes whole with its
/// unit's spawn. State of the server alone.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mines {
    left: u16,
    touched: Vec<Touch>,
}

/// A unit that touches a mine, and where it stood.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Touch {
    unit: StableId,
    at: Vec3,
}

/// What the touch pass reads of a mine.
type MineUnit = (
    Entity,
    &'static StableId,
    (
        &'static Position,
        Option<&'static Body>,
        Option<&'static UnitTags>,
    ),
    (&'static UnitType, &'static Team, Option<&'static Owner>),
    (
        Option<&'static UnitStats>,
        Option<&'static Life>,
        Option<&'static Orphaned>,
    ),
    &'static mut Mines,
);

/// What the drain reads of an orphaned mine.
type DrainedMine = (
    Entity,
    &'static StableId,
    &'static UnitType,
    &'static Life,
    &'static mut Mines,
);

/// What the fall pass reads of a mine whose life changed.
type FallingMine = (
    Entity,
    &'static StableId,
    &'static Position,
    (&'static UnitType, &'static Team, Option<&'static Owner>),
    (Option<&'static UnitStats>, &'static Life),
    &'static mut Mines,
);

impl Mines {
    /// The mines of a unit of `spec` as it spawns: all of them, and no toucher.
    pub(crate) const fn full(spec: &MineSpec) -> Self {
        Self {
            left: spec.count.get(),
            touched: Vec::new(),
        }
    }

    /// The mines it holds.
    pub const fn left(&self) -> u16 {
        self.left
    }

    /// Sets off, after the units moved, each mine at each unit that touches it, while it holds a
    /// mine and its tags meet its attack's `when`, and forgets each unit that no longer touches
    /// it, whether it holds a mine or not: of the units whose bodies touch its body, on its
    /// layer, of no mine, that may be a target and that its touchers select by how its team
    /// regards theirs and their tags, by stable id, each that sets it off for the first time or
    /// stands more than its `moved` from where it last set it off, as
    /// `MinefieldBehavior::onCollide` tests them. A detonation is its weapon's shot at the
    /// toucher, about the point of the mine's body nearest it, as `clipPointToFootprint` clips it,
    /// with the roll it draws, of the attack at the first rank whatever its period; then it holds
    /// a mine less, and spends its share of its life, by a damage of its `spend` kind of no source
    /// down to the life `MineSpec::life_of` gives, as `detonateOnce` lowers its health, no lower
    /// than the least life of an orphan its `MineSpec::least_of` gives. Every mine
    /// a pass visits each tick, as each unit's move may bring it to one, as Zero Hour tests each
    /// collision every frame.
    pub(crate) fn touch(
        (clock, rng, specs): (
            TickClock<'_>,
            Res<'_, SimRng>,
            Res<'_, ById<UnitType, MineSpec>>,
        ),
        (actions, weapons): (Res<'_, ActionBook>, Res<'_, ById<ActionId, Weapon>>),
        ((mut splashes, mut ends), mut queue, (mut touching, mut order)): (
            (
                ResMut<'_, Due<SplashShot>>,
                Option<ResMut<'_, Due<ShotEnd>>>,
            ),
            ResMut<'_, PassQueue>,
            (Local<'_, Vec<Touch>>, Local<'_, Ordered>),
        ),
        (targets, near, bodies): (
            Targets<'_, '_>,
            UnitsNear<'_>,
            Query<'_, '_, &Body, Without<Self>>,
        ),
        mut mines: Query<'_, '_, MineUnit, (Without<Dead>, Without<Unfinished>, Acting)>,
    ) {
        let now = clock.start();
        let ordered = mines.iter().map(|(entity, &id, ..)| Keyed { id, entity });
        for &Keyed { entity, .. } in order.sort(ordered) {
            let (
                _,
                &id,
                (position, body, tags),
                (&unit_type, &team, owner),
                (stats, life, orphan),
                mut mines,
            ) = mines.get_mut(entity).expect("a mine of the order");
            let spec = specs
                .get(unit_type)
                .expect("a unit of mines is of a type of a mine");
            let holder = tags.map_or(TagSet::NONE, |tags| tags.tags);
            let armed = actions
                .get(spec.action)
                .expect("a mine's attack is in the book")
                .usable_by(holder);
            let place = position.get();
            let shape = Body::shape_of(body);
            let from = Placed::new(place, shape);
            let layer = body.map_or(Layer::FIRST, |body| body.layer());
            touching.clear();
            near.current().visit_near(place, shape.bound(), |entry| {
                let touches = |unit: &LivingUnit| {
                    bodies
                        .get(entry.key)
                        .is_ok_and(|body| body.layer() == layer)
                        && spec
                            .touchers
                            .selects(targets.relation(team, unit.team), unit.tags)
                        && targets.reaches(from, Distance::ZERO, unit)
                };
                let unit = targets.target_at(entry.key);
                if let Some(unit) = unit.filter(|unit| unit.id != id && touches(unit)) {
                    touching.push(Touch {
                        unit: unit.id,
                        at: unit.position,
                    });
                }
                ControlFlow::Continue(())
            });
            touching.sort_unstable_by_key(|touch| touch.unit);
            let shot = OwnShot {
                source: id,
                unit_type,
                place,
                allegiance: Allegiance {
                    team,
                    owner: owner.map(|&owner| owner.player_slot()),
                },
                action: spec.action,
                weapon: weapons
                    .get(spec.action)
                    .expect("a mine's attack has a weapon"),
                stats: stats.map_or(&[][..], UnitStats::values),
                roll: Num::ZERO,
                swell: SwellShare::WHOLE,
            };
            let mut rolls = rng.open(TOUCH_STREAM, id);
            let mut life = life.copied();
            for touch in touching.iter().filter(|_| armed) {
                if mines.left == 0 {
                    break;
                }
                match mines
                    .touched
                    .binary_search_by_key(&touch.unit, |seen| seen.unit)
                {
                    Ok(at) if mines.touched[at].at.within(touch.at, spec.moved.get()) => continue,
                    Ok(at) => mines.touched[at].at = touch.at,
                    Err(at) => mines.touched.insert(at, *touch),
                }
                mines.left -= 1;
                let at = shape.nearest_point(place, touch.at);
                let shot = OwnShot {
                    roll: rolls.fraction(),
                    ..shot
                };
                shot.fire(
                    ShotAt::Unit {
                        unit: touch.unit,
                        at,
                    },
                    (&mut splashes, ends.as_deref_mut()),
                    &mut queue,
                    now,
                );
                if let Some(current) = &mut life {
                    let kept = spec.life_of(mines.left, current.max(), spec.least_of(orphan));
                    let spent = current.current() - kept;
                    if spent > Num::ZERO {
                        let spend = Damage {
                            source: None,
                            target: id,
                            amount: spent,
                            kind: spec.spend,
                            cause: DamageCause::Upkeep,
                            action: None,
                            depth: 0,
                            hit: None,
                        };
                        queue.push_damage(spend, now);
                        current.meter_mut().take(spent);
                    }
                }
            }
            let touches = |seen: &Touch| {
                touching
                    .binary_search_by_key(&seen.unit, |touch| touch.unit)
                    .is_ok()
            };
            if !mines.touched.iter().all(touches) {
                mines.touched.retain(touches);
            }
        }
    }

    /// Drains, before its touchers set it off, each living orphan of a mine of a `drain` by that
    /// share of its whole life a second, a tick's share, by a damage of its spend kind of no
    /// source, with the mines the drained life no longer holds gone with no detonation, as
    /// `MinefieldBehavior::onDamage` ditches the mines its own drain takes
    /// (04-capabilities/combat.md, A mine regrows while its maker stands). It visits the orphans
    /// alone.
    pub(crate) fn drain(
        (clock, rate, specs): (
            TickClock<'_>,
            Res<'_, MatchRate>,
            Res<'_, ById<UnitType, MineSpec>>,
        ),
        (mut queue, mut order): (ResMut<'_, PassQueue>, Local<'_, Ordered>),
        mut mines: Query<'_, '_, DrainedMine, (With<Orphaned>, Without<Dead>)>,
    ) {
        let now = clock.start();
        let hz = Num::from_int(NonZeroI64::from(rate.hz()).get()).expect("a tick rate is a number");
        let ordered = mines.iter().map(|(entity, &id, ..)| Keyed { id, entity });
        for &Keyed { entity, .. } in order.sort(ordered) {
            let (_, &id, &unit_type, &life, mut mines) =
                mines.get_mut(entity).expect("a mine of the order");
            let spec = specs
                .get(unit_type)
                .expect("a unit of mines is of a type of a mine");
            let Some(drain) = spec.drain else {
                continue;
            };
            // A drain past what a number holds takes more than any life.
            let amount = life
                .max()
                .checked_mul_div(drain, hz, Rounding::NearestEven)
                .unwrap_or_else(|| life.current());
            if amount <= Num::ZERO || life.current() <= Num::ZERO {
                continue;
            }
            let mut drained = life;
            drained.meter_mut().take(amount);
            let held = spec.held_falling(drained);
            if held < mines.left {
                mines.left = held;
            }
            let damage = Damage {
                source: None,
                target: id,
                amount,
                kind: spec.spend,
                cause: DamageCause::Upkeep,
                action: None,
                depth: 0,
                hit: None,
            };
            queue.push_damage(damage, now);
        }
    }

    /// Disarms `unit` as the effect applies in the tick that starts `now`: a mine of a least life
    /// loses every mine it holds with no detonation and its life down to its least, by a damage
    /// of its spend kind of no source, which its mines' fall then reads as no loss, as
    /// `MinefieldBehavior::disarm` does; a mine of none, and any other unit, ends its life with
    /// the tick, as `GameLogic::destroyObject` takes a mine that does not regenerate, a booby trap
    /// and a demo trap (04-capabilities/combat.md, A disarm is an effect).
    pub(crate) fn disarm(world: &mut World, unit: StableId, now: Tick) {
        let Some(entity) = world.entity_of(unit) else {
            return;
        };
        if world.get::<Dead>(entity).is_some() {
            return;
        }
        let spends = world.get::<UnitType>(entity).and_then(|&unit_type| {
            let spec = world
                .resource::<ById<UnitType, MineSpec>>()
                .get(unit_type)?;
            Some((spec.spend, spec.least?))
        });
        if let Some((spend, least)) = spends {
            let life = *world.get::<Life>(entity).expect("a mine has life");
            if let Some(mut mines) = world.get_mut::<Self>(entity) {
                mines.left = 0;
            }
            let amount = life.current() - least;
            if amount > Num::ZERO {
                let damage = Damage {
                    source: None,
                    target: unit,
                    amount,
                    kind: spend,
                    cause: DamageCause::Upkeep,
                    action: None,
                    depth: 0,
                    hit: None,
                };
                DamagePass::queue(world, PassEntry::Damage(damage));
            }
            return;
        }
        world.end_life(entity, now);
    }

    /// Makes each mine whose life changed since the last pass, after the tick's damage, hold the
    /// mines its life holds: one whose life fell past a mine's share sets off each mine it lost
    /// about its place, its weapon's splash, which lands in the next tick as a detonation's does,
    /// with the roll it draws, as `MinefieldBehavior::onDamage` detonates the mines its health
    /// lost, so a mine killed sets off every mine it held; one whose life rose past one holds it
    /// again, as `onHealing` gives it back. A weapon of no splash strikes no unit at its place.
    pub(crate) fn fall(
        (clock, rng, specs): (
            TickClock<'_>,
            Res<'_, SimRng>,
            Res<'_, ById<UnitType, MineSpec>>,
        ),
        (weapons, mut order): (Res<'_, ById<ActionId, Weapon>>, Local<'_, Ordered>),
        mut held: ResMut<'_, HeldHits>,
        mut mines: Query<'_, '_, FallingMine, (Changed<Life>, Without<Dead>)>,
    ) {
        let now = clock.start();
        let ordered = mines.iter().map(|(entity, &id, ..)| Keyed { id, entity });
        for &Keyed { entity, .. } in order.sort(ordered) {
            let (_, &id, position, (&unit_type, &team, owner), (stats, &life), mut mines) =
                mines.get_mut(entity).expect("a mine of the order");
            let spec = specs
                .get(unit_type)
                .expect("a unit of mines is of a type of a mine");
            let falling = spec.held_falling(life);
            if falling < mines.left {
                let lost = mines.left - falling;
                mines.left = falling;
                let place = position.get();
                let shot = OwnShot {
                    source: id,
                    unit_type,
                    place,
                    allegiance: Allegiance {
                        team,
                        owner: owner.map(|&owner| owner.player_slot()),
                    },
                    action: spec.action,
                    weapon: weapons
                        .get(spec.action)
                        .expect("a mine's attack has a weapon"),
                    stats: stats.map_or(&[][..], UnitStats::values),
                    roll: Num::ZERO,
                    swell: SwellShare::WHOLE,
                };
                let mut rolls = rng.open(FALL_STREAM, id);
                for _ in 0..lost {
                    let shot = OwnShot {
                        roll: rolls.fraction(),
                        ..shot
                    };
                    if let Some(splash) = shot.splash(place) {
                        held.hold(now, HeldStrike::Splash(splash));
                    }
                    if shot.weapon.ends {
                        held.hold(now, HeldStrike::End(shot.end(place)));
                    }
                    if let Some(suicide) = shot.suicide() {
                        held.hold(now, HeldStrike::Unit(suicide));
                    }
                }
                continue;
            }
            let rising = spec.held_rising(life);
            if rising > mines.left {
                mines.left = rising;
            }
        }
    }
}

impl SimComponent for Mines {
    const NAME: &'static str = "combat.mines";
    type Host = UnitEntity;

    // Of a unit of a type of a mine, its mines at most its count, each toucher once, by stable id.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let spec = world.get::<UnitType>(entity).and_then(|&unit_type| {
            world
                .get_resource::<ById<UnitType, MineSpec>>()?
                .get(unit_type)
        });
        spec.is_some_and(|spec| self.left <= spec.count.get())
            && self
                .touched
                .windows(2)
                .all(|pair| pair[0].unit < pair[1].unit)
    }
}

impl Replication for Mines {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
