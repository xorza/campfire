use bevy::app::{App, Plugin, Startup, Update};
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::message::MessageWriter;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Has, With};
use bevy::ecs::schedule::common_conditions::{any_with_component, resource_added};
use bevy::ecs::schedule::{IntoScheduleConfigs, SystemCondition};
use bevy::ecs::system::{Commands, Local, Res, ResMut, Single};
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerButton;
use bevy::text::TextColor;
use bevy::ui::widget::Text;
use bevy::ui::{BackgroundColor, InteractionDisabled, Node, PositionType, UiRect, Val};
use campfire_client_files::{IdleWorkers, SelectingFile};
use campfire_common::ErrorReport;
use campfire_names::MatchNames;
use campfire_sim::StableId;
use campfire_values::UnitType;
use tracing::{error, warn};

use crate::engine_text::{EngineArg, EngineMessage, EngineText};
use crate::input_map::{Act, InputMap};
use crate::pointer::{Pointer, Shown, ShownArea};
use crate::selection::mob_leaders::MobLeaders;
use crate::selection::{Selection, SelectionSystems, SelectionVoice};
use crate::selection_keys::key_targets::{KeyTargets, StepWay, Steps};
use crate::selection_keys::own_units::OwnUnits;
use crate::selection_keys::selection_sets::{SelectionSets, UnitSet};
use crate::ui_style::{self, BACK, DIMMED, TEXT};
use crate::view::bar_homes::{BarHomes, BarSystems};
use crate::view::match_hud::MatchHud;
use crate::view::match_selecting::MatchSelecting;
use crate::view::view_systems::ViewSystems;

mod key_targets;
mod own_units;
mod selection_sets;

/// The keys that select the player's sets and step through its units, and the HUD's button of its
/// idle workers, each set as the mode's selecting file names it (12-client.md, The mode
/// names what each key takes).
#[derive(Debug)]
pub(crate) struct SelectionKeysPlugin;

/// The HUD's button of the idle workers, which shows their count.
#[derive(Component, Debug)]
struct IdleButton;

/// The control bar's window of the idle workers, which takes the button's place, disabled while
/// the player has none (12-client.md, The HUD's parts draw in the bar's windows).
#[derive(Component, Debug)]
struct IdleWindow;

/// The button's line of the count, and its color.
type IdleLine<'w, 's> =
    Single<'w, 's, (&'static mut Text, &'static mut TextColor), With<IdleButton>>;

/// The bar's window of the idle workers, and whether it is disabled.
type IdleShown<'w, 's> = Single<'w, 's, (Entity, Has<InteractionDisabled>), With<IdleWindow>>;

/// How far the button stands in from the window's top left corner, in pixels.
const BUTTON_INSET: f32 = 12.0;

impl Plugin for SelectionKeysPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SelectionSets>();
        app.add_systems(Startup, Self::spawn_button);
        app.add_systems(
            Update,
            (
                Self::resolve.run_if(resource_added::<MatchNames>),
                Self::select_sets.run_if(InputMap::on(&[
                    Act::SelectArmy,
                    Act::SelectAircraft,
                    Act::SelectMatching,
                ])),
                Self::take_one.run_if(InputMap::on(&[
                    Act::NextUnit,
                    Act::PreviousUnit,
                    Act::NextWorker,
                    Act::PreviousWorker,
                    Act::IdleWorker,
                    Act::SelectHero,
                    Act::ViewBase,
                ])),
            )
                .chain()
                .in_set(SelectionSystems),
        );
        app.add_systems(
            Update,
            (
                Self::move_in
                    .run_if(resource_added::<BarHomes>)
                    .after(BarSystems),
                Self::count_idle.run_if(
                    any_with_component::<IdleButton>.or_else(any_with_component::<IdleWindow>),
                ),
            )
                .chain()
                .after(ViewSystems),
        );
    }
}

