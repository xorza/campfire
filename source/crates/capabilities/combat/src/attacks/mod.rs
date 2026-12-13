use bevy_ecs::query::{Has, Without};
use bevy_ecs::system::{Query, Res, ResMut};
use bevy_ecs::world::World;
use campfire_actions::{ActionBook, ActionProgress, ActionSlots, Purse};
use campfire_declarations::ById;
use campfire_players::{PlayerResources, PlayerRows};
use campfire_script::ScriptsWorld;
use campfire_stats::{ModifierEvents, PoolBook, UnitPoolsReadOnly};
use campfire_units::{Acting, Dead, Due, ForcedMove, Owner};
use campfire_values::{ActionId, Motion, UnitTags};

use crate::combat_event::CombatEvent;
use crate::volley::{GoingOff, Volley};
use crate::weapon::Weapon;
use crate::wielded::Wielded;

pub(crate) mod choosing;
pub(crate) mod hits;
pub(crate) mod starts;
pub(crate) mod striking;

/// The attacks of the tick that strike, collected in Hit for the scripts' events. The choice of
/// an attack's weapon, its start, its strike and its hits each have a module below this one.
#[derive(Debug)]
pub struct Attacks;

/// What tells whether a unit's attack strikes: its slots and what it has under way, its tags,
/// and what it pays the cost from.
type Attacker<'a> = (
    (&'a ActionSlots, &'a ActionProgress),
    Option<&'a UnitTags>,
    Has<ForcedMove>,
    UnitPoolsReadOnly,
    Option<&'a Owner>,
);

impl Attacks {
    /// Collects each attack of the tick's volley that strikes, by attacker's stable id, for
    /// `attack_events`, in a match that runs scripts.
    pub(crate) fn collect_attacks(
        (volley, (book, weapons), pools): (
            Res<'_, Volley>,
            (Res<'_, ActionBook>, Res<'_, ById<ActionId, Weapon>>),
            Option<Res<'_, PoolBook>>,
        ),
        attackers: Query<'_, '_, Attacker<'_>, (Without<Dead>, Acting)>,
        resources: PlayerRows<'_, '_, PlayerResources>,
        due: Option<ResMut<'_, Due<GoingOff>>>,
    ) {
        let Some(mut due) = due else {
            return;
        };
        let life = pools.as_deref().and_then(PoolBook::life);
        due.refill(volley.iter().filter(|off| {
            let Ok(((slots, progress), tags, forced, pools, owner)) = attackers.get(off.entity)
            else {
                return false;
            };
            let lives = pools.lives();
            let purse = Purse::of(pools.of(life), resources.of(owner));
            let wielded = Self::wielded(&book, &weapons, slots, progress);
            lives && wielded.strikes(tags, Motion::of(forced), purse)
        }));
    }

    /// Runs `on_attack` for each attack `collect_attacks` found striking, in its order, before any
    /// of them strikes or fires; not for one that does not strike.
    pub(crate) fn attack_events(world: &mut World) {
        let Some(mut due) = world.get_resource_mut::<Due<GoingOff>>() else {
            return;
        };
        let going = due.take();
        if let Some(events) = ModifierEvents::of(world).filter(|_| !going.is_empty()) {
            world.script_batch(|batch| {
                for &GoingOff {
                    attacker, target, ..
                } in &going
                {
                    let target = target.unit();
                    CombatEvent::Attack { attacker, target }.reach(&events, batch);
                }
            });
        }
        world.resource_mut::<Due<GoingOff>>().give_back(going);
    }

    /// The weapon of the attack `progress` has under way, of a unit with `slots`.
    fn wielded<'a>(
        book: &'a ActionBook,
        weapons: &'a ById<ActionId, Weapon>,
        slots: &ActionSlots,
        progress: &ActionProgress,
    ) -> Wielded<'a> {
        let underway = progress.in_progress().expect("an attack is under way");
        let slot = slots.slot(underway.slot()).expect("an attack's slot");
        let id = slot.action.expect("an attack's slot holds its weapon");
        let action = book.get(id).expect("a slot's action is in the book");
        let rank = slot.rank.expect("an attack's weapon is learned");
        Wielded {
            slot: underway.slot(),
            action: id,
            rank,
            weapon: weapons.get(id).expect("an attack's action is a weapon"),
            values: *action.values(rank),
            resource_cost: action.resource_cost(rank),
            projectile: action.delivery.map(|delivery| delivery.unit_type),
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use bevy_ecs::world::World;
    use campfire_actions::{
        ActionProgress, AttackAim, AttackTarget, InProgress, ProgressDues, SlotTimes,
    };
    use campfire_common::Tick;
    use campfire_sim::StableId;
    use campfire_sim::internals::SimWorldInternals;

    use crate::Combat;

    /// A unit's attack as the tests read it: its target, the tick the attack in its windup started
    /// in, and the first tick its weapon may attack again.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct Attack {
        target: Option<StableId>,
        started: Option<Tick>,
        ready_at: Tick,
    }

    impl Attack {
        /// The attack of unit `id` of `world`, whose one weapon sits in its first slot.
        pub fn of(world: &World, id: StableId) -> Self {
            let time = world.part::<SlotTimes>(id).slot(0).unwrap();
            let progress = world.part::<ActionProgress>(id);
            Self {
                target: progress.attack_target().and_then(AttackAim::unit),
                started: progress.in_progress().and_then(InProgress::started),
                ready_at: time.ready_at,
            }
        }

        pub const fn target(self) -> Option<StableId> {
            self.target
        }

        pub const fn started(self) -> Option<Tick> {
            self.started
        }

        pub const fn ready_at(self) -> Tick {
            self.ready_at
        }
    }

    impl Combat {
        /// Orders `attacker` to attack the enemy `target`.
        pub fn attack(world: &mut World, attacker: StableId, target: StableId) {
            Self::aim(world, attacker, AttackAim::Enemy(target));
        }

        /// Orders `attacker` to attack what `aim` names.
        pub fn aim(world: &mut World, attacker: StableId, aim: AttackAim) {
            ProgressDues::change_unit(world, attacker, |progress, dues| {
                progress.set_attack_target(Some(AttackTarget::ordered(aim)), dues);
            });
        }
    }
}
