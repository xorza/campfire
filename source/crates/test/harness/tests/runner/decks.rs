//! Walkers of the decks mode cross a low deck over a chasm, walk under a high deck, walk onto a
//! deck and stand on it, and spawn onto one (04-capabilities/navigation.md, A route crosses at an
//! entry; 04-capabilities/navigation.md, A walker takes its leg's layer;
//! 04-capabilities/navigation.md, A walker on a deck stands at its height;
//! 04-capabilities/navigation.md, A goal over a deck is on it).

use campfire_capabilities::Order;
use campfire_harness::{FixedMatch, FixedSession, MatchUnits};
use campfire_math::{Num, Vec3};
use campfire_orders::OrdersDirective;
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{Position, StableId};
use campfire_test_packages::TestMode;
use campfire_units::{Body, Dead, GroundPoint, Layer, MatchDecks, MatchGround, Units, UnitsWorld};
use campfire_values::UnitType;

/// The layer of the decks, the mode's second.
const DECK: Layer = Layer::new(1);

/// Where `unit` stands, and the layer its body is on.
fn stands(fixed: &FixedMatch, unit: StableId) -> (Vec3, Layer) {
    let world = fixed.game();
    (
        world.part::<Position>(unit).get(),
        world.part::<Body>(unit).layer(),
    )
}

/// How high the surface an aim at `(x, z)` meets stands above the ground
/// (04-capabilities/combat.md, A shot meets the deck over its point).
fn surface(fixed: &FixedMatch, x: Num, z: i64) -> Num {
    let world = fixed.game();
    let ground = world.resource::<MatchGround>();
    let decks = world.resource::<MatchDecks>();
    decks.surface(ground, [x, Num::int(z)]).y
}

/// Player 0 sends a move of `unit` to `(x, z)`, stamped for the next tick.
fn walk(fixed: &mut FixedMatch, unit: StableId, [x, z]: [Num; 2]) {
    let to = GroundPoint { x, z };
    let order = Order::one(unit, OrdersDirective::Move { to });
    let tick = fixed.next_tick();
    let _ = fixed.send(0, tick, &Order::payload(&[order]));
}

const fn point(x: Num, z: Num) -> Vec3 {
    Vec3::new(x, Num::ZERO, z)
}

mod scripted_match {
    use super::*;

