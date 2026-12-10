use super::*;

const WINDOW: RollbackWindow = RollbackWindow {
    now: NetTick::new(20),
    max_ticks: 16,
};

/// The local tick is 20, the window 16 ticks, and the candidate tick 18, which the surveys leave
/// checkable and which no earlier check consumed.
const fn inputs(mode: RollbackMode) -> CheckInputs {
    CheckInputs {
        window: WINDOW,
        mode,
        last_processed: None,
        received_state: false,
        forced: None,
        candidate: Some(NetTick::new(18)),
        server_held_despawn_tick_min: None,
    }
}

const SURVEYED: Surveyed = Surveyed {
    checkable: Some(NetTick::new(18)),
    has_check_entities: true,
};

fn rollback(to: u32, kind: RollbackKind) -> Decision {
    Decision::Rollback(WINDOW.request(NetTick::new(to), kind).unwrap())
}

fn refused(to: u32) -> Decision {
    Decision::Refused(RollbackRefused {
        rollback_tick: to,
        tick: 20,
        max_rollback_ticks: 16,
    })
}

const fn forced(tick: u32, kind: RollbackKind) -> ForcedRollback {
    ForcedRollback {
        tick: NetTick::new(tick),
        kind,
    }
}

struct Case {
    name: &'static str,
    inputs: CheckInputs,
    surveyed: Surveyed,
    /// The candidate the surveys report on.
    looks_at: Option<u32>,
    decision: Decision,
    last_processed: Option<u32>,
}

