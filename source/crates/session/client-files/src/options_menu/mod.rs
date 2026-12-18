use campfire_common::DeclaredName;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::error::OptionsMenuError;
use crate::player_setting::PlayerSetting;

/// The shell's options menu: its layout, the sliders of the player's settings, and its buttons
/// that accept the sliders' settings, go back to the main menu leaving them as they were, and set
/// each slider to the mode's own (02-engine-core.md, The options menu sets the player's settings).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(transparent)]
pub struct OptionsMenu {
    fields: OptionsMenuFields,
}

/// What an options menu is made of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionsMenuFields {
    pub layout: DeclaredName,
    pub accept: DeclaredName,
    pub back: DeclaredName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defaults: Option<DeclaredName>,
    pub sliders: Vec<SettingSlider>,
}

/// A slider of a setting: its window, its setting, and its value at the mode's own, a share of 1
/// (02-engine-core.md, A setting is a share of the mode's own).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingSlider {
    pub window: DeclaredName,
    pub setting: PlayerSetting,
    pub own: f32,
}

impl OptionsMenu {
    /// The options menu of `fields`; an error for a slider whose own value is not a number above
    /// 0, for a setting of two sliders, and for a window bound twice.
    pub fn new(fields: OptionsMenuFields) -> Result<Self, OptionsMenuError> {
        for (at, slider) in fields.sliders.iter().enumerate() {
            if !(slider.own.is_finite() && slider.own > 0.0) {
                return Err(OptionsMenuError::Own(slider.window.clone()));
            }
            if fields.sliders[..at]
                .iter()
                .any(|before| before.setting == slider.setting)
            {
                return Err(OptionsMenuError::SettingTwice(slider.setting));
            }
        }
        let windows: Vec<&DeclaredName> = [&fields.accept, &fields.back]
            .into_iter()
            .chain(&fields.defaults)
            .chain(fields.sliders.iter().map(|slider| &slider.window))
            .collect();
        for (at, window) in windows.iter().enumerate() {
            if windows[..at].contains(window) {
                return Err(OptionsMenuError::WindowTwice((*window).clone()));
            }
        }
        Ok(Self { fields })
    }

    pub const fn fields(&self) -> &OptionsMenuFields {
        &self.fields
    }
}

/// A package's file is untrusted, so a menu `new` refuses fails to read.
impl<'de> Deserialize<'de> for OptionsMenu {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let fields = OptionsMenuFields::deserialize(deserializer)?;
        Self::new(fields).map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests;
