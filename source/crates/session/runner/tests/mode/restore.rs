use bevy_ecs::component::Component;
use bevy_ecs::world::Mut;
use campfire_actions::internals::LooseDues;
use campfire_actions::{
    ActionProgress, AttackAim, AttackTarget, SlotCharges, SlotTimes, TimedSlots,
};
use campfire_codec::Binary;
use campfire_combat::RecentAttack;
use campfire_common::Tick;
use campfire_deliveries::DashDelivering;
use campfire_navigation::{Party, PartyKey, RouteAsk};
use campfire_orders::NextThink;
use campfire_production::{Gatherer, NodeAt, QueuePace};
use campfire_progression::{LevelUp, LevelUps, TrackBook};
use campfire_sim::{
    HostRule, Position, SimWorld, SnapshotError, StateDelta, StateRegistry, UnitDues,
};
use campfire_stats::{Ends, Lifetime, StackEnd};
use campfire_units::{
    AudienceOwner, AudienceTeam, DashTo, ForcedMove, ForcedStep, SpawnPoint, UnitEntity, UnitState,
    WalkGoal,
};
use campfire_values::{ActionStart, Allegiance, DashDelivery, VisionShare};

use super::*;

/// Each state type's restore check lets the match's own values through, and refuses one that
/// names what the match lacks or has another shape than the mode's.
#[test]
fn a_restore_check_refuses_what_the_match_lacks() {
    let mut game = mode_match(SCRIPT, ScriptLimits::ROOMY);
    let grunt = Mode::entity_by_id(&game, 2);
    // The grunt holds strike, as a unit holds the times of the slots it holds.
    let strike = game
        .resource::<ActionBook>()
        .names()
        .named((HERO_X_PACKAGE, "strike"));
    let strike = ActionSlots::new([(strike.unwrap(), SlotKind::new(0), Rank::new(1))]);
    game.entity_mut(grunt).insert(TimedSlots::new(strike));
    // Teams a, b and neutral are 0 to 2, players 0 to 2: the grunt, which no player owns, may be
    // of team 2, not of team 3.
    let id = *game.get::<StableId>(grunt).unwrap();
    let invalid = |ty| Err(SnapshotError::Invalid { ty, id: Some(id) });
    assert_eq!(game.get::<Owner>(grunt), None);
    assert_eq!(checked_with(&mut game, grunt, Team::new(2)), Ok(()));
    assert_eq!(
        checked_with(&mut game, grunt, Team::new(3)),
        invalid("units.team")
    );
    // Team a holds players 0 and 1, team b player 2. The grunt is of team a: player 0 or 1 owns
    // it, and neither player 2, of team b, nor 3, whom the session lacks.
    assert_eq!(game.get::<Team>(grunt), Some(&Team::new(0)));
    let owner = |slot| Owner::new(PlayerSlot::new(slot));
    assert!(owner(0).check(&game, grunt) && owner(1).check(&game, grunt));
    assert!(!owner(2).check(&game, grunt) && !owner(3).check(&game, grunt));
    let own_type = *game.get::<UnitType>(grunt).unwrap();
    assert_eq!(checked_with(&mut game, grunt, own_type), Ok(()));
    // A type the match did not load: the grunt's state classes, which the type lacks, refuse it
    // first. Without them, the type's own check refuses it, and the grunt's own type, whose
    // classes it lacks.
    let unloaded = UnitType::new(u16::MAX);
    let class = invalid("units.state_all");
    assert_eq!(checked_with(&mut game, grunt, unloaded), class);
    let mut unit = game.entity_mut(grunt);
    let classes = unit
        .take::<(UnitState<AudienceOwner>, UnitState<AudienceAll>)>()
        .unwrap();
    let refused = invalid("units.unit_type");
    assert_eq!(checked_with(&mut game, grunt, unloaded), refused);
    assert_eq!(checked_with(&mut game, grunt, own_type), refused);
    game.entity_mut(grunt).insert(classes);
    assert_eq!(game.resource::<StateRegistry>().check(&game), Ok(()));
    // The map has one path, 0.
    let on_path = |path| OnPath::new(PathId::new(path));
    assert!(on_path(0).check(&game, grunt) && !on_path(1).check(&game, grunt));
    // A unit respawns where it spawned: on the map's far corner, or a meter past it along x.
    let [x, z] = game.resource::<MapBook>().bounds.max();
    let point = |x: Num| SpawnPoint::new(Vec3::new(x, Num::ZERO, z));
    assert!(point(x).check(&game, grunt));
    assert!(!point(x + Num::ONE).check(&game, grunt));

    // Choices: a row of 1 + 1 + 1 + 2 values for each of 3 players, each an offer of its choice.
    let mut choices = game.resource::<Choices>().clone();
    assert!(choices.check(&game));
    assert!(!Choices::of(vec![None; 3]).check(&game));
    choices.offers_mut()[0] = Some(Offer::new(99));
    assert!(!choices.check(&game));
    // Each row is `duo`'s two values, then `faction`'s, `hero`'s and `spells`'s, by their names.
    // A choice is all chosen or none: half of `duo` is refused. Its two values differ. A unique
    // `hero` is one player's: the same hero in two rows is refused, while a `duo` two players
    // share restores. A faction is one of its two listed values.
    let chose = |values: &[(usize, usize)]| {
        let mut choices = Choices::of(vec![None; 15]);
        for &(at, offer) in values {
            choices.offers_mut()[at] = Some(Offer::new(offer));
        }
        choices.check(&game)
    };
    assert!(chose(&[(0, 0), (1, 1), (3, 0)]));
    assert!(!chose(&[(0, 0)]));
    assert!(!chose(&[(0, 1), (1, 1)]));
    assert!(chose(&[(0, 0), (1, 1), (5, 0), (6, 1)]));
    assert!(chose(&[(3, 0), (8, 1)]));
    assert!(!chose(&[(3, 0), (8, 0)]));
    assert!(chose(&[(2, 1), (7, 1)]));
    assert!(!chose(&[(2, 2)]));
    // What the players hold of `faction`, the one choice of listed values: a place of its two
    // values, or none, for each of the 3 players; a place past them, or a row short, is refused.
    let entity = game.match_entity().unwrap();
    assert!(game.get::<MatchPicks>(entity).unwrap().check(&game, entity));
    let held = |places: Vec<u8>| MatchPicks::of_places(places).check(&game, entity);
    assert!(held(vec![0, 1, PlayerSlotPicks::NONE]));
    assert!(!held(vec![0, 2, 1]));
    assert!(!held(vec![0, 1]));
    // A grunt's state: `hits`, an integer, its owner's, and `mark`, a text, of all; neither class
    // a field short, nor a value of another type, and no class it declares no field of.
    let owner_state = game.get::<UnitState<AudienceOwner>>(grunt).unwrap();
    let all_state = game.get::<UnitState<AudienceAll>>(grunt).unwrap();
    assert!(owner_state.check(&game, grunt) && all_state.check(&game, grunt));
    let int = || vec![StateValue::Int(0)];
    let text = || vec![StateValue::Text(String::new())];
    assert!(!UnitState::<AudienceOwner>::new(vec![]).check(&game, grunt));
    assert!(!UnitState::<AudienceOwner>::new(text()).check(&game, grunt));
    assert!(!UnitState::<AudienceOwner>::new([int(), text()].concat()).check(&game, grunt));
    assert!(!UnitState::<AudienceAll>::new(int()).check(&game, grunt));
    assert!(!UnitState::<AudienceTeam>::new(int()).check(&game, grunt));
    // Actions: one the book holds, at a rank it has or 0, and an order of a slot it has.
    let book = game.resource::<ActionBook>();
    let strike = book.names().named((HERO_X_PACKAGE, "strike")).unwrap();
    let slots = |action, rank| ActionSlots::new([(action, SlotKind::new(0), Rank::new(rank))]);
    assert!(slots(strike, 0).check(&game, grunt) && slots(strike, 1).check(&game, grunt));
    assert!(!slots(strike, u8::MAX).check(&game, grunt));
    assert!(!slots(ActionId::new(u32::MAX), 1).check(&game, grunt));
    let mut ordered = ActionProgress::default();
    ordered.order(1, ActionTarget::None, &mut LooseDues::default().dues());
    assert!(!ordered.check_against(&slots(strike, 1), &game));
    // A death ends what is under way and the attack target, so a dead grunt holds neither.
    let mut aiming = ActionProgress::default();
    aiming.set_attack_target(
        Some(AttackTarget::ordered(AttackAim::Enemy(id))),
        &mut LooseDues::default().dues(),
    );
    assert_eq!(checked_with(&mut game, grunt, aiming), Ok(()));
    game.entity_mut(grunt).insert(Dead);
    assert_eq!(
        checked_with(&mut game, grunt, aiming),
        invalid("actions.progress")
    );
    let ended = ActionProgress::default();
    assert_eq!(checked_with(&mut game, grunt, ended), Ok(()));
    game.entity_mut(grunt).remove::<Dead>();
    // Times of each slot the grunt has, one; a charge only on an action with them, which strike
    // is not.
    let times = game.get::<SlotTimes>(grunt).unwrap();
    assert!(times.check(&game, grunt));
    let mut charged = times.clone();
    let one = SlotCharges {
        count: 1,
        next: Tick::ZERO,
    };
    charged.force_charges(0, Some(one));
    assert!(!charged.check(&game, grunt));
    let none = SlotTimes::ready(&ActionSlots::new([]));
    assert!(!none.check(&game, grunt));
    let mut queue = TrainQueue::default();
    let queued = Queued {
        action: strike,
        rank: Rank::FIRST,
        time: Ticks::new(1),
        paid: 0,
    };
    queue.push(
        queued,
        &[],
        Tick::new(0),
        QueuePace::Own,
        &mut UnitDues::loose(),
    );
    assert!(
        !queue.check(&game, grunt),
        "a cast is no train, and a grunt trains none"
    );

    // Tracks: the mode has two, 0 and 1.
    let on_tracks = |track| Experience::new(TrackSet::from([TrackId::new(track)]));
    assert!(on_tracks(1).check(&game, grunt) && !on_tracks(2).check(&game, grunt));
    // Track 0 is the `level` track, whose level is the unit's, 1 for the grunt: the level 1 there
    // passes, a level 2 is refused.
    assert_eq!(game.get::<Level>(grunt).unwrap().get(), 1);
    let mut ahead = on_tracks(0);
    assert!(ahead.check(&game, grunt));
    ahead.tracks_mut()[0].level = Level::new(2).unwrap();
    assert!(!ahead.check(&game, grunt));
    // Track 1 holds as many levels as its book gives it, and no more.
    let levels = game.resource::<TrackBook>().levels(TrackId::new(1));
    let mut top = on_tracks(1);
    top.tracks_mut()[0].level = Level::new(u32::try_from(levels).unwrap()).unwrap();
    assert!(top.check(&game, grunt));
    top.tracks_mut()[0].level = Level::new(u32::try_from(levels + 1).unwrap()).unwrap();
    assert!(!top.check(&game, grunt));
    let id = *game.get::<StableId>(grunt).unwrap();
    let level_up = |track| LevelUp {
        id,
        track: TrackId::new(track),
        level: Level::new(2).unwrap(),
    };
    assert!(LevelUps([level_up(1)].into()).check(&game));
    assert!(!LevelUps([level_up(2)].into()).check(&game));

    // A route of the grunt, of the mode's one kind of walker, until its body grows past it.
    let route = game.get::<Route>(grunt).unwrap().clone();
    assert!(route.check(&game, grunt));
    let wide = Body::new(Num::int(3)).unwrap();
    game.entity_mut(grunt).insert(wide);
    assert!(!route.check(&game, grunt));
}