impl SelectionKeysPlugin {
    /// Resolves the mode's selecting file against the match's tags as they come; a file that
    /// names a tag the match lacks is refused, logged, and takes no set, and each act of a chord,
    /// or the button, whose set the file leaves out is logged.
    fn resolve(
        (file, names): (Res<'_, MatchSelecting>, Res<'_, MatchNames>),
        (input, hud): (Res<'_, InputMap>, Res<'_, MatchHud>),
        mut sets: ResMut<'_, SelectionSets>,
    ) {
        *sets = SelectionSets::resolve(&file.0, names.tags()).unwrap_or_else(|problem| {
            error!(path = %SelectingFile::path(), error = %ErrorReport::of(&problem), "a client data file names what the match lacks");
            SelectionSets::default()
        });
        for act in sets.unset(&input, hud.0.idle_workers) {
            warn!(path = %SelectingFile::path(), ?act, "a key's set is not in the selecting file, so it does nothing");
        }
    }

    /// Selects the set of each key of a set that went down: the army and the aircraft with their
    /// voice, the units of the selection's types that walk with none (12-client.md,
    /// The screen first, then the map).
    fn select_sets(
        (input, keys): (Res<'_, InputMap>, Res<'_, ButtonInput<KeyCode>>),
        (pointer, units, leaders): (Pointer<'_, '_>, OwnUnits<'_, '_>, MobLeaders<'_, '_>),
        sets: Res<'_, SelectionSets>,
        (mut selection, mut voices): (ResMut<'_, Selection>, MessageWriter<'_, SelectionVoice>),
        (mut found, mut types): (Local<'_, Vec<StableId>>, Local<'_, Vec<UnitType>>),
    ) {
        // Of the units shown, those a click takes, each as it takes them: the player's own, not
        // sold, each spawn of a mob as its leader.
        let selectable = |shown: &mut Vec<StableId>| {
            shown.retain(|&unit| units.get(unit).is_some());
            for unit in shown {
                *unit = leaders.led_by(*unit).unwrap_or(*unit);
            }
        };
        for (act, set) in [
            (Act::SelectArmy, UnitSet::Army),
            (Act::SelectAircraft, UnitSet::Aircraft),
        ] {
            let Some(filter) = sets.of(set).filter(|_| input.pressed(act, &keys)) else {
                continue;
            };
            // A selection of a unit the set does not take, another player's among them, starts
            // empty, as Zero Hour's 1.03 fix clears it.
            let fresh = (selection.get().iter()).any(|&unit| {
                units
                    .get(unit)
                    .is_none_or(|unit| !filter.selects_tags(unit.tags))
            });
            let takes = |shown: Shown| filter.selects_tags(units.tags_of(shown.unit_type));
            let shown = |area, out: &mut Vec<StableId>| {
                pointer.own_shown(area, takes, out);
                selectable(out);
            };
            let chosen = selection.bypass_change_detection();
            let cleared = fresh && chosen.clear();
            if take_set(chosen, shown, &mut found) || cleared {
                selection.set_changed();
                voices.write(SelectionVoice::Select);
            }
        }
        if input.pressed(Act::SelectMatching, &keys) {
            types.clear();
            let walkers = (selection.get().iter()).filter_map(|&unit| units.get(unit));
            types.extend(walkers.filter(|unit| unit.walks).map(|unit| unit.unit_type));
            let takes = |shown: Shown| shown.walks && types.contains(&shown.unit_type);
            let shown = |area, out: &mut Vec<StableId>| {
                pointer.own_shown(area, takes, out);
                selectable(out);
            };
            let chosen = selection.bypass_change_detection();
            if !types.is_empty() && take_set(chosen, shown, &mut found) {
                selection.set_changed();
            }
        }
    }

    /// Does each key that takes one unit that went down: a step through the walkers or the
    /// workers, the idle worker and the hero, which select it, and the base, which looks at it.
    fn take_one(
        (input, keys): (Res<'_, InputMap>, Res<'_, ButtonInput<KeyCode>>),
        mut targets: KeyTargets<'_, '_>,
    ) {
        let pressed = |act| input.pressed(act, &keys);
        for (act, steps, way) in [
            (Act::NextUnit, Steps::Walkers, StepWay::Next),
            (Act::PreviousUnit, Steps::Walkers, StepWay::Previous),
            (Act::NextWorker, Steps::Workers, StepWay::Next),
            (Act::PreviousWorker, Steps::Workers, StepWay::Previous),
        ] {
            if pressed(act) {
                targets.step(steps, way);
            }
        }
        if pressed(Act::IdleWorker) {
            targets.idle_worker();
        }
        if pressed(Act::SelectHero) {
            targets.hero();
        }
        if pressed(Act::ViewBase) {
            targets.base();
        }
    }

