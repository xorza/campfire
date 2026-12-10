use super::*;

#[test]
fn the_rules_bound_a_players_inputs_by_the_ticks_they_fill() {
    // On a LAN, 4 a tick and a lead of 30: the next tick and the 30 past it hold 31 × 4 = 124,
    // and by a next tick of 10 the 41 ticks from 0 hold 164.
    assert_eq!(InputRules::LAN.window(), 124);
    assert_eq!(InputRules::LAN.most_inputs_by(Tick::new(10)), 164);
    // Each of the three numbers matters: a lead of 0 holds the next tick's 4, one a tick 31.
    let lead = |max_lead| InputRules {
        max_lead: Ticks::new(max_lead),
        ..InputRules::LAN
    };
    assert_eq!(lead(0).window(), 4);
    let single = InputRules {
        max_per_tick: 1,
        ..InputRules::LAN
    };
    assert_eq!(single.window(), 31);
    // The longest lead terms decode, 2⁶², with 4 a tick passes a `u64`: its most, where the
    // product (2⁶² + 1) × 4 would wrap; so does the latest tick with the longest lead.
    assert_eq!(lead(1 << 62).window(), u64::MAX);
    let latest = lead(1 << 62).most_inputs_by(Tick::LIMIT);
    assert_eq!(latest, u64::MAX);
    let one = InputRules {
        max_per_tick: 1,
        ..lead(1 << 62)
    };
    assert_eq!(one.most_inputs_by(Tick::LIMIT), (1 << 63) + 1);
}