/// The match's and the players' entities stand at their named ids, and each state type on them
/// keeps to its entity and to the mode's shape.
#[test]
fn a_restore_check_keeps_the_match_and_its_players_to_their_entities() {
    let mut game = mode_match(SCRIPT, ScriptLimits::ROOMY);
    let grunt = Mode::entity_by_id(&game, 2);
    // The match's entity and each player's stand at their named ids, of a player the session
    // has; a unit stands at an allocated id.
    let match_entity = game.match_entity().unwrap();
    let first = game.player_entity(PlayerSlot::new(0)).unwrap();
    let player = |slot| Player::new(PlayerSlot::new(slot));
    assert!(MatchEntity.check(&game, match_entity) && !MatchEntity.check(&game, first));
    assert!(player(0).check(&game, first) && !player(1).check(&game, first));
    assert!(!player(0).check(&game, grunt));
    assert!(UnitEntity.check(&game, grunt) && !UnitEntity.check(&game, first));
    // Each state type sits on its kind of entity: the match's parts on its entity, a player's on
    // a player's, a unit's on a unit, and a team on a unit or a player's entity.
    let on = |hosted: fn(&World, Entity) -> bool| {
        [match_entity, first, grunt].map(|entity| hosted(&game, entity))
    };
    assert_eq!(on(hosts::<MatchEnd>), [true, false, false]);
    assert_eq!(on(hosts::<ModeState<AudienceNone>>), [true, false, false]);
    assert_eq!(on(hosts::<ModeState<AudienceAll>>), [true, false, false]);
    assert_eq!(on(hosts::<PlayerResources>), [false, true, false]);
    assert_eq!(on(hosts::<Life>), [false, false, true]);
    // A team sits on a unit or a player's entity, and the relations on the match's, as `units`
    // declares their hosts.
    let wrong_host = |ty, entity| {
        let id = *game.get::<StableId>(entity).unwrap();
        Err(SnapshotError::WrongHost { ty, id })
    };
    let team_on_match = wrong_host("units.team", match_entity);
    let relations_on_player = wrong_host("units.relations", first);
    assert_eq!(
        checked_with(&mut game, match_entity, Team::new(0)),
        team_on_match
    );
    let relations = Relations::default();
    assert_eq!(
        checked_with(&mut game, first, relations),
        relations_on_player
    );
    // The relations and the match's end, on the match's entity, of the mode's teams.
    let match_id = *game.get::<StableId>(match_entity).unwrap();
    let mut relations = Relations::default();
    relations.set(
        Team::new(0),
        Team::new(2),
        Relation::Friendly,
        VisionShare::Shared,
    );
    assert_eq!(
        checked_with(&mut game, match_entity, relations.clone()),
        Ok(())
    );
    relations.set(
        Team::new(0),
        Team::new(3),
        Relation::Friendly,
        VisionShare::Shared,
    );
    let unknown = Err(SnapshotError::Invalid {
        ty: "units.relations",
        id: Some(match_id),
    });
    assert_eq!(checked_with(&mut game, match_entity, relations), unknown);
    let ended = |team| MatchEnd::new(Tick::new(0), MatchResult::Won(Team::new(team)));
    assert!(ended(1).check(&game, match_entity) && !ended(3).check(&game, match_entity));
    // The mode's state, on the match's entity, each class its fields of their types in the order
    // of their names: `kind`, a text, and `seen`, an integer, kept on the server; the rest sent
    // to all, `count`, an integer, first.
    let none = game.get::<ModeState<AudienceNone>>(match_entity).unwrap();
    let all = game.get::<ModeState<AudienceAll>>(match_entity).unwrap();
    assert!(none.check(&game, match_entity) && all.check(&game, match_entity));
    let text = StateValue::Text(String::new());
    assert_eq!(none.values(), [text, StateValue::Int(0)]);
    let class = |values: &[StateValue]| {
        ModeState::<AudienceAll>::new(values.to_vec()).check(&game, match_entity)
    };
    assert!(!class(&all.values()[1..]) && !class(none.values()));
    let mut retyped = all.values().to_vec();
    retyped[0] = StateValue::Bool(true);
    assert!(!class(&retyped));
    // A player's resources: one of each of the mode's resources, on the player's entity.
    let held = game.get::<PlayerResources>(first).unwrap();
    assert!(held.check(&game, first));
    assert!(!PlayerResources::new(RESOURCES.len() + 1).check(&game, first));
}

