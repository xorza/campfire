use campfire_common::PlayerSlot;
use campfire_math::{Num, Vec3};
use campfire_sim::StableId;
use campfire_units::BuildTarget;

use super::*;
use crate::builder::BuildOrder;
use crate::docker::DockOrder;
use crate::repairer::RepairOrder;

#[test]
fn a_unit_works_while_its_build_waits_and_stands_idle_with_none() {
    // A unit of no part stands idle; one walking walks; one at its station, or one whose build
    // waits at a blocked site with no walk, works, as a bot and a probe read it alike; one on an
    // errand walks while it walks.
    let walk = Destination::to(Some(Vec3::ZERO));
    let at_work = AtWork::Station;
    let errand = AtWork::Errand;
    let order = BuildOrder {
        slot: 0,
        target: BuildTarget::Site(StableId::of_player(PlayerSlot::new(0))),
    };
    let builder = Builder::of(Some(order));
    let idle = Builder::of(None);
    let activity = |parts: ActivityParts<'_>| parts.activity();
    assert_eq!(activity(ActivityParts::default()), Activity::Idle);
    let walking = ActivityParts {
        destination: Some(&walk),
        ..ActivityParts::default()
    };
    assert_eq!(activity(walking), Activity::Walking);
    let working = ActivityParts {
        at_work: Some(&at_work),
        ..ActivityParts::default()
    };
    assert_eq!(activity(working), Activity::Working);
    let stationed_walk = ActivityParts {
        destination: Some(&walk),
        at_work: Some(&at_work),
        ..ActivityParts::default()
    };
    assert_eq!(activity(stationed_walk), Activity::Working);
    let on_errand = ActivityParts {
        destination: Some(&walk),
        at_work: Some(&errand),
        ..ActivityParts::default()
    };
    assert_eq!(activity(on_errand), Activity::Walking);
    let waiting = ActivityParts {
        builder: Some(&builder),
        ..ActivityParts::default()
    };
    assert_eq!(activity(waiting), Activity::Working);
    let unordered = ActivityParts {
        builder: Some(&idle),
        ..ActivityParts::default()
    };
    assert_eq!(activity(unordered), Activity::Idle);
    // A repairer whose repair waits works; one of none stands idle.
    let target = StableId::of_player(PlayerSlot::new(1));
    let repairing = Repairer::of(Some(RepairOrder {
        target,
        holds: false,
    }));
    let repairs = ActivityParts {
        repairer: Some(&repairing),
        ..ActivityParts::default()
    };
    assert_eq!(activity(repairs), Activity::Working);
    let rested = Repairer::default();
    let rests = ActivityParts {
        repairer: Some(&rested),
        ..ActivityParts::default()
    };
    assert_eq!(activity(rests), Activity::Idle);
    // A docker docked, or whose dock waits, works; one of no order stands idle.
    for docked in [Some(Num::ONE), None] {
        let docking = Docker::of(Some(DockOrder {
            dock: target,
            docked,
        }));
        let docks = ActivityParts {
            docker: Some(&docking),
            ..ActivityParts::default()
        };
        assert_eq!(activity(docks), Activity::Working);
    }
    let undocked = Docker::default();
    let leaves = ActivityParts {
        docker: Some(&undocked),
        ..ActivityParts::default()
    };
    assert_eq!(activity(leaves), Activity::Idle);
}
