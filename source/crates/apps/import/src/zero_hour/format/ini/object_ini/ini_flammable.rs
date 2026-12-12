use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `FlammableUpdate`, as its lines write it: the flame damage that ignites it,
/// `FlameDamageLimit`, and the time with none after which that limit is whole again,
/// `FlameDamageExpiration`; how long it burns, `AflameDuration`; the damage it takes as it burns,
/// `AflameDamageAmount`, each `AflameDamageDelay`; and when it is burned, `BurnedDelay`, none for
/// never; each time in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniFlammable {
    pub(crate) limit: f32,
    pub(crate) window_ms: f32,
    pub(crate) duration_ms: f32,
    pub(crate) damage: i32,
    pub(crate) damage_ms: f32,
    pub(crate) burned_ms: f32,
}

impl IniFlammable {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "flamedamagelimit" => self.limit = at.real()?,
            "flamedamageexpiration" => self.window_ms = at.real()?,
            "aflameduration" => self.duration_ms = at.real()?,
            "aflamedamageamount" => self.damage = at.int()?,
            "aflamedamagedelay" => self.damage_ms = at.real()?,
            "burneddelay" => self.burned_ms = at.real()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}

/// `FlammableUpdateModuleData`'s: a limit of 20 that is whole again after 2 s, and no burning.
impl Default for IniFlammable {
    fn default() -> Self {
        Self {
            limit: 20.0,
            window_ms: 2000.0,
            duration_ms: 0.0,
            damage: 0,
            damage_ms: 0.0,
            burned_ms: 0.0,
        }
    }
}