/// A snapshot of a match that lacks a part its start spawned fails its restore, by the type whose
/// check finds it missing, where a tick would find it gone.
#[test]
fn a_restore_refuses_a_match_without_a_part_its_start_spawned() {
    assert_eq!(
        refused_snapshot(&mode_match(SCRIPT, ScriptLimits::ROOMY)),
        None
    );
    // Each case breaks the match and names the error that refuses it.
    let cases: [fn(&mut World) -> SnapshotError; 13] = [
        |world| {
            let entity = world.match_entity().unwrap();
            world.entity_mut(entity).remove::<Relations>();
            invalid(Relations::NAME, Some(StableId::MATCH))
        },
        |world| {
            let entity = world.match_entity().unwrap();
            world.entity_mut(entity).remove::<ModeState<AudienceAll>>();
            invalid(ModeState::<AudienceAll>::NAME, Some(StableId::MATCH))
        },
        // A player slot the session has with no player's entity is a breach of the whole match.
        |world| {
            let entity = world.player_entity(PlayerSlot::new(2)).unwrap();
            world.despawn(entity);
            invalid(Player::NAME, None)
        },
        |world| {
            let entity = world.player_entity(PlayerSlot::new(0)).unwrap();
            world.entity_mut(entity).remove::<PlayerResources>();
            let id = StableId::of_player(PlayerSlot::new(0));
            invalid(PlayerResources::NAME, Some(id))
        },
        |world| {
            let entity = world.player_entity(PlayerSlot::new(0)).unwrap();
            world.entity_mut(entity).remove::<PlayerModifiers>();
            let id = StableId::of_player(PlayerSlot::new(0));
            invalid(PlayerModifiers::NAME, Some(id))
        },
        // A unit: one the mode spawned loses its level, which stats declares for it, a unit
        // loses a class of the state its type declares, or its team; a living unit holds a
        // respawn; a unit's life sits on the match's entity; slots come without their times.
        |world| {
            let unit = first::<Level>(world);
            world.entity_mut(unit).remove::<Level>();
            invalid(Level::NAME, Some(id_of(world, unit)))
        },
        |world| {
            let unit = first::<UnitState<AudienceOwner>>(world);
            world.entity_mut(unit).remove::<UnitState<AudienceOwner>>();
            invalid(UnitType::NAME, Some(id_of(world, unit)))
        },
        |world| {
            let unit = first::<UnitType>(world);
            world.entity_mut(unit).remove::<Team>();
            lacks(UnitEntity::NAME, Team::NAME, id_of(world, unit))
        },
        |world| {
            let unit = first::<UnitType>(world);
            world.entity_mut(unit).insert(Respawn { at: Tick::new(5) });
            lacks(Respawn::NAME, Dead::NAME, id_of(world, unit))
        },
        |world| {
            let unit = first::<Life>(world);
            let life = world.entity_mut(unit).take::<Life>().unwrap();
            let entity = world.match_entity().unwrap();
            world.entity_mut(entity).insert(life);
            SnapshotError::WrongHost {
                ty: Life::NAME,
                id: StableId::MATCH,
            }
        },
        |world| {
            let strike = world
                .resource::<ActionBook>()
                .names()
                .named((HERO_X_PACKAGE, "strike"))
                .unwrap();
            let slots = ActionSlots::new([(strike, SlotKind::new(0), Rank::new(1))]);
            let unit = first::<UnitType>(world);
            world.entity_mut(unit).insert(slots);
            lacks(ActionSlots::NAME, SlotTimes::NAME, id_of(world, unit))
        },
        // A unit a bit past the world's bound of 2²⁰ m above the ground: within the map's
        // bounds on the ground plane, and refused, as no place lies past the world's bound.
        |world| {
            let unit = first::<UnitType>(world);
            let height = Vec3::BOUND + Num::EPSILON;
            *world.get_mut::<Position>(unit).unwrap() =
                Position::from(Vec3::new(Num::ZERO, height, Num::ZERO));
            invalid(Position::NAME, Some(id_of(world, unit)))
        },
        // A player's entity takes a unit's kind and place.
        |world| {
            let entity = world.player_entity(PlayerSlot::new(0)).unwrap();
            let position = Vec3::ZERO;
            world
                .entity_mut(entity)
                .insert((UnitEntity, Position::from(position)));
            let id = StableId::of_player(PlayerSlot::new(0));
            invalid(UnitEntity::NAME, Some(id))
        },
    ];
    for strip in cases {
        let mut game = mode_match(SCRIPT, ScriptLimits::ROOMY);
        let expected = strip(&mut game);
        assert_eq!(refused_snapshot(&game), Some(expected));
    }
}

