use std::num::NonZeroU8;

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, ResMut};
use bevy::picking::Pickable;
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerButton;
use bevy::text::{TextColor, TextFont};
use bevy::ui::widget::{ImageNode, Text};
use bevy::ui::{
    AlignItems, BackgroundColor, BackgroundGradient, ConicGradient, Display, FlexDirection,
    GridPlacement, GridTrackRepetition, JustifyContent, Node, PositionType, RepeatedGridTrack,
    UiPosition, Val,
};
use campfire_actions::{ActionKind, ActionSlots};
use campfire_capabilities::Order;
use campfire_client_files::{Key, PanelCommand};
use campfire_net::PendingOrders;
use campfire_production::{ProductionDirective, TrainQueue};
use campfire_sim::StableId;
use campfire_values::ActionId;

use crate::command_panel::button::{self, Button, Does, Makes, MakingBooks, PanelUnit};
use crate::command_panel::panel_looks::{CellFace, PanelLooks, PlacedButton, ProgressLook};
use crate::command_panel::{
    BAR, BAR_HEIGHT, ButtonCell, CELL, CELL_BACK, CELL_FONT, CommandPanelPlugin, GAP, QueueCell,
    SiteRow,
};
use crate::name_texts::NameTexts;
use crate::orders::cast_takes::CastTakes;
use crate::ui_style::{PanelRow, TEXT};

/// What the panel shows, whose cells it holds: the unit, none before it shows one, its buttons in
/// the order of their places, its queue's actions in order, and the action that placed it, of a
/// site.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct Shown {
    pub(super) unit: Option<StableId>,
    pub(super) buttons: Vec<Button>,
    pub(super) queue: Vec<ActionId>,
    pub(super) site: Option<ActionId>,
}

impl Shown {
    /// Orders the shown unit to `directive`, for a left click.
    pub(super) fn order(
        &self,
        click: &PointerClick,
        mut orders: ResMut<'_, PendingOrders>,
        directive: ProductionDirective,
    ) {
        if click.button != PointerButton::Primary {
            return;
        }
        if let Some(unit) = self.unit {
            orders.push(Order::one(unit, directive));
        }
    }

    /// Shows nothing.
    pub(super) fn clear(&mut self) {
        self.unit = None;
        self.buttons.clear();
        self.queue.clear();
        self.site = None;
    }

