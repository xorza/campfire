use bevy::camera::visibility::Visibility;
use bevy::color::Color;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Allow, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::picking::Pickable;
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerButton;
use bevy::ui::widget::ImageNode;
use bevy::ui::{BackgroundGradient, Node, Val};
use campfire_actions::{
    ActionBook, ActionKind, ActionSlots, BarredOrder, PlayerBars, PlayerCooldowns, SlotTimes,
};
use campfire_common::{Tick, Ticks};
use campfire_names::MatchNames;
use campfire_players::PlayerRows;
use campfire_production::Site;
use campfire_sim::{SimTick, StableId, Unpredicted};
use campfire_units::{Dead, Owner};
use campfire_values::{ActionId, PackageIndex, TagSet, UnitTags, UnitType};
use tracing::error;

use crate::command_panel::DIMMED_ICON;
use crate::command_panel::button::{self, Makes};
use crate::command_panel::button_clock::ButtonClock;
use crate::command_panel::panel_looks::{PanelLooks, ProgressLook};
use crate::command_panel::presses::Presses;
use crate::orders::cast_takes::CastTakes;
use crate::own_player::OwnPlayer;
use crate::view::shortcut_homes::ShortcutHomes;

/// The powers' shortcut bar (02-engine-core.md, The powers' shortcut bar): its root, which shows
/// while it shows a button; its buttons, from the first; its actions, in the order it fills its
/// buttons with those the player's units hold; and, written each frame, the unit of the player's
/// that fires each action soonest, and what each button shows.
#[derive(Resource, Debug)]
pub(super) struct PowerShortcuts {
    root: Entity,
    buttons: Vec<ShortcutCell>,
    actions: Vec<ActionId>,
    picks: Vec<Option<ShortcutPick>>,
    shown: Vec<Option<ShortcutShown>>,
}

/// A button of the bar: its window and its frame's, the node of its icon and the action whose
/// icon it draws, and its clock, of a HUD of clocks.
#[derive(Debug, Clone, Copy)]
struct ShortcutCell {
    button: Entity,
    frame: Entity,
    icon: Entity,
    face: Option<ActionId>,
    clock: Option<Entity>,
}

/// The unit of the player's that fires an action soonest: its slot of the action, the share of
/// the action's cooldown run, and the tick it may start again, none for one it may start at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ShortcutPick {
    unit: StableId,
    slot: u8,
    takes: CastTakes,
    ready: Option<Tick>,
    percent: u64,
}

/// What a button shows: the action, and the unit that fires it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ShortcutShown {
    action: ActionId,
    pick: ShortcutPick,
}

/// The units whose slots the bar fires: each one's stable id, player, type, slots, slots' times and
/// tags; none dead, and no site, whose actions wait for it to complete, as
/// `findMostReadyShortcutSpecialPowerOfType` passes over one under construction.
type ShortcutUnits<'w, 's> = Query<
    'w,
    's,
    (
        &'static StableId,
        &'static Owner,
        &'static UnitType,
        &'static ActionSlots,
        Option<&'static SlotTimes>,
        Option<&'static UnitTags>,
    ),
    (Without<Dead>, Without<Site>, Allow<Unpredicted>),
>;