/// Each time a unit, the match's end and a route hold is at most `Tick::LIMIT`, which no match
/// reaches, so no sum of two restored times overflows: each decodes at the limit, and fails to a
/// tick past it.
#[test]
fn a_restore_keeps_each_time_within_the_limit() {
    let game = mode_match(SCRIPT, ScriptLimits::ROOMY);
    let grunt = Mode::entity_by_id(&game, 2);
    let unit = *game.get::<StableId>(grunt).unwrap();
    let past = Tick::new(Tick::LIMIT.get() + 1);
    for (at, holds) in [(Tick::LIMIT, true), (past, false)] {
        assert_eq!(Binary::decodes_again(&NextThink::new(at)), holds, "{at}");
        assert_eq!(Binary::decodes_again(&Respawn { at }), holds, "{at}");
        assert_eq!(
            Binary::decodes_again(&MatchEnd::new(at, MatchResult::Draw)),
            holds,
            "{at}"
        );
        let mut attackers = RecentAttackers::default();
        attackers.record(
            RecentAttack {
                source: unit,
                tick: at,
            },
            game.resource::<EntityIndex>(),
            None,
        );
        assert_eq!(Binary::decodes_again(&attackers), holds, "{at}");
        let mut route = game.get::<Route>(grunt).unwrap().clone();
        let goal = game.get::<Position>(grunt).unwrap().get();
        let ask = RouteAsk {
            goal: WalkGoal::Point(goal),
            tick: at,
            party: None,
        };
        route.ask_unreported(ask);
        assert_eq!(Binary::decodes_again(&route), holds, "{at}");
    }
}

