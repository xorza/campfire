use campfire_math::{Num, Vec3};
use campfire_sim::StableId;
use rhai::Dynamic;
use serde::{Deserialize, Serialize};

use crate::script_host::error::{NumError, Raised};
use crate::scripts::error::{ApiError, Checked};
use crate::scripts::script_text::ScriptText;
use crate::scripts::script_value::ScriptValue;
use crate::scripts::script_value::script_list::ScriptList;
use crate::scripts::state_type::StateType;
use crate::scripts::view::View;
use crate::scripts::view::unit::Unit;

/// A value of script state, of one of the declared types; an enum's is its member's place among
/// its field's members, which its field's declaration reads as the member's text. Units are held
/// by stable id, so a value outlives the handles a call holds. A text and a list are the value's
/// own, so what a snapshot, a hash and a client hold is the value itself (02-engine-core.md,
/// Script state owns its texts and lists).
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StateValue {
    Int(i64),
    Num(Num),
    Bool(bool),
    Text(String),
    Unit(Option<StableId>),
    UnitList(Vec<StableId>),
    Vec(Vec3),
    IntList(Vec<i64>),
    NumList(Vec<Num>),
    BoolList(Vec<bool>),
    TextList(Vec<String>),
    Member(u8),
}

/// By hand for its `clone_from`, which copies a text or a list into the buffer it replaces, where
/// the derived one assigns a fresh clone (02-engine-core.md, A state value copies into the buffer
/// it replaces).
impl Clone for StateValue {
    fn clone(&self) -> Self {
        match self {
            Self::Int(value) => Self::Int(*value),
            Self::Num(value) => Self::Num(*value),
            Self::Bool(value) => Self::Bool(*value),
            Self::Text(text) => Self::Text(text.clone()),
            Self::Unit(id) => Self::Unit(*id),
            Self::UnitList(ids) => Self::UnitList(ids.clone()),
            Self::Vec(vec) => Self::Vec(*vec),
            Self::IntList(items) => Self::IntList(items.clone()),
            Self::NumList(items) => Self::NumList(items.clone()),
            Self::BoolList(items) => Self::BoolList(items.clone()),
            Self::TextList(items) => Self::TextList(items.clone()),
            Self::Member(at) => Self::Member(*at),
        }
    }

    fn clone_from(&mut self, source: &Self) {
        match (self, source) {
            (Self::Text(held), Self::Text(text)) => held.clone_from(text),
            (Self::UnitList(held), Self::UnitList(ids)) => held.clone_from(ids),
            (Self::IntList(held), Self::IntList(items)) => held.clone_from(items),
            (Self::NumList(held), Self::NumList(items)) => held.clone_from(items),
            (Self::BoolList(held), Self::BoolList(items)) => held.clone_from(items),
            (Self::TextList(held), Self::TextList(items)) => held.clone_from(items),
            (held, source) => *held = source.clone(),
        }
    }
}

impl StateValue {
    /// A script's value as a field of type `kind`; an error when it is not of the type, or is an
    /// integer beyond a `Num` for a `Num` field. An integer is a `Num` too, and `()` is a unit
    /// field's none.
    pub fn from_value(kind: StateType, value: &ScriptValue) -> Checked<Self> {
        Self::of_kind(kind, value).ok_or_else(|| {
            if kind == StateType::Num && value.as_int().is_some() {
                Raised::error(NumError::IntegerBeyondNum).into()
            } else {
                ApiError::WrongStateType.fail().into()
            }
        })
    }

    /// `value` as a field of type `kind`, when it is one, as `from_value` takes it; never for an
    /// enum, whose declaration takes its members. It reads the script's value in place and copies
    /// only what it keeps.
    pub fn of_kind(kind: StateType, value: &ScriptValue) -> Option<Self> {
        let value = value.as_engine();
        Some(match kind {
            StateType::Int => Self::Int(value.as_int().ok()?),
            StateType::Num => Self::Num(Self::num(value)?),
            StateType::Bool => Self::Bool(value.as_bool().ok()?),
            StateType::String => Self::Text(Self::text(value)?),
            StateType::Unit if value.is_unit() => Self::Unit(None),
            StateType::Unit => Self::Unit(Some(Self::unit(value)?)),
            StateType::UnitList => Self::UnitList(Self::items(value, Self::unit)?),
            StateType::Vec => Self::Vec(*value.read_lock::<Vec3>()?),
            StateType::IntList => Self::IntList(Self::items(value, |item| item.as_int().ok())?),
            StateType::NumList => Self::NumList(Self::items(value, Self::num)?),
            StateType::BoolList => Self::BoolList(Self::items(value, |item| item.as_bool().ok())?),
            StateType::StringList => Self::TextList(Self::items(value, Self::text)?),
            StateType::Enum => return None,
        })
    }

