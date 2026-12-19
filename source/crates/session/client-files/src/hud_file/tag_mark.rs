use std::num::NonZeroU32;

use campfire_common::DeclaredName;
use campfire_math::Num;
use serde::{Deserialize, Serialize};

use crate::hud_file::tag_icon::TagIcon;

/// What marks a unit that holds the tag `tag` (02-engine-core.md, A tag marks its unit): the color
/// `tint` adds to its models' light, faded in as the unit gains the tag and out as it loses it,
/// each over `fade_ms`, or, with `blink_ms`, coming whole as the unit gains the tag and each so
/// many milliseconds it holds it, and fading out over `fade_ms` each time; whether it stills the clips of its draws that keep no animation of their
/// own, as Zero Hour's `Drawable` tints a disabled object and pauses its animations; and the icon
/// it shows over the unit's bars, if any.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TagMark {
    pub tag: DeclaredName,
    pub tint: MarkTint,
    pub fade_ms: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blink_ms: Option<NonZeroU32>,
    #[serde(default)]
    pub stills: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<TagIcon>,
}

/// What a mark adds to its unit's light: a color of red, green and blue, below 0 to darken, or the
/// color its unit wears.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkTint {
    Color([Num; 3]),
    Worn,
}