/// The restore checks of a unit's modifiers, their clocks and the players' modifiers let the
/// match's own through, and refuse one the book lacks or of another shape.
#[test]
fn a_restore_check_refuses_modifiers_the_book_lacks() {
    // A modifier of the book, with a value for its one change and no state, as the fighter's
    // passive is; not one the book lacks, nor one of other state or another count of changes.
    let mut set = mode_packages(SCRIPT);
    set.edit(
        DATA,
        Edit::Append("\n[modifiers.fortify]\nstats = { armor = 1 }\nmax_stacks = 3\n"),
    );
    set.edit(UNITS, Edit::Append(&stat_type("fighter", &[])));
    set.edit(UNITS, Edit::Append("passive = \"fortify\"\n"));
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    let fighter = spawn_of(&mut game, "fighter", Team::new(0));
    let fighter = Mode::entity_by_id(&game, fighter.get());
    let modifiers = game.get::<Modifiers>(fighter).unwrap();
    assert!(modifiers.check(&game, fighter));
    assert!(
        game.get::<ModifierClocks>(fighter)
            .unwrap()
            .check(&game, fighter)
    );
    let modifier = modifiers.iter().next().unwrap().id;
    let one = StatShare {
        value: Num::int(1),
        live: None,
    };
    let applied = |id, stats: Vec<StatShare>, state: Vec<StateValue>| Application {
        instance: NewInstance {
            stats,
            state,
            ..NewInstance::bare(id, None)
        },
        reapply: Reapply::Refresh,
        max_stacks: None,
        starts: false,
    };
    let modifiers_of = |application| {
        let mut modifiers = Modifiers::default();
        modifiers.apply(&mut ModifierClocks::default(), application);
        modifiers
    };
    let clocks_of = |application| {
        let mut clocks = ModifierClocks::default();
        Modifiers::default().apply(&mut clocks, application);
        clocks
    };
    let unknown = ModifierId::new(u16::MAX);
    assert!(!modifiers_of(applied(unknown, vec![one], Vec::new())).check(&game, fighter));
    // Rally reads its action's `ward`, which an instance of it from no action lacks; its next
    // application would fail.
    let rally = Stats::modifier(&game, PackageIndex::MODE, "rally").unwrap();
    assert!(!modifiers_of(applied(rally, Vec::new(), Vec::new())).check(&game, fighter));
    assert!(!modifiers_of(applied(modifier, Vec::new(), Vec::new())).check(&game, fighter));
    let state = vec![StateValue::Bool(true)];
    assert!(!clocks_of(applied(modifier, vec![one], state)).check(&game, fighter));
    // The side an instance keeps is one of the match: team 0's, not a team the match lacks.
    let sided = |team: u8| {
        let mut application = applied(modifier, vec![one], Vec::new());
        application.instance.source = Some(*game.get::<StableId>(fighter).unwrap());
        application.instance.side = Some(Allegiance {
            team: Team::new(team),
            owner: None,
        });
        modifiers_of(application)
    };
    assert!(sided(0).check(&game, fighter));
    assert!(!sided(200).check(&game, fighter));
    // Its stacks are at most its modifier's limit of 3, as each write of them keeps them.
    let stacked = |stacks| {
        let mut clocks = ModifierClocks::default();
        let mut modifiers = Modifiers::default();
        modifiers.apply(&mut clocks, applied(modifier, vec![one], Vec::new()));
        modifiers.set_stacks(&mut clocks, modifier, None, stacks, Tick::ZERO);
        modifiers
    };
    assert!(stacked(3).check(&game, fighter));
    assert!(!stacked(4).check(&game, fighter));
    // Its end, and its stacks' life and end, are at most the limit, so no sum of two overflows:
    // each restores there, and fails to decode a tick past it.
    let past = Tick::new(Tick::LIMIT.get() + 1);
    let longer = Ticks::new(Ticks::LIMIT.get() + 1);
    let timed = |ends: Tick, life: Ticks, stack_end: Tick| Application {
        instance: NewInstance {
            stats: vec![one],
            lifetime: Lifetime::applied(Ends::At(ends)),
            stack_life: Some(life),
            stack_end: Some(StackEnd {
                until: stack_end,
                count: 1,
            }),
            ..NewInstance::bare(modifier, None)
        },
        reapply: Reapply::Refresh,
        max_stacks: None,
        starts: false,
    };
    let (at, life) = (Tick::LIMIT, Ticks::LIMIT);
    let cases = [
        (timed(at, life, at), true),
        (timed(past, life, at), false),
        (timed(at, longer, at), false),
        (timed(at, life, past), false),
    ];
    for (case, (application, holds)) in cases.into_iter().enumerate() {
        let modifiers = modifiers_of(application);
        assert_eq!(
            Binary::decodes_again(&modifiers) && modifiers.check(&game, fighter),
            holds,
            "case {case}"
        );
    }
    // A player's modifiers: on its entity, each of the book, and none that reads an action's
    // param.
    let player = game.player_entity(PlayerSlot::new(0)).unwrap();
    let mut held = PlayerModifiers::default();
    held.add(ModifierId::new(0));
    let hosted = <PlayerModifiers as SimComponent>::Host::holds;
    assert!(
        held.check(&game, player)
            && hosted(&game, player)
            && !hosted(&game, Mode::entity_by_id(&game, 0))
    );
    held.add(ModifierId::new(u16::MAX));
    assert!(!held.check(&game, player));
    let mut rallied = PlayerModifiers::default();
    rallied.add(rally);
    assert!(!rallied.check(&game, player));
}

