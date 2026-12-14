use campfire_codec::{Binary, BinaryError};
use campfire_math::Num;
use campfire_values::{DamageKind, DeathKind};

use crate::per_rank::PerRank;
use crate::weapon::{Rate, WeaponDamage, WeaponDelivery};

use super::*;

#[test]
fn a_clip_of_three_empties_at_its_third_shot_and_a_full_clip_is_not_held() {
    let clip = ClipRule {
        shots: NonZeroU16::new(3).unwrap(),
        reload: Ticks::new(21),
        refill: ClipRefill::Time,
    };
    let (rifle, pistol) = (ActionId::new(4), ActionId::new(2));
    let mut shots = ClipShots::default();
    // The rifle's first two shots leave it 1 and 2 fired; its third empties it, and its
    // clip, full again, leaves the list as it began.
    assert!(!shots.shoot(rifle, clip, None));
    assert!(!shots.shoot(rifle, clip, None));
    assert_eq!(shots.fired(rifle), 2);
    // A shot of another weapon between them counts on its own, kept in the order of ids.
    assert!(!shots.shoot(pistol, clip, None));
    assert_eq!(
        shots.0.iter().map(|f| f.action).collect::<Vec<_>>(),
        [pistol, rifle]
    );
    assert!(shots.shoot(rifle, clip, None));
    assert_eq!(shots.fired(rifle), 0);
    assert_eq!(
        shots.0,
        [Fired {
            action: pistol,
            shots: 1,
            used: 0,
        }]
    );
    // A pattern's places its shots aimed at, 2 then 0, 0b101, held until the clip empties.
    let mut scud = ClipShots::default();
    assert!(!scud.shoot(rifle, clip, Some(2)));
    assert!(!scud.shoot(rifle, clip, Some(0)));
    assert_eq!(scud.used(rifle), 0b101);
    assert_eq!(scud.used(pistol), 0);
    assert!(scud.shoot(rifle, clip, Some(1)));
    assert_eq!((scud.used(rifle), scud), (0, ClipShots::default()));
    // A clip of one empties at every shot, and is never held.
    let one = ClipRule {
        shots: NonZeroU16::MIN,
        reload: Ticks::new(21),
        refill: ClipRefill::Time,
    };
    let mut single = ClipShots::default();
    assert!(single.shoot(rifle, one, None));
    assert_eq!(single, ClipShots::default());
    // A clip of two that refills at home stays empty after its second shot, its two shots kept,
    // and its home refills it: to one shot fired, its pattern's places 1 and 0 free again, then
    // full, which leaves the list. Its reload gives one shot back in ⌈21 × 1 ÷ 2⌉ = 11 ticks,
    // two in 21.
    let home = ClipRule {
        shots: NonZeroU16::new(2).unwrap(),
        reload: Ticks::new(21),
        refill: ClipRefill::Home,
    };
    let mut jet = ClipShots::default();
    assert!(!jet.shoot(rifle, home, Some(1)));
    assert!(!jet.is_empty(rifle, home.shots));
    assert!(!jet.shoot(rifle, home, Some(0)));
    assert!(jet.is_empty(rifle, home.shots));
    assert_eq!(jet.used(rifle), 0b11);
    assert_eq!(jet.fired(rifle), 2);
    let at = |fired| HomeClip {
        action: rifle,
        clip: home,
        fired,
    };
    assert_eq!(
        [at(1), at(2)].map(|home| home.reload_ticks()),
        [Ticks::new(11), Ticks::new(21)]
    );
    jet.refill(rifle, 1);
    assert_eq!(
        (
            jet.fired(rifle),
            jet.is_empty(rifle, home.shots),
            jet.used(rifle)
        ),
        (1, false, 0)
    );
    jet.refill(rifle, 0);
    assert_eq!(jet, ClipShots::default());
    // A snapshot out of order, of a weapon of no shot, or of more places used than shots, does
    // not decode: one of 2 shots holds 2 places, 0b11, and not 3, 0b111.
    let encode = |fired: &[(u32, u16, u64)]| {
        let fired: Vec<Fired> = fired
            .iter()
            .map(|&(action, shots, used)| Fired {
                action: ActionId::new(action),
                shots,
                used,
            })
            .collect();
        Binary::encode(&fired)
    };
    assert!(Binary::decode::<ClipShots>(&encode(&[(2, 1, 0), (4, 2, 0b11)])).is_ok());
    let decode = |shots: &[(u32, u16, u64)]| Binary::decode::<ClipShots>(&encode(shots)).err();
    assert_eq!(decode(&[(4, 2, 0), (2, 1, 0)]), Some(BinaryError::REFUSED));
    assert_eq!(decode(&[(2, 1, 0), (2, 1, 0)]), Some(BinaryError::REFUSED));
    assert_eq!(decode(&[(2, 0, 0)]), Some(BinaryError::REFUSED));
    assert_eq!(decode(&[(4, 2, 0b111)]), Some(BinaryError::REFUSED));
}

#[test]
fn a_restored_clip_uses_only_its_weapons_places() {
    // A weapon of a clip of 3 and a pattern of 2 places: a count of 1 shot at place 1, 0b10,
    // holds; one at place 2, 0b100, past its pattern, does not; nor one at place 0 of a weapon
    // of no pattern, whose shots use no place.
    let clip = ClipRule {
        shots: NonZeroU16::new(3).unwrap(),
        reload: Ticks::new(21),
        refill: ClipRefill::Time,
    };
    let weapon = |pattern: Option<Pattern>| Weapon {
        rate: Rate::period([Ticks::new(1)]),
        damage: WeaponDamage::amount([Num::ONE]),
        kind: DamageKind::new(0),
        death: DeathKind::FIRST,
        delivery: WeaponDelivery::Projectile {
            scatter: None,
            pattern,
        },
        splash: None,
        prefers: None,
        clip: Some(PerRank::of([clip])),
        pitch: None,
        streak: None,
        pre_attack: None,
        aim: None,
        assist: None,
        suicide: None,
        ends: false,
    };
    let (scud, rifle) = (ActionId::new(0), ActionId::new(1));
    let offsets = Box::new([[Num::ONE, Num::ZERO], [Num::ZERO, Num::ONE]]);
    let mut weapons = ById::<ActionId, Weapon>::default();
    weapons.set(scud, weapon(Some(Pattern { offsets })));
    weapons.set(rifle, weapon(None));
    let mut world = World::new();
    world.insert_resource(weapons);
    let holds = |action, used| {
        let fired = Fired {
            action,
            shots: 1,
            used,
        };
        ClipShots(vec![fired]).check(&world, Entity::PLACEHOLDER)
    };
    assert_eq!(
        [
            holds(scud, 0b10),
            holds(scud, 0b100),
            holds(rifle, 0),
            holds(rifle, 0b1)
        ],
        [true, false, true, false]
    );
}
