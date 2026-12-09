use std::str::FromStr;

use campfire_math::{Num, Vec3};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::scripts::error::{ApiError, Checked};
use crate::scripts::script_value::ScriptValue;
use crate::scripts::state_type::StateType;
use crate::scripts::state_value::StateValue;
use crate::scripts::view::View;

pub(crate) mod state_field_decl;
pub(crate) mod state_schema;

/// A declared field of script state: its type, its first value, which is of its type, and for an
/// enum, its members. Script state is declared, never invented at run time. It reads from its
/// fields as data writes them through `TryFrom` alone, so a default not of its field's type fails
/// to read, where the data enters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "DeclFields", into = "DeclFields")]
pub struct StateDecl {
    kind: StateType,
    initial: StateValue,
    /// An enum's members, in the order data gives them; empty for another type.
    members: Box<[Box<str>]>,
}

/// Why a field's keys declare no field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum StateDeclError {
    #[error("an enum with no `values`")]
    EnumWithoutValues,
    #[error("`values` of the type {0:?}")]
    ValuesOfType(StateType),
    #[error("a default not of the type {0:?}, or members none or given twice")]
    DefaultOrMembers(StateType),
}

/// A default as data writes it: the field's type turns it into its first value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum StateDefault {
    Bool(bool),
    Int(i64),
    Text(String),
}

impl StateDecl {
    /// A field of `kind` that starts at `default`, or at its type's zero without one; `None` when
    /// the default is not of the type, or for an enum, which `enumeration` makes. A unit, a list
    /// or a vector takes no default.
    pub fn new(kind: StateType, default: Option<StateDefault>) -> Option<Self> {
        let initial = match (kind, default) {
            (StateType::Int, None) => StateValue::Int(0),
            (StateType::Num, None) => StateValue::Num(Num::ZERO),
            (StateType::Bool, None) => StateValue::Bool(false),
            (StateType::String, None) => StateValue::Text(String::new()),
            (StateType::Unit, None) => StateValue::Unit(None),
            (StateType::UnitList, None) => StateValue::UnitList(Vec::new()),
            (StateType::Vec, None) => StateValue::Vec(Vec3::ZERO),
            (StateType::IntList, None) => StateValue::IntList(Vec::new()),
            (StateType::NumList, None) => StateValue::NumList(Vec::new()),
            (StateType::BoolList, None) => StateValue::BoolList(Vec::new()),
            (StateType::StringList, None) => StateValue::TextList(Vec::new()),
            (StateType::Int, Some(StateDefault::Int(value))) => StateValue::Int(value),
            (StateType::Num, Some(StateDefault::Int(value))) => {
                StateValue::Num(Num::from_int(value)?)
            }
            (StateType::Num, Some(StateDefault::Text(text))) => {
                StateValue::Num(Num::from_str(&text).ok()?)
            }
            (StateType::Bool, Some(StateDefault::Bool(value))) => StateValue::Bool(value),
            (StateType::String, Some(StateDefault::Text(text))) => StateValue::Text(text),
            _ => return None,
        };
        Some(Self {
            kind,
            initial,
            members: Box::default(),
        })
    }

    /// An enum field of `members`, which starts at `default`, or at its first member without one;
    /// `None` with no member, a member given twice, or a default that is no member.
    pub fn enumeration(members: Vec<String>, default: Option<StateDefault>) -> Option<Self> {
        let members: Box<[Box<str>]> = members.into_iter().map(String::into).collect();
        let unique = members
            .iter()
            .enumerate()
            .all(|(at, member)| !members[..at].contains(member));
        let initial = match default {
            None if members.is_empty() => return None,
            None => 0,
            Some(StateDefault::Text(text)) => {
                members.iter().position(|member| **member == *text)?
            }
            Some(StateDefault::Int(_) | StateDefault::Bool(_)) => return None,
        };
        let fits = u8::try_from(members.len()).is_ok();
        (unique && fits).then_some(Self {
            kind: StateType::Enum,
            initial: StateValue::Member(u8::try_from(initial).expect("the members fit u8")),
            members,
        })
    }