    /// A number, or an integer within a `Num`.
    fn num(value: &Dynamic) -> Option<Num> {
        match value.as_int() {
            Ok(int) => Num::from_int(int),
            Err(_) => value.read_lock::<Num>().map(|num| *num),
        }
    }

    fn text(value: &Dynamic) -> Option<String> {
        Some(value.as_immutable_string_ref().ok()?.as_str().to_owned())
    }

    fn unit(value: &Dynamic) -> Option<StableId> {
        Some(value.read_lock::<Unit>()?.id)
    }

    /// The items of `value`, a list, each as `item` takes it; `None` when one is not of its type.
    fn items<T>(value: &Dynamic, item: impl FnMut(&Dynamic) -> Option<T>) -> Option<Vec<T>> {
        value.as_array_ref().ok()?.iter().map(item).collect()
    }

    /// The type of field the value is of.
    pub const fn kind(&self) -> StateType {
        match self {
            Self::Int(_) => StateType::Int,
            Self::Num(_) => StateType::Num,
            Self::Bool(_) => StateType::Bool,
            Self::Text(_) => StateType::String,
            Self::Unit(_) => StateType::Unit,
            Self::UnitList(_) => StateType::UnitList,
            Self::Vec(_) => StateType::Vec,
            Self::IntList(_) => StateType::IntList,
            Self::NumList(_) => StateType::NumList,
            Self::BoolList(_) => StateType::BoolList,
            Self::TextList(_) => StateType::StringList,
            Self::Member(_) => StateType::Enum,
        }
    }

    /// The value as a script sees it: a unit the view did not read is `()`, and is left out of a
    /// list. An enum's member reads through its field's declaration, `StateDecl::read`, which
    /// holds its members.
    pub fn to_value(&self, view: &View) -> ScriptValue {
        let list = |items: &mut dyn Iterator<Item = ScriptValue>| {
            ScriptValue::of(items.collect::<ScriptList>())
        };
        match self {
            Self::Int(value) => ScriptValue::of(*value),
            Self::Num(value) => ScriptValue::of(*value),
            Self::Bool(value) => ScriptValue::of(*value),
            Self::Text(text) => ScriptValue::of(ScriptText::from(text.as_str())),
            Self::Unit(id) => view.unit_value(*id),
            Self::UnitList(ids) => list(
                &mut ids
                    .iter()
                    .filter_map(|&id| view.unit(id))
                    .map(ScriptValue::of),
            ),
            Self::Vec(vec) => ScriptValue::of(*vec),
            Self::IntList(items) => list(&mut items.iter().map(|&item| ScriptValue::of(item))),
            Self::NumList(items) => list(&mut items.iter().map(|&item| ScriptValue::of(item))),
            Self::BoolList(items) => list(&mut items.iter().map(|&item| ScriptValue::of(item))),
            Self::TextList(items) => list(
                &mut items
                    .iter()
                    .map(|item| ScriptValue::of(ScriptText::from(item.as_str()))),
            ),
            Self::Member(_) => panic!("an enum's member reads through its field's declaration"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script_host::error::ScriptError;
    use crate::scripts::error::CallError;
    use crate::scripts::error::FailureKind;

    #[test]
    fn a_value_takes_its_fields_type_and_an_integer_past_a_num_fails_as_the_number_apis() {
        let kind = |field, value: i64| {
            let error = StateValue::from_value(field, &ScriptValue::of(value)).unwrap_err();
            CallError::from_script(ScriptError::from_eval(error)).kind()
        };
        // 3 is an integer, and a `Num` too; 2³⁹ is the least integer past a `Num`.
        let three = ScriptValue::of(3_i64);
        assert_eq!(
            StateValue::from_value(StateType::Int, &three).unwrap(),
            StateValue::Int(3)
        );
        assert_eq!(
            StateValue::from_value(StateType::Num, &three).unwrap(),
            StateValue::Num(Num::from_int(3).unwrap())
        );
        assert_eq!(
            kind(StateType::Num, 1 << 39),
            FailureKind::Raised(Some(NumError::IntegerBeyondNum))
        );
        assert_eq!(
            StateValue::of_kind(StateType::Num, &ScriptValue::of(1_i64 << 39)),
            None
        );
        assert_eq!(
            kind(StateType::Bool, 1),
            FailureKind::Api(ApiError::WrongStateType)
        );
    }
}
