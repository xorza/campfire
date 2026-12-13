use campfire_abilities::{Abilities, CastData};
use campfire_actions::{
    ActionData, ActionKeys, Actions, EffectData, EffectTo, FirstCaseData, FirstEffectData,
    ListedEffect, Targeting,
};
use campfire_capabilities::internals::*;
use campfire_capabilities::{Match, Release};
use campfire_common::{DeclaredName, PlayerSlot};
use campfire_declarations::internals::BookLoad;
use campfire_interaction::{Pickup, PickupActionData, PickupSpec};
use campfire_math::{Distance, Num};
use campfire_mode::ResourceEffectData;
use campfire_names::Filter;
use campfire_players::{Players, PlayersWorld};
use campfire_progression::{Experience, TrackBook, TrackSet, TypeTracks, XpEffectData, XpGives};
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{Capability, SimWorld, StableId};
use campfire_stats::Stats;
use campfire_units::internals::Spawn;
use campfire_units::{BodyForm, BodyShape, Layer, Owner, UnitTypeCore, Units};
use campfire_values::Number;
use campfire_values::{
    Block, FilterData, FilterTag, PackageIndex, PackagePath, ResourceId, Scalar, TagFilterData,
    Team, TrackId, TypeScope, UnitType,
};

use crate::interaction::failed;

/// The track `level`, the first of the sample's, of levels 2 at 100 and 3 at 300.
const LEVEL: TrackId = TrackId::new(0);

/// Player 0, whose units take.
const PLAYER: Owner = Owner::new(PlayerSlot::new(0));

/// The gold every player holds.
const GOLD: ResourceId = ResourceId::new(0);

/// The taker's hook: its taker takes 1 of damage, so a test sees who took.
const TAKE_SCRIPT: &str = r#"
fn on_resolve(ctx, taker, pickup) {
    ctx.damage(taker, "true", 1);
}
"#;

/// The pickups of a match of `stats`, `combat`, `navigation`, `abilities`, `orders`,
/// `interaction` and `progression`, each a body of no radius that its takers' bodies of half a
/// meter take within 1 m: a `coin`, which all take, and a `token`, which only its allies take.
/// Each runs `take`, whose list gives its taker the first case that holds: an avatar a level,
/// none at a chance of 0, each unit 10 to 20 gold and a level at a chance of 1, and 2 levels
/// with no condition. The takers are the casters, on the `level` track, `caster` on the ground and
/// `flier` in the air.
#[derive(Debug, Clone, Copy)]
struct Pickups {
    coin: UnitType,
    token: UnitType,
    flier: UnitType,
}

impl Pickups {
    /// The match, with its pickups and takers loaded, its two players, of gold, and no unit.
    fn load() -> (Match, Self) {
        let (mut game, pickups) = Self::books();
        Players::spawn(&mut game, 2, 1);
        (game, pickups)
    }

    /// The match `load` gives, with no player: one a snapshot restores into.
    fn books() -> (Match, Self) {
        let declared = [
            Capability::Stats,
            Capability::Combat,
            Capability::Navigation,
            Capability::Abilities,
            Capability::Orders,
            Capability::Interaction,
            Capability::Progression,
        ];
        let mut game = Match::builder(&declared).players(2).build();
        Units::name_kinds(&mut game, &["true"], &["health", "mana", "rage"], &["gold"]);
        Abilities::load_types(&mut game);
        Abilities::load_stats(&mut game);
        TrackBook::sample().load_into(&mut game);
        TrackBook::share_names(&mut game);
        let core = UnitTypeCore::default();
        let flier = Units::load_type(&mut game, TypeScope::Mode, "flier", &core);
        Abilities::give_caster(&mut game, flier, 100, 20);
        let circle = |layer| BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), layer);
        let caster = Units::type_named(&game, "caster").unwrap();
        for (taker, layer) in [(caster, Layer::FIRST), (flier, Layer::new(1))] {
            Units::give_type(&mut game, taker, circle(layer));
            Units::give_type(&mut game, taker, TypeTracks::from(TrackSet::from([LEVEL])));
        }
        let script = Units::compile_hooked(&mut game, TAKE_SCRIPT).unwrap();
        let data = take_data();
        let take = Actions::load(
            &mut game,
            PackageIndex::MODE,
            "take",
            &data,
            Some(script),
            1,
        );
        let take = take.unwrap();
        Actions::load_effect_lists(&mut game, take, PackageIndex::MODE, &data);
        let mut pickup = |name: &str, takers: &str| {
            let pickup = Units::load_type(&mut game, TypeScope::Mode, name, &core);
            let spec = PickupSpec {
                action: take,
                takers: Filter::of_match(&game, takers),
                radius: Distance::new(Num::ONE).unwrap(),
            };
            Units::give_type(&mut game, pickup, spec);
            pickup
        };
        let pickups = Self {
            coin: pickup("coin", "all"),
            token: pickup("token", "allies"),
            flier,
        };
        (game, pickups)
    }
}