#[test]
fn a_quiet_tick_changes_no_state_but_the_tick() {
    // A mode with a death hook and a timer each tick, on its map's tower alone, and a projectile
    // type none fires: once its start settles, a tick with no input and no event writes no state
    // but the tick, so its copy carries nothing more; the timer's call reads the mode's state and
    // writes none, so only the timer, set again, changes besides.
    let script = r#"
fn on_match_start(ctx) {
    ctx.every("each", 100);
}

fn on_timer(ctx, name, data) {
    if ctx.state.phase == "never" {
        ctx.state.phase = "now";
    }
}

fn on_unit_death(ctx, unit, killer, assisters) {}
"#;
    let mut set = mode_packages(script);
    set.edit(
        UNITS,
        Edit::Append("[units.bolt]\nprojectile = { speed = \"10\" }\n"),
    );
    set.edit(
        MANIFEST,
        Edit::Replace("\"abilities\", ", "\"abilities\", \"projectiles\", "),
    );
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    Mode::tick_inputs(&mut game, &[]);
    Mode::tick_inputs(&mut game, &[]);
    let mut delta = StateDelta::default();
    game.resource_scope(|world, registry: Mut<'_, StateRegistry>| {
        registry.track(world, &mut delta);
    });
    Mode::tick_inputs(&mut game, &[]);
    let changed = game.resource_scope(|world, registry: Mut<'_, StateRegistry>| {
        registry.changes(world, &mut delta);
        registry.changed_types(world, &delta)
    });
    assert_eq!(changed, ["mode.timers", "sim.tick"]);
}

