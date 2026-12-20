use std::collections::BTreeMap;
use std::sync::Arc;

use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::system::SystemState;
use campfire_actions::{AttackAim, Targets};
use campfire_areas::{Area, AreaData, AreaInsideData, AreaTrigger, Areas};
use campfire_capabilities::internals::*;
use campfire_capabilities::{Match, Release};
use campfire_combat::Combat;
use campfire_common::PlayerSlot;
use campfire_common::{Tick, Ticks};
use campfire_declarations::ById;
use campfire_deliveries::{Deliveries, Delivering};
use campfire_geometry::{Bounds, Grid, Polygon};
use campfire_math::{Distance, Num, Vec3};
use campfire_names::{Filter, Filters, MatchNames, Teams};
use campfire_players::{Players, PlayersWorld};
use campfire_production::Production;
use campfire_script::FailureKind;
use campfire_script::{ApiError, Unit};
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{Capability, Position, SimResource, SimWorld, SnapshotError, StableId};
use campfire_stats::{StatBook, StatRule, Stats};
use campfire_units::internals::Spawn;
use campfire_units::{
    BodyForm, BodyShape, BreakTicks, Dead, Disguise, Layer, Life, MoveStep, Orphaned, PlayArea,
    SeeingRider, StatusTags, StealthRider, UnitTypeCore, Units, UnitsWorld,
};
use campfire_values::{
    EngineStat, Names, PackageIndex, Rank, Relation, RelationSet, Stat, TagProperties, Team,
    TeamSet, TypeScope, UnitTags, UnitType, VisionShare,
};
use campfire_vision::*;

/// A match of three teams.
fn vision_match() -> Match {
    vision_match_of_teams(3)
}

/// A match of three teams, whose names scripts read, the first of a player slot.
fn vision_match_of_named_teams() -> Match {
    let mut game = vision_match();
    let mut names = Names::default();
    for name in ["north", "south", "west"] {
        names.add(name);
    }
    let teams = Teams::new(Arc::new(names), [1, 0, 0], vec![Team::new(0)]);
    MatchNames::amend(&mut game, |_, names| names.set_teams(Arc::new(teams)));
    game
}

/// A match of `teams` teams.
fn vision_match_of_teams(teams: usize) -> Match {
    vision_match_with_brush(teams, &[])
}

/// A match of `teams` teams whose map has the brush of `brush`'s areas, in order, with the
/// tests' seers and a husk, a type of no life.
fn vision_match_with_brush(teams: usize, brush: &[Polygon]) -> Match {
    let declared = [Capability::Stats, Capability::Combat, Capability::Vision];
    let mut game = Match::builder(&declared).build();
    let bounds = Bounds::new([Num::int(-10), Num::int(-10)], [Num::int(10), Num::int(10)]).unwrap();
    let grid = Grid::new(Num::int(1), bounds).unwrap();
    Vision::load_grid(&mut game, grid, brush, teams);
    Vision::load_seers(&mut game);
    Units::load_type(&mut game, TypeScope::Mode, "husk", &UnitTypeCore::default());
    game
}

#[test]
fn each_team_sees_the_cells_its_living_units_reveal() {
    let mut game = vision_match();
    // Team 0 sees 3 m from (0, 0). The cell of (2, 0) has its center at (2.5, 0.5), √6.5 ≈ 2.55 m
    // away; the cell of (3, 0), at (3.5, 0.5), √12.5 ≈ 3.54 m away.
    let seer = Vision::spawn_seer(&mut game, 0, 0, Team::new(0), Some(3));
    let near = Vision::spawn_seer(&mut game, 2, 0, Team::new(1), Some(0));
    let far = Vision::spawn_seer(&mut game, 3, 0, Team::new(1), None);
    // A dead unit reveals nothing, however far it sees.
    let dead = Vision::spawn_seer(&mut game, 5, 5, Team::new(2), Some(20));
    game.insert_parts(dead, Dead);
    // An enemy of a type of no life, a projectile of team 1, is no target: no query finds it.
    let husk = Units::type_named(&game, "husk").unwrap();
    let shell = Deliveries::spawn_of(&mut game, near, husk, (1, 0, 0), ());
    let team = |index| TeamSet::of(Team::new(index));

    // Before the first Vision stage each unit is seen by its vision group: here its team alone.
    assert_eq!(Vision::seen_by(&game, near), team(1));
    game.step();
    let teams = [seer, near, far, dead].map(|id| Vision::seen_by(&game, id));
    assert_eq!(
        teams,
        [team(0), team(1).with(Team::new(0)), team(1), team(2)]
    );
    assert!(Vision::seen_by(&game, shell).contains(Team::new(0)));

    // Seen through the view: `find` returns both enemies within 10 m, `find_visible` and
    // `nearest_visible` only the one team 0 sees, and `can_see` asks the other's teams.
    let read = |game: &mut Match, expression: &str, of| {
        Unit::ids(Units::read(game, expression, of).unwrap())
    };
    let find = r#"ctx.find(of, of.position, 10, "enemies")"#;
    assert_eq!(read(&mut game, find, seer), [near, far]);
    let visible = r#"ctx.find_visible(of, of.position, 10, "enemies")"#;
    assert_eq!(read(&mut game, visible, seer), [near]);
    let nearest = r#"ctx.nearest_visible(of, 10, "enemies")"#;
    assert_eq!(read(&mut game, nearest, seer), [near]);
    assert_eq!(read(&mut game, nearest, far), <[StableId; 0]>::default());
    // Over itself, near and far, by stable id: the seer sees itself and near.
    let can_see = r#"let seen = [];
        for unit in ctx.find(of, of.position, 10, "all") { seen.push(of.can_see(unit)); }
        seen"#;
    let flags = Units::read(&mut game, can_see, seer)
        .unwrap()
        .into_list()
        .unwrap();
    let flags: Vec<bool> = flags
        .into_iter()
        .map(|flag| flag.as_bool().unwrap())
        .collect();
    assert_eq!(flags, [true, true, false]);

    // The seer steps 1 m: far's cell, now √6.5 m away, comes into sight in the next Vision stage.
    let entity = game.unit_entity(seer);
    *game.get_mut::<Position>(entity).unwrap() = Position::from((1, 0, 0));
    assert_eq!(Vision::seen_by(&game, far), team(1));
    game.step();
    assert_eq!(Vision::seen_by(&game, far), team(1).with(Team::new(0)));

    // A stealthed unit of team 1 at (−1, 0), in the seer's sight, √2.5 ≈ 1.58 m from its cell's
    // center at (−0.5, 0.5); a ward of team 0 in the true sight state at (−4, 0), seeing 3 m,
    // √12.5 ≈ 3.54 m from that center. The seer's sight does not show it, nor does the ward's
    // true sight, beyond: team 1 alone sees it. The ward steps to (−3, 0), √6.5 ≈ 2.55 m off:
    // its true sight shows the sneak to team 0.
    let sneak = Vision::spawn_seer(&mut game, -1, 0, Team::new(1), None);
    Units::hold_properties(&mut game, sneak, TagProperties::default().with_hidden());
    let ward = Vision::spawn_seer(&mut game, -4, 0, Team::new(0), Some(3));
    Units::hold_properties(&mut game, ward, TagProperties::default().with_detects());
    game.step();
    assert_eq!(Vision::seen_by(&game, sneak), team(1));
    let entity = game.unit_entity(ward);
    *game.get_mut::<Position>(entity).unwrap() = Position::from((-3, 0, 0));
    game.step();
    assert_eq!(Vision::seen_by(&game, sneak), team(1).with(Team::new(0)));

    // A rider out of the world reveals nothing, but one that sees from its container does
    // (04-capabilities/interaction.md, A garrison's riders see from it): a rider of team 0 at (−7,
    // −7), seeing 3 m, shows team 1's unit at (−8, −7), whose cell's center lies √0.5 ≈ 0.71 m off,
    // only once it holds `SeeingRider`.
    let rider = Vision::spawn_seer(&mut game, -7, -7, Team::new(0), Some(3));
    let watched = Vision::spawn_seer(&mut game, -8, -7, Team::new(1), None);
    game.insert_parts(rider, Disabled);
    game.step();
    assert_eq!(Vision::seen_by(&game, watched), team(1));
    game.insert_parts(rider, SeeingRider);
    game.step();
    assert_eq!(Vision::seen_by(&game, watched), team(1).with(Team::new(0)));

    // A new unit is seen by its whole group before its first Vision stage, as that stage gives
    // it: teams 1 and 2 become friends that share vision.
    let relations = &mut game.relations_mut();
    relations.set(
        Team::new(1),
        Team::new(2),
        Relation::Friendly,
        VisionShare::Shared,
    );
    let new = Vision::spawn_seer(&mut game, 9, 9, Team::new(2), None);
    assert_eq!(Vision::seen_by(&game, new), team(2).with(Team::new(1)));
    game.step();
    assert_eq!(Vision::seen_by(&game, new), team(2).with(Team::new(1)));

    // What a team sees is state, restored with the rest.
    let mut restored = vision_match();
    Release::restore_into(&game, &mut restored);
    assert_eq!(Vision::seen_by(&restored, new), team(2).with(Team::new(1)));
}