    #[test]
    fn walkers_cross_a_deck_walk_under_one_stand_on_one_and_fall_with_one() {
        let mut fixed = FixedSession::new(TestMode::Decks.packages(), 1).start();
        let walker = Units::type_named(fixed.game(), "walker").unwrap();
        let ids: Vec<StableId> = (MatchUnits::of(fixed.game()).owned(walker, 0))
            .map(|(id, _)| id)
            .collect();
        let [crosser, ducker, stander, lander, faller, follower] = ids[..] else {
            panic!("six walkers: {ids:?}");
        };
        let span_type = Units::type_named(fixed.game(), "span").unwrap();
        let span = (MatchUnits::of(fixed.game()).all())
            .find(|(_, unit)| unit.get::<UnitType>() == Some(&span_type))
            .map(|(id, _)| id)
            .unwrap();
        let half = |halves: i64| Num::from_int(halves).unwrap() / 2;
        let int = |value: i64| Num::from_int(value).unwrap();
        assert_eq!(
            stands(&fixed, crosser),
            (point(int(-8), int(-4)), Layer::FIRST)
        );
        assert_eq!(
            stands(&fixed, ducker),
            (point(half(-13), int(1)), Layer::FIRST)
        );
        assert_eq!(
            stands(&fixed, stander),
            (point(int(-8), int(-1)), Layer::FIRST)
        );
        // The lander spawns on the high deck, 3 m above the ground, as its first tick takes it.
        assert_eq!(
            stands(&fixed, lander),
            (point(half(-13), int(4)), Layer::FIRST)
        );
        fixed.step();
        let landed = (Vec3::new(half(-13), int(3), int(4)), DECK);
        assert_eq!(stands(&fixed, lander), landed);
        // An aim meets the map's decks, the low one's middle at ½ m, and the span at its 1 m.
        assert_eq!(surface(&fixed, half(-13), 4), int(3));
        assert_eq!(surface(&fixed, Num::ZERO, -4), Num::HALF);
        assert_eq!(surface(&fixed, Num::ZERO, 0), Num::ONE);
        assert_eq!(surface(&fixed, Num::ZERO, 3), Num::ZERO);
        walk(&mut fixed, crosser, [int(8), int(-4)]);
        walk(&mut fixed, ducker, [half(-13), int(7)]);
        // A goal under the low deck, where it walls the ground, is on it: 2.5 m along it, 0.375 m
        // above the ground, by its south edge, clear of the way along its middle.
        walk(&mut fixed, stander, [half(-5), int(-5)]);
        // The faller walks across the span, 1 m above the ground, and the span dies under it as
        // it passes over the chasm's middle.
        walk(&mut fixed, faller, [int(6), Num::ZERO]);
        let mut crossed = false;
        let mut ducked = false;
        let mut fell = None;
        let mut died = None;
        for tick in 0..300 {
            // The follower's route crosses the span, which falls before it gets there: it plans
            // again, and crosses on the low deck.
            if tick == 60 {
                walk(&mut fixed, follower, [int(6), Num::ZERO]);
            }
            fixed.step();
            if fell.is_none() {
                let (at, layer) = stands(&fixed, faller);
                if at.x >= Num::ZERO {
                    // Its deck is the span's box, flat at the height the span stands at.
                    assert_eq!((layer, at.y), (DECK, Num::ONE), "{at:?}");
                    fixed.game_mut().kill(span, None);
                    fell = Some(tick);
                }
            } else if died.is_none() && fixed.game().try_part::<Dead>(faller).is_some() {
                died = Some(tick);
            }
            let (at, layer) = stands(&fixed, crosser);
            // Over the chasm, where the ground is walled, the crosser walks the deck, above the
            // ground; off the deck's corridor, it walks the ground.
            if at.x.abs() < Num::ONE {
                assert_eq!(layer, DECK, "{at:?}");
                assert!(at.y >= Num::QUARTER, "{at:?}");
                crossed = true;
            }
            if at.x.abs() > int(13) / 2 {
                assert_eq!((layer, at.y), (Layer::FIRST, Num::ZERO), "{at:?}");
            }
            let (at, layer) = stands(&fixed, follower);
            if at.x.abs() < Num::ONE {
                assert_eq!(layer, DECK, "{at:?}");
                assert!(at.z < int(-2), "{at:?}");
            }
            // The ducker passes under the high deck, on the ground, through the lander standing on
            // it.
            let (at, layer) = stands(&fixed, ducker);
            assert_eq!((layer, at.y), (Layer::FIRST, Num::ZERO), "{at:?}");
            ducked |= (int(3)..=int(5)).contains(&at.z);
        }
        assert!(crossed);
        assert!(ducked);
        // The span dies between two ticks; the next drains the faller's life as it collides, and
        // its deaths find it.
        assert_eq!(died, fell.map(|fell| fell + 1));
        assert_eq!(surface(&fixed, Num::ZERO, 0), Num::ZERO);
        assert_eq!(surface(&fixed, Num::ZERO, -4), Num::HALF);
        assert_eq!(
            stands(&fixed, crosser),
            (point(int(8), int(-4)), Layer::FIRST)
        );
        assert_eq!(
            stands(&fixed, ducker),
            (point(half(-13), int(7)), Layer::FIRST)
        );
        let goal = Vec3::new(half(-5), Num::from_bits(3 << (Num::FRAC_BITS - 3)), int(-5));
        assert_eq!(stands(&fixed, stander), (goal, DECK));
        assert_eq!(stands(&fixed, lander), landed);
        // A route planned after the span fell crosses the chasm on the low deck alone: from
        // (8, −4) to (−8, 0), over the chasm south of z = −2.
        walk(&mut fixed, crosser, [int(-8), Num::ZERO]);
        for _ in 0..300 {
            fixed.step();
            for walker in [crosser, follower] {
                let (at, layer) = stands(&fixed, walker);
                if at.x.abs() < Num::ONE {
                    assert_eq!(layer, DECK, "{at:?}");
                    assert!(at.z < int(-2), "{at:?}");
                }
            }
        }
        assert_eq!(
            stands(&fixed, crosser),
            (point(int(-8), Num::ZERO), Layer::FIRST)
        );
        assert_eq!(
            stands(&fixed, follower),
            (point(int(6), Num::ZERO), Layer::FIRST)
        );
    }
}
