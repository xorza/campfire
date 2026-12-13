use campfire_actions::internals::LooseDues;
use campfire_actions::{ActionTarget, AttackAim, AttackTarget, StartedOrder};
use campfire_common::Tick;
use campfire_math::Vec3;
use campfire_values::{ActionStart, Rank};

use super::*;

#[test]
fn a_progress_holds_attack_while_it_aims_and_cast_once_its_cast_starts() {
    let loose = &mut LooseDues::default();
    let idle = ActionProgress::default();
    assert_eq!(Breaks::of_progress(&idle), Breaks::default());
    let mut aiming = idle;
    let target = AttackTarget::ordered(AttackAim::Ground(Vec3::ZERO));
    aiming.set_attack_target(Some(target), &mut loose.dues());
    assert_eq!(
        Breaks::of_progress(&aiming),
        Breaks::from([StealthBreak::Attack])
    );
    // An order shows nothing until its cast starts: ordered, it may still walk.
    let mut casting = idle;
    let at = ActionTarget::Point(Vec3::ZERO);
    casting.order(0, at, &mut loose.dues());
    assert_eq!(Breaks::of_progress(&casting), Breaks::default());
    let started = StartedOrder {
        resolves_at: Tick::new(30),
        start: ActionStart {
            origin: Vec3::ZERO,
            charge: None,
        },
        rank: Rank::FIRST,
    };
    casting.schedule(at, started, &mut loose.dues());
    assert_eq!(
        Breaks::of_progress(&casting),
        Breaks::from([StealthBreak::Cast])
    );
}

#[test]
fn a_set_holds_the_breaks_it_was_made_of_alone() {
    let set = Breaks::from([StealthBreak::Fire, StealthBreak::Riders]);
    assert!(set.holds(StealthBreak::Fire));
    assert!(set.holds(StealthBreak::Riders));
    assert!(!set.holds(StealthBreak::Attack));
    assert!(!set.holds(StealthBreak::Move));
    assert!(set.meets(Breaks::default().with(StealthBreak::Riders, true)));
    assert!(!set.meets(Breaks::default().with(StealthBreak::Riders, false)));
    assert!(!set.meets(Breaks::from([StealthBreak::Damage, StealthBreak::Cast])));
}
