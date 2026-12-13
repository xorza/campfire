use std::num::NonZeroU32;

use campfire_common::DeclaredName;
use campfire_values::{FilterTag, Speed, TagFilterData};

use super::*;
use crate::stealth_data::StealthBreak;

#[test]
fn a_stealths_data_takes_ticks_and_steps_at_the_rate_and_tags_of_its_match() {
    let tags = TagNames::new(&[]);
    let rate = MatchRate::new(NonZeroU32::new(30).unwrap());
    let data = StealthData {
        delay_ms: 2_500,
        breaks: vec![StealthBreak::Fire, StealthBreak::Move],
        speed_max: Speed::new(Num::int(6)),
        requires: TagFilterData::default(),
        rider: false,
    };
    // 2.5 s at 30 Hz is 75 ticks, 6 m/s a fifth of a meter a tick.
    let stealth = Stealth::of(&data, &tags, rate).unwrap();
    assert_eq!(stealth.delay, Ticks::new(75));
    assert_eq!(
        stealth.breaks,
        Breaks::from([StealthBreak::Fire, StealthBreak::Move])
    );
    assert_eq!(stealth.step_max, Num::int(1) / 5);
    assert_eq!(
        stealth.requires,
        Filter::resolve(TagFilterData::default().filter(), &tags).unwrap()
    );
    // 2501 ms is 75.03 ticks, rounded up; with no speed any step breaks it.
    let rounded = StealthData {
        delay_ms: 2_501,
        speed_max: None,
        ..data.clone()
    };
    let stealth = Stealth::of(&rounded, &tags, rate).unwrap();
    assert_eq!(stealth.delay, Ticks::new(76));
    assert_eq!(stealth.step_max, Num::ZERO);
    let forever = StealthData {
        delay_ms: u64::MAX,
        ..data.clone()
    };
    assert_eq!(
        Stealth::of(&forever, &tags, rate),
        Err(StealthDataError::Time(TimeTooLarge))
    );
    let tag = FilterTag {
        name: DeclaredName::new("cloaked").unwrap(),
        negated: false,
    };
    let unknown = StealthData {
        requires: TagFilterData::new([tag]),
        ..data
    };
    assert!(matches!(
        Stealth::of(&unknown, &tags, rate),
        Err(StealthDataError::Unknown(_))
    ));
}
