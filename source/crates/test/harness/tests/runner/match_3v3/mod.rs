//! The MOBA 3v3 as its packages hold it, played by scripted players, plays a match with no
//! failed call that replays to the same state hashes: a skirmish of first blood, mend, haste and
//! a tower that turns on a diver; a camp whose wolf answers, resets past its leash and falls; the
//! lanes, where heroes farm the first waves; and heroes that learn ranks with their points. Each
//! rule's result is computed from the mode's numbers. The test pins the content's units and
//! values, so a change to the content changes it, by design. The match checkpoints as a server
//! does, and each segment replays from its own checkpoint. The shop and the showcase, in which
//! each hero at level 6 learns its ultimate, uses its items and casts each of its abilities, are
//! a case of their own, from their setup (02-engine-core.md, A rule's case starts from its
//! setup).

mod showcase;

use bevy_ecs::system::SystemState;
use bevy_ecs::world::World;
use campfire_actions::{ActionProgress, ActionSlot, ActionSlots, AttackAim, SlotKind};
use campfire_capabilities::{Match, MatchVitals, ProbeCounts, WorkSection};
use campfire_combat::Respawn;
use campfire_common::Tick;
use campfire_harness::{
    ArchetypeWatch, FixedMatch, MatchRecord, MatchUnits, Moba3v3, ScriptedMode,
};
use campfire_math::{Num, Vec3};
use campfire_mode::ModeParam;
use campfire_mode::internals::ModeWorldInternals;
use campfire_navigation::{CollisionWork, PathWalker, RouteBudget, RouteWork};
use campfire_progression::Points;
use campfire_protocol::SegmentCount;
use campfire_runner::SessionWorld;
use campfire_script::{ScriptHost, ScriptOperations, ScriptWork, StateValue};
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{EntityIndex, MatchRate, Position, SimWorld, StableId};
use campfire_stats::{Level, Stats};
use campfire_units::{Dead, Deaths, Life, Owner};
use campfire_values::{PackageIndex, Rank, Scalar, Team, UnitType};
use campfire_vitals::SampleWindow;

use crate::runner::moba::{gold, level_xp};

/// The ticks of the skirmish: the pick, the skirmish, the camp, and the first 400 ticks of the
/// first waves' fight, which begins in tick 2803.
const SKIRMISH: u64 = 3200;
/// The ticks the match plays: the skirmish, and the waves' fight to the fourth segment's end.
const TICKS: u64 = 4_000;
/// The ticks between two checkpoints, which the match takes before each multiple of it: 3 in
/// its 4,000 ticks.
const CHECKPOINT_EVERY: u64 = 1000;
/// The segments the match's seed chain holds: one before its first checkpoint and one after
/// each.
const SEGMENTS: SegmentCount = SegmentCount::new(4).unwrap();

#[derive(Debug)]
struct Run<'p> {
    fixed: FixedMatch,
    record: MatchRecord<'p>,
    /// The snapshot of each checkpoint, in order.
    snapshots: Vec<Vec<u8>>,
    /// Each unit after the tick the heroes spawn in, and after the one the first wave spawns in.
    at_pick_end: Vec<Unit>,
    at_first_wave: Vec<Unit>,
    deaths: Vec<Death>,
    seen: Seen,
}

/// A unit that died: in tick `tick`, felled by `killer` with `assisters`, and the tick it comes
/// back in, if its type stays.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Death {
    tick: u64,
    id: StableId,
    killer: Option<StableId>,
    assisters: Vec<StableId>,
    respawn: Option<Tick>,
}