/// What a restore's checks say of `game` with `value` on `entity`, which then holds again what it
/// held.
fn checked_with<C: Component + Clone>(
    game: &mut Match,
    entity: Entity,
    value: C,
) -> Result<(), SnapshotError> {
    let held = game.get::<C>(entity).cloned();
    game.entity_mut(entity).insert(value);
    let checked = game.resource::<StateRegistry>().check(game);
    let mut holder = game.entity_mut(entity);
    match held {
        Some(held) => holder.insert(held),
        None => holder.remove::<C>(),
    };
    checked
}

/// Whether `entity` is of the kind `C` sits on.
fn hosts<C: SimComponent>(world: &World, entity: Entity) -> bool {
    C::Host::holds(world, entity)
}

/// The first entity that holds a `C`.
/// Each state type that holds a place refuses one a bit past the world's bound of 2²⁰ m, as no
/// place lies past it, and takes one at the bound: a destination, a dash's point and the start
/// of the action it delivers, a route's goal and its party's, an ordered point, and a gatherer's
/// last node.
#[test]
fn a_place_past_the_world_bound_fails_its_types_check() {
    let game = mode_match(SCRIPT, ScriptLimits::ROOMY);
    let grunt = Mode::entity_by_id(&game, 2);
    let id = *game.get::<StableId>(grunt).unwrap();
    let past = Vec3::new(Num::ZERO, Num::ZERO, Vec3::BOUND + Num::EPSILON);
    let at = Vec3::new(Num::ZERO, Num::ZERO, Vec3::BOUND);
    let start = |origin| ActionStart {
        origin,
        charge: None,
    };
    let party = |goal| Party {
        key: PartyKey::Spawn(id),
        goal,
    };
    let strike = game
        .resource::<ActionBook>()
        .names()
        .named((HERO_X_PACKAGE, "strike"))
        .unwrap();
    for (point, holds) in [(at, true), (past, false)] {
        let destination = Destination::to(Some(point));
        assert_eq!(destination.check(&game, grunt), holds, "{point:?}");
        let dash = ForcedMove::Dash {
            to: DashTo::Point(point),
            step: ForcedStep::new(Num::ONE).unwrap(),
        };
        assert_eq!(dash.check(&game, grunt), holds);
        let started = DashDelivering::new(DashDelivery {
            source: id.into(),
            action: ActionId::new(0),
            rank: Rank::FIRST,
            start: Some(start(point)),
        });
        assert_eq!(started.check(&game, grunt), holds);
        let mut route = game.get::<Route>(grunt).unwrap().clone();
        let tick = Tick::new(0);
        let ask = |goal, party| RouteAsk {
            goal: WalkGoal::Point(goal),
            tick,
            party,
        };
        route.ask_unreported(ask(point, None));
        assert_eq!(route.check(&game, grunt), holds, "{point:?}");
        route.ask_unreported(ask(at, Some(party(point))));
        assert_eq!(route.check(&game, grunt), holds, "{point:?}");
        let slots = ActionSlots::new([(strike, SlotKind::new(0), Rank::new(1))]);
        let mut progress = ActionProgress::default();
        let target = ActionTarget::Point(point);
        progress.order(0, target, &mut LooseDues::default().dues());
        let checked = slots.check(&game, grunt) && progress.check_against(&slots, &game);
        assert_eq!(checked, holds, "{point:?}");
        let last = NodeAt {
            node: id,
            position: point,
        };
        let gatherer = Gatherer::of_fields(None, None, Some(last));
        assert_eq!(gatherer.check(&game, grunt), holds, "{point:?}");
    }
}