/// Each row changes the base inputs in what its name says.
#[test]
fn the_decision_follows_its_inputs() {
    use RollbackMode::{Always, Check, Disabled};
    let tick = |tick| Some(NetTick::new(tick));
    let checkable = |checkable| Surveyed {
        checkable,
        ..SURVEYED
    };
    let cases = [
        Case {
            name: "a new candidate is scanned, and consumed",
            inputs: inputs(Check),
            surveyed: SURVEYED,
            looks_at: Some(18),
            decision: Decision::Scan {
                at: NetTick::new(18),
            },
            last_processed: Some(18),
        },
        Case {
            name: "a candidate past the consumed tick is scanned",
            inputs: CheckInputs {
                last_processed: tick(17),
                ..inputs(Check)
            },
            surveyed: SURVEYED,
            looks_at: Some(18),
            decision: Decision::Scan {
                at: NetTick::new(18),
            },
            last_processed: Some(18),
        },
        Case {
            name: "a consumed candidate is not surveyed or scanned again",
            inputs: CheckInputs {
                last_processed: tick(18),
                ..inputs(Check)
            },
            surveyed: SURVEYED,
            looks_at: None,
            decision: Decision::None,
            last_processed: Some(18),
        },
        Case {
            name: "a pending diff lowers the scan to the completed tick before it",
            inputs: inputs(Check),
            surveyed: checkable(tick(15)),
            looks_at: Some(18),
            decision: Decision::Scan {
                at: NetTick::new(15),
            },
            last_processed: Some(15),
        },
        Case {
            name: "a new candidate whose checkable tick is consumed scans nothing",
            inputs: CheckInputs {
                last_processed: tick(15),
                ..inputs(Check)
            },
            surveyed: checkable(tick(15)),
            looks_at: Some(18),
            decision: Decision::None,
            last_processed: Some(15),
        },
        Case {
            name: "a pending diff with no completed tick before it waits",
            inputs: inputs(Check),
            surveyed: checkable(None),
            looks_at: Some(18),
            decision: Decision::None,
            last_processed: None,
        },
        Case {
            name: "no completed tick at or before the local tick is no check",
            inputs: CheckInputs {
                candidate: None,
                ..inputs(Check)
            },
            surveyed: checkable(None),
            looks_at: None,
            decision: Decision::None,
            last_processed: None,
        },
        Case {
            name: "a predicted despawn of a server-held entity at the tick rolls back with no scan",
            inputs: CheckInputs {
                server_held_despawn_tick_min: tick(18),
                ..inputs(Check)
            },
            surveyed: SURVEYED,
            looks_at: Some(18),
            decision: rollback(18, RollbackKind::Policy),
            last_processed: Some(18),
        },
        Case {
            name: "a predicted despawn after the tick is scanned past",
            inputs: CheckInputs {
                server_held_despawn_tick_min: tick(19),
                ..inputs(Check)
            },
            surveyed: SURVEYED,
            looks_at: Some(18),
            decision: Decision::Scan {
                at: NetTick::new(18),
            },
            last_processed: Some(18),
        },
        Case {
            name: "a policy rollback past the window is refused, and its tick consumed",
            inputs: CheckInputs {
                candidate: tick(3),
                server_held_despawn_tick_min: tick(1),
                ..inputs(Check)
            },
            surveyed: checkable(tick(3)),
            looks_at: Some(3),
            decision: refused(3),
            last_processed: Some(3),
        },
        Case {
            name: "each new state rolls back with no scan",
            inputs: CheckInputs {
                received_state: true,
                ..inputs(Always)
            },
            surveyed: SURVEYED,
            looks_at: Some(18),
            decision: rollback(18, RollbackKind::Policy),
            last_processed: Some(18),
        },
        Case {
            name: "each new state rolls back to a consumed tick again",
            inputs: CheckInputs {
                received_state: true,
                last_processed: tick(18),
                ..inputs(Always)
            },
            surveyed: SURVEYED,
            looks_at: Some(18),
            decision: rollback(18, RollbackKind::Policy),
            last_processed: Some(18),
        },
        Case {
            name: "each new state rolls back to the tick the pending diffs allow",
            inputs: CheckInputs {
                received_state: true,
                ..inputs(Always)
            },
            surveyed: checkable(tick(15)),
            looks_at: Some(18),
            decision: rollback(15, RollbackKind::Policy),
            last_processed: Some(15),
        },
        Case {
            name: "a frame with no new state rolls back nothing",
            inputs: inputs(Always),
            surveyed: SURVEYED,
            looks_at: None,
            decision: Decision::None,
            last_processed: None,
        },
        Case {
            name: "a new state with no check target rolls back nothing",
            inputs: CheckInputs {
                received_state: true,
                ..inputs(Always)
            },
            surveyed: Surveyed {
                has_check_entities: false,
                ..SURVEYED
            },
            looks_at: Some(18),
            decision: Decision::None,
            last_processed: None,
        },
        Case {
            name: "a disabled policy looks at nothing",
            inputs: CheckInputs {
                received_state: true,
                server_held_despawn_tick_min: tick(18),
                ..inputs(Disabled)
            },
            surveyed: SURVEYED,
            looks_at: None,
            decision: Decision::None,
            last_processed: None,
        },
        Case {
            name: "a forced rollback runs where the policy is disabled, and consumes no tick",
            inputs: CheckInputs {
                forced: Some(forced(10, RollbackKind::Snapshot)),
                last_processed: tick(7),
                ..inputs(Disabled)
            },
            surveyed: SURVEYED,
            looks_at: None,
            decision: rollback(10, RollbackKind::Snapshot),
            last_processed: Some(7),
        },
        Case {
            name: "a forced rollback comes before the policy, which keeps its candidate",
            inputs: CheckInputs {
                forced: Some(forced(12, RollbackKind::Switch)),
                received_state: true,
                server_held_despawn_tick_min: tick(18),
                ..inputs(Check)
            },
            surveyed: SURVEYED,
            looks_at: None,
            decision: rollback(12, RollbackKind::Switch),
            last_processed: None,
        },
        Case {
            name: "a forced rollback to the window's first tick, 16 back, runs",
            inputs: CheckInputs {
                forced: Some(forced(4, RollbackKind::Snapshot)),
                ..inputs(Check)
            },
            surveyed: SURVEYED,
            looks_at: None,
            decision: rollback(4, RollbackKind::Snapshot),
            last_processed: None,
        },
        Case {
            name: "a forced rollback to the local tick runs",
            inputs: CheckInputs {
                forced: Some(forced(20, RollbackKind::Snapshot)),
                ..inputs(Check)
            },
            surveyed: SURVEYED,
            looks_at: None,
            decision: rollback(20, RollbackKind::Snapshot),
            last_processed: None,
        },
        Case {
            name: "a forced rollback 17 back, past the window, is refused",
            inputs: CheckInputs {
                forced: Some(forced(3, RollbackKind::Snapshot)),
                ..inputs(Check)
            },
            surveyed: SURVEYED,
            looks_at: None,
            decision: refused(3),
            last_processed: None,
        },
        Case {
            name: "a forced rollback ahead of the local tick is refused",
            inputs: CheckInputs {
                forced: Some(forced(21, RollbackKind::Switch)),
                ..inputs(Check)
            },
            surveyed: SURVEYED,
            looks_at: None,
            decision: refused(21),
            last_processed: None,
        },
    ];
    for case in cases {
        assert_eq!(
            case.inputs.surveyed(),
            case.looks_at.map(NetTick::new),
            "{}",
            case.name
        );
        assert_eq!(
            case.inputs.decide(case.surveyed),
            Decided {
                decision: case.decision,
                last_processed: case.last_processed.map(NetTick::new),
            },
            "{}",
            case.name
        );
    }
}
