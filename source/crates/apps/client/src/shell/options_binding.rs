use bevy::ecs::component::Component;
use bevy::ecs::resource::Resource;
use campfire_client_files::{LayoutFile, OptionsMenu, PlayerSetting, WindowKind};

use crate::error::ShellLoadError;
use crate::layout_bind_error::LayoutBindError;
use crate::player_settings::settings_file::SettingsFile;
use crate::shell::layout_places::{BoundKind, LayoutPlaces};
use crate::shell::shell_binding::ShellBinding;

/// The options menu of the mode's shell file bound to its layout: the layout, each button of no
/// action disabled, the window of each of its sliders and of its buttons, each found once, as
/// the shell opens (12-client.md, The options menu sets the player's settings).
#[derive(Resource, Debug)]
pub(crate) struct OptionsBinding {
    pub(crate) layout: LayoutFile,
    pub(crate) sliders: Vec<BoundSlider>,
    pub(crate) buttons: Vec<BoundOptionsButton>,
}

/// A slider of the options menu: its window's place in the layout, its setting, and its value
/// at the mode's own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BoundSlider {
    pub(crate) window: usize,
    pub(crate) setting: PlayerSetting,
    pub(crate) own: f32,
}

/// A button of the options menu: its window's place in the layout, and what it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BoundOptionsButton {
    pub(crate) window: usize,
    pub(crate) button: OptionsButton,
}

/// What a button of the options menu does, on its entity: take the sliders' settings, go back
/// to the main menu leaving them as they were, or set each slider to the mode's own.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OptionsButton {
    Accept,
    Back,
    Defaults,
}

impl OptionsBinding {
    /// The options menu `menu`, `layout` the layout it names; an error for a window the layout
    /// lacks or holds of another kind, and for a slider that reaches below no share or past the
    /// most a share is.
    pub(crate) fn bind(menu: &OptionsMenu, layout: &LayoutFile) -> Result<Self, ShellLoadError> {
        let fields = menu.fields();
        let places = LayoutPlaces {
            name: &fields.layout,
            layout,
        };
        let mut sliders = Vec::with_capacity(fields.sliders.len());
        for slider in &fields.sliders {
            let window = places.of(&slider.window, BoundKind::Slider)?;
            let WindowKind::Slider(range) = &layout.windows()[window].kind else {
                unreachable!("the window was found a slider");
            };
            let most = range.most as f32 / slider.own;
            if range.least < 0 || most > SettingsFile::MOST_SHARE {
                return Err(ShellLoadError::Share(slider.window.clone()));
            }
            sliders.push(BoundSlider {
                window,
                setting: slider.setting,
                own: slider.own,
            });
        }
        let named = [
            Some((&fields.accept, OptionsButton::Accept)),
            Some((&fields.back, OptionsButton::Back)),
            (fields.defaults.as_ref()).map(|window| (window, OptionsButton::Defaults)),
        ];
        let buttons = (named.into_iter().flatten())
            .map(|(window, button)| {
                Ok(BoundOptionsButton {
                    window: places.of(window, BoundKind::Button)?,
                    button,
                })
            })
            .collect::<Result<Vec<_>, LayoutBindError>>()?;
        let acts = |at| buttons.iter().any(|bound| bound.window == at);
        Ok(Self {
            layout: ShellBinding::disabled_but(layout, acts),
            sliders,
            buttons,
        })
    }
}

impl BoundSlider {
    /// Its value at its setting's share in `settings`, whole, as the slider steps.
    pub(crate) fn value(&self, settings: &SettingsFile) -> f32 {
        (settings.share(self.setting) * self.own).round()
    }

    /// Sets its setting's share in `settings` to its own at `value`.
    pub(crate) fn take(&self, value: f32, settings: &mut SettingsFile) {
        (settings.set(self.setting, value / self.own))
            .expect("a slider's values are shares a setting takes, as it was bound");
    }
}

#[cfg(test)]
pub(crate) mod samples {
    use std::num::NonZeroU16;

    use campfire_client_files::{
        ByState, LayoutFile, LayoutWindow, OptionsMenu, OptionsMenuFields, PanelIcon, PixelRect,
        PlayerSetting, SettingSlider, Slider, SliderBoxes, WindowKind,
    };
    use campfire_common::DeclaredName;
    use campfire_values::PackagePath;

    pub(crate) fn name(text: &str) -> DeclaredName {
        DeclaredName::new(text).unwrap()
    }