#[test]
fn a_sight_scale_widens_a_units_sight_by_its_stats() {
    // A seer of 1 m whose type gives `sight_scale` 2 sees 3 m: team 1's unit at (2, 0), whose
    // cell's center lies √6.5 ≈ 2.55 m off, is seen by team 0, and its type's sight stays 1 m; a
    // seer of 2 m at (−6, 0) whose type gives none keeps its 2 m and sees nothing of team 1's unit
    // at (−4, 0), whose cell's center lies as far.
    let mut game = vision_match();
    let scale = Stat::Engine(EngineStat::SightScale);
    let rules = BTreeMap::from([(scale, StatRule::default())]);
    Stats::load_book(&mut game, StatBook::new(&rules, Num::MAX));
    let scaled = Units::type_named(&game, &Vision::seer(Some(1))).unwrap();
    Stats::give_type_stats(&mut game, scaled, &[Num::int(2)]);
    let wide = Vision::spawn_seer(&mut game, 0, 0, Team::new(0), Some(1));
    let seen = Vision::spawn_seer(&mut game, 2, 0, Team::new(1), None);
    let narrow = Vision::spawn_seer(&mut game, -6, 0, Team::new(2), Some(2));
    let unseen = Vision::spawn_seer(&mut game, -4, 0, Team::new(1), None);
    game.step();
    let range = |game: &Match, id| game.part::<Sight>(id).range();
    assert_eq!(range(&game, wide), Num::int(3));
    assert_eq!(range(&game, narrow), Num::int(2));
    // Its watch scales alike (04-capabilities/vision.md, A unit watches to its own range).
    let watch = |game: &Match, id| game.part::<Watch>(id).range();
    assert_eq!(
        [wide, narrow].map(|id| watch(&game, id)),
        [3, 2].map(Num::int)
    );
    let team = |index| TeamSet::of(Team::new(index));
    assert_eq!(Vision::seen_by(&game, seen), team(1).with(Team::new(0)));
    assert_eq!(Vision::seen_by(&game, unseen), team(1));
    let sights = game.resource::<ById<UnitType, Sight>>();
    assert_eq!(
        sights.get(scaled).map(|sight| sight.range()),
        Some(Num::ONE)
    );
}

#[test]
fn a_call_gives_a_unit_its_own_sight_which_its_stats_scale() {
    // The scaled seer of 1 m, of `sight_scale` 2, given 2 m sees 2 × 3 = 6 m; the seer of 2 m,
    // of no scale, given 1 m sees 1 m; a unit of no sight at (−9, 9) given 3 m sees 3 m, and
    // team 1's unit at (−5, 9), whose cell's center lies √(4.5² + 0.5²) ≈ 4.53 m off it and
    // √(4.5² + 9.5²) ≈ 10.5 m off the wide seer, is seen by none but its own team until the
    // unit of no sight is given 5 m. Its type's sight stays its own.
    let mut game = vision_match();
    let scale = Stat::Engine(EngineStat::SightScale);
    let rules = BTreeMap::from([(scale, StatRule::default())]);
    Stats::load_book(&mut game, StatBook::new(&rules, Num::MAX));
    let scaled = Units::type_named(&game, &Vision::seer(Some(1))).unwrap();
    Stats::give_type_stats(&mut game, scaled, &[Num::int(2)]);
    let wide = Vision::spawn_seer(&mut game, 0, 0, Team::new(0), Some(1));
    let narrow = Vision::spawn_seer(&mut game, 9, 9, Team::new(2), Some(2));
    let blind = Vision::spawn_seer(&mut game, -9, 9, Team::new(2), None);
    let seen = Vision::spawn_seer(&mut game, -5, 9, Team::new(1), None);
    game.step();
    assert_eq!(game.try_part::<Sight>(blind), None);
    let give = |game: &mut Match, at, range: &str| {
        let body = format!("ctx.set_sight(at, {range});");
        assert_eq!(Vision::run(game, None, at, &body), Ok(()));
    };
    give(&mut game, wide, "2");
    give(&mut game, narrow, "1");
    give(&mut game, blind, "3");
    game.step();
    let range = |game: &Match, id| game.part::<Sight>(id).range();
    assert_eq!(range(&game, wide), Num::int(6));
    assert_eq!(range(&game, narrow), Num::ONE);
    assert_eq!(range(&game, blind), Num::int(3));
    assert_eq!(
        *game.part::<OwnSight>(blind),
        OwnSight(Sight::new(Num::int(3)).unwrap())
    );
    let team = |index| TeamSet::of(Team::new(index));
    assert_eq!(Vision::seen_by(&game, seen), team(1));
    give(&mut game, blind, "5");
    game.step();
    assert_eq!(Vision::seen_by(&game, seen), team(1).with(Team::new(2)));
    // A restored match keeps each own sight.
    let mut restored = vision_match();
    Stats::load_book(&mut restored, StatBook::new(&rules, Num::MAX));
    Release::restore_into(&game, &mut restored);
    assert_eq!(range(&restored, wide), Num::int(6));
    assert_eq!(range(&restored, blind), Num::int(5));
    assert_eq!(
        *restored.part::<OwnSight>(wide),
        OwnSight(Sight::new(Num::int(2)).unwrap())
    );
    let sights = game.resource::<ById<UnitType, Sight>>();
    assert_eq!(
        sights.get(scaled).map(|sight| sight.range()),
        Some(Num::ONE)
    );
    // A range below 0 is refused.
    let refused = Vision::run(&mut game, None, wide, "ctx.set_sight(at, -1);");
    assert!(refused.is_err(), "{refused:?}");
}

#[test]
fn a_call_gives_a_unit_its_own_watch_which_its_stats_scale() {
    // The scaled seer of 1 m, of `sight_scale` 2, given a watch of 2 m watches 2 × 3 = 6 m, its
    // sight still 3 m; the blind unit, of no watch, given 4 m watches 4 m; a save keeps both, and
    // a range below 0 is refused (04-capabilities/vision.md, A unit watches to its own range).
    let mut game = vision_match();
    let scale = Stat::Engine(EngineStat::SightScale);
    let rules = BTreeMap::from([(scale, StatRule::default())]);
    Stats::load_book(&mut game, StatBook::new(&rules, Num::MAX));
    let scaled = Units::type_named(&game, &Vision::seer(Some(1))).unwrap();
    Stats::give_type_stats(&mut game, scaled, &[Num::int(2)]);
    let wide = Vision::spawn_seer(&mut game, 0, 0, Team::new(0), Some(1));
    let blind = Vision::spawn_seer(&mut game, -9, 9, Team::new(2), None);
    game.step();
    assert_eq!(game.try_part::<Watch>(blind), None);
    for (at, range) in [(wide, 2), (blind, 4)] {
        let body = format!("ctx.set_watch(at, {range});");
        assert_eq!(Vision::run(&mut game, None, at, &body), Ok(()));
    }
    game.step();
    let watch = |game: &Match, id| game.part::<Watch>(id).range();
    assert_eq!(
        [wide, blind].map(|id| watch(&game, id)),
        [6, 4].map(Num::int)
    );
    assert_eq!(game.part::<Sight>(wide).range(), Num::int(3));
    assert_eq!(
        *game.part::<OwnWatch>(wide),
        OwnWatch(Watch::new(Num::int(2)).unwrap())
    );
    let mut restored = vision_match();
    Stats::load_book(&mut restored, StatBook::new(&rules, Num::MAX));
    Release::restore_into(&game, &mut restored);
    assert_eq!(
        [wide, blind].map(|id| watch(&restored, id)),
        [6, 4].map(Num::int)
    );
    let refused = Vision::run(&mut game, None, wide, "ctx.set_watch(at, -1);");
    assert!(refused.is_err(), "{refused:?}");
}

