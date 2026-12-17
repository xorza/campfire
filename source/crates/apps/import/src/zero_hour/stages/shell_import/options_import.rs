use campfire_client_files::{
    LayoutFile, OptionsMenu, OptionsMenuFields, PlayerSetting, SettingSlider, WindowKind,
};
use campfire_common::DeclaredName;

use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::ini::audio_ini::AudioSettings;
use crate::zero_hour::format::ini::game_data_ini::GameDataIni;
use crate::zero_hour::format::wnd::wnd_file::WndKind;
use crate::zero_hour::rules::shell_layouts::ShellLayouts;
use crate::zero_hour::stages::layout_import::{self, LayoutImport};

/// What sets the mode's own of each setting the options menu sets: the default volumes of
/// `AudioSettings.ini` and the default scroll factor of `GameData.ini`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct OptionsSources<'a> {
    pub(crate) audio: &'a AudioSettings,
    pub(crate) game_data: &'a GameDataIni,
}

/// The options menu and its layout (09-zero-hour.md, Zero Hour's options are its own).
#[derive(Debug)]
pub(super) struct OptionsImport {
    pub(super) name: DeclaredName,
    pub(super) layout: LayoutFile,
    pub(super) menu: OptionsMenu,
}

/// The sliders of the settings the engine holds, each its window's own name: the sounds', which
/// `OptionsMenu.cpp` sets for the flat and the positional sounds alike, the voices', which sets
/// the speech, the music's and the scroll's.
const SLIDERS: [(&str, PlayerSetting); 4] = [
    ("SliderSFXVolume", PlayerSetting::Sounds),
    ("SliderVoiceVolume", PlayerSetting::Speech),
    ("SliderMusicVolume", PlayerSetting::Music),
    ("SliderScrollSpeed", PlayerSetting::Scroll),
];

impl OptionsImport {
    /// The options menu of `layouts`, each slider's own value its setting's of `sources` as the
    /// original's slider shows it, a hundredth a step; every other widget disabled, and a slider
    /// the layout's import drops, or of a setting whose own is none, which no share scales,
    /// bound to nothing.
    pub(super) fn convert<F: Fn(&str) -> Option<ArchivePath>>(
        layouts: &ShellLayouts,
        sources: OptionsSources<'_>,
        import: &mut LayoutImport<'_, F>,
    ) -> Result<Self, ZeroHourError> {
        let mut options = layouts.options.clone();
        let mut named = |own: &str| -> Result<DeclaredName, ZeroHourError> {
            options.own_window(own)?;
            Ok(layout_import::window_name(own).expect("an options window is named"))
        };
        let [accept, back, defaults] = [
            named("ButtonAccept")?,
            named("ButtonBack")?,
            named("ButtonDefaults")?,
        ];
        let bound: Vec<(&str, PlayerSetting, f32)> = (SLIDERS.iter())
            .map(|&(own, setting)| (own, setting, Self::own(sources, setting)))
            .filter(|&(_, _, own)| own > 0.0)
            .collect();
        for window in &mut options.file.windows {
            let own = window.name.rsplit_once(':').map(|(_, own)| own);
            let binds = own.is_some_and(|own| {
                (bound.iter()).any(|(slider, ..)| slider.eq_ignore_ascii_case(own))
            });
            let widget = !matches!(
                window.kind,
                WndKind::User | WndKind::PushButton | WndKind::StaticText
            );
            if widget && !binds {
                window.status.enabled = false;
            }
        }
        let layout = import.layout(&options)?;
        let sliders = (bound.into_iter())
            .filter_map(|(own, setting, value)| {
                let window = layout_import::window_name(own).expect("a slider is named");
                let place = layout.place_of(window.as_str())?;
                let converted = matches!(layout.windows()[place].kind, WindowKind::Slider(_));
                converted.then_some(SettingSlider {
                    window,
                    setting,
                    own: value,
                })
            })
            .collect();
        let name = DeclaredName::new("options_menu").expect("a layout's name is a name");
        let menu = OptionsMenu::new(OptionsMenuFields {
            layout: name.clone(),
            accept,
            back,
            defaults: Some(defaults),
            sliders,
        })?;
        Ok(Self { name, layout, menu })
    }

    /// The slider's value of the mode's own `setting`, as `OptionsMenu.cpp` sets it: a hundred
    /// times its default, the sounds' the louder of the flat and the positional ones', whole.
    fn own(sources: OptionsSources<'_>, setting: PlayerSetting) -> f32 {
        let audio = sources.audio;
        let default = match setting {
            PlayerSetting::Sounds => audio.sound_volume.max(audio.sound_3d_volume),
            PlayerSetting::Speech => audio.speech_volume,
            PlayerSetting::Music => audio.music_volume,
            PlayerSetting::Scroll => sources.game_data.default_scroll,
        };
        (default * 100.0).round()
    }
}
