use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::{FlagList, FlagSet, IniLine};

/// An object's `StealthUpdate`, as its lines write it: the milliseconds no forbidden condition
/// may hold before it stealths, `StealthDelay`, 0 when absent, as the game's default of
/// `UINT_MAX` frames wraps the frame it adds to round to the frame before; the conditions that
/// forbid it, `StealthForbiddenConditions`; the speed a second past which it moves,
/// `MoveThresholdSpeed`; whether it stealths from its start, `InnateStealth`, or once an upgrade
/// lets it; whether it disguises its object, `DisguisesAsTeam`, and how near its target its
/// disguise ends, `RevealDistanceFromTarget`, 0 for never; whether its rider's rules it,
/// `UseRiderStealth`; and the fields the import does not convert: a test of its status,
/// `RequiredStatus` or `ForbiddenStatus`, and a grant of a special power's,
/// `GrantedBySpecialPower`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniStealth {
    pub(crate) delay_ms: f32,
    pub(crate) forbidden: StealthLevels,
    pub(crate) move_threshold: f32,
    pub(crate) innate: bool,
    pub(crate) disguises: bool,
    pub(crate) reveal_distance: f32,
    pub(crate) rider_stealth: bool,
    pub(crate) tests_status: bool,
    pub(crate) granted: bool,
}

/// The conditions a `StealthForbiddenConditions` names, of `TheStealthLevelNames`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct StealthLevels(u16);

/// A condition of `TheStealthLevelNames`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StealthLevel {
    Attacking,
    Moving,
    UsingAbility,
    FiringPrimary,
    FiringSecondary,
    FiringTertiary,
    NoBlackMarket,
    TakingDamage,
    RidersAttacking,
}

impl IniStealth {
    /// Reads a line of the module: whether it is one of its fields; `NotListed` for a condition
    /// the game does not name.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "stealthdelay" => self.delay_ms = at.real()?,
            "stealthforbiddenconditions" => at.set_flags(&mut self.forbidden)?,
            "movethresholdspeed" => self.move_threshold = at.real()?,
            "innatestealth" => self.innate = at.yes()?,
            "disguisesasteam" => self.disguises = at.yes()?,
            "revealdistancefromtarget" => self.reveal_distance = at.real()?,
            "useriderstealth" => self.rider_stealth = at.yes()?,
            "requiredstatus" | "forbiddenstatus" => {
                self.tests_status |= !matches!(at.flags()?, FlagList::Clear);
            }
            "grantedbyspecialpower" => self.granted = at.yes()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}

/// `StealthUpdateModuleData`'s: no condition, no threshold, and innate.
impl Default for IniStealth {
    fn default() -> Self {
        Self {
            delay_ms: 0.0,
            forbidden: StealthLevels::default(),
            move_threshold: 0.0,
            innate: true,
            disguises: false,
            reveal_distance: 0.0,
            rider_stealth: false,
            tests_status: false,
            granted: false,
        }
    }
}

impl StealthLevels {
    /// Whether it holds `level`.
    pub(crate) const fn holds(self, level: StealthLevel) -> bool {
        self.0 & Self::bit(level) != 0
    }

    /// Each condition it holds, in the game's order.
    pub(crate) fn iter(self) -> impl Iterator<Item = StealthLevel> {
        StealthLevel::ALL
            .into_iter()
            .filter(move |&level| self.holds(level))
    }

    const fn bit(level: StealthLevel) -> u16 {
        1 << level as u16
    }
}

impl FlagSet for StealthLevels {
    fn clear(&mut self) {
        *self = Self::default();
    }

    fn set(&mut self, name: &str, on: bool) -> bool {
        let Some(level) = StealthLevel::named(name) else {
            return false;
        };
        if on {
            self.0 |= Self::bit(level);
        } else {
            self.0 &= !Self::bit(level);
        }
        true
    }
}

impl<const N: usize> From<[StealthLevel; N]> for StealthLevels {
    fn from(levels: [StealthLevel; N]) -> Self {
        Self(
            levels
                .into_iter()
                .fold(0, |bits, level| bits | Self::bit(level)),
        )
    }
}

impl StealthLevel {
    /// Every condition, in the game's order.
    pub(crate) const ALL: [Self; 9] = [
        Self::Attacking,
        Self::Moving,
        Self::UsingAbility,
        Self::FiringPrimary,
        Self::FiringSecondary,
        Self::FiringTertiary,
        Self::NoBlackMarket,
        Self::TakingDamage,
        Self::RidersAttacking,
    ];

    /// The condition of `name`, in either case, as `TheStealthLevelNames` names it.
    fn named(name: &str) -> Option<Self> {
        const NAMES: [&str; 9] = [
            "ATTACKING",
            "MOVING",
            "USING_ABILITY",
            "FIRING_PRIMARY",
            "FIRING_SECONDARY",
            "FIRING_TERTIARY",
            "NO_BLACK_MARKET",
            "TAKING_DAMAGE",
            "RIDERS_ATTACKING",
        ];
        let at = NAMES
            .iter()
            .position(|held| held.eq_ignore_ascii_case(name))?;
        Some(Self::ALL[at])
    }
}
