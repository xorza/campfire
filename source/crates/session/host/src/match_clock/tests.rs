use campfire_codec::Binary;

use super::*;

fn clock(start: u32, first: u64) -> Result<MatchClock, MatchClockRange> {
    MatchClock::new(NetTick::new(start), Tick::new(first))
}

#[test]
fn a_clock_holds_only_a_first_that_leaves_the_stacks_ticks_room() {
    // The latest first is 2⁶² − 2³²: the stack's last tick, 2³² − 1, is then sim tick
    // 2⁶² − 1, and the one after it the limit, 2⁶². One tick later, there is no clock.
    let latest = (1 << 62) - (1 << 32);
    let last = clock(0, latest).unwrap();
    assert_eq!(
        last.sim_tick(NetTick::new(u32::MAX)),
        Some(Tick::new((1 << 62) - 1))
    );
    assert_eq!(last.next_after(NetTick::new(u32::MAX)), Tick::LIMIT);
    assert_eq!(clock(0, latest + 1), Err(MatchClockRange));
    assert_eq!(clock(u32::MAX, latest + 1), Err(MatchClockRange));
    // The stack's last tick has a next sim tick whatever the clock's start.
    let late = clock(u32::MAX, 5).unwrap();
    assert_eq!(late.next_after(NetTick::new(u32::MAX)), Tick::new(6));
    assert_eq!(late.next_after(NetTick::new(u32::MAX - 1)), Tick::new(5));
    // A clock decodes through the same check: the bytes of the latest first read back, and
    // those of one tick later are refused.
    let decoded =
        |first: u64| Binary::decode::<MatchClock>(&Binary::encode(&(NetTick::new(7), first)));
    assert_eq!(decoded(latest).ok(), clock(7, latest).ok());
    assert!(decoded(latest + 1).is_err());
    // The clock of a match whose next sim tick, 500, runs after the stack's tick 6.
    assert_eq!(
        Ok(MatchClock::rebase(NetTick::new(6), Tick::new(500))),
        clock(7, 500)
    );
}

#[test]
fn a_resumed_clock_runs_its_first_sim_tick_in_its_start() {
    // A match that starts, its sim tick 0 at the stack's tick 100.
    let fresh = clock(100, 0).unwrap();
    assert_eq!(fresh.sim_tick(NetTick::new(99)), None);
    assert_eq!(fresh.sim_tick(NetTick::new(100)), Some(Tick::new(0)));
    assert_eq!(fresh.sim_tick(NetTick::new(103)), Some(Tick::new(3)));
    // Restored at sim tick 5000 in a server whose timeline runs from 0.
    let resumed = clock(7, 5000).unwrap();
    assert_eq!(resumed.sim_tick(NetTick::new(6)), None);
    assert_eq!(resumed.sim_tick(NetTick::new(7)), Some(Tick::new(5000)));
    assert_eq!(resumed.sim_tick(NetTick::new(9)), Some(Tick::new(5002)));
    assert_eq!(resumed.net_tick(Tick::new(5002)), NetTick::new(9));
    // The state sent in the stack's tick 100 stands after sim tick 0, before tick 1; sent
    // before the start, it stands before the first.
    assert_eq!(fresh.next_after(NetTick::new(100)), Tick::new(1));
    assert_eq!(fresh.next_after(NetTick::new(103)), Tick::new(4));
    assert_eq!(fresh.next_after(NetTick::new(99)), Tick::new(0));
    assert_eq!(fresh.next_after(NetTick::new(40)), Tick::new(0));
    assert_eq!(resumed.next_after(NetTick::new(6)), Tick::new(5000));
    assert_eq!(fresh.net_tick(Tick::new(0)), NetTick::new(100));
    // From sim tick 4 on, the fresh clock starts at the stack's tick 104, and holds no tick
    // before.
    let joined = fresh.since(Tick::new(4));
    assert_eq!(
        (joined.start(), joined.first()),
        (NetTick::new(104), Tick::new(4))
    );
    assert_eq!(joined.sim_tick(NetTick::new(103)), None);
    assert_eq!(
        joined.sim_tick(NetTick::new(105)),
        fresh.sim_tick(NetTick::new(105))
    );
}
