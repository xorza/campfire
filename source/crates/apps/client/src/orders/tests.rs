use std::num::NonZeroU8;

use bevy::math::Vec3;
use campfire_actions::{ActionTarget, Aim, SlotKind, SlotKindData, SlotRanks};
use campfire_common::DeclaredName;
use campfire_math::{Num, Vec3 as SimVec3};
use campfire_sim::IdAllocator;
use campfire_units::GroundPoint;
use campfire_values::{ActionId, Rank};

use super::*;
use crate::pointer::Pointed;

#[test]
fn the_ability_keys_cast_the_slots_of_the_kinds_whose_ranks_are_learned() {
    // A weapon of ranks from the spawn, then two learned basics and an ultimate: Q, W and E
    // take slots 1 to 3, whatever the weapon stands first.
    let kind = |name, ranks: Option<u8>| SlotKindData {
        name: DeclaredName::new(name).unwrap(),
        ranks: ranks.map(|count| SlotRanks::new(NonZeroU8::new(count).unwrap(), None).unwrap()),
    };
    let kinds = [
        kind("weapon", None),
        kind("basic", Some(2)),
        kind("ultimate", Some(1)),
    ];
    let kinds = SlotKinds::new(kinds).unwrap();
    let held = |kind| (ActionId::new(0), SlotKind::new(kind), Some(Rank::FIRST));
    let slots = ActionSlots::new([held(0), held(1), held(1), held(2)]);
    let abilities: Vec<u8> = OrdersPlugin::abilities(&slots, &kinds).collect();
    assert_eq!(abilities, [1, 2, 3]);
}

#[test]
fn a_key_aims_as_its_action_takes() {
    let unit = IdAllocator::default().allocate();
    let point = SimVec3::from((3, 0, -2));
    // An action of a point, or of a direction, takes the point; of none, or no action,
    // nothing.
    let aims = [
        (Aim::Point { clamp: false }, CastTakes::Point),
        (Aim::Direction, CastTakes::Point),
        (Aim::None, CastTakes::Nothing),
    ];
    for (aim, takes) in aims {
        assert_eq!(CastTakes::of(Some(&aim)), takes, "{aim:?}");
    }
    assert_eq!(CastTakes::of(None), CastTakes::Nothing);
    // With a unit and a point under the cursor: the unit, the point, or nothing; with
    // neither under it, nothing.
    for (takes, both) in [
        (CastTakes::Unit, ActionTarget::Unit(unit)),
        (CastTakes::Point, ActionTarget::Point(point)),
        (CastTakes::Nothing, ActionTarget::None),
    ] {
        assert_eq!(takes.target(Some(unit), Some(point)), both, "{takes:?}");
        assert_eq!(takes.target(None, None), ActionTarget::None, "{takes:?}");
    }
}

#[test]
fn a_right_click_no_module_took_attacks_a_hostile_unit_and_else_walks() {
    let mut ids = IdAllocator::default();
    let (north, south) = (Team::new(0), Team::new(1));
    let mut unit = |team| Pointed {
        id: ids.allocate(),
        team,
        owner: None,
    };
    let (enemy, friend, creep) = (unit(south), unit(north), unit(Team::new(2)));
    let point = Vec3::new(3.0, 1.0, -2.5);
    // To (3, −2.5): x = 3, z = −5 / 2, the height not sent.
    let (x, z) = (Num::int(3), Num::int(-5) / Num::int(2));
    let walk = Some(
        OrdersDirective::Move {
            to: GroundPoint { x, z },
        }
        .into(),
    );
    // North regards south as hostile, its own team as friendly, and the creeps' as neutral.
    let regard = |side: Option<Team>| {
        move |team: Team| {
            let side = side?;
            Some(if team == side {
                Relation::Friendly
            } else if team == Team::new(2) {
                Relation::Neutral
            } else {
                Relation::Hostile
            })
        }
    };
    // Every unit but the creep is attackable, which counts for a neutral one alone.
    let barrel = unit(Team::new(2));
    let attackable = |id| id != creep.id;
    let click = |under, side| {
        OrdersPlugin::click_directive(ClickAt { under, point }, regard(side), attackable)
    };
    assert_eq!(
        click(Some(barrel), Some(north)),
        Some(OrdersDirective::ForceAttack { target: barrel.id }.into())
    );
    assert_eq!(
        click(Some(enemy), Some(north)),
        Some(OrdersDirective::Attack { target: enemy.id }.into())
    );
    assert_eq!(click(Some(friend), Some(north)), walk);
    assert_eq!(click(None, Some(north)), walk);
    // A neutral unit that is not attackable is walked to; a client of no side has no enemy.
    assert_eq!(click(Some(creep), Some(north)), walk);
    assert_eq!(click(Some(enemy), None), walk);
    // A ground point far off any map orders no walk.
    let far = ClickAt {
        under: None,
        point: Vec3::new(1e15, 0.0, 0.0),
    };
    assert_eq!(
        OrdersPlugin::click_directive(far, regard(Some(north)), attackable),
        None
    );
    // With its modifiers, a click forces an attack at any unit under it, a friend's too, or at
    // the ground, and sends a waypoint whatever is under it; far off any map, it orders nothing.
    let to = GroundPoint { x, z };
    let modified = |under, kind| OrdersPlugin::modified_directive(ClickAt { under, point }, kind);
    assert_eq!(
        modified(Some(friend), ClickKind::ForceAttack),
        Some((
            OrdersDirective::ForceAttack { target: friend.id }.into(),
            SelectionVoice::Attack
        ))
    );
    assert_eq!(
        modified(None, ClickKind::ForceAttack),
        Some((
            OrdersDirective::AttackGround { at: to }.into(),
            SelectionVoice::Attack
        ))
    );
    assert_eq!(
        modified(Some(enemy), ClickKind::Waypoint),
        Some((
            OrdersDirective::Waypoint { to }.into(),
            SelectionVoice::Move
        ))
    );
    assert_eq!(
        OrdersPlugin::modified_directive(far, ClickKind::Waypoint),
        None
    );
}