#[test]
fn friendly_teams_share_vision_as_one_group_unless_their_vision_is_off() {
    // A match of 64 one-unit teams, the most a map with vision holds. Team 0 at the origin sees
    // 3 m; team 40 at (6, 0) sees 2 m, so neither sees the other's cell; team 63 at (−2, 0), in
    // team 0's sight, sees nothing; team 1, far off at (9, 9), sees nothing either. A secret unit
    // of team 63 stands at (1, 0), in team 0's sight, and one of team 1 at (0, 1), in it too
    // (04-capabilities/control.md, Beacons).
    let mut game = vision_match_of_teams(64);
    let units = [
        (0, 0, 0, Some(3)),
        (40, 6, 0, Some(2)),
        (63, -2, 0, None),
        (1, 9, 9, None),
        (63, 1, 0, None),
        (1, 0, 1, None),
    ]
    .map(|(team, x, z, sight)| Vision::spawn_seer(&mut game, x, z, Team::new(team), sight));
    let [zero, forty, sixty_three, one, secret, enemy_secret] = units;
    // 0 and 40 friends that share vision, 0 and 63 friends with vision off.
    let mut relations = game.relations_mut();
    relations.set(
        Team::new(0),
        Team::new(40),
        Relation::Friendly,
        VisionShare::Shared,
    );
    relations.set(
        Team::new(63),
        Team::new(0),
        Relation::Friendly,
        VisionShare::Apart,
    );
    let teams = |list: &[u8]| {
        list.iter()
            .fold(TeamSet::NONE, |set, &team| set.with(Team::new(team)))
    };
    game.step();
    // 0 and 40 see as one: each is seen by both, and 63, in 0's sight, by both and itself.
    assert_eq!(Vision::seen_by(&game, zero), teams(&[0, 40]));
    assert_eq!(Vision::seen_by(&game, forty), teams(&[0, 40]));
    assert_eq!(Vision::seen_by(&game, sixty_three), teams(&[0, 40, 63]));
    assert_eq!(Vision::seen_by(&game, one), teams(&[1]));
    assert_eq!(Vision::seen_by(&game, secret), teams(&[0, 40, 63]));
    assert_eq!(Vision::seen_by(&game, enemy_secret), teams(&[0, 1, 40]));
    // Kept secret, each is seen by its team and its friends alone, whether their vision is shared
    // and whether they see its cell: team 63's by 63 and 0, whose vision is apart, not 40, which
    // sees it through 0 but is no friend of 63; team 1's by 1 alone, far off, though 0 and 40 see
    // its cell. The property is an engine tag's alone, which no test tag holds, so the test holds
    // it on the units' derived tags, which, spawned, no change of their modifiers or status
    // derives again.
    for id in [secret, enemy_secret] {
        let tags = UnitTags {
            properties: TagProperties::default().with_secret(),
            ..UnitTags::default()
        };
        game.insert_parts(id, tags);
    }
    game.step();
    assert_eq!(Vision::seen_by(&game, secret), teams(&[0, 63]));
    assert_eq!(Vision::seen_by(&game, enemy_secret), teams(&[1]));

    // With vision off between 0 and 40, as between 0 and 63, each team sees alone.
    let mut relations = game.relations_mut();
    relations.set(
        Team::new(0),
        Team::new(40),
        Relation::Friendly,
        VisionShare::Apart,
    );
    game.step();
    assert_eq!(Vision::seen_by(&game, zero), teams(&[0]));
    assert_eq!(Vision::seen_by(&game, forty), teams(&[40]));
    assert_eq!(Vision::seen_by(&game, sixty_three), teams(&[0, 63]));
}

#[test]
fn a_reveal_shows_its_cells_to_the_caster_group_alone_for_its_time_and_no_hidden_unit() {
    let mut game = vision_match();
    let team = |index| TeamSet::of(Team::new(index));
    // Team 0's caster far off sees nothing near (5, 0). Its reveal of 2 m round (5, 0) holds the
    // cell of (5, 0), its center at (5.5, 0.5) √0.5 ≈ 0.71 m away, and of (5, 1), at (5.5, 1.5)
    // √2.5 ≈ 1.58 m away; not that of (7, 0), at (7.5, 0.5) √6.5 ≈ 2.55 m away. Team 2 sees
    // nothing there, and team 1's sneak at (5, 1) stays hidden.
    let caster = Vision::spawn_seer(&mut game, -9, -9, Team::new(0), Some(1));
    let target = Vision::spawn_seer(&mut game, 5, 0, Team::new(1), None);
    let sneak = Vision::spawn_seer(&mut game, 5, 1, Team::new(1), None);
    Units::hold_properties(&mut game, sneak, TagProperties::default().with_hidden());
    let beyond = Vision::spawn_seer(&mut game, 7, 0, Team::new(1), None);
    Vision::spawn_seer(&mut game, -9, 9, Team::new(2), Some(1));
    game.step();
    assert_eq!(Vision::seen_by(&game, target), team(1));

    // 100 ms at 30 ticks a second is 3 ticks: the Vision stages of ticks 1, 2 and 3.
    assert_eq!(game.now().get(), 1);
    assert_eq!(
        Vision::reveal(&mut game, Some(caster), target, "2", 100),
        Ok(())
    );
    let seen = |game: &Match| [target, sneak, beyond].map(|id| Vision::seen_by(game, id));
    for tick in 1..=3 {
        game.step();
        assert_eq!(
            seen(&game),
            [team(1).with(Team::new(0)), team(1), team(1)],
            "tick {tick}"
        );
        // The reveal under way is state, restored with the rest, and its restored match sees
        // the same in the next tick.
        if tick == 2 {
            let mut restored = vision_match();
            Release::restore_into(&game, &mut restored);
            restored.step();
            assert_eq!(
                Vision::seen_by(&restored, target),
                team(1).with(Team::new(0))
            );
        }
    }
    // Its last tick past, it reveals nothing, and is gone.
    game.step();
    assert_eq!(seen(&game), [team(1), team(1), team(1)]);
    assert_eq!(*game.resource::<Reveals>(), Reveals::default());

    // The mode's call that names no team, as it has no acting unit, fails, as do a negative
    // radius, a time of 0 and a negative one.
    let fails = [
        (None, "2", 100, ApiError::NoActingUnit),
        (Some(caster), "-1", 100, ApiError::NegativeRadius),
        (Some(caster), "2", 0, ApiError::ZeroTime),
        (Some(caster), "2", -1, ApiError::NegativeTime),
    ];
    for (actor, radius, ms, error) in fails {
        let failed = Vision::reveal(&mut game, actor, target, radius, ms);
        assert_eq!(failed, Err(FailureKind::Api(error)), "{error:?}");
    }
    assert_eq!(*game.resource::<Reveals>(), Reveals::default());

    // A match holds 4,096 reveals under way: of the 4,097 that the calls of a tick queue, 16 of
    // 250 each, within a call's operations, and one of 97, the last is refused and counted, until
    // the next Vision stage begins; a snapshot of 4,097 is refused by name.
    assert_eq!(game.resource::<RefusedReveals>().get(), 0);
    for times in [[250; 16].as_slice(), &[97]].concat() {
        assert_eq!(
            Vision::reveal_times(&mut game, caster, target, times),
            Ok(())
        );
    }
    assert_eq!(game.resource::<Reveals>().len(), Reveals::MOST);
    assert_eq!(game.resource::<RefusedReveals>().get(), 1);
    let mut restored = vision_match();
    assert_eq!(Release::refusal_into(&game, &mut restored), None);
    let held: Vec<Reveal> = game.resource::<Reveals>().iter().copied().collect();
    let over = Reveals::unchecked(held.iter().copied().chain([held[0]]));
    game.insert_resource(over);
    let refused = SnapshotError::Invalid {
        ty: Reveals::NAME,
        id: None,
    };
    assert_eq!(
        Release::refusal_into(&game, &mut vision_match()),
        Some(refused)
    );
    game.insert_resource(Reveals::unchecked(held));
    game.step();
    assert_eq!(game.resource::<RefusedReveals>().get(), 0);
    assert!(!game.resource::<Reveals>().is_empty());
}