/// The pickup action: it aims at any unit, and its list's `first`, to its taker, gives the first
/// case that holds, as `Pickups` gives them.
fn take_data() -> ActionData {
    let number = |value| Number::Value(Scalar::Int(value));
    let name = |name| DeclaredName::new(name).unwrap();
    let levels = |levels| -> Box<dyn ListedEffect> {
        Box::new(XpEffectData {
            track: name("level"),
            gives: XpGives::Levels(number(levels)),
        })
    };
    let gold = Box::new(ResourceEffectData {
        name: name("gold"),
        amount: number(10),
        amount_max: Some(number(20)),
    });
    let to_taker = |does| EffectData {
        does,
        to: EffectTo::Source,
    };
    let avatar = TagFilterData::new([FilterTag {
        name: name("avatar"),
        negated: false,
    }]);
    let case = |when, chance: Option<i64>, then| FirstCaseData {
        when,
        chance: chance.map(number),
        then,
    };
    let first = Box::new(FirstEffectData(vec![
        case(Some(avatar), None, vec![to_taker(levels(1))]),
        case(None, Some(0), vec![to_taker(levels(1))]),
        case(None, Some(1), vec![to_taker(gold), to_taker(levels(1))]),
        case(None, None, vec![to_taker(levels(2))]),
    ]));
    let unit = || Targeting::Unit(vec![FilterData::parse("all").unwrap()]);
    ActionData {
        keys: ActionKeys {
            script: Some(PackagePath::parse("take.rhai").unwrap()),
            ..ActionData::of(unit(), CastData::default()).keys
        },
        section: Box::new(PickupActionData::default()),
        on_resolve: vec![to_taker(first)],
        ..ActionData::of(unit(), CastData::default())
    }
}

/// A taker of the type `name` at `x`, `z` on team 0, of `owner` or of no player.
fn taker(game: &mut Match, name: &str, (x, z): (i16, i16), owner: Option<Owner>) -> StableId {
    let spawn = Spawn::named(game, name, (x, 0, z)).team(Team::new(0));
    match owner {
        Some(owner) => spawn.parts(owner).place(game),
        None => spawn.place(game),
    }
}

/// A pickup of `pickup` at `x` of team 1.
fn pickup(game: &mut Match, pickup: UnitType, x: i16) -> StableId {
    Spawn::of(pickup, (x, 0, 0)).team(Team::new(1)).place(game)
}

/// Each of `ids`' health.
fn healths<const N: usize>(game: &Match, ids: [StableId; N]) -> [i64; N] {
    ids.map(|id| Stats::health(game, id))
}

