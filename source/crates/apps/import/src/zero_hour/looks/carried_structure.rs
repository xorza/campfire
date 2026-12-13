use campfire_common::DeclaredName;

use crate::zero_hour::error::NameError;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::looks::portable_structure;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;

/// A portable structure the import folds into its carrier: the structure, and the tag that arms
/// it, its upgrade's, none for the payload its carrier is made with, armed always
/// (09-zero-hour.md, A portable structure is a part of its carrier; containers-left.md, A payload's
/// portable structure is a part of its carrier).
#[derive(Debug, Clone)]
pub(crate) struct CarriedStructure<'r> {
    pub(crate) structure: &'r IniObject,
    pub(crate) tag: Option<DeclaredName>,
}

impl<'r> CarriedStructure<'r> {
    /// The portable structures `object` of `rules` carries: those its upgrade modules of a trigger
    /// make inside it, in their order, then its payload; an error for a tag past the bytes a name
    /// holds.
    pub(crate) fn of(rules: &'r ZeroHourRules, object: &IniObject) -> Result<Vec<Self>, NameError> {
        let mut carried = Vec::new();
        for module in object.upgrades() {
            let Some(structure) = portable_structure::structure(rules, module) else {
                continue;
            };
            let Some(tag) = portable_structure::tag(module)? else {
                continue;
            };
            carried.push(Self {
                structure,
                tag: Some(tag),
            });
        }
        let payload = portable_structure::payload(rules, object);
        carried.extend(payload.map(|structure| Self {
            structure,
            tag: None,
        }));
        Ok(carried)
    }
}