/// What the run reads in the ticks its rules play out in.
#[derive(Debug, Default)]
struct Seen {
    /// Whether Husk holds haste after ticks 1400 and 1401.
    hasted: Vec<bool>,
    /// Gale's life after ticks 1878 to 1880.
    gale: Vec<Num>,
    /// After each of ticks 2190 to 2219, the target of the south's west outer tower, and
    /// Kensho's life.
    tower: Vec<(Option<StableId>, Num)>,
    /// Each hero's experience after tick 2312, when the skirmish's deaths have shared theirs.
    xp_after_skirmish: Vec<Num>,
    /// The south camp's wolf's target after tick 2460; how far from its camp it chases, in
    /// ticks 2500 to 2619; and its target and its place after tick 2640.
    wolf_answers: Option<StableId>,
    wolf_farthest: Num,
    wolf_home: Option<(Option<StableId>, Vec3)>,
    /// Each hero's experience after ticks 2993 and 2994, the wolf's fall.
    xp_at_wolf_fall: Vec<Vec<Num>>,
    /// Cinder's, Veil's and Rime's learning after ticks 1200, 1201 and 1900, in that order.
    learning: Vec<[Learning; 3]>,
    /// Each player's gold at the skirmish's end.
    gold: Vec<i64>,
}

/// A hero's learning as a tick left it: the ranks of its basic abilities and its ultimate, its
/// unspent points, and whether it is dead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Learning {
    ranks: [u8; 4],
    points: u32,
    dead: bool,
}

impl Learning {
    fn of(world: &World, hero: StableId) -> Self {
        let entity = world.entity_of(hero).unwrap();
        let unit = world.entity(entity);
        let slots = unit.get::<ActionSlots>().unwrap();
        Self {
            ranks: [0, 1, 2, 3].map(|slot| Rank::count(slots.slot(slot).unwrap().rank)),
            points: unit.get::<Points>().unwrap().get(),
            dead: unit.contains::<Dead>(),
        }
    }
}

/// A unit as a test sees it: its stable id, its team, its unit type, where it stands, who
/// controls it, whether it walks a lane, and its ability slots.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Unit {
    id: StableId,
    team: Team,
    kind: UnitType,
    position: Vec3,
    controller: Option<u32>,
    walks: bool,
    slots: Vec<ActionSlot>,
}

/// Player `slot`'s hero, as the pick's end spawned it.
fn hero_of(run: &Run<'_>, slot: u32) -> StableId {
    let hero = run
        .at_pick_end
        .iter()
        .find(|unit| unit.controller == Some(slot));
    hero.expect("each player has a hero").id
}

/// The mode param `name` of the MOBA, a number of milliseconds.
fn param_ms(moba: &ScriptedMode<Moba3v3>, name: &str) -> u64 {
    let ModeParam::Value(Scalar::Int(ms)) = moba.packages().data().params[name] else {
        panic!("{name} is a whole number");
    };
    u64::try_from(ms).unwrap()
}

fn units(game: &Match) -> Vec<Unit> {
    game.resource::<EntityIndex>()
        .iter()
        .filter_map(|(id, entity)| {
            let unit = game.entity(entity);
            Some(Unit {
                id,
                team: *unit.get::<Team>()?,
                kind: *unit.get::<UnitType>()?,
                position: unit.get::<Position>()?.get(),
                controller: unit.get::<Owner>().map(|owner| owner.player_slot().get()),
                walks: unit.contains::<PathWalker>(),
                slots: unit
                    .get::<ActionSlots>()
                    .map_or_else(Vec::new, |slots| slots.iter().collect()),
            })
        })
        .collect()
}

