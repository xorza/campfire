use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use campfire_capabilities::{Match, Release};
use campfire_common::Ticks;
use campfire_math::Num;
use campfire_names::Filter;
use campfire_script::StateSchema;
use campfire_stats::*;
use campfire_units::{StatId, UnitTypes};
use campfire_values::{
    FilterData, ModifierId, NameId, Named, Names, Number, Param, Ranked, Scalar, Stat, UnknownName,
};

use crate::name;
use crate::param;

#[test]
fn a_spec_resolves_every_name_of_its_modifier_at_load() {
    let mut types = UnitTypes::new(Release::engine_tags());
    types.declare("rooted").unwrap();
    let one = Param::Ranked(Ranked::One(Scalar::Int(1)));
    let mut data = ModifierData {
        script: None,
        duration_ms: Some(param("bind_ms")),
        interval_ms: Some(Number::Value(Scalar::Int(1500))),
        interval_revival: IntervalRevival::Reset,
        interval_action: None,
        start_action: None,
        expire_action: None,
        stacks_expire_ms: Some(param("stun_ms")),
        reapply: Reapply::Stack,
        held_sources: HeldSources::One,
        max_stacks: NonZeroU32::new(3),
        stats: BTreeMap::from([
            (
                Stat::named("armor").unwrap(),
                StatChange {
                    op: StatOp::Add,
                    value: param("gain"),
                },
            ),
            (
                Stat::named("move_speed").unwrap(),
                StatChange {
                    op: StatOp::Pct,
                    value: param("slow"),
                },
            ),
        ]),
        tags: Vec::new(),
        shield: Some(Number::Value(Scalar::Int(40))),
        aura: Some(AuraData {
            radius: Number::Value(Scalar::Int(2)),
            affects: FilterData::parse("enemies:rooted").unwrap(),
            spares_source: true,
            modifier: name("chill"),
        }),
        affects: Some(FilterData::parse("allies:!rooted").unwrap()),
        player: Some(name("chill")),
        params: BTreeMap::from([(name("bind_ms"), one.clone()), (name("slow"), one)]),
        given: BTreeSet::from([name("gain")]),
        state: BTreeMap::new(),
    };
    let rate = Match::TEST_RATE;
    let stats = ["armor", "move_speed"].map(|stat| Stat::named(stat).unwrap());
    let stat = |stat: &Stat| {
        let at = stats.iter().position(|at| at == stat);
        at.map(StatId::at)
            .ok_or_else(|| UnknownName::new(StatId::NAMES, stat))
    };
    let names = SpecNames {
        stat,
        tags: types.tags(),
        tick_rate: rate,
        modifier: |modifier: &str| {
            assert_eq!(modifier, "chill");
            Ok(ModifierId::new(7))
        },
    };
    let filter = |text| Filter::parse(text, types.tags()).unwrap();
    let mut appliers = Names::default();
    let spec = ModifierSpec::of(&data, &names, &mut appliers);
    // `bind_ms` and `slow` are its own, the first and second of its params by name; `gain` its
    // call's, the first it gives; `stun_ms` is the applier's, the one name the spec adds to
    // `appliers`. 1500 ms at 30 Hz is
    // 1500 × 30 / 1000 = 45 ticks. The changes follow the stats' order, an engine stat's first.
    let expected = ModifierSpec {
        duration: Some(SpecTime::Param(ParamPlace::Own(0))),
        interval: Some(SpecTime::Fixed(Ticks::new(45))),
        revival: IntervalRevival::Reset,
        stacks_expire: Some(SpecTime::Param(ParamPlace::Applier(
            appliers.named("stun_ms").unwrap(),
        ))),
        reapply: Reapply::Stack,
        held_sources: HeldSources::One,
        max_stacks: NonZeroU32::new(3),
        stats: Box::new([
            SpecChange {
                stat: StatId::new(1),
                op: StatOp::Pct,
                value: SpecNumber::Param(ParamPlace::Own(1)),
            },
            SpecChange {
                stat: StatId::new(0),
                op: StatOp::Add,
                value: SpecNumber::Param(ParamPlace::Given(0)),
            },
        ]),
        shield: Some(SpecNumber::Value(Num::from_int(40).unwrap())),
        aura: Some(AuraSpec {
            radius: SpecNumber::Value(Num::from_int(2).unwrap()),
            affects: Affects::Others(filter("enemies:rooted")),
            modifier: ModifierId::new(7),
        }),
        affects: Some(filter("allies:!rooted")),
        player: Some(ModifierId::new(7)),
        state: StateSchema::default(),
        given: Box::new([name("gain")]),
    };
    assert_eq!(spec, Ok(expected));
    assert_eq!(appliers.texts().collect::<Vec<_>>(), ["stun_ms"]);
    assert_ne!(filter("enemies:rooted"), filter("allies:!rooted"));
    // 2³⁹ is past what a number holds, with 24 bits of fraction in 64; a negative time does
    // not count in ticks.
    data.shield = Some(Number::Value(Scalar::Int(1 << 39)));
    let overflow = Err(SpecError::Problem(ModifierProblem::Overflow));
    assert_eq!(ModifierSpec::of(&data, &names, &mut appliers), overflow);
    data.shield = None;
    data.interval_ms = Some(Number::Value(Scalar::Int(-1)));
    let time = Err(SpecError::Problem(ModifierProblem::Time));
    assert_eq!(ModifierSpec::of(&data, &names, &mut appliers), time);
    // A name read again keeps its id.
    assert_eq!(appliers.len(), 1);
    // A param a call gives is not one of its own, is read by a stat change, by no time, shield
    // or radius, and a call gives at most 4.
    data.interval_ms = None;
    let problem = |problem| Err(SpecError::Problem(problem));
    data.given.insert(name("slow"));
    let own = problem(ModifierProblem::GivenOwn);
    assert_eq!(ModifierSpec::of(&data, &names, &mut appliers), own);
    data.given.remove("slow");
    data.given.insert(name("spare"));
    let unread = problem(ModifierProblem::GivenUnread);
    assert_eq!(ModifierSpec::of(&data, &names, &mut appliers), unread);
    data.given.remove("spare");
    data.shield = Some(param("gain"));
    let not_stat = problem(ModifierProblem::GivenNotStat);
    assert_eq!(ModifierSpec::of(&data, &names, &mut appliers), not_stat);
    data.given.extend(["a", "b", "c", "d"].map(name));
    let too_many = problem(ModifierProblem::GivenTooMany);
    assert_eq!(ModifierSpec::of(&data, &names, &mut appliers), too_many);
    data.shield = None;
    data.given = BTreeSet::from([name("gain")]);
    assert!(ModifierSpec::of(&data, &names, &mut appliers).is_ok());
}

