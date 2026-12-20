//! A caster's withdrawal from what its list reached (04-capabilities/control.md, A caster may
//! withdraw from what it reached).

use campfire_abilities::{Abilities, CastData};
use campfire_actions::{ActionData, EffectTo, Targeting};
use campfire_capabilities::internals::AbilitiesFixtures;

use crate::abilities::effect;

use super::*;

/// A caster that walks a meter a tick casts at once an action whose resolve withdraws it 4 m
/// from the point it reached: from the origin, cast at x = 3, it walks to x = −4, along −x, a
/// meter a tick, and stands there 4 ticks on; cast at its own place, it has no way to walk away,
/// and stands.
#[test]
fn a_caster_walks_its_distance_away_from_the_point_it_reached() {
    let caps = [
        Capability::Stats,
        Capability::Combat,
        Capability::Navigation,
        Capability::Orders,
        Capability::Abilities,
    ];
    let mut game = Abilities::match_of(ScriptLimits::ROOMY, &caps);
    Combat::load_weapon_stats(&mut game);
    let withdraw = WithdrawEffectData {
        distance: Num::int(4),
    };
    let data = ActionData {
        on_resolve: vec![effect(Box::new(withdraw), EffectTo::Reached)],
        ..ActionData::of(Targeting::Point, CastData::default())
    };
    let action = Abilities::load_weapon(&mut game, "withdraw", &data);
    let caster = armed(&mut game, combatant(100, 1, 1, 5, 0), Some(meter()));
    let slots = [(action, SlotKind::new(0), Some(Rank::FIRST))];
    let caster = Spawn::of(caster, (0, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .parts(TimedSlots::new(ActionSlots::new(slots)))
        .place(&mut game);
    game.steps(1);
    Abilities::cast(
        &mut game,
        caster,
        ActionTarget::Point(Vec3::from((3, 0, 0))),
    );
    game.steps(1);
    assert_eq!(
        game.part::<Destination>(caster).get(),
        Some(Vec3::from((-4, 0, 0)))
    );
    game.steps(4);
    assert_eq!(game.part::<Position>(caster).get(), Vec3::from((-4, 0, 0)));
    assert_eq!(game.part::<Destination>(caster).get(), None);
    Abilities::cast(
        &mut game,
        caster,
        ActionTarget::Point(Vec3::from((-4, 0, 0))),
    );
    game.steps(2);
    assert_eq!(game.part::<Destination>(caster).get(), None);
    assert_eq!(game.part::<Position>(caster).get(), Vec3::from((-4, 0, 0)));
}