/// A match of `TICKS` ticks in which each player picks a hero and two spells before tick 0, and
/// then plays as the MOBA's script says.
fn run(moba: &ScriptedMode<Moba3v3>) -> Run<'_> {
    let mut fixed = moba.start();
    let mut record = MatchRecord::of(fixed.game_mut(), moba.packages(), Moba3v3::PLAYERS);
    let game = fixed.game();
    // A timer fires in the tick its time ends in. The pick's, set in tick 0, ends in the tick
    // before its count of ticks; the first wave's, set then, its own count later.
    let rate = *game.resource::<MatchRate>();
    let timer = |name| rate.ticks(param_ms(moba, name)).unwrap().get();
    let pick_end = timer("pick_ms") - 1;
    let first_wave = pick_end + timer("first_wave_ms");
    let (mut at_pick_end, mut at_first_wave) = (Vec::new(), Vec::new());
    let mut deaths = Vec::new();
    let mut seen = Seen::default();
    let mut watch = ArchetypeWatch::of(fixed.game_mut());
    let mut snapshots = Vec::new();
    for tick in 0..TICKS {
        if tick > 0 && tick % CHECKPOINT_EVERY == 0 {
            let mut snapshot = Vec::new();
            fixed.checkpoint(&mut snapshot);
            snapshots.push(snapshot);
        }
        moba.play_tick(&mut fixed);
        record.tick(fixed.game_mut());
        watch.tick(fixed.game(), tick);
        let game = fixed.game();
        deaths.extend(game.resource::<Deaths>().iter().map(|death| {
            Death {
                tick,
                id: death.fallen.id,
                killer: death.killer,
                assisters: death.assisters.to_vec(),
                respawn: game
                    .try_part::<Respawn>(death.fallen.id)
                    .map(|respawn| respawn.at),
            }
        }));
        if tick == pick_end {
            at_pick_end = units(game);
        } else if tick == first_wave {
            at_first_wave = units(game);
        }
        if (pick_end..SKIRMISH).contains(&tick) {
            seen.read(game, moba, tick);
        }
    }
    watch.assert_kept();
    fixed.game_mut().session_mut().reveal_seed();
    Run {
        fixed,
        record,
        snapshots,
        at_pick_end,
        at_first_wave,
        deaths,
        seen,
    }
}

impl Seen {
    /// Reads what tick `tick` of the 3v3 of `moba`, which `world` just ran, shows of the
    /// rules the script plays out.
    fn read(&mut self, world: &World, moba: &ScriptedMode<Moba3v3>, tick: u64) {
        let units = MatchUnits::of(world);
        let heroes = [0, 1, 2, 3, 4, 5].map(|slot| units.hero(slot));
        let [_, gale, husk, kensho, ..] = heroes;
        let target = |unit| {
            let entity = world.entity_of(unit).unwrap();
            world
                .get::<ActionProgress>(entity)
                .unwrap()
                .attack_target()
                .and_then(AttackAim::unit)
        };
        let xp = || heroes.map(|hero| level_xp(moba, world, hero)).to_vec();
        if [1400, 1401].contains(&tick) {
            let spells = moba
                .packages()
                .packages()
                .position(|view| view.package.header.name == "player-spells");
            let spells = PackageIndex::new(u16::try_from(spells.unwrap()).unwrap());
            let haste = Stats::modifier(world, spells, "haste").unwrap();
            let carried = Stats::carried_modifiers(world, husk);
            self.hasted.push(carried.iter().any(|&(id, _)| id == haste));
        }
        if (1878..=1880).contains(&tick) {
            self.gale.push(world.part::<Life>(gale).current());
        }
        if (2190..2220).contains(&tick) {
            let tower = units.spawned_at((-42, 0, 16));
            self.tower
                .push((target(tower), world.part::<Life>(kensho).current()));
        }
        if tick == 2312 {
            self.xp_after_skirmish = xp();
        }
        let wolf = units.spawned_at((-18, 0, 12));
        let home = Vec3::from((-18, 0, 12));
        match tick {
            2460 => self.wolf_answers = target(wolf),
            2500..2620 => {
                let away = units.position(wolf).distance(home);
                self.wolf_farthest = self.wolf_farthest.max(away);
            }
            2640 => self.wolf_home = Some((target(wolf), units.position(wolf))),
            2993 | 2994 => self.xp_at_wolf_fall.push(xp()),
            _ => {}
        }
        if [1200, 1201, 1900].contains(&tick) {
            let [cinder, .., rime, veil] = heroes;
            let learning = [cinder, veil, rime].map(|hero| Learning::of(world, hero));
            self.learning.push(learning);
        }
        if tick == SKIRMISH - 1 {
            self.gold = (0..Moba3v3::PLAYERS)
                .map(|slot| gold(world, slot))
                .collect();
        }
    }
}

