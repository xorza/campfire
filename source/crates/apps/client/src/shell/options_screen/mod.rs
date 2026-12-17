use std::path::PathBuf;

use bevy::app::{App, Plugin, Startup, Update};
use bevy::asset::AssetServer;
use bevy::camera::visibility::Visibility;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Added, Has, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::resource_changed;
use bevy::ecs::system::{Commands, Query, Res, ResMut, Single, SystemParam};
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerButton;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::{SliderRange, SliderValue};
use campfire_client_files::SettingsFile;
use campfire_common::ErrorReport;
use tracing::error;

use crate::player_settings;
use crate::shell::ShellMode;
use crate::shell::options_binding::{OptionsBinding, OptionsButton};
use crate::shell::shell_screen::ShellScreen;
use crate::window_layouts::drawn_layout::DrawnLayout;

/// The shell's options menu, of a mode whose shell file gives one: a slider of each of the
/// player's settings, which shows the settings as the menu opens, and its accept, which writes
/// what the sliders set into the data directory (02-engine-core.md, The options menu sets the
/// player's settings; 02-engine-core.md, The player's settings are a file).
#[derive(Debug)]
pub(crate) struct OptionsScreenPlugin;

/// The player's settings as the shell holds them, read as it opens, and the data directory it
/// writes them into.
#[derive(Resource, Debug)]
pub(crate) struct ShellSettings {
    pub(crate) file: SettingsFile,
    pub(crate) data: PathBuf,
}

/// The options menu's root.
#[derive(Component, Debug)]
struct OptionsRoot;

/// The sliders of the options menu, each its window's value and range, which its binding reads
/// and sets.
#[derive(SystemParam)]
struct OptionsSliders<'w, 's> {
    binding: Res<'w, OptionsBinding>,
    layout: Single<'w, 's, &'static DrawnLayout, With<OptionsRoot>>,
    values: Query<'w, 's, (&'static SliderValue, &'static SliderRange)>,
    commands: Commands<'w, 's>,
}

impl Plugin for OptionsScreenPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, Self::open);
        app.add_systems(
            Update,
            (
                Self::bind,
                Self::show.run_if(resource_changed::<ShellScreen>),
            )
                .chain(),
        );
        app.add_observer(Self::click);
    }
}

impl OptionsScreenPlugin {
    /// Spawns the options menu, hidden until the main menu opens it.
    fn open(
        binding: Res<'_, OptionsBinding>,
        mode: Res<'_, ShellMode>,
        assets: Res<'_, AssetServer>,
        mut commands: Commands<'_, '_>,
    ) {
        let sources = mode.layout_sources(&assets);
        let root = DrawnLayout::spawn(&mut commands, &binding.layout, sources);
        commands
            .entity(root)
            .insert((OptionsRoot, Visibility::Hidden));
    }

    /// Gives each button of the menu what it does as its layout spawns.
    fn bind(
        layouts: Query<'_, '_, &DrawnLayout, (Added<DrawnLayout>, With<OptionsRoot>)>,
        binding: Res<'_, OptionsBinding>,
        mut commands: Commands<'_, '_>,
    ) {
        for layout in &layouts {
            for bound in &binding.buttons {
                (commands.entity(layout.window(bound.window))).insert(bound.button);
            }
        }
    }

    /// Shows the menu while the shell shows it, each slider at the setting it sets as it opens.
    fn show(
        screen: Res<'_, ShellScreen>,
        settings: Res<'_, ShellSettings>,
        mut visibility: Single<'_, '_, &mut Visibility, With<OptionsRoot>>,
        mut sliders: OptionsSliders<'_, '_>,
    ) {
        let shows = *screen == ShellScreen::Options;
        visibility.set_if_neq(if shows {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if shows {
            sliders.set(&settings.file);
        }
    }

    /// Does what a clicked button of the menu does: its accept takes and writes the sliders'
    /// settings, its back leaves them as they were, each closing the menu, and its defaults sets
    /// each slider to the mode's own; a disabled button does nothing.
    fn click(
        click: On<'_, '_, PointerClick>,
        buttons: Query<'_, '_, (&OptionsButton, Has<InteractionDisabled>)>,
        mut sliders: OptionsSliders<'_, '_>,
        mut settings: ResMut<'_, ShellSettings>,
        mut screen: ResMut<'_, ShellScreen>,
    ) {
        if click.button != PointerButton::Primary {
            return;
        }
        let Ok((&button, false)) = buttons.get(click.entity) else {
            return;
        };
        match button {
            OptionsButton::Accept => {
                sliders.take(&mut settings.file);
                if let Err(failure) = player_settings::write(&settings.data, &settings.file) {
                    let report = ErrorReport::of(&failure);
                    error!(error = %report, "the options menu does not write the player's settings");
                }
                *screen = ShellScreen::MainMenu;
            }
            OptionsButton::Back => *screen = ShellScreen::MainMenu,
            OptionsButton::Defaults => sliders.set(&SettingsFile::default()),
        }
    }
}

impl OptionsSliders<'_, '_> {
    /// Sets each slider to its setting's value in `settings`, within its range.
    fn set(&mut self, settings: &SettingsFile) {
        for bound in &self.binding.sliders {
            let window = self.layout.window(bound.window);
            let (shown, range) = (self.values.get(window)).expect("a bound slider is a slider");
            let value = range.clamp(bound.value(settings));
            if shown.0 != value {
                self.commands.entity(window).insert(SliderValue(value));
            }
        }
    }

    /// Takes each slider's setting into `settings`.
    fn take(&self, settings: &mut SettingsFile) {
        for bound in &self.binding.sliders {
            let window = self.layout.window(bound.window);
            let (value, _) = (self.values.get(window)).expect("a bound slider is a slider");
            bound.take(value.0, settings);
        }
    }
}

#[cfg(test)]
mod tests;
