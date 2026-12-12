use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `SpecialAbilityUpdate`, as its lines write it: the power it runs,
/// `SpecialPowerTemplate`; how near its unit walks to its target before it starts,
/// `StartAbilityRange`, of no bound by default (`SPECIAL_ABILITY_HUGE_DISTANCE`); and the
/// milliseconds it unpacks, `UnpackTime`, prepares, `PreparationTime`, prepares again while it
/// persists, `PersistentPrepTime`, and packs, `PackTime`, each 0 by default
/// (`SpecialAbilityUpdate::update`); and the milliseconds its effect lasts, `EffectDuration`, 0
/// by default, and its amount, `EffectValue`, 1 by default (`triggerAbilityEffect`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniSpecialAbility {
    pub(crate) power: Option<String>,
    pub(crate) start_range: f32,
    pub(crate) unpack_ms: i32,
    pub(crate) prep_ms: i32,
    pub(crate) persistent_ms: i32,
    pub(crate) pack_ms: i32,
    pub(crate) effect_ms: i32,
    pub(crate) effect_value: i32,
}

impl IniSpecialAbility {
    /// The range of an ability that names none, `SPECIAL_ABILITY_HUGE_DISTANCE`.
    pub(crate) const NO_RANGE: f32 = 10_000_000.0;

    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "specialpowertemplate" => self.power = at.named()?.map(str::to_owned),
            "startabilityrange" => self.start_range = at.real()?,
            "unpacktime" => self.unpack_ms = at.int()?,
            "preparationtime" => self.prep_ms = at.int()?,
            "persistentpreptime" => self.persistent_ms = at.int()?,
            "packtime" => self.pack_ms = at.int()?,
            "effectduration" => self.effect_ms = at.int()?,
            "effectvalue" => self.effect_value = at.int()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}

impl Default for IniSpecialAbility {
    fn default() -> Self {
        Self {
            power: None,
            start_range: Self::NO_RANGE,
            unpack_ms: 0,
            prep_ms: 0,
            persistent_ms: 0,
            pack_ms: 0,
            effect_ms: 0,
            effect_value: 1,
        }
    }
}