    /// Shows `unit`, as `held`, `books` and `looks` give it, unless it is no site and has no
    /// button: then it shows nothing. Whether it shows the unit. A site shows its own row alone,
    /// as its actions wait for it to complete. A look's places lay its buttons: each action its
    /// unit's slots hold of a train, a build or a research, and each command its unit takes, a
    /// sale of a type that sells, a rally of a unit that trains, each exit place the next of a
    /// container's riders, and an evacuation of a container that holds one; a look of no places
    /// lays its unit's trains, builds and researches in slot order, from the grid's first place.
    pub(super) fn fill(
        &mut self,
        unit: StableId,
        held: PanelUnit<'_>,
        books: MakingBooks<'_>,
        looks: &PanelLooks,
    ) -> bool {
        self.clear();
        if let Some(site) = held.site {
            self.unit = Some(unit);
            self.site = Some(site.action());
            return true;
        }
        let tags = held.tags;
        // Each pass over the unit's actions reads its slots again, as a look's places look each
        // up by its id, so no frame collects them.
        let actions = || {
            let slots = held.slots.into_iter().flat_map(ActionSlots::indexed);
            slots.filter_map(move |(slot, held)| {
                let action = held.action?;
                let making = match books.actions.get(action)?.kind {
                    ActionKind::Train => Makes::Train,
                    ActionKind::Build => Makes::Build(books.builds.of(action)?.unit_type),
                    ActionKind::Research => Makes::Research(books.queued.get(action)?.research()?),
                    ActionKind::Cast => {
                        let cast = books.actions.get(action)?;
                        Makes::cast(cast.when, CastTakes::of(Some(&cast.aim)), tags)?
                    }
                    _ => return None,
                };
                Some(Does::Action {
                    slot,
                    action,
                    making,
                })
            })
        };
        let key = |does: Does| match does {
            Does::Action { action, .. } => looks.action(action)?.key,
            Does::Command(command) => looks.command(command).face.key,
            Does::Exit { .. } => looks.command(PanelCommand::Exit).face.key,
        };
        let places = looks.places(held.unit_type, held.tags);
        if places.is_empty() {
            let laid = actions()
                .enumerate()
                .map_while(|(at, does)| Some((looks.cell_in_order(at)?, does)));
            self.buttons.extend(laid.map(|(cell, does)| Button {
                cell,
                does,
                key: key(does),
            }));
        } else {
            let sells = books.sales.get(held.unit_type).is_some();
            let mut riders = held.riders.iter();
            for placed in places {
                let does = match placed.button {
                    PlacedButton::Action(id) => actions()
                        .find(|does| matches!(does, Does::Action { action, .. } if *action == id)),
                    PlacedButton::Command(PanelCommand::Sell) => {
                        sells.then_some(Does::Command(PanelCommand::Sell))
                    }
                    PlacedButton::Command(PanelCommand::Rally) => {
                        held.queue.map(|_| Does::Command(PanelCommand::Rally))
                    }
                    PlacedButton::Command(PanelCommand::Exit) => {
                        let rider = riders.next();
                        rider.map(|&(rider, unit_type)| Does::Exit { rider, unit_type })
                    }
                    PlacedButton::Command(PanelCommand::Evacuate) => {
                        (!held.riders.is_empty()).then_some(Does::Command(PanelCommand::Evacuate))
                    }
                    PlacedButton::Command(command) => Some(Does::Command(command)),
                };
                if let Some(does) = does {
                    self.buttons.push(Button {
                        cell: placed.cell,
                        does,
                        key: key(does),
                    });
                }
            }
        }
        if self.buttons.is_empty() {
            return false;
        }
        self.unit = Some(unit);
        let queue = held.queue.map_or(&[][..], TrainQueue::entries);
        self.queue.extend(queue.iter().map(|queued| queued.action));
        true
    }