    pub const fn kind(&self) -> StateType {
        self.kind
    }

    pub const fn initial(&self) -> &StateValue {
        &self.initial
    }

    /// A script's value as a value of the field; an error when it is not of the field's type, or
    /// for an enum, a text that is no member.
    pub fn take(&self, value: &ScriptValue) -> Checked<StateValue> {
        if self.kind != StateType::Enum {
            return StateValue::from_value(self.kind, value);
        }
        let Ok(text) = value.as_engine().as_immutable_string_ref() else {
            return Err(ApiError::WrongStateType.fail().into());
        };
        let member = self
            .members
            .iter()
            .position(|member| **member == *text.as_str());
        member
            .map(|at| StateValue::Member(u8::try_from(at).expect("the members fit u8")))
            .ok_or_else(|| ApiError::NotAMember.fail().into())
    }

    /// Whether `value` is a value of the field: of its type, and for an enum, a member.
    pub fn holds(&self, value: &StateValue) -> bool {
        match value {
            StateValue::Member(at) => usize::from(*at) < self.members.len(),
            value => value.kind() == self.kind,
        }
    }

    /// `value`, a value of the field, as a script sees it: an enum's member as its text, which
    /// `view` keeps for each member, and any other as `StateValue::to_value` gives it.
    pub fn read(&self, value: &StateValue, view: &View) -> ScriptValue {
        match value {
            StateValue::Member(at) => ScriptValue::of(view.member_text(self.member(*at))),
            value => value.to_value(view),
        }
    }

    /// The text of member `at` of the field, an enum.
    pub fn member(&self, at: u8) -> &str {
        &self.members[usize::from(at)]
    }
}

/// A declared field as data writes it, which reads and writes the same keys.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DeclFields {
    #[serde(rename = "type")]
    pub(crate) kind: StateType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) default: Option<StateDefault>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) values: Option<Vec<String>>,
}

/// `StateDecl::new`, or for an enum `StateDecl::enumeration` of its `values`: members of another
/// type, or a default not of the type, fail it.
impl TryFrom<DeclFields> for StateDecl {
    type Error = StateDeclError;

    fn try_from(fields: DeclFields) -> Result<Self, StateDeclError> {
        let DeclFields {
            kind,
            default,
            values,
        } = fields;
        let decl = match (kind, values) {
            (StateType::Enum, Some(members)) => Self::enumeration(members, default),
            (StateType::Enum, None) => return Err(StateDeclError::EnumWithoutValues),
            (_, Some(_)) => return Err(StateDeclError::ValuesOfType(kind)),
            (_, None) => Self::new(kind, default),
        };
        decl.ok_or(StateDeclError::DefaultOrMembers(kind))
    }
}

/// Its first value as its default, but of a type that takes none, and an enum's members, which
/// read back to it.
impl From<StateDecl> for DeclFields {
    fn from(decl: StateDecl) -> Self {
        let StateDecl {
            kind,
            initial,
            members,
        } = decl;
        let default = match initial {
            StateValue::Int(value) => Some(StateDefault::Int(value)),
            StateValue::Num(value) => Some(StateDefault::Text(value.to_string())),
            StateValue::Bool(value) => Some(StateDefault::Bool(value)),
            StateValue::Text(text) => Some(StateDefault::Text(text)),
            StateValue::Member(at) => {
                Some(StateDefault::Text(members[usize::from(at)].to_string()))
            }
            StateValue::Unit(_)
            | StateValue::UnitList(_)
            | StateValue::Vec(_)
            | StateValue::IntList(_)
            | StateValue::NumList(_)
            | StateValue::BoolList(_)
            | StateValue::TextList(_) => None,
        };
        let values = (kind == StateType::Enum)
            .then(|| members.into_vec().into_iter().map(String::from).collect());
        Self {
            kind,
            default,
            values,
        }
    }
}

#[cfg(test)]
mod tests;