/// The work of the match's 4,000 ticks, as its modules count it outside its state, and its units by
/// what they do at its end, as a sample reads them (02-engine-core.md, Work is counted where it is
/// done): a change to a rule's cost, or to what the units do, moves them. A sample's first take of
/// a window holds the whole match's.
fn assert_work(fixed: &mut FixedMatch) {
    let world = fixed.game_mut();
    let scripts = world.resource::<ScriptWork>().total();
    let routes = world.resource::<RouteBudget>().total_work();
    let pairs = world.resource::<CollisionWork>().total();
    let index = world.resource::<EntityIndex>().iter();
    let placed = index.filter(|(id, _)| id.is_allocated()).count();
    let placed = u64::try_from(placed).unwrap();
    assert_eq!(
        scripts,
        ScriptOperations {
            action: 51,
            modifier: 946,
            mode: 171_908,
            ai: 1_827_184,
            bot: 0,
        }
    );
    assert_eq!(
        routes,
        RouteWork {
            work: 1_638_865,
            searches: 1_024,
            cells: 72_178,
        }
    );
    assert_eq!(pairs, 23_852);
    let mut state = SystemState::<MatchVitals<'_, '_>>::new(world);
    let mut vitals = state.get_mut(world).unwrap();
    let units = vitals.units();
    let taken = vitals.take_work(SampleWindow::Second);
    assert_eq!(
        taken,
        WorkSection {
            scripts,
            routes,
            contact_pairs: pairs,
        }
    );
    assert_eq!(
        vitals.take_work(SampleWindow::Second),
        WorkSection::default()
    );
    assert_eq!(
        units,
        ProbeCounts {
            idle: 34,
            walking: 14,
            stuck: 0,
            working: 0,
            fighting: 20,
            acting: 0,
        }
    );
    // Each unit counts once, by what it does.
    let ProbeCounts {
        idle,
        walking,
        working,
        fighting,
        acting,
        ..
    } = units;
    assert_eq!(idle + walking + working + fighting + acting, placed);
}

/// The unit that stood at `x`, `z` at the pick's end: a structure or a camp.
fn placed(run: &Run<'_>, x: i16, z: i16) -> StableId {
    let position = Vec3::from((x, 0, z));
    let unit = run
        .at_pick_end
        .iter()
        .find(|unit| unit.position == position);
    unit.expect("a placed unit").id
}

/// The mode's scripted match, which `source/.config/nextest.toml` exempts from the bound of 1 s.
mod scripted_match {
    use super::*;

    #[test]
    fn a_3v3_match_replays_each_segment_to_the_same_hashes() {
        let moba = Moba3v3::load().segments(SEGMENTS);
        let mut run = run(&moba);
        run.record.check("3v3");
        let melee = assert_start(&moba, &run);
        assert_skirmish(&run);
        assert_camp(&run);
        assert_gold(&run, melee);
        assert_learning(&run);
        assert_work(&mut run.fixed);
        let log = run.fixed.game().session().log();
        assert_eq!(log.segment(), 3);
        run.record.assert_segments_replay(log, &run.snapshots);
    }
}

