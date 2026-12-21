use bevy_ecs::change_detection::Mut;
use bevy_ecs::entity::Entity;
use bevy_ecs::system::Local;
use bevy_ecs::world::World;
use campfire_actions::{
    ActionBook, ActionProgress, ActionTarget, EffectListBook, ListCall, ListHook, ListsOf,
    ProgressDues,
};
use campfire_common::Tick;
use campfire_declarations::{BookWorld, ById};
use campfire_math::{Num, Rounding};
use campfire_script::{
    ActionCast, CallStart, CastCall, Ctx, Hook, HookAnswer, HookDecl, ScriptBatch, ScriptRole,
    ScriptsWorld,
};
use campfire_sim::{EntityIndex, SimTick, SimWorld, StableId};
use campfire_stats::{
    Applier, CarriedMut, ModifierBook, ModifierClocks, ModifierEvents, ModifierHooks, Stats,
    StatsWorld, UnitStats,
};
use campfire_units::{
    BreakTicks, DamageHit, DamageHits, DeathRecord, Deaths, Fallen, Life, Owner, StatId, TagEffect,
    UnitsWorld,
};
use campfire_values::{ActionId, Block, DamageKind, DeathKind, NameId, UnitTags, UnitType};

use crate::armor_book::ArmorBook;
use crate::combat_book::CombatBook;
use crate::combat_event::CombatEvent;
use crate::damage::{Damage, WeaponHit};
use crate::damage_handle::DamageHandle;
use crate::heal::{Heal, HealCause};
use crate::heal_handle::HealHandle;
use crate::in_second_life::InSecondLife;
use crate::last_damage::LastDamage;
use crate::next_damage::NextDamage;
use crate::pass_queue::{PassEntry, PassQueue};
use crate::player_attackers::PlayerAttackers;
use crate::recent_attack::RecentAttack;
use crate::recent_attackers::RecentAttackers;
use crate::response_limits::{HeardDamage, ResponseLimits};
use crate::second_life::SecondLife;
use crate::type_struck::TypeStruck;
use crate::undying::Undying;
use crate::weapon::Weapon;
use crate::weighers::{Weigh, Weighers};

/// The tick's damage pass: the queue of damage and heals, dealt in order, with the combat events
/// they cause.
#[derive(Debug)]
pub struct DamagePass;

/// What a damage of the pass did: nothing, as to a unit at zero life or an invulnerable one;
/// damage; or a kill, which the tick's deaths record at `death`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Landed {
    Nothing,
    Taken,
    Killed { death: usize },
}

/// What the pass runs in: the world alone, for a match with none of its scripts, or a script
/// batch.
#[derive(Debug)]
enum PassRun<'a, 'w> {
    Plain(&'a mut World),
    Scripted(&'a mut ScriptBatch<'w>),
}

impl<'w> PassRun<'_, 'w> {
    const fn world(&mut self) -> &mut World {
        match self {
            PassRun::Plain(world) => world,
            PassRun::Scripted(batch) => batch.world(),
        }
    }

    const fn batch(&mut self) -> Option<&mut ScriptBatch<'w>> {
        match self {
            PassRun::Plain(_) => None,
            PassRun::Scripted(batch) => Some(batch),
        }
    }
}

/// What the pass keeps between its runs: the assisters of a death, then of the kill whose events
/// run.
#[derive(Debug, Default)]
pub(crate) struct DamageScratch {
    assisters: Vec<StableId>,
}

/// `calc_damage(ctx, d)`: the mode's pure hook that gives a damage's amount.
#[derive(Debug)]
pub struct CalcDamage;

/// `calc_heal(ctx, h)`: the mode's pure hook that gives a heal's amount before the heal scale.
#[derive(Debug)]
pub struct CalcHeal;

impl HookDecl for CalcDamage {
    const NAME: &'static str = "calc_damage";
    const ANSWERS: HookAnswer = HookAnswer::Value;
    const ROLE: ScriptRole = ScriptRole::Mode;
    const PARAMS: &'static [&'static str] = &["ctx", "d"];
    type Args = (Ctx, DamageHandle);
}

