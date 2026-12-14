use crate::zero_hour::format::ini::ini_text::FlagSet;

/// A weapon's `RadiusDamageAffects`, of `TheWeaponAffectsMaskNames`: whom its radius damages, by
/// their relation to its unit, its unit itself, `SELF`, and whether it kills its own unit, spares
/// the units of its unit's own template, or spares the airborne; `ALLIES ENEMIES NEUTRALS` by
/// default. An EMP's `DoesNotAffect` reads the same names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RadiusAffects {
    pub(crate) source: bool,
    pub(crate) allies: bool,
    pub(crate) enemies: bool,
    pub(crate) neutrals: bool,
    pub(crate) suicide: bool,
    pub(crate) not_similar: bool,
    pub(crate) not_airborne: bool,
}

impl RadiusAffects {
    /// `DEFAULT_AFFECTS_MASK`.
    pub(crate) const DEFAULT: Self = Self {
        allies: true,
        enemies: true,
        neutrals: true,
        ..Self::NONE
    };

    pub(crate) const NONE: Self = Self {
        source: false,
        allies: false,
        enemies: false,
        neutrals: false,
        suicide: false,
        not_similar: false,
        not_airborne: false,
    };
}

impl FlagSet for RadiusAffects {
    fn clear(&mut self) {
        *self = Self::NONE;
    }

    /// One of the game's names; another is refused, as `BitFlags::parse` refuses it.
    fn set(&mut self, name: &str, on: bool) -> bool {
        let flag = match name.to_ascii_lowercase().as_str() {
            "self" => &mut self.source,
            "allies" => &mut self.allies,
            "enemies" => &mut self.enemies,
            "neutrals" => &mut self.neutrals,
            "suicide" => &mut self.suicide,
            "not_similar" => &mut self.not_similar,
            "not_airborne" => &mut self.not_airborne,
            _ => return false,
        };
        *flag = on;
        true
    }
}
