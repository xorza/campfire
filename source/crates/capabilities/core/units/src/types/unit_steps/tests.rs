use std::fmt::Debug;

use campfire_codec::{Binary, BinaryError};
use campfire_math::Num;
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::*;

/// A step type is its number from 0, in a snapshot as in the code: `new` and a decode refuse
/// the largest number below 0, and take 0 and 1, which encode as their numbers do.
fn holds_from_zero<S>(new: fn(Num) -> Option<S>, get: fn(S) -> Num)
where
    S: Debug + Copy + PartialEq + Serialize + DeserializeOwned,
{
    assert_eq!(new(-Num::EPSILON), None);
    let negative = Binary::encode(&-Num::EPSILON);
    assert_eq!(
        Binary::decode::<S>(&negative).err(),
        Some(BinaryError::REFUSED)
    );
    for number in [Num::ZERO, Num::ONE] {
        let step = new(number).unwrap();
        assert_eq!(get(step), number);
        let bytes = Binary::encode(&number);
        assert_eq!(Binary::encode(&step), bytes);
        assert_eq!(Binary::decode::<S>(&bytes).ok(), Some(step));
    }
}

#[test]
fn a_step_is_never_negative() {
    holds_from_zero(MoveStep::new, MoveStep::get);
    holds_from_zero(TurnStep::new, TurnStep::get);
    holds_from_zero(AccelStep::new, AccelStep::get);
}
