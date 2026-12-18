use std::num::NonZeroU32;

use campfire_math::Num;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::hud_file::tag_icon::TagIcon;

/// What shows over a unit as its level rises (02-engine-core.md, A level's rise shows over its
/// unit): its icon, in a loop, standing at its unit's place as the rise starts and rising `rise`
/// a second, for `show_ms`, its alpha falling linearly to none over its last `fade_ms`, each of
/// its frames drawn `scale` pixels of the screen for each of its own, as Zero Hour's
/// `createVeterancyLevelFX` adds its world animation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PromotionMark {
    icon: TagIcon,
    show_ms: NonZeroU32,
    fade_ms: u32,
    rise: Num,
    scale: Num,
}

/// `PromotionMark` as a file writes it, before its check.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PromotionMarkFields {
    icon: TagIcon,
    show_ms: NonZeroU32,
    fade_ms: u32,
    rise: Num,
    scale: Num,
}

impl PromotionMark {
    /// The mark of `icon`, shown for `show_ms`, fading over its last `fade_ms`, rising `rise` a
    /// second, drawn at `scale`; none for a fade longer than its show or a scale of no size.
    pub fn new(
        icon: TagIcon,
        show_ms: NonZeroU32,
        fade_ms: u32,
        rise: Num,
        scale: Num,
    ) -> Option<Self> {
        let holds = fade_ms <= show_ms.get() && scale > Num::ZERO;
        holds.then_some(Self {
            icon,
            show_ms,
            fade_ms,
            rise,
            scale,
        })
    }

    pub const fn icon(&self) -> &TagIcon {
        &self.icon
    }

    pub const fn show_ms(&self) -> NonZeroU32 {
        self.show_ms
    }

    pub const fn fade_ms(&self) -> u32 {
        self.fade_ms
    }

    pub const fn rise(&self) -> Num {
        self.rise
    }

    pub const fn scale(&self) -> Num {
        self.scale
    }
}

/// A package's file is untrusted, so a mark `new` refuses fails to read.
impl<'de> Deserialize<'de> for PromotionMark {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let PromotionMarkFields {
            icon,
            show_ms,
            fade_ms,
            rise,
            scale,
        } = PromotionMarkFields::deserialize(deserializer)?;
        Self::new(icon, show_ms, fade_ms, rise, scale).ok_or_else(|| {
            D::Error::custom("a promotion's mark fades within its show and has a size")
        })
    }
}
