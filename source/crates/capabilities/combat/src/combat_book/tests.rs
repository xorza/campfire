use std::num::NonZeroU32;

use campfire_values::NameId;

use super::*;
use crate::damage_scale_data::DamageScaleData;
use crate::mode_combat_data::LeechData;

#[test]
fn a_book_binds_its_stats_and_counts_its_window_in_ticks() {
    // At 30 ticks a second, 1,000 ms is 30 ticks and 1,010 ms rounds up to 31; `vamp` at
    // stat 2 and `heal` at stat 5, the damage scale's stat `heal` sparing `unresistable`, kind 3,
    // two death kinds counted, and a stat or a kind the book lacks is the error.
    let rate = MatchRate::new(NonZeroU32::new(30).unwrap());
    let stat = |held: &Stat| match held.name() {
        "vamp" => Ok(StatId::new(2)),
        "heal" => Ok(StatId::new(5)),
        _ => Err(held.clone()),
    };
    let kind = |held: &DeclaredName| match held.as_str() {
        "unresistable" => Ok(DamageKind::at(3)),
        _ => Err(Stat::named(held.as_str()).unwrap()),
    };
    let named = |name: &str| Some(Stat::named(name).unwrap());
    let rules = |ms, other| ModeCombatData {
        assist_window_ms: Some(ms),
        leech: Some(LeechData {
            attack: None,
            other: named(other),
        }),
        heal_scale: named("heal"),
        damage_scale: Some(DamageScaleData {
            stat: Stat::named("heal").unwrap(),
            spares: vec![DeclaredName::new("unresistable").unwrap()],
        }),
        death_kinds: ["normal", "burned"]
            .map(|kind| DeclaredName::new(kind).unwrap())
            .into(),
        ..ModeCombatData::default()
    };
    let book = CombatBook::new(&rules(1_000, "vamp"), rate, stat, kind).unwrap();
    assert_eq!(
        book,
        CombatBook {
            leech_attack: None,
            leech_other: Some(StatId::new(2)),
            heal_scale: Some(StatId::new(5)),
            damage_scale: Some(DamageScale {
                stat: StatId::new(5),
                spares: Box::new([DamageKind::at(3)]),
            }),
            assist_window: Some(Ticks::new(30)),
            attackers_kept: None,
            struck: None,
            death_kinds: 2,
        }
    );
    let later = CombatBook::new(&rules(1_010, "vamp"), rate, stat, kind).unwrap();
    assert_eq!(later.assist_window, Some(Ticks::new(31)));
    let lacking = CombatBook::new(&rules(1_000, "drain"), rate, stat, kind);
    assert_eq!(lacking, Err(Stat::named("drain").unwrap()));
    let mut unknown = rules(1_000, "vamp");
    let scale = unknown.damage_scale.as_mut().unwrap();
    scale.spares = vec![DeclaredName::new("poison").unwrap()];
    let unknown = CombatBook::new(&unknown, rate, stat, kind);
    assert_eq!(unknown, Err(Stat::named("poison").unwrap()));
}