/// The match's state at its end, its scripts, and its units at the pick's end and as the first
/// wave spawns; the unit type of the first wave's melee creeps.
fn assert_start(moba: &ScriptedMode<Moba3v3>, run: &Run<'_>) -> UnitType {
    let world = run.fixed.game();
    // State in the order of its fields' names.
    let packages = moba.packages();
    let at = packages
        .data()
        .state
        .keys()
        .position(|name| name.as_str() == "phase");
    let phase = &world.mode_state()[at.unwrap()];
    assert_eq!(phase, &StateValue::Text("play".into()));
    // Each script file compiles once, however many abilities or unit types run it.
    let scripts = packages.packages().map(|view| view.package.scripts.len());
    assert_eq!(
        world.non_send::<ScriptHost>().compiled(),
        scripts.sum::<usize>()
    );

    // The map's 14 structures and 2 fountains from the start; at the pick's end, the 6 heroes at
    // the room nearest their teams' spawns, slots 0 to 2 north and 3 to 5 south, and the 5
    // neutral camps. A hero of 0.5 m a meter clear of the others stands 2 m from them: the first
    // at the spawn, the second at the nearest such point, 2 m along +x, and the third at the next
    // by angle, 2 m along -z.
    let hero = |slot: u32| {
        let team = u8::from(slot >= 3);
        let z = if team == 0 { -60 } else { 60 };
        let off = [(0, 0), (2, 0), (0, -2)][(slot % 3) as usize];
        (
            Team::new(team),
            Vec3::from((off.0, 0, z + off.1)),
            Some(slot),
        )
    };
    let heroes: Vec<_> = run.at_pick_end[16..22]
        .iter()
        .map(|unit| (unit.team, unit.position, unit.controller))
        .collect();
    assert_eq!(heroes, (0..Moba3v3::PLAYERS).map(hero).collect::<Vec<_>>());
    // Each hero's slots, kind after kind: its three basic abilities and its ultimate, unlearned,
    // then the two spells its player chose, haste and mend, learned from the spawn: the same
    // two abilities for every hero; its weapon, learned from the spawn; and last the six slots of
    // its inventory, empty, of one rank.
    let [basic, ultimate, spell, weapon, item] = [0, 1, 2, 3, 4].map(SlotKind::new);
    let spells = &run.at_pick_end[16].slots[4..6];
    for unit in &run.at_pick_end[16..22] {
        let slots: Vec<_> = unit
            .slots
            .iter()
            .map(|slot| (slot.kind, Rank::count(slot.rank)))
            .collect();
        let kinds = [
            (basic, 0),
            (basic, 0),
            (basic, 0),
            (ultimate, 0),
            (spell, 1),
            (spell, 1),
            (weapon, 1),
            (item, 1),
            (item, 1),
            (item, 1),
            (item, 1),
            (item, 1),
            (item, 1),
        ];
        assert_eq!(slots, kinds);
        assert!(unit.slots[7..].iter().all(|slot| slot.action.is_none()));
        assert_eq!(&unit.slots[4..6], spells);
    }
    assert_ne!(spells[0].action, spells[1].action);
    // Each camp on its marker, in the map's order.
    let camps: Vec<_> = run.at_pick_end[22..]
        .iter()
        .map(|unit| (unit.team, unit.position))
        .collect();
    let markers = packages.map().markers.iter();
    let camp_markers =
        markers.filter(|marker| marker.tags.iter().any(|tag| tag.as_str() == "camp"));
    let neutral = Team::new(2);
    let expected: Vec<_> = camp_markers
        .map(|marker| (neutral, marker.position.unwrap().position().unwrap()))
        .collect();
    assert_eq!(expected.len(), 5);
    assert_eq!(camps, expected);
    // The first wave: on each lane, west then east, each team's six creeps at its end: 24.
    let wave = &run.at_first_wave[27..];
    let seen: Vec<_> = wave.iter().map(|unit| (unit.team, unit.position)).collect();
    let ends = [(0, -6, -50), (1, -6, 50), (0, 6, -50), (1, 6, 50)];
    let expected: Vec<_> = ends
        .iter()
        .flat_map(|&(team, x, z)| [(Team::new(team), Vec3::from((x, 0, z))); 6])
        .collect();
    assert_eq!(seen, expected);
    assert!(wave.iter().all(|unit| unit.walks));
    // Melee creeps first, then casters, both types of the wave list.
    assert_eq!(wave[0].kind, wave[1].kind);
    assert_ne!(wave[0].kind, wave[5].kind);
    wave[0].kind
}

