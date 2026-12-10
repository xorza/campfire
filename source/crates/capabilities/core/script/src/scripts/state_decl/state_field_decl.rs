use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

use crate::scripts::state_decl::{DeclFields, StateDecl, StateDeclError, StateDefault};
use crate::scripts::state_type::StateType;

/// A declared field of the mode's or a unit type's script state: its type, its first value, and
/// the clients it is sent to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "FieldDeclFields", into = "FieldDeclFields")]
pub struct StateFieldDecl {
    pub decl: StateDecl,
    pub audience: Audience,
}

/// Which clients a field of script state is sent to: none unless the field says so.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, EnumAll)]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    #[default]
    None,
    Owner,
    Team,
    All,
}

impl Audience {
    /// Its place among the classes, `ALL`'s: none, owner, team, all.
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// A declared field as data writes it, its audience beside its declaration's keys, which reads
/// and writes the same keys.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FieldDeclFields {
    #[serde(rename = "type")]
    kind: StateType,
    #[serde(skip_serializing_if = "Option::is_none")]
    default: Option<StateDefault>,
    #[serde(skip_serializing_if = "Option::is_none")]
    values: Option<Vec<String>>,
    #[serde(default)]
    audience: Audience,
}

/// Through its declaration's own conversion, so the declaration's check runs in one place.
impl TryFrom<FieldDeclFields> for StateFieldDecl {
    type Error = StateDeclError;

    fn try_from(fields: FieldDeclFields) -> Result<Self, StateDeclError> {
        let FieldDeclFields {
            kind,
            default,
            values,
            audience,
        } = fields;
        let decl = StateDecl::try_from(DeclFields {
            kind,
            default,
            values,
        })?;
        Ok(Self { decl, audience })
    }
}

impl From<StateFieldDecl> for FieldDeclFields {
    fn from(field: StateFieldDecl) -> Self {
        let DeclFields {
            kind,
            default,
            values,
        } = field.decl.into();
        Self {
            kind,
            default,
            values,
            audience: field.audience,
        }
    }
}
