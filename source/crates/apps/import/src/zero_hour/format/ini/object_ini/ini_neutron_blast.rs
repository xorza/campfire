use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `NeutronBlastBehavior`, as `NeutronBlastBehaviorModuleData` reads it, each its
/// default when absent: the reach of the blast its death sets off, `BlastRadius`, 10, and whether
/// it reaches what is airborne, `AffectAirborne`, and its allies, `AffectAllies`, each yes
/// (superweapons.md, The neutron blast is a detonation of cases).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniNeutronBlast {
    pub(crate) radius: f32,
    pub(crate) airborne: bool,
    pub(crate) allies: bool,
}

impl Default for IniNeutronBlast {
    fn default() -> Self {
        Self {
            radius: 10.0,
            airborne: true,
            allies: true,
        }
    }
}

impl IniNeutronBlast {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "blastradius" => self.radius = at.real()?,
            "affectairborne" => self.airborne = at.yes()?,
            "affectallies" => self.allies = at.yes()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