#[test]
fn a_held_reveal_shows_its_cells_until_a_script_ends_it() {
    // Team 2 shares its vision with team 0, which the reveals to team 0 pass by.
    let mut game = vision_match_of_named_teams();
    for (of, other) in [(0, 2), (2, 0)] {
        let (of, other) = (Team::new(of), Team::new(other));
        let mut relations = game.relations_mut();
        relations.set(of, other, Relation::Friendly, VisionShare::Shared);
    }
    Players::spawn(&mut game, 1, 0);
    let team = |index| TeamSet::of(Team::new(index));
    let caster = Vision::spawn_seer(&mut game, -9, -9, Team::new(0), None);
    let target = Vision::spawn_seer(&mut game, 5, 0, Team::new(1), None);
    let far = Vision::spawn_seer(&mut game, 9, 9, Team::new(1), None);
    let run_at = |game: &mut Match, at, body: &str| {
        assert_eq!(Vision::run(game, None, at, body), Ok(()));
        game.step();
        [target, far].map(|id| Vision::seen_by(game, id))
    };
    let run = |game: &mut Match, body: &str| run_at(game, caster, body);
    let (own, shown) = (team(1), team(1).with(Team::new(0)));
    let cells = |game: &Match| {
        let player = game.player_entity(PlayerSlot::new(0)).unwrap();
        let cells = game.get::<SeenCells>(player).unwrap().cells();
        (0..400).filter(|&cell| cells.holds(cell)).count()
    };
    // 2 m round (5, 0) shows the target alone, for as long as it holds, also in a restored match.
    let disc = "ctx.hold_reveal(vector(5, 0, 0), 2, at.team);";
    assert_eq!(run(&mut game, disc), [shown, own]);
    for _ in 0..50 {
        game.step();
    }
    assert_eq!(run(&mut game, ""), [shown, own]);
    let mut restored = vision_match_of_named_teams();
    Players::spawn(&mut restored, 1, 0);
    Release::restore_into(&game, &mut restored);
    assert_eq!(run(&mut restored, ""), [shown, own]);
    // Every cell, beside it; then the disc's end leaves the whole area's, whose end leaves none.
    // An end of another radius, or of another team, ends none.
    let whole = "ctx.hold_reveal(at.team);";
    assert_eq!(run(&mut game, whole), [shown, shown]);
    assert_eq!(cells(&game), 400);
    let other = "ctx.end_reveal(vector(5, 0, 0), 3, at.team);";
    assert_eq!(run(&mut game, other), [shown, shown]);
    let other = "ctx.end_reveal(at.team);";
    assert_eq!(run_at(&mut game, target, other), [shown, shown]);
    assert_eq!(game.resource::<Reveals>().len(), 2);
    let ends = "ctx.end_reveal(vector(5, 0, 0), 2, at.team);";
    assert_eq!(run(&mut game, ends), [shown, shown]);
    assert_eq!(game.resource::<Reveals>().len(), 1);
    assert_eq!(run(&mut game, "ctx.end_reveal(at.team);"), [own, own]);
    assert_eq!(*game.resource::<Reveals>(), Reveals::default());
    assert_eq!(cells(&game), 0);
    // Two alike each end by a call of their own.
    assert_eq!(run(&mut game, &disc.repeat(2)), [shown, own]);
    assert_eq!(run(&mut game, ends), [shown, own]);
    assert_eq!(run(&mut game, ends), [own, own]);
}

#[test]
fn no_team_sees_past_the_play_area() {
    let mut game = vision_match_of_named_teams();
    let team = |index| TeamSet::of(Team::new(index));
    // Team 0 sees 20 m from the origin, so the whole map of 20 m by 20 m; a unit of team 1 stands
    // at (5, 0), one at (−5, 0).
    let seer = Vision::spawn_seer(&mut game, 0, 0, Team::new(0), Some(20));
    let units = [5, -5].map(|x| Vision::spawn_seer(&mut game, x, 0, Team::new(1), None));
    let (own, shown) = (team(1), team(1).with(Team::new(0)));
    let seen = |game: &mut Match| {
        game.step();
        units.map(|id| Vision::seen_by(game, id))
    };
    assert_eq!(seen(&mut game), [shown, shown]);
    // In the half of x 0 to 10, the unit at (−5, 0) lies past the area; a reveal of it shows none
    // of it either. The area back over the map shows both.
    let area = |least| Bounds::new([Num::int(least), Num::int(-10)], [Num::int(10); 2]).unwrap();
    PlayArea::set(&mut game, area(0));
    assert_eq!(seen(&mut game), [shown, own]);
    let held = "ctx.hold_reveal(at.team); ctx.hold_reveal(vector(-5, 0, 0), 2, at.team);";
    assert_eq!(Vision::run(&mut game, None, seer, held), Ok(()));
    assert_eq!(seen(&mut game), [shown, own]);
    PlayArea::set(&mut game, area(-10));
    assert_eq!(seen(&mut game), [shown, shown]);
}

#[test]
fn a_script_explores_and_shrouds_cells_for_a_teams_players() {
    let mut game = vision_match_of_named_teams();
    Vision::shroud_grid(&mut game);
    Players::spawn(&mut game, 2, 0);
    let seer = Vision::spawn_seer(&mut game, 0, 0, Team::new(0), Some(1));
    let other = Vision::spawn_seer(&mut game, 0, 5, Team::new(1), None);
    game.step();
    let explored = |game: &Match| {
        let player = game.player_entity(PlayerSlot::new(0)).unwrap();
        let cells = game.get::<ExploredCells>(player).unwrap().cells();
        (0..400).filter(|&cell| cells.holds(cell)).count()
    };
    let mut run = |at, body: &str| {
        assert_eq!(Vision::run(&mut game, None, at, body), Ok(()));
        let applied = explored(&game);
        game.step();
        [applied, explored(&game)]
    };
    // The seer's team sees the 4 cells round it. 1 m round (5, 5) are 4 more; all of the map 400.
    let near = |call: &str| format!("ctx.{call}(vector(5, 0, 5), 1, at.team);");
    assert_eq!(run(seer, ""), [4, 4]);
    assert_eq!(run(seer, &near("explore")), [8, 8]);
    assert_eq!(run(other, "ctx.explore(at.team);"), [8, 8]);
    // Shrouded 1 m round (5, 5), those 4 are gone; all of the map, all but what the tick's Vision
    // stage sees.
    assert_eq!(run(seer, &near("shroud")), [4, 4]);
    assert_eq!(run(seer, "ctx.explore(at.team);"), [400, 400]);
    assert_eq!(run(seer, "ctx.shroud(at.team);"), [0, 4]);
    // A map that starts known keeps none explored.
    let mut known = vision_match_of_named_teams();
    Players::spawn(&mut known, 1, 0);
    let seer = Vision::spawn_seer(&mut known, 0, 0, Team::new(0), Some(1));
    let body = "ctx.explore(at.team);";
    assert_eq!(Vision::run(&mut known, None, seer, body), Ok(()));
    assert_eq!(explored(&known), 0);
}

#[test]
fn a_unit_in_brush_is_seen_only_from_its_brush_and_by_a_reveal() {
    // Brush A from (2, −2) to (6, 2) holds the 1 m cells whose centers have x from 2.5 to 5.5 and z
    // from −1.5 to 1.5; brush B from (5, −2) to (9, 2) those from 6.5 to 8.5, as the column of
    // 5.5, which both hold, is A's, the first the map lists.
    let area = |[x0, z0]: [i64; 2], [x1, z1]: [i64; 2]| {
        let corners = [[x0, z0], [x1, z0], [x1, z1], [x0, z1]].map(|point| point.map(Num::int));
        Polygon::new(corners).unwrap()
    };
    let brush = [area([2, -2], [6, 2]), area([5, -2], [9, 2])];
    let mut game = vision_match_with_brush(3, &brush);
    let team = |index| TeamSet::of(Team::new(index));
    let and = |a: u8, b: u8| team(a).with(Team::new(b));
    // Team 1 hides in A at (3, 0), its cell's center (3.5, 0.5); team 0 watches from (0, 0), 3.54 m
    // off, and team 2 lurks in B at (8, 0), 5 m off. Each sees 6 m.
    let hider = Vision::spawn_seer(&mut game, 3, 0, Team::new(1), Some(6));
    let watcher = Vision::spawn_seer(&mut game, 0, 0, Team::new(0), Some(6));
    let lurker = Vision::spawn_seer(&mut game, 8, 0, Team::new(2), Some(6));
    game.step();
    // The hider is seen by no one outside A; it sees out of A, so the watcher is seen by it, and
    // not into B, so the lurker is not. The watcher sees no brush cell at all.
    let seen = |game: &Match| [hider, watcher, lurker].map(|id| Vision::seen_by(game, id));
    assert_eq!(seen(&game), [team(1), and(0, 1), team(2)]);
    // A unit of team 2 at (5, 0), in the column both hold, stands in A, and so sees the hider, 2 m
    // off.
    Vision::spawn_seer(&mut game, 5, 0, Team::new(2), Some(3));
    game.step();
    assert_eq!(seen(&game)[0], and(1, 2));
    // The watcher's reveal of 1 m round the hider sees into A for its 3 ticks.
    assert_eq!(
        Vision::reveal(&mut game, Some(watcher), hider, "1", 100),
        Ok(())
    );
    for _ in 0..3 {
        game.step();
        assert_eq!(seen(&game)[0], and(1, 2).with(Team::new(0)));
    }
    game.step();
    assert_eq!(seen(&game)[0], and(1, 2));
    // Once the watcher stands in A too, at (2, 1), its cell's center (2.5, 1.5), it sees the hider
    // from there.
    *game.part_mut::<Position>(watcher) = Position::from((2, 0, 1));
    game.step();
    assert_eq!(seen(&game)[0], and(1, 2).with(Team::new(0)));
}