impl HookDecl for CalcHeal {
    const NAME: &'static str = "calc_heal";
    const ANSWERS: HookAnswer = HookAnswer::Value;
    const ROLE: ScriptRole = ScriptRole::Mode;
    const PARAMS: &'static [&'static str] = &["ctx", "h"];
    type Args = (Ctx, HealHandle);
}

impl DamagePass {
    /// Applies the tick's damage and heals in the queue's order, with the units as the pass began:
    /// each damage through the mode's `calc_damage` when it has one, then an attack's weapon's
    /// `on_hit` list, then its combat events, whose damage joins the end of the queue, and whose
    /// heals, as leech's, are dealt next; each heal through the mode's `calc_heal` when it has one.
    /// Damage to a unit that does not live, or to an invulnerable one, does nothing, and so does a
    /// heal of a unit that does not live.
    pub(crate) fn run(world: &mut World, mut scratch: Local<'_, DamageScratch>) {
        let now = world.resource::<SimTick>().start();
        world.resource_mut::<Deaths>().clear(now);
        world.resource_mut::<DamageHits>().clear();
        // Only a tick that carries entries writes the next tick's damage, which is state.
        if world.resource::<NextDamage>().is_empty() {
            world.resource_mut::<PassQueue>().begin([]);
        } else {
            world.resource_scope(|world, mut carried: Mut<'_, NextDamage>| {
                world.resource_mut::<PassQueue>().begin(carried.drain());
            });
        }
        let hooks = ModifierEvents::of(world);
        let weigh = world.resource::<Weighers>().get();
        if weigh.is_none() && hooks.is_none() {
            Self::drain(
                &mut PassRun::Plain(world),
                hooks.as_ref(),
                weigh,
                &mut scratch,
            );
        } else if !world.resource::<PassQueue>().is_empty() {
            world.script_batch(|batch| {
                let run = &mut PassRun::Scripted(batch);
                Self::drain(run, hooks.as_ref(), weigh, &mut scratch);
            });
        }
        world.resource_mut::<PassQueue>().end(now);
    }

    /// Queues `entry` for the tick's pass, or, once that ran, as a mode's hook deals one after
    /// it, for the next tick's, which deals it first.
    pub fn queue(world: &mut World, entry: PassEntry) {
        let now = world.resource::<SimTick>().start();
        let mut queue = world.resource_mut::<PassQueue>();
        if !queue.open_at(now) {
            world.resource_mut::<NextDamage>().push(entry);
            return;
        }
        match entry {
            PassEntry::Damage(damage) => queue.push_damage(damage, now),
            PassEntry::Heal(heal) => queue.push_heal(heal, now),
        }
    }

    /// Deals the queue's entries in order, with the pass's `hooks` and the mode's `weigh` when
    /// `run` runs them, and its buffers, `scratch`.
    fn drain(
        run: &mut PassRun<'_, '_>,
        hooks: Option<&ModifierHooks>,
        weigh: Option<Weigh>,
        scratch: &mut DamageScratch,
    ) {
        let now = run.world().resource::<SimTick>().start();
        while let Some(entry) = run.world().resource_mut::<PassQueue>().next() {
            let damage = match entry {
                PassEntry::Damage(damage) => damage,
                PassEntry::Heal(heal) => {
                    let Some(entity) = Self::living(run.world(), heal.target) else {
                        continue;
                    };
                    let amount = match (weigh, run.batch()) {
                        (Some(weigh), Some(batch)) => match (weigh.heal)(batch, heal) {
                            Ok(Some(amount)) => amount,
                            Err(error) => {
                                batch.record(Some(heal.target), Hook::of::<CalcHeal>(), &error);
                                heal.amount
                            }
                            Ok(None) => heal.amount,
                        },
                        _ => heal.amount,
                    };
                    Self::heal(run.world(), entity, amount);
                    continue;
                }
            };
            let Some(target) = Self::damageable(run.world(), damage.target) else {
                continue;
            };
            let damage = Damage {
                amount: Self::armored(run.world(), target, damage),
                ..damage
            };
            let amount = match (weigh, run.batch()) {
                (Some(weigh), Some(batch)) => match (weigh.damage)(batch, damage) {
                    Ok(Some(amount)) => amount,
                    Err(error) => {
                        batch.record(Some(damage.target), Hook::of::<CalcDamage>(), &error);
                        damage.amount
                    }
                    Ok(None) => damage.amount,
                },
                _ => damage.amount,
            };
            let weighed = Damage { amount, ..damage };
            let landed = Self::deal(run.world(), weighed, scratch);
            let Some(batch) = run.batch() else {
                continue;
            };
            if landed != Landed::Nothing {
                let ctx = batch.ctx().clone();
                Self::run_weapon_list(batch, &ctx, damage, now);
            }
            if let Some(events) = hooks {
                let dealt = Damage {
                    amount: amount.max(Num::ZERO),
                    ..damage
                };
                Self::answer(batch, events, dealt, landed, &mut scratch.assisters);
            }
        }
    }

    /// The entity of `id`, when it exists, the sim simulates it, it has a life and it lives, as
    /// `StatsWorld::lives` says: one that damage, heals and restores reach, and write. A
    /// predicting client writes none of a unit it holds as the server sent it, which
    /// `Unpredicted` hides.
    pub(super) fn living(world: &World, id: StableId) -> Option<Entity> {
        let entity = world.queried_entity_of(id)?;
        (world.get::<Life>(entity).is_some() && world.lives(entity)).then_some(entity)
    }

    /// What `damage` deals to `target` through the armor its type gives its tags, the whole for
    /// none, then through the mode's damage scale of its stats, when the mode names one, before
    /// the mode weighs it (04-capabilities/combat.md, A stat scales the damage a unit takes).
    fn armored(world: &World, target: Entity, damage: Damage) -> Num {
        let armored = ArmorBook::of_unit(world, target).map_or(damage.amount, |armor| {
            armor.take(damage.kind, damage.amount)
        });
        let scale = world.resource::<CombatBook>().damage_scale.as_ref();
        match (scale, world.get::<UnitStats>(target)) {
            (Some(scale), Some(stats)) => scale.take(stats.values(), damage.kind, armored),
            _ => armored,
        }
    }

    /// The entity of `id`, when it is living and its tags let damage reach it.
    fn damageable(world: &World, id: StableId) -> Option<Entity> {
        Self::living(world, id).filter(|&entity| {
            let tags = world.get::<UnitTags>(entity);
            !tags.is_some_and(|tags| tags.properties.blocks(Block::Damage))
        })
    }

    /// Runs the `on_hit` list of the weapon of `damage`, an attack's that reached its target, in
    /// one call: to the target, from the attacker, at the weapon's rank, with the attack's hit, one
    /// link down the chain of combat events, as a hook its events cause runs; its effects apply as
    /// a hook's do. A call at `ScriptLimits::CHAIN_DEPTH`, or one that fails, applies nothing and
    /// is recorded. Any other damage has no list.
    fn run_weapon_list(batch: &mut ScriptBatch<'_>, ctx: &Ctx, damage: Damage, now: Tick) {
        let (Some(WeaponHit { rank, allegiance }), Some(weapon)) =
            (damage.cause.weapon_hit(), damage.action)
        else {
            return;
        };
        let world = batch.world();
        if world
            .resource::<EffectListBook>()
            .of(ListsOf::Action(weapon, ListHook::OnHit))
            .is_empty()
        {
            return;
        }
        let source = damage
            .source
            .expect("an attack of a weapon names its attacker");
        let package = world
            .resource::<ActionBook>()
            .get(weapon)
            .expect("a weapon is in the book")
            .package;
        let cast = ActionCast {
            action: weapon,
            rank,
            caster: source,
            allegiance,
            package,
        };
        let start = CallStart::cast(
            CastCall {
                depth: damage.depth.saturating_add(1),
                hit: damage.hit,
                ..CastCall::of(cast)
            },
            now,
        );
        batch.answer(start, ListHook::OnHit.hook(), Some(source), |batch| {
            let call = ListCall {
                of: ListsOf::Action(weapon, ListHook::OnHit),
                reached: ActionTarget::Unit(damage.target),
            };
            EffectListBook::queue(batch.world(), call, ctx)
        });
    }

    /// Runs the events of `damage`, which `landed`, its amount after `calc_damage`: an attack's
    /// hit, the damage taken, then a kill's: the killer's, then the takedowns of the killer and
    /// each assister, by stable id, whom `assisters` holds while their hooks run.
    fn answer(
        batch: &mut ScriptBatch<'_>,
        events: &ModifierHooks,
        damage: Damage,
        landed: Landed,
        assisters: &mut Vec<StableId>,
    ) {
        if landed == Landed::Nothing {
            return;
        }
        if damage.cause.is_attack() {
            CombatEvent::AttackHit(damage).reach(events, batch);
        }
        CombatEvent::DamageTaken(damage).reach(events, batch);
        let Landed::Killed { death } = landed else {
            return;
        };
        let kill = batch.world().resource::<Deaths>().get(death);
        let killer = kill.killer;
        assisters.clear();
        assisters.extend_from_slice(kill.assisters);
        let (victim, depth) = (damage.target, damage.depth);
        if let Some(killer) = killer {
            CombatEvent::Kill {
                killer,
                victim,
                depth,
            }
            .reach(events, batch);
        }
        for unit in killer.into_iter().chain(assisters.iter().copied()) {
            CombatEvent::Takedown {
                unit,
                victim,
                depth,
            }
            .reach(events, batch);
        }
    }

    /// Whether `left` of a damage of `kind` would kill the unit of `entity`, living on its first
    /// life, of a type of a second life that the kind does not kill through.
    fn starts_second_life(world: &World, entity: Entity, kind: DamageKind, left: Num) -> bool {
        let unit = world.entity(entity);
        if unit.contains::<InSecondLife>() {
            return false;
        }
        let life = unit.get::<Life>().expect("a unit that takes damage");
        let lives = unit.get::<UnitType>().and_then(|&unit_type| {
            world
                .get_resource::<ById<UnitType, SecondLife>>()?
                .get(unit_type)
        });
        !life.is_empty()
            && left >= life.current()
            && lives.is_some_and(|lives| !lives.is_lethal(kind))
    }

    /// Deals `damage`, its amount weighed, in this tick, a negative amount as 0: more than 0 cuts a
    /// channel that damage interrupts, then shields absorb it, and the life pool takes the rest.
    /// The source is recorded as the target's attacker, and the player of the side it was dealt for
    /// as its last damage's (04-capabilities/combat.md, A unit keeps whose damage was last); when
    /// the damage took the target to zero,
    /// the source is its killer if it still exists, and the others that damaged it within the
    /// assist window assisted. A target the damage took life of and left living holds the mode's
    /// struck modifier anew, and its type's responses hear the damage (04-capabilities/combat.md,
    /// A type answers the damage it takes); of a stealth, the strike is recorded
    /// (04-capabilities/vision.md, A break comes by a contract). A living source heals by its
    /// `leech` stat, `attack` for an attack's damage and `other` for the rest, times the life
    /// taken. Each write follows the reads it needs, which go to `scratch`.
    fn deal(world: &mut World, damage: Damage, scratch: &mut DamageScratch) -> Landed {
        let Some(entity) = Self::damageable(world, damage.target) else {
            return Landed::Nothing;
        };
        let now = world.resource::<SimTick>().start();
        let index = world.resource::<EntityIndex>();
        let source = damage.source.filter(|&source| index.get(source).is_some());
        let source_type = (source.and_then(|source| index.get(source)))
            .and_then(|source| world.get::<UnitType>(source).copied());
        let mut left = damage.amount.max(Num::ZERO);
        let progress = world.get::<ActionProgress>(entity);
        let book = world.resource::<ActionBook>();
        if left > Num::ZERO && progress.is_some_and(|progress| progress.damage_cuts(book)) {
            ProgressDues::change(world, damage.target, entity, |progress, dues| {
                progress.cut_channel(dues);
            })
            .expect("a unit whose channel runs");
        }
        let clocks = world.get::<ModifierClocks>(entity);
        if clocks.is_some_and(ModifierClocks::is_shielded) {
            let takes_effect = TagEffect::of(world, entity);
            let absorbed = world.with_book(|world, book: &ModifierBook| {
                CarriedMut::with(world, entity, |carried| {
                    carried.absorb(left, |id| takes_effect.takes(book.tags(id)))
                })
            });
            left = absorbed.unwrap_or(left);
        }
        let living = |world: &World| {
            let life = world.get::<Life>(entity);
            !life.expect("a unit that takes damage").is_empty()
        };
        // The first damage that would kill a unit of a second life leaves it the least life, then
        // its life whole, and the second life's modifier raises its maximum, and its life by as
        // much, as the tick's stats refresh (04-capabilities/combat.md, A type may live twice).
        let second_life =
            left > Num::ZERO && Self::starts_second_life(world, entity, damage.kind, left);
        if second_life {
            let life = world.get::<Life>(entity).expect("a unit that takes damage");
            left = life.current() - Num::EPSILON;
        }
        // An undying unit takes no damage past its floor but of a lethal kind
        // (04-capabilities/combat.md, A type may be undying).
        let undying = world.get::<UnitType>(entity).and_then(|&unit_type| {
            world
                .get_resource::<ById<UnitType, Undying>>()?
                .get(unit_type)
        });
        if let Some(undying) = undying {
            let life = world.get::<Life>(entity).expect("a unit that takes damage");
            left = undying.bound(damage.kind, life.current(), left);
        }
        // A write marks the life changed, so damage that takes nothing writes nothing.
        let taken = if left > Num::ZERO && living(world) {
            let mut life = world
                .get_mut::<Life>(entity)
                .expect("a unit that takes damage");
            life.take(left)
        } else {
            Num::ZERO
        };
        if second_life {
            world
                .get_mut::<Life>(entity)
                .expect("a unit that takes damage")
                .fill();
            world.entity_mut(entity).insert(InSecondLife);
        }
        let killed = !living(world);
        // The side it was dealt for, or its living source's, as an upkeep's.
        let side = (damage.cause.side()).or_else(|| world.allegiance_of(source?));
        // From no source, so that every damage renews one instance (04-capabilities/combat.md, A
        // struck unit holds a modifier for a time; 04-capabilities/combat.md, A type may hold its
        // own struck modifier).
        if taken > Num::ZERO && !killed {
            let struck = world.resource::<CombatBook>().struck;
            if let Some(struck) = struck {
                Stats::apply(world, damage.target, struck, None);
            }
            let own = world.get::<UnitType>(entity).and_then(|&unit_type| {
                let book = world.resource::<ById<UnitType, TypeStruck>>();
                book.get(unit_type).copied()
            });
            if let Some(TypeStruck(own)) = own {
                Stats::apply(world, damage.target, own, None);
            }
            // From its source, gone or not, for the side it was dealt for; an upkeep for its
            // living source's.
            let heard = HeardDamage {
                kind: damage.kind,
                taken,
                from: Applier::own(damage.source, side),
            };
            ResponseLimits::answer(world, entity, damage.target, heard, now);
        }
        if taken > Num::ZERO
            && let Some(mut ticks) = world.get_mut::<BreakTicks>(entity)
        {
            ticks.strike(now);
        }
        let last = LastDamage {
            player: side.and_then(|side| side.owner),
            unit_type: source_type,
        };
        if let Some(mut attackers) = world.get_mut::<RecentAttackers>(entity) {
            attackers.take_damage(last);
        }
        let owner = world.get::<Owner>(entity).map(|owner| owner.player_slot());
        if let (Some(player_slot), Some(by)) = (owner, last.player) {
            PlayerAttackers::record(world, player_slot, by);
        }
        if let Some(source) = source {
            let target = damage.target;
            world
                .resource_mut::<DamageHits>()
                .push(DamageHit { target, source });
            let kept = world.resource::<CombatBook>().attackers_kept;
            world.resource_scope(|world, index: Mut<'_, EntityIndex>| {
                if let Some(mut attackers) = world.get_mut::<RecentAttackers>(entity) {
                    let strike = RecentAttack { source, tick: now };
                    attackers.record(strike, &index, kept);
                }
            });
        }
        let death = killed.then(|| {
            let window = world.resource::<CombatBook>().assist_window;
            let index = world.resource::<EntityIndex>();
            let assisted = |attack: &RecentAttack| {
                let within = window
                    .zip(now.since(attack.tick))
                    .is_some_and(|(window, since)| since <= window);
                let exists = index.get(attack.source).is_some();
                Some(attack.source) != damage.source && within && exists
            };
            let assisters = world
                .get::<RecentAttackers>(entity)
                .into_iter()
                .flat_map(RecentAttackers::iter)
                .filter(assisted)
                .map(|attack| attack.source);
            scratch.assisters.clear();
            scratch.assisters.extend(assisters);
            // What the damage passed the life by, of the most life, as Zero Hour's
            // `getProbabilityModifier` weighs a slow death by its overkill.
            let most = world
                .get::<Life>(entity)
                .expect("a unit that takes damage")
                .max();
            let overkill = (left - taken).checked_div(most, Rounding::NearestEven);
            let record = DeathRecord {
                fallen: Fallen::of(world.entity(entity)),
                killer: source,
                kind: world
                    .get_resource::<ById<ActionId, Weapon>>()
                    .map_or(DeathKind::FIRST, |weapons| damage.death(weapons)),
                overkill: overkill.unwrap_or(Num::ZERO),
            };
            let mut deaths = world.resource_mut::<Deaths>();
            deaths.push(record, scratch.assisters.iter().copied())
        });
        if let Some((id, entity)) =
            source.and_then(|id| Self::living(world, id).map(|entity| (id, entity)))
        {
            let book = world.resource::<CombatBook>();
            let stat = if damage.cause.is_attack() {
                book.leech_attack
            } else {
                book.leech_other
            };
            let amount =
                taken.saturating_mul(Self::stat(world, entity, stat), Rounding::NearestEven);
            if amount > Num::ZERO {
                let heal = Heal {
                    source: Some(id),
                    target: id,
                    amount,
                    cause: HealCause::Leech,
                    action: damage.action,
                    depth: damage.depth,
                };
                world.resource_mut::<PassQueue>().push_heal(heal, now);
            }
        }
        death.map_or(Landed::Taken, |death| Landed::Killed { death })
    }

    /// Heals the life pool of `entity`, a living unit, by `amount` times one plus its
    /// `heal_scale` stat.
    pub(super) fn heal(world: &mut World, entity: Entity, amount: Num) {
        let heal_scale = world.resource::<CombatBook>().heal_scale;
        let scale = Self::stat(world, entity, heal_scale);
        let received = Num::ONE.checked_add(scale).unwrap_or(Num::MAX);
        let amount = amount.saturating_mul(received, Rounding::NearestEven);
        if amount > Num::ZERO {
            let mut life = world.get_mut::<Life>(entity).expect("a living unit");
            life.add(amount);
        }
    }

    /// `entity`'s value of the stat at `stat` among the stats; 0 when `[combat]` binds none, or
    /// the unit has no stats.
    fn stat(world: &World, entity: Entity, stat: Option<StatId>) -> Num {
        let values = world.get::<UnitStats>(entity);
        stat.zip(values)
            .map_or(Num::ZERO, |(at, values)| values.values()[at.index()])
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use bevy_ecs::world::World;
    use campfire_math::Num;
    use campfire_sim::StableId;

    use crate::Combat;
    use crate::damage_pass::DamagePass;

    impl Combat {
        /// Heals `id` at once, as the pass heals it, when it exists and its life is above zero.
        pub fn heal_unit(world: &mut World, id: StableId, amount: impl Into<Num>) {
            let amount = amount.into();
            if let Some(entity) = DamagePass::living(world, id) {
                DamagePass::heal(world, entity, amount);
            }
        }
    }
}
