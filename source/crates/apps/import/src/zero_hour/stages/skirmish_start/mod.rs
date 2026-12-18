use campfire_common::DeclaredName;
use campfire_math::Num;

use crate::zero_hour::error::{NameError, TypeError, ZeroHourError};
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::player_template_ini::PlayerTemplate;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::{ModeModifiers, ModifierSource};
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::import_names::ImportNames;
use crate::zero_hour::types::import_team::SLOTS;

/// The lead of a template's name that its faction's name drops: `FactionChina` is `china`.
const LEAD: &str = "Faction";

/// The mode's choice of a player's faction, whose value names the player's faction.
const CHOICE: &str = "faction";

/// The mode's choice of a player's start place, one player slot's each.
const PLACE_CHOICE: &str = "start_place";

/// What a skirmish starts each player with, by the faction it picked, which the mode's params
/// give its script (09-zero-hour.md, A skirmish starts with the faction's start objects;
/// 09-zero-hour.md, Each player picks a faction): each template a player plays, in the
/// store's order, the order its lobby lists them in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SkirmishStart {
    pub(crate) factions: Vec<FactionStart>,
}

/// A faction's start: its name, its template's without the lead `Faction`, its building and
/// starting units, by their unit types, the building's `PlacementViewAngle` it faces, how far
/// along `+z` from the building its units ring on a map with no rally, half the building's
/// bounding sphere, as `placeNetworkBuildingsForPlayer` moves them toward the original's `−y`,
/// and the radii of their ring, 0.7 and 1.3 of that sphere, as it bounds `findPositionAround`'s
/// search, each in the game's 32-bit arithmetic (09-zero-hour.md, A start is turned and ringed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FactionStart {
    pub(crate) name: DeclaredName,
    pub(crate) building: DeclaredName,
    pub(crate) units: Vec<DeclaredName>,
    pub(crate) angle: Num,
    pub(crate) offset: Num,
    pub(crate) inner: Num,
    pub(crate) outer: Num,
    /// Its template's `Side`, whose text names it in the skirmish's setup, none for one of none.
    pub(crate) side: Option<String>,
    /// Its template's `BaseSide`, whose music the skirmish scripts play, none for one of none.
    pub(crate) base_side: Option<String>,
    /// Whether the game locks it, so a setup lists it not and no random pick draws it
    /// (09-zero-hour.md, A locked general is no pick of the setup).
    pub(crate) locked: bool,
}

impl SkirmishStart {
    /// The factions a player slot picks of in the setup and a random one is drawn of, in order.
    pub(crate) fn open(&self) -> impl Iterator<Item = &FactionStart> {
        self.factions.iter().filter(|faction| !faction.locked)
    }

    /// Gives the mode each faction's modifier, of nothing, which a type's entry tests for its
    /// owner's faction (09-zero-hour.md, A faction is a player modifier).
    pub(crate) fn declare(&self, modifiers: &mut ModeModifiers) -> Result<(), ZeroHourError> {
        for faction in &self.factions {
            let name = FactionStart::modifier_of(&faction.name)?;
            modifiers.insert(ModifierSource::Faction, name, ImportedModifier::default())?;
        }
        Ok(())
    }

    /// The start of each template of `rules` a player plays, its objects unit types `names`
    /// takes; an error for no such template, one of no building, an object the install lacks,
    /// or an object that gives no unit type.
    pub(crate) fn of<'r>(
        rules: &'r ZeroHourRules,
        names: &mut ImportNames<'r>,
    ) -> Result<Self, ZeroHourError> {
        let factions = rules
            .templates
            .playable()
            .map(|(template_name, template)| {
                FactionStart::of(rules, names, template_name, template)
            })
            .collect::<Result<Vec<_>, _>>()?;
        if factions.iter().all(|faction| faction.locked) {
            return Err(ZeroHourError::NoFaction);
        }
        Ok(Self { factions })
    }
}

/// The mode's choice of a player's start place, whose n-th value, `place_<n>`, is the map's
/// `Player_<n>_Start` (09-zero-hour.md, A start of no pick is drawn).
#[derive(Debug)]
pub(crate) struct StartPlaces;

impl StartPlaces {
    /// The choice's name.
    pub(crate) fn choice() -> DeclaredName {
        DeclaredName::new(PLACE_CHOICE).expect("the place's choice is a declared name")
    }

    /// Its values, as many as a skirmish's player slots.
    pub(crate) fn values() -> Vec<DeclaredName> {
        (1..=SLOTS)
            .map(|place| format!("place_{place}"))
            .map(|value| DeclaredName::new(&value).expect("a place is a declared name"))
            .collect()
    }
}

impl FactionStart {
    /// The start of `template`, of the name `template_name`, as `SkirmishStart::of` makes each.
    fn of<'r>(
        rules: &'r ZeroHourRules,
        names: &mut ImportNames<'r>,
        template_name: &str,
        template: &PlayerTemplate,
    ) -> Result<Self, ZeroHourError> {
        let ini = &rules.objects;
        let no_start = || ZeroHourError::NoStart(template_name.to_owned());
        let building = template.building.as_deref().ok_or_else(no_start)?;
        let object = |name: &str| {
            ini.named(name)
                .ok_or_else(|| ZeroHourError::NoStartObject(name.to_owned()))
        };
        let mut unit_type = |object: &'r IniObject| {
            names
                .unit_type(object, rules)
                .map(|named| named.name.declared().clone())
                .map_err(|error| Self::type_error(object, error))
        };
        let building = object(building)?;
        let sphere = building.geometry().bounding_sphere();
        let num = |value: f32| {
            game_float::to_num(value).map_err(|_| Self::type_error(building, TypeError::Number))
        };
        let [offset, inner, outer] = [sphere / 2.0, sphere * 0.7, sphere * 1.3].map(num);
        Ok(Self {
            name: Self::name_of(template_name)?,
            building: unit_type(building)?,
            units: template
                .units()
                .map(|name| unit_type(object(name)?))
                .collect::<Result<_, _>>()?,
            angle: building.build().placement_angle.unwrap_or(Num::ZERO),
            offset: offset?,
            inner: inner?,
            outer: outer?,
            side: template.side.clone(),
            base_side: template.base_side.clone(),
            locked: rules.challenge.locks(template_name),
        })
    }

    /// The name of the mode's choice of a player's faction, which the end's icons, the perks'
    /// pages and the music pick by.
    pub(crate) fn choice() -> DeclaredName {
        DeclaredName::new(CHOICE).expect("the faction's choice is a declared name")
    }

    /// The name of the faction of the template `template_name`, the template's without the lead
    /// `Faction`.
    pub(crate) fn name_of(template_name: &str) -> Result<DeclaredName, ZeroHourError> {
        let faction = template_name.strip_prefix(LEAD).unwrap_or(template_name);
        Ok(ImportName::of(faction.as_bytes()).declared()?)
    }

    /// The modifier of the faction `faction`, `faction_<faction>`, which the rules script gives
    /// each player of the faction as the match starts (09-zero-hour.md, A faction is a player
    /// modifier).
    pub(crate) fn modifier_of(faction: &DeclaredName) -> Result<DeclaredName, NameError> {
        ImportName::of(faction.as_str().as_bytes()).id("faction")
    }

    fn type_error(object: &IniObject, error: TypeError) -> ZeroHourError {
        ZeroHourError::StartType {
            object: object.name.clone(),
            error,
        }
    }
}

#[cfg(test)]
mod tests;