#[test]
fn a_box_is_seen_and_detected_by_any_cell_it_covers() {
    // A box of 6 by 2 m at (5, 0) covers the 1 m cells from column 2 to 7 and rows -1 and 0; its
    // own cell, (5, 0), lies 5.5 m and more from (-1, 0). A seer of team 0 there sees 4 m: the
    // center of cell (2, 0), (2.5, 0.5), lies √12.5 ≈ 3.54 m off, in sight, and that of (3, 0),
    // (3.5, 0.5), √20.5 ≈ 4.53 m off, out of it. So team 0 sees the box by its edge's cells alone,
    // where a unit seen by the cell of its position would stay hidden.
    let mut game = vision_match();
    let team = |index| TeamSet::of(Team::new(index));
    let core = UnitTypeCore::default();
    let building = Units::load_type(&mut game, TypeScope::Mode, "building", &core);
    Units::give_type(&mut game, building, Life::full(Num::int(100)));
    let body = BodyForm::new(
        BodyShape::box_sized([Num::int(6), Num::int(2)]).unwrap(),
        Layer::FIRST,
    );
    Units::give_type(&mut game, building, body);
    let building = Spawn::of(building, (5, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    let seer = Vision::spawn_seer(&mut game, -1, 0, Team::new(0), Some(4));
    game.step();
    assert_eq!(Vision::seen_by(&game, building), team(1).with(Team::new(0)));
    // A script's query reaches the box from its edge too, 3 m from the seer: within 3 m, not
    // within 3 m less a bit. Its radius reads `()`, as a box has none.
    let read = |game: &mut Match, expression: &str, of| Units::read(game, expression, of).unwrap();
    let find = |radius: &str| format!(r#"ctx.find(of, of.position, {radius}, "enemies")"#);
    assert_eq!(Unit::ids(read(&mut game, &find("3"), seer)), [building]);
    let short = find("3 - num(1) / 16777216");
    assert_eq!(
        Unit::ids(read(&mut game, &short, seer)),
        <[StableId; 0]>::default()
    );
    assert!(read(&mut game, "of.radius", building).is_unit());
    // A step west, to (-2, 0), and the edge's centers lie √20.5 m off: no cell of it is seen.
    let entity = game.unit_entity(seer);
    *game.get_mut::<Position>(entity).unwrap() = Position::from((-2, 0, 0));
    game.step();
    assert_eq!(Vision::seen_by(&game, building), team(1));
    // Hidden, it is seen only by detection: a detector of team 0 at (-1, 0), seeing 4 m, detects
    // the edge's cells, and the seer, which does not detect, back there too, does not.
    Units::hold_properties(&mut game, building, TagProperties::default().with_hidden());
    *game.get_mut::<Position>(entity).unwrap() = Position::from((-1, 0, 0));
    game.step();
    assert_eq!(Vision::seen_by(&game, building), team(1));
    let ward = Vision::spawn_seer(&mut game, -1, 1, Team::new(0), Some(4));
    Units::hold_properties(&mut game, ward, TagProperties::default().with_detects());
    game.step();
    assert_eq!(Vision::seen_by(&game, building), team(1).with(Team::new(0)));
}

#[test]
fn a_player_holds_the_cells_its_team_sees_and_of_a_shrouded_map_those_it_explored() {
    // A seer of team 0 sees 1 m: the four cells round its point (x, 0), whose centers stand
    // √0.5 m off, at x ± 0.5 by ±0.5.
    let around = |x: i64| {
        let grid = Grid::new(
            Num::int(1),
            Bounds::new([Num::int(-10), Num::int(-10)], [Num::int(10), Num::int(10)]).unwrap(),
        )
        .unwrap();
        let mut cells: Vec<usize> = [(-1, -1), (1, -1), (-1, 1), (1, 1)]
            .map(|(dx, dz)| {
                let half = |twice: i64| Num::int(twice) / Num::int(2);
                grid.cell_of(Vec3::new(half(2 * x + dx), Num::ZERO, half(dz)))
                    .unwrap()
            })
            .into();
        cells.sort_unstable();
        cells
    };
    let held =
        |cells: &CellBits| -> Vec<usize> { (0..400).filter(|&cell| cells.holds(cell)).collect() };
    let start = |shroud: bool| {
        let mut game = vision_match();
        if shroud {
            Vision::shroud_grid(&mut game);
        }
        Players::spawn(&mut game, 1, 0);
        let seer = Vision::spawn_seer(&mut game, 0, 0, Team::new(0), Some(1));
        game.step();
        (game, seer)
    };
    let (mut game, seer) = start(true);
    let cells = |game: &Match| {
        let player = game.player_entity(PlayerSlot::new(0)).unwrap();
        let seen = game.get::<SeenCells>(player).unwrap().cells();
        let explored = game.get::<ExploredCells>(player).unwrap().cells();
        (held(seen), held(explored))
    };
    assert_eq!(cells(&game), (around(0), around(0)));
    // It steps 5 m: its team sees the four cells there, and explored those and the four before.
    let entity = game.unit_entity(seer);
    *game.get_mut::<Position>(entity).unwrap() = Position::from((5, 0, 0));
    game.step();
    let mut both = [around(0), around(5)].concat();
    both.sort_unstable();
    assert_eq!(cells(&game), (around(5), both.clone()));
    // A stage that sees what the last saw writes neither.
    let written = |game: &Match| {
        let player = game.player_entity(PlayerSlot::new(0)).unwrap();
        let seen = game
            .entity(player)
            .get_ref::<SeenCells>()
            .unwrap()
            .last_changed();
        let explored = game
            .entity(player)
            .get_ref::<ExploredCells>()
            .unwrap()
            .last_changed();
        (seen, explored)
    };
    let before = written(&game);
    game.step();
    assert_eq!(written(&game), before);
    // The explored cells are state, restored with the rest; the seen ones the next stage derives
    // again.
    let mut restored = vision_match();
    Vision::shroud_grid(&mut restored);
    Release::restore_into(&game, &mut restored);
    assert_eq!(cells(&restored), (Vec::new(), both.clone()));
    restored.step();
    assert_eq!(cells(&restored), (around(5), both));
    // A map that starts known keeps no explored cell, and its team sees alike.
    let (known, _) = start(false);
    let player = known.player_entity(PlayerSlot::new(0)).unwrap();
    assert!(
        known
            .get::<ExploredCells>(player)
            .unwrap()
            .cells()
            .is_empty()
    );
    assert_eq!(
        held(known.get::<SeenCells>(player).unwrap().cells()),
        around(0)
    );
}

#[test]
fn a_neutral_unit_that_does_not_walk_is_seen_by_a_neutral_team_where_it_explored() {
    // Team 0 regards team 2 as neutral and team 1 as hostile; nothing of team 0 sees (8, 8). A
    // grid of `neutral_in_fog` shows team 0 the neutral units that do not walk.
    let start = |shroud: bool, neutral_in_fog: bool| {
        let mut game = vision_match();
        if shroud {
            Vision::shroud_grid(&mut game);
        }
        if neutral_in_fog {
            Vision::neutral_in_fog(&mut game);
        }
        Players::spawn(&mut game, 2, 0);
        let relations = &mut game.relations_mut();
        relations.set(
            Team::new(0),
            Team::new(2),
            Relation::Neutral,
            VisionShare::Apart,
        );
        let building = Vision::spawn_seer(&mut game, 8, 8, Team::new(2), None);
        let hostile = Vision::spawn_seer(&mut game, 8, -8, Team::new(1), None);
        let walker = Vision::spawn_seer(&mut game, -8, 8, Team::new(2), None);
        game.insert_parts(walker, MoveStep::new(Num::ONE).unwrap());
        game.step();
        (game, [building, hostile, walker])
    };
    let seen = |game: &Match, id| Vision::seen_by(game, id).contains(Team::new(0));
    // A map that starts known: team 0 sees the neutral building alone, not a hostile one nor a
    // neutral walker, as Zero Hour draws only a neutral immobile object in the fog.
    let (known, units) = start(false, true);
    assert_eq!(units.map(|id| seen(&known, id)), [true, false, false]);
    // A grid that does not say so shows none of them.
    let (plain, units) = start(false, false);
    assert_eq!(units.map(|id| seen(&plain, id)), [false; 3]);
    // A shrouded map: none until team 0 explores the building's cell, then the building after
    // its seer left.
    let (mut shrouded, [building, ..]) = start(true, true);
    assert!(!seen(&shrouded, building));
    let scout = Vision::spawn_seer(&mut shrouded, 7, 8, Team::new(0), Some(2));
    shrouded.step();
    assert!(seen(&shrouded, building));
    let entity = shrouded.unit_entity(scout);
    *shrouded.get_mut::<Position>(entity).unwrap() = Position::from((-7, 0, -8));
    shrouded.step();
    assert!(seen(&shrouded, building));
    // Team 0 has two players, and the building is seen where either explored its cell: with the
    // first player's cells forgotten, none of the grid's 400 held, the second's still hold it,
    // and with both forgotten it is seen no more.
    for (player_slot, still) in [(0, true), (1, false)] {
        let player = shrouded
            .player_entity(PlayerSlot::new(player_slot))
            .unwrap();
        *shrouded.get_mut::<ExploredCells>(player).unwrap() = ExploredCells::of_cells(400, &[]);
        shrouded.step();
        assert_eq!(seen(&shrouded, building), still, "player {player_slot}");
    }
}

/// A unit type of 100 life that `world` loads, named `name`, of `stealth`, and of no sight.
fn load_stealthy(world: &mut Match, name: &str, stealth: Stealth) {
    let core = UnitTypeCore::default();
    let unit_type = Units::load_type(world, TypeScope::Mode, name, &core);
    Units::give_type(world, unit_type, Life::full(Num::int(100)));
    Units::give_type(world, unit_type, stealth);
}

/// Whether the unit `id`'s stealth hides it.
fn hiding(game: &Match, id: StableId) -> bool {
    let tags = game.part::<StatusTags>(id).get();
    tags.contains(Vision::HIDING.tag())
}

#[test]
fn a_unit_of_a_stealth_hides_once_no_break_held_for_its_delay() {
    // Team 0 sees 6 m from (0, 0); team 1's sneak, at (2, 0), well within, hides 3 ticks after
    // its spawn and after each tick a break of its own held: a step past 1 m, a shot or a strike,
    // these two through the tick after theirs, or a rider attacking from it.
    let mut game = vision_match_of_teams(2);
    Units::name_kinds(&mut game, &["true"], &[], &[]);
    let all = Filter::of_match_relations(&game, RelationSet::All);
    let stealth = |breaks: &[StealthBreak]| Stealth {
        delay: Ticks::new(3),
        breaks: breaks.iter().copied().collect(),
        step_max: Num::ONE,
        requires: Filters::from(all),
        rider: false,
    };
    let every = [
        StealthBreak::Move,
        StealthBreak::Fire,
        StealthBreak::Damage,
        StealthBreak::Riders,
    ];
    load_stealthy(&mut game, "sneak", stealth(&every));
    load_stealthy(&mut game, "still", stealth(&[StealthBreak::Move]));
    let seer = Vision::spawn_seer(&mut game, 0, 0, Team::new(0), Some(6));
    let spawn = |game: &mut Match, name: &str, z: i64| {
        let at = Vec3::new(Num::int(2), Num::ZERO, Num::int(z));
        Spawn::named(game, name, at).team(Team::new(1)).place(game)
    };
    let sneak = spawn(&mut game, "sneak", 0);
    let still = spawn(&mut game, "still", 2);
    let team = |index| TeamSet::of(Team::new(index));
    let both = team(0).with(Team::new(1));
    // Spawned before tick 0, each counts its delay from it: seen in ticks 0 to 2, hidden from 3.
    let steps = |game: &mut Match, count: usize| {
        (0..count)
            .map(|_| {
                game.step();
                [sneak, still].map(|id| hiding(game, id))
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        steps(&mut game, 4),
        [[false; 2], [false; 2], [false; 2], [true; 2]]
    );
    assert_eq!(Vision::seen_by(&game, sneak), team(1));
    assert_eq!(Vision::seen_by(&game, seer), team(0));

    // A step of 1 m, in tick 4, is no break; one of 1.5 m shows the sneak in the tick it lands,
    // 5, and it hides again 3 ticks on, in 8.
    let step_to = |game: &mut Match, x: Num| {
        let entity = game.unit_entity(sneak);
        *game.get_mut::<Position>(entity).unwrap() =
            Position::from(Vec3::new(x, Num::ZERO, Num::ZERO));
    };
    step_to(&mut game, Num::int(3));
    assert_eq!(steps(&mut game, 1), [[true; 2]]);
    step_to(&mut game, Num::int(3) + Num::HALF + Num::ONE);
    assert_eq!(
        steps(&mut game, 4),
        [[false, true], [false, true], [false, true], [true, true]]
    );
    assert_eq!(Vision::seen_by(&game, sneak), team(1));

    // A shot fired in tick 9 holds through 10: the sneak shows from 9 and hides in 13. A strike,
    // dealt in 14, shows it as long, to 17; `still`, whose stealth breaks on no strike, stays
    // hidden.
    let fired = Tick::new(9);
    game.part_mut::<BreakTicks>(sneak).fire(fired);
    let shown = |game: &mut Match| {
        let flags = steps(game, 5);
        flags
            .into_iter()
            .map(|[sneak, _]| sneak)
            .collect::<Vec<_>>()
    };
    assert_eq!(shown(&mut game), [false, false, false, false, true]);
    assert_eq!(Vision::seen_by(&game, sneak), team(1));
    Combat::queue_damage(&mut game, None, sneak, Num::ONE, "true");
    Combat::queue_damage(&mut game, None, still, Num::ONE, "true");
    assert_eq!(steps(&mut game, 1), [[false, true]]);
    assert_eq!(Vision::seen_by(&game, sneak), both);
    assert_eq!(shown(&mut game), [false, false, false, true, true]);

    // A rider attacking from it in 20 shows it in 20 alone, and it hides 3 ticks on, in 23.
    game.part_mut::<BreakTicks>(sneak)
        .rider_attacks(Tick::new(20));
    assert_eq!(shown(&mut game), [false, false, false, true, true]);

    // What its stealth counted is state, restored with the rest.
    let mut restored = vision_match_of_teams(2);
    Units::name_kinds(&mut restored, &["true"], &[], &[]);
    load_stealthy(&mut restored, "sneak", stealth(&every));
    load_stealthy(&mut restored, "still", stealth(&[StealthBreak::Move]));
    Release::restore_into(&game, &mut restored);
    assert_eq!(
        restored.part::<StealthClock>(sneak),
        game.part::<StealthClock>(sneak)
    );
    assert!(hiding(&restored, sneak));
}

#[test]
fn a_stealth_waits_for_the_tags_it_requires() {
    // A camouflaged unit requires the test tag that detects, as Zero Hour's camouflage waits for
    // its upgrade: lacking it in ticks 0 to 4, it hides 3 ticks after the last, in 7.
    let mut game = vision_match_of_teams(2);
    Stats::load_test_modifiers(&mut game);
    let requires = Filter::of_match(&game, "all:test_detects");
    let stealth = Stealth {
        delay: Ticks::new(3),
        breaks: Breaks::default(),
        step_max: Num::ZERO,
        requires: Filters::from(requires),
        rider: false,
    };
    load_stealthy(&mut game, "camo", stealth);
    let at = Vec3::new(Num::int(2), Num::ZERO, Num::ZERO);
    let camo = Spawn::named(&game, "camo", at)
        .team(Team::new(1))
        .place(&mut game);
    for _ in 0..5 {
        game.step();
        assert!(!hiding(&game, camo));
    }
    Units::hold_properties(&mut game, camo, TagProperties::default().with_detects());
    let hidden: Vec<bool> = (0..4)
        .map(|_| {
            game.step();
            hiding(&game, camo)
        })
        .collect();
    assert_eq!(hidden, [false, false, true, true]);
}

#[test]
fn a_stealth_by_its_rider_takes_its_first_riders_rules_and_its_own_while_none_rides() {
    // A bike, of no break and no delay of its own, hides in its first tick while empty. Led by
    // a camouflaged rider, which lacks the tag its stealth requires in tick 1, it shows; once the
    // rider holds it, the bike hides 3 ticks, the rider's delay, after the last it showed in, 1,
    // in 4. Led by a rider of no stealth, it shows; empty again, it hides in the next tick
    // (04-capabilities/vision.md, A container may hide as its rider does).
    let mut game = vision_match_of_teams(2);
    Stats::load_test_modifiers(&mut game);
    let all = Filter::of_match_relations(&game, RelationSet::All);
    let bike = Stealth {
        delay: Ticks::ZERO,
        breaks: Breaks::default(),
        step_max: Num::ZERO,
        requires: Filters::from(all),
        rider: true,
    };
    load_stealthy(&mut game, "bike", bike.clone());
    let camo = Stealth {
        delay: Ticks::new(3),
        requires: Filters::from(Filter::of_match(&game, "all:test_detects")),
        rider: false,
        ..bike
    };
    load_stealthy(&mut game, "camo", camo);
    let core = UnitTypeCore::default();
    let plain = Units::load_type(&mut game, TypeScope::Mode, "plain", &core);
    Units::give_type(&mut game, plain, Life::full(Num::int(100)));
    let spawn = |game: &mut Match, name: &str, x: i64| {
        let at = Vec3::new(Num::int(x), Num::ZERO, Num::ZERO);
        Spawn::named(game, name, at).team(Team::new(1)).place(game)
    };
    let bike = spawn(&mut game, "bike", 2);
    let [camo, plain] = [("camo", 3), ("plain", 4)].map(|(name, x)| spawn(&mut game, name, x));
    assert_eq!(game.part::<StealthRider>(bike).get(), None);
    let step = |game: &mut Match| {
        game.step();
        hiding(game, bike)
    };
    assert!(step(&mut game));
    *game.part_mut::<StealthRider>(bike) = StealthRider::new(Some(camo));
    assert!(!step(&mut game));
    Units::hold_properties(&mut game, camo, TagProperties::default().with_detects());
    let hidden: Vec<bool> = (0..4).map(|_| step(&mut game)).collect();
    assert_eq!(hidden, [false, false, true, true]);
    *game.part_mut::<StealthRider>(bike) = StealthRider::new(Some(plain));
    assert!(!step(&mut game));
    *game.part_mut::<StealthRider>(bike) = StealthRider::default();
    assert!(step(&mut game));
}

#[test]
fn a_detector_shows_a_hidden_enemy_where_its_group_sees_and_it_detects() {
    // Team 1's sneak, hidden at once, stands at (5, 0), its cell's center at (5.5, 0.5), √30.5 ≈
    // 5.52 m from team 0's detectors at (0, 0). One sees 6 m and detects 4: none shows it. One sees
    // 6 m and detects 9: it shows it to team 0, and to no third team. One sees 3 m and detects 9,
    // alone: its group does not see the cell, so its detection shows nothing. One that sees 6 m and
    // detects 9 orphans alone, as a detector of mines detects mines alone, shows a second sneak, an
    // orphan, at (5, 1), and not the first (04-capabilities/vision.md, A detector may detect mines
    // alone).
    let mut game = vision_match_of_teams(3);
    let all = Filter::of_match_relations(&game, RelationSet::All);
    let stealth = Stealth {
        delay: Ticks::ZERO,
        breaks: Breaks::default(),
        step_max: Num::ZERO,
        requires: Filters::from(all),
        rider: false,
    };
    load_stealthy(&mut game, "sneak", stealth);
    let core = UnitTypeCore::default();
    let detector = |game: &mut Match, name: &str, sight: i64, detect: i64| {
        let unit_type = Units::load_type(game, TypeScope::Mode, name, &core);
        Units::give_type(game, unit_type, Life::full(Num::int(100)));
        Units::give_type(game, unit_type, Sight::new(Num::int(sight)).unwrap());
        let range = Distance::new(Num::int(detect)).unwrap();
        Units::give_type(game, unit_type, DetectRange::new(range));
        unit_type
    };
    detector(&mut game, "short", 6, 4);
    detector(&mut game, "long", 6, 9);
    detector(&mut game, "near", 3, 9);
    let sapper = detector(&mut game, "sapper", 6, 9);
    Units::give_type(&mut game, sapper, DetectedTag(Orphaned::TAG.tag()));
    let at = Vec3::new(Num::int(5), Num::ZERO, Num::ZERO);
    let sneak = Spawn::named(&game, "sneak", at)
        .team(Team::new(1))
        .place(&mut game);
    Vision::spawn_seer(&mut game, 9, 9, Team::new(2), Some(20));
    let place = |game: &mut Match, name: &str| {
        let id = Spawn::named(game, name, Vec3::ZERO)
            .team(Team::new(0))
            .place(game);
        Units::hold_properties(game, id, TagProperties::default().with_detects());
        id
    };
    let team = |index| TeamSet::of(Team::new(index));
    // Whether team 0 may attack the sneak, as an enemy and by a forced aim, and team 2 as an
    // enemy, and whether team 0 and its own team 1 may cast at it: never a team it hides from
    // (04-capabilities/vision.md, A hiding unit is no target for those it hides from).
    let targeted = |game: &mut Match| {
        let mut state = SystemState::<Targets<'_, '_>>::new(game);
        let targets = state.get(game).unwrap();
        [
            targets.enemy(Team::new(0), sneak).is_some(),
            (targets.aimed(Team::new(0), AttackAim::Forced(sneak))).is_some(),
            targets.enemy(Team::new(2), sneak).is_some(),
            targets.target_for(Team::new(0), sneak).is_some(),
            targets.target_for(Team::new(1), sneak).is_some(),
        ]
    };
    assert_eq!(targeted(&mut game), [true; 5]);
    let short = place(&mut game, "short");
    game.step();
    assert!(hiding(&game, sneak));
    assert_eq!(Vision::seen_by(&game, sneak), team(1));
    assert_eq!(targeted(&mut game), [false, false, false, false, true]);
    let long = place(&mut game, "long");
    game.step();
    assert_eq!(Vision::seen_by(&game, sneak), team(1).with(Team::new(0)));
    assert_eq!(targeted(&mut game), [true, true, false, true, true]);
    for id in [short, long] {
        game.insert_parts(id, Dead);
    }
    let near = place(&mut game, "near");
    game.step();
    assert_eq!(Vision::seen_by(&game, sneak), team(1));
    game.insert_parts(near, Dead);
    let at = Vec3::new(Num::int(5), Num::ONE, Num::ZERO);
    let orphan = Spawn::named(&game, "sneak", at)
        .team(Team::new(1))
        .place(&mut game);
    let entity = game.unit_entity(orphan);
    game.entity_mut(entity).insert(Orphaned);
    let mut status = game.get_mut::<StatusTags>(entity).unwrap();
    *status = status.turned(Orphaned::TAG, true);
    place(&mut game, "sapper");
    game.step();
    assert!(hiding(&game, orphan));
    assert_eq!(Vision::seen_by(&game, sneak), team(1));
    assert_eq!(Vision::seen_by(&game, orphan), team(1).with(Team::new(0)));
}

/// Team 1's disguised husk, which does not hide, stands at (5, 0), √30.5 ≈ 5.52 m from the
/// detectors at (0, 0), each of which sees 6 m. Team 0 sees it by sight alone. Team 2, friendly to
/// team 1, detects it 9 m, and its disguise stays; team 0's detector of 4 m falls short of it, and
/// it stays; team 0's of 9 m ends it as the stage ends (04-capabilities/vision.md, A disguise is a
/// look and a pass).
#[test]
fn a_disguise_ends_as_a_team_hostile_to_its_own_detects_it() {
    let mut game = vision_match_of_teams(3);
    let mut relations = game.relations_mut();
    relations.set(
        Team::new(2),
        Team::new(1),
        Relation::Friendly,
        VisionShare::Shared,
    );
    relations.set(
        Team::new(1),
        Team::new(2),
        Relation::Friendly,
        VisionShare::Shared,
    );
    let core = UnitTypeCore::default();
    let detector = |game: &mut Match, name: &str, detect: i64| {
        let unit_type = Units::load_type(game, TypeScope::Mode, name, &core);
        Units::give_type(game, unit_type, Life::full(Num::int(100)));
        Units::give_type(game, unit_type, Sight::new(Num::int(6)).unwrap());
        let range = Distance::new(Num::int(detect)).unwrap();
        Units::give_type(game, unit_type, DetectRange::new(range));
    };
    detector(&mut game, "short", 4);
    detector(&mut game, "long", 9);
    let husk = Units::type_named(&game, "husk").unwrap();
    let at = Vec3::new(Num::int(5), Num::ZERO, Num::ZERO);
    let disguised = Spawn::named(&game, "husk", at)
        .team(Team::new(1))
        .place(&mut game);
    game.insert_parts(
        disguised,
        Disguise {
            unit_type: husk,
            team: Team::new(0),
            player_slot: None,
            reveal_range: None,
        },
    );
    let place = |game: &mut Match, name: &str, team: u8| {
        let id = Spawn::named(game, name, Vec3::ZERO)
            .team(Team::new(team))
            .place(game);
        Units::hold_properties(game, id, TagProperties::default().with_detects());
    };
    let kept = |game: &mut Match| game.try_part::<Disguise>(disguised).is_some();
    place(&mut game, "long", 2);
    game.step();
    assert!(kept(&mut game));
    place(&mut game, "short", 0);
    game.step();
    assert!(kept(&mut game));
    let teams = TeamSet::of(Team::new(1))
        .with(Team::new(2))
        .with(Team::new(0));
    assert_eq!(Vision::seen_by(&game, disguised), teams);
    place(&mut game, "long", 0);
    game.step();
    assert!(!kept(&mut game));
}

#[test]
fn a_shown_type_is_seen_by_every_other_team_while_its_tags_pass() {
    // Team 1's beacon at (5, 0), of 1 m of sight, is shown within 2 m: teams 0 and 2, which see
    // nothing of their own, see it. One that requires the test tag that detects is not shown
    // until it holds it.
    let mut game = vision_match_of_teams(3);
    Stats::load_test_modifiers(&mut game);
    let core = UnitTypeCore::default();
    let beacon = |game: &mut Match, name: &str, requires: &str| {
        let unit_type = Units::load_type(game, TypeScope::Mode, name, &core);
        Units::give_type(game, unit_type, Life::full(Num::int(100)));
        Units::give_type(game, unit_type, Sight::new(Num::ONE).unwrap());
        let requires = Filter::of_match(game, requires);
        let range = Num::int(2);
        Units::give_type(game, unit_type, ShownRange { range, requires });
    };
    beacon(&mut game, "open", "all");
    beacon(&mut game, "tagged", "all:test_detects");
    let at = Vec3::new(Num::int(5), Num::ZERO, Num::ZERO);
    let place =
        |game: &mut Match, name: &str| Spawn::named(game, name, at).team(Team::new(1)).place(game);
    let team = |index| TeamSet::of(Team::new(index));
    let all = team(0).with(Team::new(1)).with(Team::new(2));
    let open = place(&mut game, "open");
    game.step();
    assert_eq!(Vision::seen_by(&game, open), all);
    game.insert_parts(open, Dead);
    let tagged = place(&mut game, "tagged");
    game.step();
    assert_eq!(Vision::seen_by(&game, tagged), team(1));
    Units::hold_properties(&mut game, tagged, TagProperties::default().with_detects());
    game.step();
    assert_eq!(Vision::seen_by(&game, tagged), all);
}

#[test]
fn a_spy_sees_what_the_hostile_units_it_selects_see_while_it_lives_and_its_tags_pass() {
    // Team 0's station at (-5, 0) spies on the hostile units of the test tag that detects while it
    // holds that tag itself: team 1's scout at (5, 0) holds it, so team 0 sees the husk at its
    // feet, in the cell its 1 m of sight reveals; team 2's scout at (5, 6) does not, so its husk
    // stays its own team's. The station's own sight of 1 m reaches neither; once it dies, its spy
    // ends.
    let mut game = vision_match_of_teams(3);
    Stats::load_test_modifiers(&mut game);
    let core = UnitTypeCore::default();
    let seer = |game: &mut Match, name: &str| {
        let unit_type = Units::load_type(game, TypeScope::Mode, name, &core);
        Units::give_type(game, unit_type, Life::full(Num::int(100)));
        Units::give_type(game, unit_type, Sight::new(Num::ONE).unwrap());
        unit_type
    };
    let station = seer(&mut game, "station");
    seer(&mut game, "scout");
    let spy = Spy {
        on: Filter::of_match(&game, "hostiles:test_detects"),
        requires: Filter::of_match(&game, "all:test_detects"),
    };
    Units::give_type(&mut game, station, Spies::from_iter([spy]));
    let place = |game: &mut Match, name: &str, (x, z): (i64, i64), team: u8| {
        let at = Vec3::new(Num::int(x), Num::ZERO, Num::int(z));
        Spawn::named(game, name, at)
            .team(Team::new(team))
            .place(game)
    };
    let station = place(&mut game, "station", (-5, 0), 0);
    let tagged = place(&mut game, "scout", (5, 0), 1);
    place(&mut game, "scout", (5, 6), 2);
    let near_tagged = place(&mut game, "husk", (5, 0), 1);
    let near_plain = place(&mut game, "husk", (5, 6), 2);
    let detects = TagProperties::default().with_detects();
    Units::hold_properties(&mut game, tagged, detects);
    let team = |index| TeamSet::of(Team::new(index));
    let seen = |game: &Match| [near_tagged, near_plain].map(|id| Vision::seen_by(game, id));
    game.step();
    assert_eq!(seen(&game), [team(1), team(2)]);
    Units::hold_properties(&mut game, station, detects);
    game.step();
    assert_eq!(seen(&game), [team(0).with(Team::new(1)), team(2)]);
    assert_eq!(Vision::seen_by(&game, tagged), team(0).with(Team::new(1)));
    game.insert_parts(station, Dead);
    game.step();
    assert_eq!(seen(&game), [team(1), team(2)]);
}

#[test]
fn an_area_of_sight_shows_its_casters_team_the_cells_round_it_while_it_lasts() {
    // Team 0's caster at (−8, 0) sees nothing; its scan, an area type that sees 3 m, lands at
    // (6, 0) and ends at tick 3: team 1's unit at (7, 0), its cell's center √3.25 ≈ 1.80 m from
    // the scan's, is seen by team 0 from the stage after it lands until it ends, and the scan
    // itself detects nothing, so team 1's hidden sneak beside it stays unseen.
    let declared = [
        Capability::Stats,
        Capability::Combat,
        Capability::Vision,
        Capability::Areas,
    ];
    let mut game = Match::builder(&declared).build();
    let bounds = Bounds::new([Num::int(-10), Num::int(-10)], [Num::int(10), Num::int(10)]).unwrap();
    Vision::load_grid(&mut game, Grid::new(Num::ONE, bounds).unwrap(), &[], 2);
    Vision::load_seers(&mut game);
    let core = UnitTypeCore::default();
    let scan = Units::load_type(&mut game, TypeScope::Mode, "scan", &core);
    let area = AreaData {
        radius: Distance::new(Num::int(3)).unwrap(),
        delay_ms: 0,
        duration_ms: 0,
        affects: None,
        inside: AreaInsideData::default(),
    };
    Areas::load_type(&mut game, scan, PackageIndex::MODE, &area);
    Units::give_type(&mut game, scan, Sight::new(Num::int(3)).unwrap());
    let action = Production::add_train(&mut game, scan, Ticks::ZERO, None);
    let all = Filter::of_match_relations(&game, RelationSet::All);
    let stealth = Stealth {
        delay: Ticks::ZERO,
        breaks: Breaks::default(),
        step_max: Num::ZERO,
        requires: Filters::from(all),
        rider: false,
    };
    load_stealthy(&mut game, "sneak", stealth);
    let caster = Vision::spawn_seer(&mut game, -8, 0, Team::new(0), None);
    let enemy = Vision::spawn_seer(&mut game, 7, 0, Team::new(1), None);
    let sneak = Spawn::named(&game, "sneak", Vec3::new(Num::int(6), Num::ZERO, Num::ONE))
        .team(Team::new(1))
        .place(&mut game);
    game.step();
    let team = |index| TeamSet::of(Team::new(index));
    assert_eq!(Vision::seen_by(&game, enemy), team(1));
    let by = Delivering {
        source: caster,
        action,
        rank: Rank::FIRST,
        start: None,
        launch: None,
    };
    let lasts = (
        Area::new(by, None, Tick::new(3)),
        AreaTrigger::at(Tick::new(3)),
    );
    Deliveries::spawn_of(&mut game, caster, scan, (6, 0, 0), lasts);
    let seen: Vec<[TeamSet; 2]> = (0..4)
        .map(|_| {
            game.step();
            [enemy, sneak].map(|id| Vision::seen_by(&game, id))
        })
        .collect();
    let both = team(1).with(Team::new(0));
    assert_eq!(
        seen,
        [
            [both, team(1)],
            [both, team(1)],
            [team(1), team(1)],
            [team(1), team(1)]
        ]
    );
}