    /// Its buttons whose keys `take` says went down, each with its place among them, in the order
    /// of their places, `take` asked of each key once at most, so of buttons of one key the first
    /// alone.
    pub(super) fn keyed<'a>(
        &'a self,
        mut take: impl FnMut(Key) -> bool + 'a,
    ) -> impl Iterator<Item = (usize, Button)> + 'a {
        let buttons = &self.buttons;
        buttons.iter().enumerate().filter_map(move |(at, &button)| {
            let key = button.key?;
            let first = !buttons[..at].iter().any(|earlier| earlier.key == Some(key));
            (first && take(key)).then_some((at, button))
        })
    }

    /// Spawns its cells in `rows`, each face as `looks` and `names` give it: its buttons in the
    /// grid, then its queue's entries in a line, then its site's row.
    pub(super) fn spawn_cells(
        &self,
        commands: &mut Commands<'_, '_>,
        rows: Entity,
        looks: &PanelLooks,
        names: &NameTexts<ActionId>,
    ) {
        let grid = looks.grid();
        let count = |tracks: NonZeroU8| GridTrackRepetition::Count(tracks.get().into());
        let grid_node = Node {
            display: Display::Grid,
            grid_template_columns: RepeatedGridTrack::px(count(grid.columns), CELL[0]),
            grid_template_rows: RepeatedGridTrack::px(count(grid.rows), CELL[1]),
            column_gap: Val::Px(GAP),
            row_gap: Val::Px(GAP),
            ..Node::default()
        };
        let grid_node = commands.spawn((grid_node, ChildOf(rows))).id();
        for (at, &button) in self.buttons.iter().enumerate() {
            let face = match button.does {
                Does::Action { action, .. } => looks.action(action).cloned(),
                Does::Command(command) => Some(looks.command(command).face.clone()),
                Does::Exit { unit_type, .. } => {
                    let exit = &looks.command(PanelCommand::Exit).face;
                    Some(
                        looks
                            .unit(unit_type)
                            .cloned()
                            .unwrap_or_else(|| exit.clone()),
                    )
                }
            };
            let name = button.name(looks, names);
            let cell = Node {
                grid_column: GridPlacement::start(i16::from(button.cell.column) + 1),
                grid_row: GridPlacement::start(i16::from(button.cell.row) + 1),
                ..cell_node(CELL)
            };
            let cell = commands
                .spawn((cell, BackgroundColor(CELL_BACK), ChildOf(grid_node)))
                .id();
            let face = spawn_face(commands, cell, face.unwrap_or_default(), name);
            commands
                .entity(cell)
                .insert(ButtonCell { at, face })
                .observe(CommandPanelPlugin::click)
                .observe(CommandPanelPlugin::hover)
                .observe(CommandPanelPlugin::unhover);
        }
        if !self.queue.is_empty() {
            let line = Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(GAP),
                ..Node::default()
            };
            let line = commands.spawn((line, ChildOf(rows))).id();
            for (place, &action) in (0..=u8::MAX).zip(&self.queue) {
                let cell = commands
                    .spawn((cell_node(CELL), BackgroundColor(CELL_BACK), ChildOf(line)))
                    .id();
                let face = looks.action(action).cloned().unwrap_or_default();
                spawn_face(commands, cell, face, names.of(action));
                let progress = (place == 0).then(|| match looks.progress() {
                    ProgressLook::Bar => {
                        let bar = Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(0.0),
                            bottom: Val::Px(0.0),
                            height: Val::Px(BAR_HEIGHT),
                            width: Val::Percent(0.0),
                            ..Node::default()
                        };
                        let bar = (bar, BackgroundColor(BAR), ChildOf(cell));
                        commands.spawn(bar).id()
                    }
                    ProgressLook::Clock(color) => {
                        let over = Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(0.0),
                            top: Val::Px(0.0),
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..Node::default()
                        };
                        let stops = button::clock_stops(None, color);
                        let clock = ConicGradient::new(UiPosition::CENTER, stops.into());
                        let clock = BackgroundGradient::from(clock);
                        commands
                            .spawn((over, clock, Pickable::IGNORE, ChildOf(cell)))
                            .id()
                    }
                });
                commands
                    .entity(cell)
                    .insert(QueueCell { place, progress })
                    .observe(CommandPanelPlugin::cancel_train);
            }
        }
        if let Some(action) = self.site {
            let lines = PanelRow::spawn(commands, rows, names.of(action));
            commands
                .entity(lines.row)
                .insert(SiteRow {
                    progress: lines.value,
                })
                .observe(CommandPanelPlugin::cancel_build);
        }
    }
}

/// A cell's node of `size` pixels, its face centered in it.
fn cell_node(size: [f32; 2]) -> Node {
    Node {
        width: Val::Px(size[0]),
        height: Val::Px(size[1]),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..Node::default()
    }
}

/// Spawns in `cell` the face `face`: its icon, filling the cell, or else `name`; the face's node.
fn spawn_face(commands: &mut Commands<'_, '_>, cell: Entity, face: CellFace, name: &str) -> Entity {
    match face.icon {
        Some(icon) => {
            let image = ImageNode {
                image: icon.image,
                rect: Some(icon.rect),
                ..ImageNode::default()
            };
            let fill = Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..Node::default()
            };
            commands.spawn((image, fill, ChildOf(cell))).id()
        }
        None => commands
            .spawn((
                Text::new(name),
                TextFont::from_font_size(CELL_FONT),
                TextColor(TEXT),
                ChildOf(cell),
            ))
            .id(),
    }
}