#[test]
fn a_spec_fails_on_a_name_the_match_does_not_have() {
    // The match has the stat armor, the tag rooted and the modifier chill.
    let mut types = UnitTypes::new(Release::engine_tags());
    types.declare("rooted").unwrap();
    let armor = Stat::named("armor").unwrap();
    let names = SpecNames {
        stat: |stat: &Stat| {
            let found = (*stat == armor).then(|| StatId::new(0));
            found.ok_or_else(|| UnknownName::new(StatId::NAMES, stat))
        },
        tags: types.tags(),
        tick_rate: Match::TEST_RATE,
        modifier: |modifier: &str| {
            let found = (modifier == "chill").then(|| ModifierId::new(0));
            found.ok_or_else(|| UnknownName::new(ModifierId::NAMES, modifier))
        },
    };
    let change = StatChange {
        op: StatOp::Add,
        value: Number::Value(Scalar::Int(1)),
    };
    let aura = |modifier: &str| AuraData {
        radius: Number::Value(Scalar::Int(2)),
        affects: FilterData::parse("enemies").unwrap(),
        spares_source: false,
        modifier: name(modifier),
    };
    let known = ModifierData {
        stats: BTreeMap::from([(armor.clone(), change.clone())]),
        aura: Some(aura("chill")),
        affects: Some(FilterData::parse("allies:rooted").unwrap()),
        ..ModifierData::default()
    };
    assert!(ModifierSpec::of(&known, &names, &mut Names::default()).is_ok());
    let speed = Stat::named("attack_speed").unwrap();
    let cases = [
        ModifierData {
            aura: Some(aura("frost")),
            ..known.clone()
        },
        ModifierData {
            stats: BTreeMap::from([(speed, change)]),
            ..known.clone()
        },
        ModifierData {
            affects: Some(FilterData::parse("allies:frozen").unwrap()),
            ..known
        },
    ];
    let unknown = [
        (ModifierId::NAMES, "frost"),
        (StatId::NAMES, "attack_speed"),
        (Filter::NAMES, "allies:frozen"),
    ];
    for (data, (of, name)) in cases.iter().zip(unknown) {
        let fails = Err(SpecError::Unknown(UnknownName::new(of, name)));
        assert_eq!(ModifierSpec::of(data, &names, &mut Names::default()), fails);
    }
}
