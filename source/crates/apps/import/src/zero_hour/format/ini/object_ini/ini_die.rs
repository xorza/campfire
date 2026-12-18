use crate::zero_hour::format::ini::object_ini::ini_create_die::IniCreateDie;
use crate::zero_hour::format::ini::object_ini::ini_death::IniDeath;
use crate::zero_hour::format::ini::object_ini::ini_die_mux::IniDieMux;
use crate::zero_hour::format::ini::object_ini::ini_instant_death::IniInstantDeath;

/// A die module of an object's whose look plays as its death starts: an `FXListDie`, an
/// `InstantDeathBehavior` or a `CreateObjectDie` (02-engine-core.md, A death plays by its kind).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum IniDie<'a> {
    Effect(&'a IniDeath),
    Instant(&'a IniInstantDeath),
    Create(&'a IniCreateDie),
}

/// Why an object's look leaves a die module: it tests a level other than every one, which no
/// retail module does; it requires a status no tag says, which no unit holds; or it is an
/// `InstantDeathBehavior` that takes a death an earlier one takes, which the game plays not, as
/// `onDie` marks its object's AI dead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DieLeft {
    Level,
    Status,
    Overlap,
}

impl<'a> IniDie<'a> {
    /// Its die test.
    pub(crate) const fn mux(self) -> &'a IniDieMux {
        match self {
            Self::Effect(death) => &death.mux,
            Self::Instant(death) => &death.mux,
            Self::Create(die) => &die.mux,
        }
    }
}