/// The skirmish: first blood and its assist, a tower's kill, the experience a hero's fall
/// shares, the respawns, mend, haste, and the tower that turns on the diver.
fn assert_skirmish(run: &Run<'_>) {
    let heroes = [0, 1, 2, 3, 4, 5].map(|slot| hero_of(run, slot));
    let [cinder, gale, husk, _, rime, _] = heroes;
    let tower = placed(run, -42, 16);
    // Cinder fells Rime in tick 1840, Gale assisting, and the tower fells Husk in tick 2311,
    // with no hero assisting. A hero of level 1 comes back 5000 + 2500 × 1 ms, 150 ticks, after
    // the end of the tick it fell in.
    let fallen: Vec<&Death> = run
        .deaths
        .iter()
        .filter(|death| death.tick < SKIRMISH && heroes.contains(&death.id))
        .collect();
    let rime_fell = Death {
        tick: 1840,
        id: rime,
        killer: Some(cinder),
        assisters: vec![gale],
        respawn: Some(Tick::new(1840 + 1 + 150)),
    };
    let husk_fell = Death {
        tick: 2311,
        id: husk,
        killer: Some(tower),
        assisters: Vec::new(),
        respawn: Some(Tick::new(2311 + 1 + 150)),
    };
    assert_eq!(fallen, [&rime_fell, &husk_fell]);

    // A fallen hero of level 1 shares 150 + 25 × 1 experience among the enemy heroes within
    // 16 m: Rime's between Cinder and Gale, 87.5 each; Husk's to Kensho, beside the tower.
    let half = Num::int(175) / 2;
    let xp = [half, half, Num::ZERO, Num::int(175), Num::ZERO, Num::ZERO];
    assert_eq!(run.seen.xp_after_skirmish, xp);

    // Mend heals Gale by 75 + 15 × (1 − 1) in tick 1880, beside the regen of every tick; haste,
    // cast in tick 1200, lasts 10 s, 200 ticks, and its end comes as tick 1401 starts.
    let gale = &run.seen.gale;
    let regen = gale[1] - gale[0];
    assert_eq!(gale[2] - gale[1] - regen, Num::int(75));
    assert_eq!(run.seen.hasted, [true, false]);

    // The tower holds Cinder, the nearest hero in its range, until Husk strikes Kensho, which
    // turns it on Husk within one think of 250 ms, 5 ticks.
    let tower = &run.seen.tower;
    let struck = tower
        .iter()
        .position(|&(_, kensho)| kensho < Num::int(444))
        .unwrap();
    assert_eq!(tower[struck - 1].0, Some(cinder));
    assert_eq!(tower[struck + 5].0, Some(husk));
}

/// The south camp: its wolf answers Kensho, who struck it, chases him south past its 8 m leash
/// and goes home; then he fells it, Rime assisting.
fn assert_camp(run: &Run<'_>) {
    let [kensho, rime] = [3, 4].map(|slot| hero_of(run, slot));
    let wolf = placed(run, -18, 12);
    assert_eq!(run.seen.wolf_answers, Some(kensho));
    assert!(
        run.seen.wolf_farthest > Num::int(8),
        "{}",
        run.seen.wolf_farthest
    );
    assert_eq!(run.seen.wolf_home, Some((None, Vec3::from((-18, 0, 12)))));
    // It falls in tick 2994 and comes back 60 s, 1200 ticks, after the end of that tick; its 90
    // experience is split between the two heroes within 16 m, 45 each, in that tick alone.
    let fell = run.deaths.iter().find(|death| death.id == wolf);
    let expected = Death {
        tick: 2994,
        id: wolf,
        killer: Some(kensho),
        assisters: vec![rime],
        respawn: Some(Tick::new(2994 + 1 + 1200)),
    };
    assert_eq!(fell, Some(&expected));
    let [before, after] = [0, 1].map(|at| &run.seen.xp_at_wolf_fall[at]);
    let gained: Vec<Num> = after.iter().zip(before).map(|(a, b)| *a - *b).collect();
    let share = Num::int(45);
    let zero = Num::ZERO;
    assert_eq!(gained, [zero, zero, zero, share, share, zero]);
}