    /// Spawns the idle workers' button in the window's top left corner, when the HUD shows it.
    fn spawn_button(hud: Res<'_, MatchHud>, mut commands: Commands<'_, '_>) {
        if hud.0.idle_workers == IdleWorkers::Hidden {
            return;
        }
        let node = Node {
            position_type: PositionType::Absolute,
            left: Val::Px(BUTTON_INSET),
            top: Val::Px(BUTTON_INSET),
            padding: UiRect::all(Val::Px(6.0)),
            ..Node::default()
        };
        commands
            .spawn((
                IdleButton,
                node,
                BackgroundColor(BACK),
                Text::default(),
                ui_style::font(),
                TextColor(DIMMED),
            ))
            .observe(Self::click_button);
    }

    /// Moves the button into the control bar's window of it, whose click takes the next idle
    /// worker; the button despawned.
    fn move_in(
        homes: Res<'_, BarHomes>,
        button: Option<Single<'_, '_, Entity, With<IdleButton>>>,
        mut commands: Commands<'_, '_>,
    ) {
        if let Some(button) = button {
            commands.entity(*button).despawn();
        }
        commands
            .entity(homes.idle_workers)
            .insert(IdleWindow)
            .observe(Self::click_button);
    }

    /// Writes the count of idle workers on the button, dimmed at none; or disables the bar's
    /// window of them at none.
    fn count_idle(
        (units, sets, text): (
            OwnUnits<'_, '_>,
            Res<'_, SelectionSets>,
            Res<'_, EngineText>,
        ),
        button: Option<IdleLine<'_, '_>>,
        window: Option<IdleShown<'_, '_>>,
        (mut line, mut commands): (Local<'_, String>, Commands<'_, '_>),
    ) {
        let count = units
            .iter()
            .filter(|unit| sets.is_idle_worker(unit))
            .count();
        if let Some(window) = window {
            let (window, disabled) = *window;
            match (count == 0, disabled) {
                (true, false) => {
                    commands.entity(window).insert(InteractionDisabled);
                }
                (false, true) => {
                    commands.entity(window).remove::<InteractionDisabled>();
                }
                _ => {}
            }
        }
        let Some(button) = button else {
            return;
        };
        line.clear();
        let idle = EngineArg::Count(u64::try_from(count).expect("a count fits u64"));
        text.write(EngineMessage::IdleWorkers, &[("count", idle)], &mut line);
        let (mut shown, mut color) = button.into_inner();
        if shown.0 != *line {
            line.clone_into(&mut shown.0);
        }
        color.set_if_neq(TextColor(if count == 0 { DIMMED } else { TEXT }));
    }

    /// A left click on the button takes the next idle worker, as the idle worker key does.
    fn click_button(click: On<'_, '_, PointerClick>, mut targets: KeyTargets<'_, '_>) {
        if click.button == PointerButton::Primary {
            targets.idle_worker();
        }
    }
}

/// Adds to `selection` the units of a set `shown` gives on the screen that it does not hold, or,
/// when the screen gives none such, those it gives across the map, through `found`; whether it
/// changed.
fn take_set(
    selection: &mut Selection,
    mut shown: impl FnMut(ShownArea, &mut Vec<StableId>),
    found: &mut Vec<StableId>,
) -> bool {
    for area in [ShownArea::Screen, ShownArea::Map] {
        found.clear();
        shown(area, found);
        found.retain(|unit| selection.get().binary_search(unit).is_err());
        if !found.is_empty() {
            break;
        }
    }
    selection.add(found, |_| None)
}

#[cfg(test)]
mod tests;