#[test]
fn a_pickup_goes_to_the_lowest_id_of_the_players_units_that_touch_it_and_that_it_admits() {
    let (mut game, pickups) = Pickups::load();
    // Two takers of player 0 whose bodies reach the coin at the origin: one 1.5 m off, its edge
    // at the radius, and one 1 m off on the other side, placed after it. The first, of the lower
    // stable id, takes it; the second takes nothing.
    let coin = pickup(&mut game, pickups.coin, 0);
    let first = taker(&mut game, "caster", (1, 1), Some(PLAYER));
    let second = taker(&mut game, "caster", (-1, 0), Some(PLAYER));
    // A taker of no player 1 m from a coin; one of player 0 whose edge lies past the radius,
    // √(2² + 1²) − 0.5 ≈ 1.74 m off; one blocked from use and one on another layer, 1 m off; and
    // one 1 m from a token of the other team, which takes only its allies: none takes.
    let unowned = pickup(&mut game, pickups.coin, 20);
    let nobody = taker(&mut game, "caster", (21, 0), None);
    let far = pickup(&mut game, pickups.coin, 40);
    let beyond = taker(&mut game, "caster", (42, 1), Some(PLAYER));
    let blocked = pickup(&mut game, pickups.coin, 60);
    let unusing = taker(&mut game, "caster", (61, 0), Some(PLAYER));
    Units::set_blocks(&mut game, unusing, &[Block::Use]);
    let aloft = pickup(&mut game, pickups.coin, 80);
    let flier = Spawn::of(pickups.flier, (81, 0, 0))
        .team(Team::new(0))
        .parts(PLAYER)
        .place(&mut game);
    let token = pickup(&mut game, pickups.token, 100);
    let foreign = taker(&mut game, "caster", (101, 0), Some(PLAYER));
    // A taker blocked only from casting takes a coin, as a pickup is a use.
    let casting = pickup(&mut game, pickups.coin, 120);
    let uncasting = taker(&mut game, "caster", (121, 0), Some(PLAYER));
    Units::set_blocks(&mut game, uncasting, &[Block::Cast]);
    game.step();
    let stands = |game: &Match, ids: &[StableId]| -> Vec<bool> {
        ids.iter().map(|&id| game.entity_of(id).is_some()).collect()
    };
    let all = [coin, unowned, far, blocked, aloft, token, casting];
    assert_eq!(
        stands(&game, &all),
        [false, true, true, true, true, true, false]
    );
    let takers = [
        first, second, nobody, beyond, unusing, flier, foreign, uncasting,
    ];
    assert_eq!(
        healths(&game, takers),
        [499, 500, 500, 500, 500, 500, 500, 499]
    );
    assert_eq!(failed(&mut game), []);
    // The pickups that stand restore, each a pickup by its type.
    let mut restored = Pickups::books().0;
    Release::restore_into(&game, &mut restored);
    assert_eq!(restored.part::<Pickup>(unowned), &Pickup);
}

#[test]
fn a_takers_list_gives_the_first_case_that_holds_its_gold_drawn_and_its_levels_to_the_next() {
    let (mut game, pickups) = Pickups::load();
    // Three casters of player 0, none an avatar, so no `when` of `avatar` holds and a chance of 0
    // never draws: each takes the third case, gold drawn from 10 to 20, and a level more on
    // `level`, of levels 2 at 100 and 3 at 300. One at 30 takes the 70 to level 2; one at 150,
    // at level 2, the 150 to level 3; one at 300, at level 3, the last, nothing. The fourth case,
    // 2 levels, which holds on each, never runs, as the third came first.
    let thresholds = TrackBook::sample();
    let mut takers = Vec::new();
    for (at, xp) in [(0, 30), (20, 150), (40, 300)] {
        pickup(&mut game, pickups.coin, at);
        let taker = taker(&mut game, "caster", (at + 1, 0), Some(PLAYER));
        game.part_mut::<Experience>(taker)
            .add(LEVEL, Num::int(xp), thresholds.thresholds(LEVEL));
        takers.push(taker);
    }
    let gold = |game: &Match| {
        let resources = game.player_resources(PlayerSlot::new(0)).unwrap();
        resources.amount(GOLD)
    };
    assert_eq!(gold(&game), 0);
    game.step();
    let held: Vec<(i64, u32)> = takers
        .iter()
        .map(|&taker| {
            let held = game.part::<Experience>(taker).get(LEVEL).unwrap();
            (held.xp.to_int().unwrap(), held.level.get())
        })
        .collect();
    assert_eq!(held, [(100, 2), (300, 3), (300, 3)]);
    // Each draw is its taker's own, from 10 to 20: the three sum 40, neither 3 × 10, all at
    // the least, nor 3 × 20, all at the most.
    assert_eq!(gold(&game), 40);
    assert_eq!(failed(&mut game), []);
}