    /// The options menu's layout, 800 by 600: its root; the sliders `sounds`, from 0 to 100,
    /// `scroll`, from 10 to 145, and `gamma`, from 0 to 100; and the buttons `accept`, `back`,
    /// `defaults` and `keys`.
    pub(crate) fn layout() -> LayoutFile {
        let icon = PanelIcon {
            texture: PackagePath::parse("art/buttons.ktx2").unwrap(),
            rect: PixelRect::new(0, 0, 6, 6).unwrap(),
        };
        let window = |own: &str, kind: WindowKind| LayoutWindow {
            name: Some(name(own)),
            parent: (own != "root").then_some(0),
            rect: PixelRect::new(0, 0, 100, 20).unwrap(),
            kind,
            draws: ByState::default(),
            text: None,
            hidden: false,
            disabled: false,
            passes: false,
        };
        let slider = |own: &str, least: i32, most: i32| {
            let slider = Slider {
                least,
                most,
                thumb: [NonZeroU16::new(13).unwrap(), NonZeroU16::new(16).unwrap()],
                page_percent: 20,
                boxes: SliderBoxes {
                    filled: icon.clone(),
                    empty: icon.clone(),
                    hilite: None,
                    gap: 2,
                },
            };
            window(own, WindowKind::Slider(Box::new(slider)))
        };
        let windows = vec![
            window("root", WindowKind::Plain),
            slider("sounds", 0, 100),
            slider("scroll", 10, 145),
            slider("gamma", 0, 100),
            window("accept", WindowKind::Button),
            window("back", WindowKind::Button),
            window("defaults", WindowKind::Button),
            window("keys", WindowKind::Button),
        ];
        let size = [800, 600].map(|edge| NonZeroU16::new(edge).unwrap());
        LayoutFile::new(size, windows).unwrap()
    }

    /// The options menu of `layout`: `sounds` sets the sounds, 80 the mode's own, and `scroll`
    /// the scroll, 50 its own; `gamma` and `keys` set nothing.
    pub(crate) fn menu() -> OptionsMenu {
        let slider = |window: &str, setting, own| SettingSlider {
            window: name(window),
            setting,
            own,
        };
        OptionsMenu::new(OptionsMenuFields {
            layout: name("options_menu"),
            accept: name("accept"),
            back: name("back"),
            defaults: Some(name("defaults")),
            sliders: vec![
                slider("sounds", PlayerSetting::Sounds, 80.0),
                slider("scroll", PlayerSetting::Scroll, 50.0),
            ],
        })
        .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use campfire_client_files::{OptionsMenu, PlayerSetting, SettingSlider};

    use crate::error::ShellLoadError;
    use crate::layout_bind_error::LayoutBindError;
    use crate::player_settings::settings_file::SettingsFile;
    use crate::shell::options_binding::samples::{layout, menu, name};
    use crate::shell::options_binding::{
        BoundOptionsButton, BoundSlider, OptionsBinding, OptionsButton,
    };

    #[test]
    fn the_options_bind_their_sliders_and_buttons_and_disable_a_button_of_none() {
        let bound = OptionsBinding::bind(&menu(), &layout()).unwrap();
        let sounds = BoundSlider {
            window: 1,
            setting: PlayerSetting::Sounds,
            own: 80.0,
        };
        let scroll = BoundSlider {
            window: 2,
            setting: PlayerSetting::Scroll,
            own: 50.0,
        };
        assert_eq!(bound.sliders, [sounds, scroll]);
        let button = |window, button| BoundOptionsButton { window, button };
        assert_eq!(
            bound.buttons,
            [
                button(4, OptionsButton::Accept),
                button(5, OptionsButton::Back),
                button(6, OptionsButton::Defaults),
            ]
        );
        // `keys` alone, a button of no action, draws disabled.
        let disabled: Vec<bool> = (bound.layout.windows().iter())
            .map(|window| window.disabled)
            .collect();
        assert_eq!(
            disabled,
            [false, false, false, false, false, false, false, true]
        );
        // The mode's own: 80 and 50; half the sounds and the most scroll, 40 and 145; a share of
        // 1.234 of 80 is 98.72, the whole 99.
        let mut settings = SettingsFile::default();
        assert_eq!(
            [sounds, scroll].map(|slider| slider.value(&settings)),
            [80.0, 50.0]
        );
        sounds.take(40.0, &mut settings);
        scroll.take(145.0, &mut settings);
        assert_eq!(settings.share(PlayerSetting::Sounds), 0.5);
        assert_eq!(settings.share(PlayerSetting::Scroll), 2.9);
        assert_eq!(
            [sounds, scroll].map(|slider| slider.value(&settings)),
            [40.0, 145.0]
        );
        settings.set(PlayerSetting::Sounds, 1.234).unwrap();
        assert_eq!(sounds.value(&settings), 99.0);
    }

    #[test]
    fn the_options_refuse_a_window_of_another_kind_and_a_slider_past_the_shares() {
        let mut fields = menu().fields().clone();
        fields.accept = name("gamma");
        let refused = OptionsBinding::bind(&OptionsMenu::new(fields).unwrap(), &layout());
        assert!(matches!(
            refused,
            Err(ShellLoadError::Bind(LayoutBindError::Kind {
                kind: "button",
                ..
            }))
        ));
        // 100 of an own value of 9 is a share past 10.
        let mut fields = menu().fields().clone();
        fields.sliders.push(SettingSlider {
            window: name("gamma"),
            setting: PlayerSetting::Music,
            own: 9.0,
        });
        let refused = OptionsBinding::bind(&OptionsMenu::new(fields).unwrap(), &layout());
        assert!(matches!(refused, Err(ShellLoadError::Share(window)) if window == name("gamma")));
        let mut fields = menu().fields().clone();
        fields.sliders[0].own = 10.0;
        assert!(OptionsBinding::bind(&OptionsMenu::new(fields).unwrap(), &layout()).is_ok());
    }
}