fn first<C: Component>(world: &mut World) -> Entity {
    let mut holders = world.query_filtered::<Entity, With<C>>();
    holders.iter(world).next().unwrap()
}

/// How a fresh match of the script refuses the snapshot of `game`; none when it restores.
fn refused_snapshot(game: &Match) -> Option<SnapshotError> {
    let mut snapshot = Vec::new();
    game.snapshot(&mut snapshot);
    let mut fresh = mode_match(SCRIPT, ScriptLimits::ROOMY);
    let index = fresh.resource::<EntityIndex>();
    let held: Vec<Entity> = index.iter().map(|(_, entity)| entity).collect();
    for entity in held {
        fresh.despawn(entity);
    }
    fresh.restore(&snapshot).err()
}

/// The stable id of `entity`.
fn id_of(world: &World, entity: Entity) -> StableId {
    *world.get::<StableId>(entity).unwrap()
}

/// The error of a snapshot whose entity of `id` holds `holder` and lacks `needs`.
const fn lacks(holder: &'static str, needs: &'static str, id: StableId) -> SnapshotError {
    SnapshotError::Lacks { holder, needs, id }
}

/// The error of a snapshot whose value of `ty` breaks its rules, on the entity of `id`.
const fn invalid(ty: &'static str, id: Option<StableId>) -> SnapshotError {
    SnapshotError::Invalid { ty, id }
}
