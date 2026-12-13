use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::{FlagSet, IniLine};

/// An object's `MinefieldBehavior`, as its lines write it, its defaults
/// `MinefieldBehaviorModuleData`'s: the weapon each of its mines fires as it goes off,
/// `DetonationWeapon`; the relations of the units that set one off, `DetonatedBy`; whether a
/// worker, a unit of both `INFANTRY` and `DOZER`, sets one off, `WorkersDetonate`; how many mines
/// it holds, `NumVirtualMines`; how far a unit moves before it sets off another,
/// `RepeatDetonateMoveThresh`; whether its last mine leaves it standing to grow its mines back,
/// `Regenerates`; whether it stops growing them back and wears down, by
/// `DegenPercentPerSecondAfterCreatorDies` of its life a second, after its maker dies,
/// `StopsRegenAfterCreatorDies`, as `CreatorDeathCheckRate` milliseconds look; the milliseconds it
/// rolls from where it was made before it arms, `ScootFromStartingPointTime`; and the objects each
/// mine creates as it goes off, `CreationList`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniMinefield {
    pub(crate) weapon: Option<String>,
    pub(crate) detonated_by: Relationships,
    pub(crate) workers: bool,
    pub(crate) count: i32,
    pub(crate) moved: f32,
    pub(crate) regenerates: bool,
    pub(crate) stops_regen: bool,
    pub(crate) drain: f32,
    pub(crate) death_check_ms: f32,
    pub(crate) scoot_ms: f32,
    pub(crate) creation_list: Option<String>,
}

/// A mask of `TheRelationshipNames`, as `INI::parseBitString32` sets it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Relationships {
    pub(crate) enemies: bool,
    pub(crate) neutral: bool,
    pub(crate) allies: bool,
}

impl Default for IniMinefield {
    fn default() -> Self {
        Self {
            weapon: None,
            detonated_by: Relationships {
                enemies: true,
                neutral: true,
                allies: false,
            },
            workers: false,
            count: 1,
            moved: 1.0,
            regenerates: false,
            stops_regen: true,
            drain: 0.0,
            death_check_ms: 1000.0,
            scoot_ms: 0.0,
            creation_list: None,
        }
    }
}

impl IniMinefield {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "detonationweapon" => self.weapon = at.named()?.map(str::to_owned),
            "detonatedby" => at.set_flags(&mut self.detonated_by)?,
            "workersdetonate" => self.workers = at.yes()?,
            "numvirtualmines" => self.count = at.int()?,
            "repeatdetonatemovethresh" => self.moved = at.real()?,
            "regenerates" => self.regenerates = at.yes()?,
            "stopsregenaftercreatordies" => self.stops_regen = at.yes()?,
            "degenpercentpersecondaftercreatordies" => self.drain = at.real()? / 100.0,
            "creatordeathcheckrate" => self.death_check_ms = at.real()?,
            "scootfromstartingpointtime" => self.scoot_ms = at.real()?,
            "creationlist" => self.creation_list = at.named()?.map(str::to_owned),
            _ => return Ok(false),
        }
        Ok(true)
    }
}

impl FlagSet for Relationships {
    fn clear(&mut self) {
        *self = Self::default();
    }

    fn set(&mut self, name: &str, on: bool) -> bool {
        let relation = match name.to_ascii_lowercase().as_str() {
            "enemies" => &mut self.enemies,
            "neutral" => &mut self.neutral,
            "allies" => &mut self.allies,
            _ => return false,
        };
        *relation = on;
        true
    }
}