impl PowerShortcuts {
    /// Moves into the shortcut bar's windows as they lay: the bar's actions of the mode's package,
    /// one the match lacks logged and left out; an icon and a clock over each button, a click on
    /// it pressing it; the root passing the pointer, and the root and each frame hidden until the
    /// bar shows a button.
    pub(super) fn move_in(
        homes: Res<'_, ShortcutHomes>,
        (names, looks): (Res<'_, MatchNames>, Res<'_, PanelLooks>),
        mut commands: Commands<'_, '_>,
    ) {
        let actions: Vec<ActionId> = (homes.actions.iter())
            .filter_map(|name| {
                let action = names.named::<ActionId>((PackageIndex::MODE, name.as_str()));
                if action.is_none() {
                    error!(action = name.as_str(), "a shortcut bar names no action");
                }
                action
            })
            .collect();
        let buttons = (homes.buttons.iter())
            .map(|home| {
                let fill = Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..Node::default()
                };
                let icon = (ImageNode::default(), fill, Pickable::IGNORE);
                let icon = commands.spawn((icon, ChildOf(home.button))).id();
                let clock = match looks.progress() {
                    ProgressLook::Clock(color) => {
                        Some(ButtonClock::spawn(&mut commands, home.button, color))
                    }
                    ProgressLook::Bar => None,
                };
                commands.entity(home.frame).insert(Visibility::Hidden);
                commands.entity(home.button).observe(Self::click);
                ShortcutCell {
                    button: home.button,
                    frame: home.frame,
                    icon,
                    face: None,
                    clock,
                }
            })
            .collect::<Vec<_>>();
        commands
            .entity(homes.root)
            .insert((Visibility::Hidden, Pickable::IGNORE));
        commands.insert_resource(Self {
            root: homes.root,
            picks: vec![None; actions.len()],
            shown: vec![None; buttons.len()],
            buttons,
            actions,
        });
    }

    /// Shows the bar: each action the player's units hold, of a rank and not barred from it, whose
    /// cast their tags let them take, at the next of its buttons, in the order of its actions, as
    /// `populateSpecialPowerShortcut` fills them; each shown button its icon, dimmed and under its
    /// clock while the unit that fires it soonest cools, and its frame; and the bar while it shows
    /// a button.
    pub(super) fn show(
        (own, tick, book): (OwnPlayer<'_, '_>, Res<'_, SimTick>, Res<'_, ActionBook>),
        (units, cooldowns, bars): (
            ShortcutUnits<'_, '_>,
            PlayerRows<'_, '_, PlayerCooldowns>,
            PlayerRows<'_, '_, PlayerBars>,
        ),
        mut bar: ResMut<'_, Self>,
        looks: Res<'_, PanelLooks>,
        mut shows: Query<'_, '_, &mut Visibility>,
        mut icons: Query<'_, '_, &mut ImageNode>,
        mut clocks: Query<'_, '_, &mut BackgroundGradient>,
    ) {
        let Some(player_slot) = own.player_slot() else {
            return;
        };
        let now = tick.start();
        let player = cooldowns.of_player_slot(player_slot);
        let bars = bars.of_player_slot(player_slot);
        let bar = &mut *bar;
        bar.picks.fill(None);
        for (&unit, owner, &unit_type, slots, times, tags) in &units {
            if owner.player_slot() != player_slot {
                continue;
            }
            let tags = tags.map_or_else(TagSet::default, |tags| tags.tags);
            for (slot, held) in slots.indexed() {
                let (Some(id), Some(rank)) = (held.action, held.rank) else {
                    continue;
                };
                let Some(at) = bar.actions.iter().position(|&action| action == id) else {
                    continue;
                };
                if bars.is_some_and(|bars| bars.bars(unit_type, BarredOrder::Action(id))) {
                    continue;
                }
                let Some(action) = book
                    .get(id)
                    .filter(|action| action.kind == ActionKind::Cast)
                else {
                    continue;
                };
                let takes = CastTakes::of(Some(&action.aim));
                if Makes::cast(action.when, takes, tags).is_none() {
                    continue;
                }
                let time = times.and_then(|times| times.slot(slot));
                let ready = button::cast_ready(action, time, player, now).filter(|&at| now < at);
                let left = ready
                    .and_then(|ready| ready.since(now))
                    .map_or(0, Ticks::get);
                let pick = ShortcutPick {
                    unit,
                    slot,
                    takes,
                    ready,
                    percent: button::ready_percent(left, action.values(rank).cooldown),
                };
                bar.offer(at, pick);
            }
        }
        bar.fill();
        for (cell, &shown) in bar.buttons.iter_mut().zip(&bar.shown) {
            if let Ok(mut show) = shows.get_mut(cell.frame) {
                show.set_if_neq(if shown.is_some() {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
            let Some(next) = shown else {
                continue;
            };
            if let Ok(mut icon) = icons.get_mut(cell.icon) {
                if cell.face != Some(next.action) {
                    cell.face = Some(next.action);
                    let face = looks.action(next.action).and_then(|face| face.icon.clone());
                    let (image, rect) =
                        face.map_or_else(Default::default, |icon| (icon.image, Some(icon.rect)));
                    icon.image = image;
                    icon.rect = rect;
                }
                let tint = if next.pick.ready.is_some() {
                    DIMMED_ICON
                } else {
                    Color::WHITE
                };
                if icon.color != tint {
                    icon.color = tint;
                }
            }
            if let (Some(clock), ProgressLook::Clock(color)) = (cell.clock, looks.progress()) {
                let percent = next.pick.ready.map(|_| next.pick.percent);
                ButtonClock::set(&mut clocks, clock, percent, color);
            }
        }
        let shown = bar.shown.iter().any(Option::is_some);
        if let Ok(mut show) = shows.get_mut(bar.root) {
            show.set_if_neq(if shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }

    /// Takes `pick` for the action at `at` among its actions when it fires the action sooner than
    /// the unit it holds, or it holds none.
    fn offer(&mut self, at: usize, pick: ShortcutPick) {
        let held = &mut self.picks[at];
        if held.is_none_or(|held| ShortcutPick::sooner(pick, held)) {
            *held = Some(pick);
        }
    }

    /// Fills its buttons, from the first, with each action a unit fires, in the order of its
    /// actions, and the rest with none; an action past its last button shows nowhere.
    fn fill(&mut self) {
        let mut fills = (self.actions.iter().zip(&self.picks)).filter_map(|(&action, pick)| {
            Some(ShortcutShown {
                action,
                pick: (*pick)?,
            })
        });
        for shown in &mut self.shown {
            *shown = fills.next();
        }
    }

    /// A left click on a shown button whose unit may fire it now presses its cast, as the unit's
    /// own button does, so a cast that takes a target aims.
    fn click(click: On<'_, '_, PointerClick>, bar: Res<'_, Self>, mut presses: Presses<'_, '_>) {
        if click.button != PointerButton::Primary {
            return;
        }
        let at = bar
            .buttons
            .iter()
            .position(|cell| cell.button == click.entity);
        let shown = at.and_then(|at| bar.shown[at]);
        if let Some(ShortcutShown { action, pick }) = shown
            && pick.ready.is_none()
        {
            presses.cast(pick.unit, pick.slot, action, pick.takes);
        }
    }
}

impl ShortcutPick {
    /// Whether `pick` fires sooner than `held`: ready before it, as
    /// `findMostReadyShortcutSpecialPowerOfType` takes the lowest ready frame, the first of
    /// those ready at once.
    fn sooner(pick: Self, held: Self) -> bool {
        match (pick.ready, held.ready) {
            (_, None) => false,
            (None, Some(_)) => true,
            (Some(pick), Some(held)) => pick < held,
        }
    }
}

#[cfg(test)]
mod tests;
