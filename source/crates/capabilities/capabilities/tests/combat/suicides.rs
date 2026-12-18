use super::*;

/// A bomber at the origin of 100 health, of 30 within 8 m, 2 ticks after its attack's start every
/// 5 ticks, its splash 3 m about itself at every unit but itself, sparing its kin when `kin`,
/// dealing itself `suicide` as its hit lands; its target, an enemy 6 m along `x`; an enemy 1 m
/// along `x`; an ally of another type 1 m along `z`; and a bomber of its team 1 m along −`z`,
/// kept from attacking.
fn bombing(kin: bool, suicide: Option<i64>) -> (Match, StableId, [StableId; 4]) {
    let mut game = fight_match();
    let all = Filter::of_release_relations(RelationSet::All);
    let splash = Splash::new(Num::int(3), all, true).unwrap().at_source();
    let splash = if kin { splash.sparing_kin() } else { splash };
    let bomber = combatant(100, 8, 2, 5, 30).splashing(splash);
    let bomber = match suicide {
        Some(amount) => bomber.suiciding(Num::int(amount)),
        None => bomber,
    };
    let [bomber, dummy] = load_types(&mut game, [bomber, dummy()]);
    let place = |game: &mut Match, unit_type, (x, z), team| {
        Spawn::of(unit_type, (x, 0, z))
            .team(Team::new(team))
            .place(game)
    };
    let source = place(&mut game, bomber, (0, 0), 0);
    let units = [
        place(&mut game, dummy, (6, 0), 1),
        place(&mut game, dummy, (1, 0), 1),
        place(&mut game, dummy, (0, 1), 0),
        place(&mut game, bomber, (0, -1), 0),
    ];
    Units::set_blocks(&mut game, units[3], &[Block::Attack]);
    Combat::attack(&mut game, source, units[0]);
    (game, source, units)
}

#[test]
fn a_splash_at_its_source_goes_off_about_its_attacker_and_a_suicide_spends_it() {
    let healths = |game: &Match, units: [StableId; 4]| units.map(|id| Stats::health(game, id));
    // The strike in tick 2 goes off about the bomber, not its target 6 m away: 30 to the enemy and
    // the ally within 3 m, and to the kin, as the splash spares none; the bomber spares itself.
    let (mut game, bomber, units) = bombing(false, None);
    game.run_until(2);
    assert_eq!(healths(&game, units), [100; 4]);
    game.step();
    assert_eq!(healths(&game, units), [100, 70, 70, 70]);
    assert_eq!(Stats::health(&game, bomber), 100);
    // A splash that spares its kin spares the bomber of its team, not the ally of another type.
    let (mut game, _, units) = bombing(true, None);
    game.run_until(3);
    assert_eq!(healths(&game, units), [100, 70, 70, 100]);
    // A suicide of 40 deals the bomber 40 as the splash goes off, in the same tick; one of 1,000
    // kills it, so it strikes no more: in tick 8, its next strike's, the enemy keeps its 70.
    let (mut game, bomber, units) = bombing(true, Some(40));
    game.run_until(3);
    assert_eq!(Stats::health(&game, bomber), 60);
    assert_eq!(healths(&game, units), [100, 70, 70, 100]);
    let (mut game, bomber, units) = bombing(true, Some(1000));
    game.run_until(2);
    assert!(game.try_part::<Dead>(bomber).is_none());
    game.step();
    // Its own damage killed it.
    let demise = game.try_part::<Demise>(bomber).copied();
    assert_eq!(demise.map(|demise| demise.by_itself), Some(true));
    game.run_until(9);
    assert_eq!(healths(&game, units), [100, 70, 70, 100]);

    // A suicide of no splash strikes its unit alone: its target keeps its 100.
    let mut game = fight_match();
    let bomber = combatant(100, 8, 2, 5, 30).suiciding(Num::int(1000));
    let [bomber, dummy] = load_types(&mut game, [bomber, dummy()]);
    let bomber = Spawn::of(bomber, (0, 0, 0)).place(&mut game);
    let target = Spawn::of(dummy, (6, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    Combat::attack(&mut game, bomber, target);
    game.run_until(3);
    assert!(game.try_part::<Dead>(bomber).is_some());
    assert_eq!(Stats::health(&game, target), 100);
}
