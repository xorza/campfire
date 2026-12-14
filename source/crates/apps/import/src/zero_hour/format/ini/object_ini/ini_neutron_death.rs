use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// What a `NeutronMissileSlowDeathBehavior` adds to a slow death, as
/// `NeutronMissileSlowDeathBehaviorModuleData` reads it: its blasts, `Blast1` to `Blast9` by
/// their places, each disabled and of nothing by default (`NeutronMissileSlowDeathBehavior::update`),
/// and the effect list it plays as it begins, its `FXList`, none by default.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniNeutronDeath {
    pub(crate) blasts: [IniBlast; 9],
    pub(crate) effect: Option<String>,
}

/// One blast: whether it goes off, `Enabled`; the milliseconds from its object's death it waits,
/// `Delay`, a real time the game keeps in frames; what it reaches, `InnerRadius` and
/// `OuterRadius`; and what it deals within its inner radius, `MaxDamage`, falling to 0 at its
/// outer, at least `MinDamage` (`NeutronMissileSlowDeathBehavior::doBlast`). Its scorch, its
/// topple and its push are the client's or lost.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniBlast {
    pub(crate) enabled: bool,
    pub(crate) delay_ms: f32,
    pub(crate) inner: f32,
    pub(crate) outer: f32,
    pub(crate) max_damage: f32,
    pub(crate) min_damage: f32,
}

impl IniNeutronDeath {
    /// Every blast disabled and of nothing, and no effect, as the game makes its module.
    pub(crate) const NONE: Self = Self {
        blasts: [IniBlast {
            enabled: false,
            delay_ms: 0.0,
            inner: 0.0,
            outer: 0.0,
            max_damage: 0.0,
            min_damage: 0.0,
        }; 9],
        effect: None,
    };

    /// Takes the module's line of `word`, if it is its effect or one of a blast's fields; whether
    /// it was.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        if word == "fxlist" {
            self.effect = at.named()?.map(str::to_owned);
            return Ok(true);
        }
        let Some(rest) = word.strip_prefix("blast") else {
            return Ok(false);
        };
        let mut chars = rest.chars();
        let Some(place) = chars.next().and_then(|digit| digit.to_digit(10)) else {
            return Ok(false);
        };
        let Some(blast) = (place.checked_sub(1))
            .and_then(|index| usize::try_from(index).ok())
            .and_then(|index| self.blasts.get_mut(index))
        else {
            return Ok(false);
        };
        match chars.as_str() {
            "enabled" => blast.enabled = at.yes()?,
            "delay" => blast.delay_ms = at.real()?,
            "innerradius" => blast.inner = at.real()?,
            "outerradius" => blast.outer = at.real()?,
            "maxdamage" => blast.max_damage = at.real()?,
            "mindamage" => blast.min_damage = at.real()?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The blasts that go off and deal damage, with their places from 1.
    pub(crate) fn damaging(&self) -> impl Iterator<Item = (usize, &IniBlast)> {
        let places = self
            .blasts
            .iter()
            .enumerate()
            .map(|(index, blast)| (index + 1, blast));
        places.filter(|(_, blast)| {
            blast.enabled
                && blast.outer != 0.0
                && (blast.max_damage != 0.0 || blast.min_damage != 0.0)
        })
    }
}