/// The players' gold at the skirmish's end: the income, first blood and its assist, the wolf's
/// bounty, and the bounty of each creep of the first wave a hero felled, by its kind, `melee` or a
/// caster's.
fn assert_gold(run: &Run<'_>, melee: UnitType) {
    // A creep a hero fells pays its player 20 for a melee creep, the first three of a group, and
    // 15 for a caster: Cinder fells two melee creeps and a caster of the south's west group, 55,
    // and Veil a melee creep and a caster, 35, each hero walking into the creep it attacks
    // (04-capabilities/combat.md, An attack walks into its unit).
    let [cinder, veil] = [0, 5].map(|slot| hero_of(run, slot));
    let bounty = |killer| -> i64 {
        let felled = run
            .deaths
            .iter()
            .filter(|death| death.tick < SKIRMISH && death.killer == Some(killer));
        felled
            .filter_map(|death| {
                let creep = run
                    .at_first_wave
                    .iter()
                    .find(|unit| unit.id == death.id && unit.walks)?;
                Some(if creep.kind == melee { 20 } else { 15 })
            })
            .sum()
    };
    assert_eq!([bounty(cinder), bounty(veil)], [55, 35]);

    // Income: 8 gold every 5 s from the pick's end, 100 ticks, in ticks 1299 to 3199: 20 times,
    // 160. Cinder's player takes first blood, 300 + 100, and the creeps' 55; Gale's the assist's
    // 150, split among one assister; Kensho's the wolf's 30; Veil's the creeps' 35.
    assert_eq!(
        run.seen.gold,
        [160 + 455, 160 + 150, 160, 160 + 30, 160, 160 + 35]
    );
}

/// Learning: each hero spawns with a point, which a learn spends on a rank its level allows.
fn assert_learning(run: &Run<'_>) {
    let learning = |ranks, points, dead| Learning {
        ranks,
        points,
        dead,
    };
    // Tick 1200: Cinder learns Fire Lance with her point, and her second learn finds none; Veil's
    // ultimate needs level 6, so her point stays. Tick 1201: Veil learns Dusk Mark. Tick 1900,
    // between Rime's fall in tick 1840 and her return in tick 1991: she learns Fan of Frost.
    let [cinder_learned, veil_unlearned, rime_unlearned] = [
        learning([1, 0, 0, 0], 0, false),
        learning([0, 0, 0, 0], 1, false),
        learning([0, 0, 0, 0], 1, false),
    ];
    let veil_learned = learning([1, 0, 0, 0], 0, false);
    let expected = [
        [cinder_learned, veil_unlearned, rime_unlearned],
        [cinder_learned, veil_learned, rime_unlearned],
        [
            cinder_learned,
            veil_learned,
            learning([0, 1, 0, 0], 0, true),
        ],
    ];
    assert_eq!(run.seen.learning, expected);
    // At the end, a hero's points are its levels less the ranks it learned.
    let world = run.fixed.game();
    for slot in 0..Moba3v3::PLAYERS {
        let hero = hero_of(run, slot);
        let learned = Learning::of(world, hero);
        let entity = world.entity_of(hero).unwrap();
        let level = world.get::<Level>(entity).unwrap().get();
        let ranks: u32 = learned.ranks.iter().map(|&rank| u32::from(rank)).sum();
        assert_eq!(learned.points, level - ranks, "slot {slot}");
    }
}
