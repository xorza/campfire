use std::num::NonZeroU32;

use super::*;

#[test]
fn an_action_door_opens_before_its_slot_is_ready_and_closes_after_its_use() {
    // At 30 Hz, 8,000 ms of opening are 240 ticks, 2,000 open 60 and 7,000 closing 210, of a
    // slot ready at tick 1,000.
    let door = LookDoor {
        action: ActionId::new(0),
        drives: DoorDrive::FirstDoor,
        lead_ms: 0,
        opening_ms: 8000,
        open_ms: 2000,
        closing_ms: 7000,
    };
    let rate = |hz: u32| MatchRate::new(NonZeroU32::new(hz).unwrap());
    let time = |ready_at: u64, waits_from: Option<u64>| SlotTime {
        ready_at: Tick::new(ready_at),
        charges: None,
        toggle: false,
        waits_from: waits_from.map(Tick::new),
    };
    let at = |stage: Option<DoorStage>, settled: bool| DoorAt { stage, settled };
    let unused = |now: u64| door.at(time(1000, None), None, Tick::new(now), rate(30));
    // 300 ticks before, closed; 240 before and later, opening; at its ready tick and past,
    // open until its times change. Each stage but the ready one ends with the time.
    assert_eq!(
        [700, 759, 760, 999, 1000, 5000].map(unused),
        [
            at(None, false),
            at(None, false),
            at(Some(DoorStage::Opening), false),
            at(Some(DoorStage::Opening), false),
            at(Some(DoorStage::Open), true),
            at(Some(DoorStage::Open), true),
        ]
    );
    // Used at tick 1,200 and ready again at 12,000: open for 60 ticks, closing for 210 more,
    // then closed.
    let used = |now: u64| {
        door.at(
            time(12_000, None),
            Some(Tick::new(1200)),
            Tick::new(now),
            rate(30),
        )
    };
    assert_eq!(
        [1200, 1259, 1260, 1469, 1470].map(used),
        [
            at(Some(DoorStage::Open), false),
            at(Some(DoorStage::Open), false),
            at(Some(DoorStage::Closing), false),
            at(Some(DoorStage::Closing), false),
            at(None, false),
        ]
    );
    // A cooldown that waits counts on its clock, which stands from its wait's start: from 700,
    // 300 ticks before, closed; from 800, 200 before, opening; each until its times change.
    // A wait from past its ready tick leaves it open.
    let waiting = |waits_from: u64| {
        door.at(
            time(1000, Some(waits_from)),
            None,
            Tick::new(5000),
            rate(30),
        )
    };
    assert_eq!(
        [700, 800, 1100].map(waiting),
        [
            at(None, true),
            at(Some(DoorStage::Opening), true),
            at(Some(DoorStage::Open), true),
        ]
    );
    // At 20 Hz the opening is 160 ticks: 200 before its ready tick, still closed.
    assert_eq!(
        door.at(time(1000, None), None, Tick::new(800), rate(20)),
        at(None, false)
    );
    assert_eq!(unused(800), at(Some(DoorStage::Opening), false));
    // Of a lead of 2,000 ms, 60 ticks, as an antenna deploys: opening from 300 ticks before its
    // ready tick, open from 60 before, which holds until its times change; 301 before, closed.
    let antenna = LookDoor {
        lead_ms: 2000,
        ..door
    };
    let leading = |now: u64| antenna.at(time(1000, None), None, Tick::new(now), rate(30));
    assert_eq!(
        [699, 700, 939, 940, 1000].map(leading),
        [
            at(None, false),
            at(Some(DoorStage::Opening), false),
            at(Some(DoorStage::Opening), false),
            at(Some(DoorStage::Open), true),
            at(Some(DoorStage::Open), true),
        ]
    );
}
