use campfire_names::TagNames;
use campfire_values::RelationSet;

use crate::airfield_data::ApproachData;

use super::*;

/// 2²⁰ m, the bound of a frame's coordinate.
const BOUND: i64 = 1 << 20;

fn frame(x: i64, z: i64) -> FramePoint {
    FramePoint::new([Num::int(x), Num::int(z)]).unwrap()
}

/// An airfield of two places, both of runway 0, from `start` to `end` on its `x` axis, its
/// approach 4 m up and `past` of the runway's length past its end.
fn airfield(start: i64, end: i64, past: Num) -> AirfieldData {
    AirfieldData {
        places: [4, -4]
            .map(|z| AirfieldPlace {
                prep: frame(2, z),
                runway: 0,
            })
            .into(),
        runways: vec![RunwayData {
            start: frame(start, 0),
            end: frame(end, 0),
        }],
        approach: ApproachData {
            height: Num::int(4),
            past,
        },
        heal: None,
        docks: None,
    }
}

#[test]
fn an_airfields_approach_lies_past_each_runways_end_within_its_frame() {
    // 10 m of runway from 0 to 10, and half of it past its end: 10 + 10 × 0.5 = 15.
    let spec = AirfieldSpec::of(&airfield(0, 10, Num::HALF), 2, None).unwrap();
    assert_eq!(spec.places.len(), 2);
    assert_eq!(spec.approach_height, Num::int(4));
    assert_eq!(spec.heal, None);
    assert_eq!(
        *spec.runways,
        [RunwaySpec {
            start: frame(0, 0),
            end: frame(10, 0),
            approach: frame(15, 0),
        }]
    );
    // None of it past its end is its end, and a runway that runs back has its approach behind:
    // 4 + (4 − 14) × 0.5 = −1.
    let approach = |start, end, past| {
        AirfieldSpec::of(&airfield(start, end, past), 2, None).map(|spec| spec.runways[0].approach)
    };
    assert_eq!(approach(0, 10, Num::ZERO), Ok(frame(10, 0)));
    assert_eq!(approach(14, 4, Num::HALF), Ok(frame(-1, 0)));
    // The approach may lie on the frame's bound, 2²⁰ − 10 + 10 × 1, and not a bit past it: a
    // meter times 1 + 2⁻²⁴ is a meter and a bit.
    assert_eq!(
        approach(BOUND - 20, BOUND - 10, Num::ONE),
        Ok(frame(BOUND, 0))
    );
    let refused = Err(AirfieldDataError::Approach);
    let bit_more = Num::ONE + Num::EPSILON;
    assert_eq!(approach(BOUND - 2, BOUND - 1, bit_more), refused);
    // The whole frame's width times 2²⁰ passes a number, and 100 m times 20,000 the bound.
    assert_eq!(approach(-BOUND, BOUND, Num::int(BOUND)), refused);
    assert_eq!(approach(0, 100, Num::int(20_000)), refused);
    assert_eq!(approach(0, 10, -Num::EPSILON), refused);
    // Each coordinate is rounded once, a tie to the even: half of 3 bits is 2, half of 1 is 0.
    let bits = |x, z| FramePoint::new([Num::from_bits(x), Num::from_bits(z)]).unwrap();
    let mut data = airfield(0, 10, Num::HALF);
    data.runways[0].end = bits(3, 1);
    let spec = AirfieldSpec::of(&data, 2, None).unwrap();
    assert_eq!(spec.runways[0].approach, bits(5, 1));
}

#[test]
fn an_airfields_places_runways_height_and_heal_are_checked() {
    let of = |edit: fn(&mut AirfieldData), places| {
        let mut data = airfield(0, 10, Num::ZERO);
        edit(&mut data);
        AirfieldSpec::of(&data, places, None).map(|spec| (spec.approach_height, spec.heal))
    };
    assert_eq!(of(|_| {}, 2), Ok((Num::int(4), None)));
    // Its places are its production's, one for one.
    assert_eq!(of(|_| {}, 3), Err(AirfieldDataError::Places));
    assert_eq!(of(|_| {}, 1), Err(AirfieldDataError::Places));
    assert_eq!(
        of(|data| data.places.push(data.places[0]), 2),
        Err(AirfieldDataError::Places)
    );
    // Its one runway is runway 0.
    assert_eq!(
        of(|data| data.places[1].runway = 1, 2),
        Err(AirfieldDataError::Runway)
    );
    // Its approach's height lies from the ground to the world's bound.
    assert_eq!(
        of(|data| data.approach.height = Num::ZERO, 2),
        Ok((Num::ZERO, None))
    );
    assert_eq!(
        of(|data| data.approach.height = Vec3::BOUND, 2),
        Ok((Vec3::BOUND, None))
    );
    assert_eq!(
        of(|data| data.approach.height = -Num::EPSILON, 2),
        Err(AirfieldDataError::Approach)
    );
    assert_eq!(
        of(|data| data.approach.height = Vec3::BOUND + Num::EPSILON, 2),
        Err(AirfieldDataError::Approach)
    );
    // It heals more than none, or does not heal.
    assert_eq!(
        of(|data| data.heal = Some(Num::EPSILON), 2),
        Ok((Num::int(4), Some(Num::EPSILON)))
    );
    assert_eq!(
        of(|data| data.heal = Some(Num::ZERO), 2),
        Err(AirfieldDataError::Heal)
    );
    assert_eq!(
        of(|data| data.heal = Some(-Num::ONE), 2),
        Err(AirfieldDataError::Heal)
    );
    // It docks units only as it heals.
    let allies = Filter::of_relations(RelationSet::Allies, &TagNames::default());
    let mut data = airfield(0, 10, Num::ZERO);
    assert_eq!(
        AirfieldSpec::of(&data, 2, Some(allies)),
        Err(AirfieldDataError::Docks)
    );
    data.heal = Some(Num::ONE);
    let docks = AirfieldSpec::of(&data, 2, Some(allies)).map(|spec| spec.docks);
    assert_eq!(docks, Ok(Some(allies)));
}
