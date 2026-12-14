use crate::zero_hour::format::ini::death_type::{DeathType, DeathTypes};
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::ini_fall::{FallKind, IniFall};
use crate::zero_hour::format::ini::object_ini::ini_neutron_death::IniNeutronDeath;
use crate::zero_hour::format::ini::object_ini::module_class::DeathClass;

/// An object's `SlowDeathBehavior`, the jet's, the helicopter's and the neutron missile's that
/// extend it, or `FXListDie`, as its module data and its `DieMuxData` read it: the time its
/// object stays dead before it is destroyed, its `DestructionDelay` in milliseconds; its weight
/// among the slow deaths a death may take, its `ProbabilityModifier`; the effect list an
/// `FXListDie` plays, its `DeathFX`, empty for none, and none for a slow death; a slow death's
/// phases, and its sink, `SinkDelay` and the most `SinkDelayVariance` adds to it in milliseconds
/// and `SinkRate` in world units a second; an aircraft's fall; a neutron missile's blasts and
/// effect; and, each as its last line says, the deaths it takes, its `DeathTypes`, whether its
/// `VeterancyLevels` hold `REGULAR`, and whether its `RequiredStatus` names a status.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniDeath {
    pub(crate) delay_ms: f32,
    pub(crate) weight: i32,
    pub(crate) effect: Option<String>,
    pub(crate) phases: [DeathPhase; 3],
    pub(crate) sink_delay_ms: f32,
    pub(crate) sink_variance_ms: f32,
    pub(crate) sink_rate: f32,
    pub(crate) fall: Option<IniFall>,
    pub(crate) neutron: Option<IniNeutronDeath>,
    pub(crate) deaths: DeathTypes,
    regular: bool,
    requires: bool,
}

/// What a slow death's phase, `INITIAL`, `MIDPOINT` or `FINAL` by its place, names, of which
/// `doPhaseStuff` plays one of each kind drawn at random: its FX lists, its object creation
/// lists and its weapons, each in the order given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeathPhase {
    pub(crate) effects: Vec<String>,
    pub(crate) objects: Vec<String>,
    pub(crate) weapons: Vec<String>,
}

impl DeathPhase {
    /// A phase that names nothing.
    pub(crate) const NONE: Self = Self {
        effects: Vec::new(),
        objects: Vec::new(),
        weapons: Vec::new(),
    };
}

impl IniDeath {
    /// The levels a `VeterancyLevels` line names, `TheVeterancyNames`.
    const VETERANCY_LEVELS: [&str; 4] = ["regular", "veteran", "elite", "heroic"];

    /// The module a `Behavior` line of the class `class` opens, as the game makes it: no delay, a
    /// weight of 10, no phase and no sink, every death, level and status; an aircraft's with its
    /// fall, a neutron missile's with its blasts and effect, and an `FXListDie` with its effect,
    /// none named yet.
    pub(crate) fn new(class: DeathClass) -> Self {
        let fall = match class {
            DeathClass::JetSlowDeath => Some(IniFall::new(FallKind::Jet)),
            DeathClass::HelicopterSlowDeath => Some(IniFall::new(FallKind::Helicopter)),
            DeathClass::SlowDeath | DeathClass::NeutronSlowDeath | DeathClass::FxListDie => None,
        };
        let neutron = (class == DeathClass::NeutronSlowDeath).then_some(IniNeutronDeath::NONE);
        let effect = (class == DeathClass::FxListDie).then(String::new);
        Self {
            delay_ms: 0.0,
            weight: 10,
            effect,
            phases: [DeathPhase::NONE, DeathPhase::NONE, DeathPhase::NONE],
            sink_delay_ms: 0.0,
            sink_variance_ms: 0.0,
            sink_rate: 0.0,
            fall,
            neutron,
            deaths: DeathTypes::ALL,
            regular: true,
            requires: false,
        }
    }

    /// Whether it applies to a normal death of an object of the first veterancy that holds no
    /// status, as `DieMuxData::isDieApplicable` tests it.
    pub(crate) const fn applies(&self) -> bool {
        self.applies_to(DeathType::Normal)
    }

    /// Whether it applies to a death by toppling of an object of the first veterancy that holds
    /// no status, as `ToppleUpdate` kills its object by `DEATH_TOPPLED`.
    pub(crate) const fn applies_toppled(&self) -> bool {
        self.applies_to(DeathType::Toppled)
    }

    /// Whether it applies to a death of `death` of an object of the first veterancy that holds no
    /// status.
    const fn applies_to(&self, death: DeathType) -> bool {
        self.deaths.contains(death) && self.applies_unconditioned()
    }

    /// Whether it applies to each death of an object of the first veterancy that holds no status:
    /// a death of its types alone.
    pub(crate) const fn applies_unconditioned(&self) -> bool {
        self.regular && !self.requires
    }

    /// Takes the module's line of `word`, as `SlowDeathBehaviorModuleData` and `DieMuxData`
    /// read it; a death type or a level of no name the game lists fails the read.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<(), IniError> {
        if let Some(fall) = &mut self.fall
            && fall.field(word, at)?
        {
            return Ok(());
        }
        if let Some(neutron) = &mut self.neutron
            && neutron.field(word, at)?
        {
            return Ok(());
        }
        match word {
            "sinkdelay" => self.sink_delay_ms = at.real()?,
            "sinkdelayvariance" => self.sink_variance_ms = at.real()?,
            "sinkrate" => self.sink_rate = at.real()?,
            "destructiondelay" => self.delay_ms = at.real()?,
            "probabilitymodifier" => self.weight = at.int()?,
            "deathfx" => {
                if let Some(effect) = &mut self.effect {
                    at.value()?.clone_into(effect);
                }
            }
            "fx" | "ocl" | "weapon" if self.effect.is_none() => {
                let phase: usize = at.listed(&[("INITIAL", 0), ("MIDPOINT", 1), ("FINAL", 2)])?;
                let named = at.tokens.get(2).copied();
                let named = named.ok_or(IniError::NoValue { line: at.number })?;
                let phase = &mut self.phases[phase];
                match word {
                    "fx" => phase.effects.push(named.to_owned()),
                    "ocl" => phase.objects.push(named.to_owned()),
                    _ => phase.weapons.push(named.to_owned()),
                }
            }
            "deathtypes" => self.deaths = DeathTypes::read(at)?,
            "veterancylevels" => {
                self.regular = at.flags_from_all(&Self::VETERANCY_LEVELS)? & 1 != 0;
            }
            "requiredstatus" => {
                let named = at.tokens[1..].iter();
                self.requires = named
                    .clone()
                    .any(|status| !status.eq_ignore_ascii_case("none"));
            }
            _ => {}
        }
        Ok(())
    }
}
