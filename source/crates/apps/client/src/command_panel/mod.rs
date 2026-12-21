use std::fmt::Write as _;
use std::num::NonZeroU64;
use std::{iter, mem, slice};

use bevy::app::{App, Plugin, PreUpdate, Startup, Update};
use bevy::asset::{AssetPath, AssetServer};
use bevy::camera::visibility::Visibility;
use bevy::color::Color;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::entity_disabling::Disabled;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::message::MessageWriter;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Allow, With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::{
    resource_added, resource_exists, resource_exists_and_changed,
};
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut, Single};
use bevy::input::keyboard::KeyCode;
use bevy::input::mouse::MouseButton;
use bevy::input::{ButtonInput, InputSystems};
use bevy::picking::Pickable;
use bevy::picking::events::{PointerClick, PointerOut, PointerOver};
use bevy::picking::pointer::PointerButton;
use bevy::state::condition::in_state;
use bevy::state::state::{NextState, OnExit};
use bevy::text::TextColor;
use bevy::ui::widget::{ImageNode, Text};
use bevy::ui::{
    BackgroundColor, BackgroundGradient, GlobalZIndex, InteractionDisabled, Node, PositionType,
    UiRect, Val,
};
use campfire_actions::{
    Action, ActionBook, ActionSlots, ActionTarget, PlayerBars, PlayerCooldowns, Price, SlotTimes,
};
use campfire_capabilities::Order;
use campfire_client_files::{BarTexts, Chord};
use campfire_common::Ticks;
use campfire_declarations::ById;
use campfire_interaction::{EnterSpec, Network, Riders};
use campfire_names::MatchNames;
use campfire_orders::OrdersDirective;
use campfire_package::ShownText;
use campfire_players::PlayerRows;
use campfire_production::{
    BuildBook, HeldPlaces, PlayerLimits, Prices, ProductionDirective, QueuedSpec, RequirementBook,
    SellSpec, Site, SiteProgress, TrainQueue,
};
use campfire_session::PendingOrders;
use campfire_sim::{EntityIndex, MatchRate, SimTick, StableId, Unpredicted};
use campfire_stats::Modifiers;
use campfire_units::{Dead, Owner, TypeOriginBook};
use campfire_values::{ActionId, Names, ResourceId, TagSet, TextId, UnitTags, UnitType};

use crate::client_packages::ClientPackages;
use crate::command_panel::aimed_command::{AimedCommand, PointCommand};
use crate::command_panel::button::{
    Button, ButtonTip, ButtonValue, Does, Makes, MakingBooks, PanelUnit,
};
use crate::command_panel::button_clock::ButtonClock;
use crate::command_panel::panel_looks::{LookSources, PanelLooks, ProgressLook};
use crate::command_panel::power_shortcuts::PowerShortcuts;
use crate::command_panel::presses::Presses;
use crate::command_panel::radius_cursor::RadiusCursor;
use crate::command_panel::shown::Shown;
use crate::command_panel::upgrade_conflicts::UpgradeConflicts;
use crate::engine_text::EngineText;
use crate::input_map::{Act, InputMap};
use crate::input_mode::InputMode;
use crate::name_texts::NameTexts;
use crate::orders::OrderSystems;
use crate::own_player::OwnPlayer;
use crate::pointer::Pointer;
use crate::selection::{Selection, SelectionSystems, SelectionVoice};
use crate::ui_style::{self, Corner, DIMMED, Panel, PanelNodes, TEXT};
use crate::view::bar_homes::{BarHomes, BarSystems};
use crate::view::client_data::ClientLoad;
use crate::view::float_num;
use crate::view::match_hud::MatchHud;
use crate::view::package_source::PackageAssets;
use crate::view::shortcut_homes::ShortcutHomes;
use crate::window_layouts::layout_sources::LayoutSources;

mod aimed_command;
mod button;
mod button_clock;
mod panel_looks;
mod power_shortcuts;
mod presses;
mod radius_cursor;
mod shown;
pub(crate) mod upgrade_conflicts;

/// The command panel (02-engine-core.md, A command panel from the actions; 02-engine-core.md, A key
/// presses a shown button; 02-engine-core.md, A tooltip tells what an icon hides;
/// 02-engine-core.md, The panel's commands are the engine's orders): it shows the first selected
/// unit, in stable id order, of the player's own that has a button or is a site. It shows the
/// player's amount of each of the mode's resources; the unit's buttons in the HUD file's grid, at
/// the places its look gives, or a look of none its trains, builds and researches in slot order,
/// each its icon or its name, dimmed while the player cannot press it, as one it cannot pay or a
/// research its player or its unit holds; a container's riders, each at an exit place, its icon its
/// type's; the unit's train queue, each entry's icon or name, the head's progress a bar over it, a
/// click on an entry cancelling it; of a site, its progress, a click cancelling it; and the name,
/// the key, the cost and the time of the button under the cursor. A left click on a button, or a
/// key with no modifier that a shown button's look gives, presses it: a train or a research orders
/// the unit alone to start it; a build starts the build preview; a sale, a stop and an evacuation
/// order the selection at once; a rider's button orders its container to let it out
/// (02-engine-core.md, The client orders entries by the right click); an attack move and a rally
/// take the point the next left click on the ground picks, a right click or the drop chord dropping
/// it; the beacon's key, or a left click on the bar's window of it, takes the point of the
/// player's beacon so (04-capabilities/control.md, Beacons). It stands in the window's bottom right
/// corner, or in the control bar's windows once the bar lays (02-engine-core.md, The HUD's parts
/// draw in the bar's windows).
#[derive(Debug)]
pub(crate) struct CommandPanelPlugin;

/// What the panel shows of the mode: the player resources whose amounts it shows, in the order
/// the match names them.
#[derive(Resource, Debug)]
struct PanelSetup {
    resources: Vec<ShownResource>,
}

/// A player resource whose amount the panel shows, and its name, by which a text takes it.
#[derive(Debug)]
struct ShownResource {
    id: ResourceId,
    name: String,
}

/// A button's cell of the grid: its button's place among the shown buttons, the node of its face,
/// its icon or its name, and a cast's clock of its cooldown, of a HUD of clocks.
#[derive(Component, Debug)]
struct ButtonCell {
    at: usize,
    face: Entity,
    clock: Option<Entity>,
}

/// Whether the player may press each shown button now, in the shown buttons' order, written each
/// frame the panel shows, so a press reads it in the frame after the panel's cells change, before
/// they show; none while the panel shows nothing.
#[derive(Resource, Debug, Default)]
struct Pressable(Vec<bool>);

/// A cell of the queue: its entry's place, and the bar or the clock of its progress, the head's
/// alone.
#[derive(Component, Debug)]
struct QueueCell {
    place: u8,
    progress: Option<Entity>,
}

/// A site's row: its line of progress, how it shows its percent, and the percent it shows, none
/// while it shows no site's, so it writes its line again only as it changes.
#[derive(Component, Debug)]
struct SiteRow {
    line: Entity,
    text: LineText,
    percent: Option<i64>,
}

/// The line of the name, the key, the cost and the time of the button under the cursor, which
/// stands over the panel, out of its layout, so its text moves no button out from under the
/// cursor; hidden while it is empty.
#[derive(Component, Debug)]
struct Tooltip;

/// The tooltip's order over the control bar, whose foreground's images draw after the window of
/// buttons that holds it.
const OVER_BAR: GlobalZIndex = GlobalZIndex(1);

/// The cell of the button under the cursor, none off every button.
#[derive(Resource, Debug, Default)]
struct Hovered(Option<Entity>);

/// Where the panel draws: its line of amounts, and its cells' home.
#[derive(Resource, Debug)]
struct PanelHome {
    funds: FundsLine,
    cells: CellHome,
}

/// The panel's line of the player's amounts: its text, how it shows them, and the amounts it
/// shows, none before it shows any, so it writes its text again only as they change.
#[derive(Debug)]
struct FundsLine {
    entity: Entity,
    text: LineText,
    shown: Option<Vec<i64>>,
}

/// How a line of the panel shows its numbers: in its own form, in the panel's corner, the amounts
/// each apart from the next by two spaces and a site's percent followed by `%`; or in the mode's
/// text the control bar names, each number its argument by its name (03-game-scripting.md, A text
/// takes its arguments by name).
#[derive(Debug)]
enum LineText {
    Own,
    Mode(TextId),
}

/// Where the panel's cells draw: in the rows of its own panel in the window's corner, which shows
/// while it shows a unit; or in the control bar's windows (02-engine-core.md, The HUD's parts draw
/// in the bar's windows).
#[derive(Debug)]
enum CellHome {
    Corner { root: Entity, rows: Entity },
    Bar(BarCells),
}

/// The control bar's windows of the panel's cells: the window of the buttons, which shows while
/// it shows one, a window of each place of its grid's, row by row, of each entry of its queue, and
/// of a site, which shows while it shows one, with the window of its line of progress.
#[derive(Debug)]
struct BarCells {
    panel: Entity,
    places: Vec<Entity>,
    queue: Vec<Entity>,
    site: Entity,
}

/// The books the panel reads: production's actions, builds, what each queued action makes and
/// sales, the actions' names, and the conflicts of the unit types' upgrades.
type PanelBooks<'w> = (
    Res<'w, ActionBook>,
    Res<'w, BuildBook>,
    Res<'w, ById<ActionId, QueuedSpec>>,
    Res<'w, ById<UnitType, SellSpec>>,
    Res<'w, NameTexts<ActionId>>,
    Res<'w, UpgradeConflicts>,
);

/// The units the panel may show: each one's player, type, slots, train queue, site and its
/// progress, the modifiers it carries, its slots' times, its riders and its places.
type PanelUnits<'w, 's> = Query<
    'w,
    's,
    (
        Option<&'static Owner>,
        &'static UnitType,
        Option<&'static ActionSlots>,
        Option<&'static TrainQueue>,
        Option<&'static Site>,
        Option<&'static SiteProgress>,
        Option<&'static Modifiers>,
        Option<&'static UnitTags>,
        Option<&'static SlotTimes>,
        Option<&'static Riders>,
        Option<&'static HeldPlaces>,
    ),
    (Without<Dead>, Allow<Unpredicted>),
>;

/// The containers a network gathers from: each one's entity, stable id, owner and type.
type NetworkUnits<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static StableId, &'static Owner, &'static UnitType),
    (With<Riders>, Without<Dead>, Allow<Unpredicted>),
>;

/// What the panel reads of a network: its containers, the containers' specs, and the network,
/// scratch.
type PanelNetwork<'w, 's> = (
    NetworkUnits<'w, 's>,
    Option<Res<'w, ById<UnitType, EnterSpec>>>,
    Local<'s, Network>,
);

/// The types of the riders the client holds, out of the world.
type RiderTypes<'w, 's> = Query<'w, 's, &'static UnitType, (Allow<Disabled>, Allow<Unpredicted>)>;

/// The nodes the panel writes each frame: the lines' texts and colors, the icons' tints, the
/// bars' widths, and the clocks' stops.
type PanelLines<'w, 's> = (
    Query<'w, 's, &'static mut Text>,
    Query<'w, 's, &'static mut TextColor>,
    Query<'w, 's, &'static mut ImageNode>,
    Query<'w, 's, &'static mut Node, Without<ButtonCell>>,
    Query<'w, 's, &'static mut BackgroundGradient>,
);

/// The panel's cells: its buttons', its queue's, its site's row, its tooltip's line, and the
/// visibility of the nodes it shows and hides.
type PanelCells<'w, 's> = (
    Query<'w, 's, (Entity, &'static ButtonCell)>,
    Query<'w, 's, (Entity, &'static QueueCell)>,
    Query<'w, 's, &'static mut SiteRow>,
    Query<'w, 's, (Entity, &'static mut Visibility), With<Tooltip>>,
    Query<'w, 's, &'static mut Visibility, Without<Tooltip>>,
);

/// A cell's width and height in pixels, as Zero Hour's buttons of 50 by 44 at 800 by 600, and the
/// gap between cells.
const CELL: [f32; 2] = [56.0, 48.0];

const GAP: f32 = 3.0;

/// The panel's padding on each side, as the panels' style gives it.
const PADDING: f32 = 8.0;

/// A cell's background, and the bar of the head's progress.
const CELL_BACK: Color = Color::srgba(0.15, 0.15, 0.2, 0.9);

const BAR: Color = Color::srgb(0.3, 0.85, 0.4);

/// The tint of a dimmed icon.
const DIMMED_ICON: Color = Color::srgb(0.35, 0.35, 0.35);

/// The height of the bar of progress, in pixels.
const BAR_HEIGHT: f32 = 5.0;

/// The size of a name in a cell of no icon.
const CELL_FONT: f32 = 11.0;

impl Plugin for CommandPanelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Shown>();
        app.init_resource::<Hovered>();
        app.init_resource::<Pressable>();
        app.init_resource::<UpgradeConflicts>();
        app.add_systems(
            Startup,
            (Self::set_up, Self::load_looks, Self::spawn).chain(),
        );
        app.add_systems(PreUpdate, Self::press_keys.after(InputSystems));
        app.add_systems(
            Update,
            Self::move_in
                .run_if(resource_added::<BarHomes>)
                .after(BarSystems)
                .before(Self::show),
        );
        app.add_systems(
            Update,
            (
                PowerShortcuts::move_in.run_if(resource_added::<ShortcutHomes>),
                PowerShortcuts::show.run_if(resource_exists::<PowerShortcuts>),
            )
                .chain()
                .after(BarSystems)
                .after(SelectionSystems),
        );
        app.add_systems(
            OnExit(InputMode::Aim),
            (Self::end_aiming, RadiusCursor::hide),
        );
        app.add_systems(
            Update,
            (
                Self::show.after(SelectionSystems),
                Self::show_funds,
                Self::place_beacon.run_if(InputMap::on(&[Act::PlaceBeacon])),
                Self::aim
                    .run_if(in_state(InputMode::Aim))
                    .after(SelectionSystems)
                    .after(OrderSystems),
                (
                    RadiusCursor::show.run_if(resource_exists_and_changed::<AimedCommand>),
                    RadiusCursor::follow.run_if(in_state(InputMode::Aim)),
                )
                    .chain(),
            ),
        );
    }
}

impl CommandPanelPlugin {
    /// Takes the player resources the match names, whose amounts the panel shows.
    fn set_up(names: Res<'_, MatchNames>, mut commands: Commands<'_, '_>) {
        let resources = (names.table::<ResourceId>().into_iter())
            .flat_map(Names::iter)
            .map(|(id, name)| ShownResource {
                id,
                name: name.to_owned(),
            })
            .collect();
        commands.insert_resource(PanelSetup { resources });
    }

    /// Loads the buttons' looks, as the start reads the client files.
    fn load_looks(
        (origins, names): (Res<'_, TypeOriginBook>, Res<'_, MatchNames>),
        (load, hud, text): (Res<'_, ClientLoad>, Res<'_, MatchHud>, Res<'_, EngineText>),
        (assets, packages): (Res<'_, AssetServer>, Res<'_, ClientPackages>),
        mut commands: Commands<'_, '_>,
    ) {
        let ClientPackages { packages, texts } = &*packages;
        let describe = |package, id: &_| {
            let view = packages.packages().find(|view| view.index == package)?;
            let header = &view.package.header;
            texts.text(ShownText::own(header, id))
        };
        let sources = LookSources {
            origins: &origins,
            names: &names,
            load: &load,
            hud: &hud.0,
            text: &text,
        };
        let image = |package, path: &_| {
            assets.load(AssetPath::from(PackageAssets::asset_path(package, path)))
        };
        let looks = PanelLooks::of(sources, image, describe);
        commands.insert_resource(looks);
    }

    /// Spawns the panel, as wide as its grid, and its tooltip over it.
    fn spawn(looks: Res<'_, PanelLooks>, mut commands: Commands<'_, '_>) {
        let columns = f32::from(looks.grid().columns.get());
        let width = columns * CELL[0] + (columns - 1.0) * GAP + 2.0 * PADDING;
        let PanelNodes { root, funds, rows } =
            Panel::<Self>::spawn(&mut commands, Corner::BottomRight, width);
        commands.insert_resource(PanelHome {
            funds: FundsLine {
                entity: funds,
                text: LineText::Own,
                shown: None,
            },
            cells: CellHome::Corner { root, rows },
        });
        let over = Node {
            position_type: PositionType::Absolute,
            bottom: Val::Percent(100.0),
            right: Val::Px(0.0),
            margin: UiRect::bottom(Val::Px(GAP)),
            padding: UiRect::all(Val::Px(PADDING)),
            ..Node::default()
        };
        commands.spawn((
            Text::default(),
            ui_style::font(),
            TextColor(TEXT),
            over,
            BackgroundColor(ui_style::BACK),
            Visibility::Hidden,
            Pickable::IGNORE,
            ChildOf(root),
            Tooltip,
        ));
    }

    /// Shows the unit the panel reads: its cells, made again when what it shows changes, and
    /// each frame the player's amounts, the buttons' dimming, the bar of the queue's head, the
    /// progress of a site, and the tooltip of the button under the cursor.
    #[expect(
        clippy::too_many_arguments,
        reason = "a system takes each resource and query it reads"
    )]
    fn show(
        own: OwnPlayer<'_, '_>,
        (selection, index, units, rider_types): (
            Res<'_, Selection>,
            Res<'_, EntityIndex>,
            PanelUnits<'_, '_>,
            RiderTypes<'_, '_>,
        ),
        (book, builds, queued, sales, names, conflicts): PanelBooks<'_>,
        (looks, hovered, mut pressable): (
            Res<'_, PanelLooks>,
            Res<'_, Hovered>,
            ResMut<'_, Pressable>,
        ),
        (tick, rate, text): (Res<'_, SimTick>, Res<'_, MatchRate>, Res<'_, EngineText>),
        (packages, assets): (Res<'_, ClientPackages>, Res<'_, AssetServer>),
        (requirements, cooldowns, player_bars, prices, limits): (
            Res<'_, RequirementBook>,
            PlayerRows<'_, '_, PlayerCooldowns>,
            PlayerRows<'_, '_, PlayerBars>,
            Prices<'_, '_>,
            PlayerLimits<'_, '_>,
        ),
        (mut shown, mut next, home): (ResMut<'_, Shown>, Local<'_, Shown>, Res<'_, PanelHome>),
        (mut texts, mut colors, mut icons, mut bars, mut clocks): PanelLines<'_, '_>,
        (cells, queue_cells, mut site_rows, mut tooltips, mut shows): PanelCells<'_, '_>,
        mut commands: Commands<'_, '_>,
        (mut line, mut riders): (Local<'_, String>, Local<'_, Vec<(StableId, UnitType)>>),
        (members, specs, mut network): PanelNetwork<'_, '_>,
    ) {
        let player_slot = own.player_slot();
        let books = MakingBooks {
            actions: &book,
            builds: &builds,
            queued: &queued,
            sales: &sales,
        };
        next.clear();
        for &unit in selection.get() {
            let Some(Ok((owner, &unit_type, slots, queue, site, _, _, tags, _, held_riders, _))) =
                index.get(unit).map(|at| units.get(at))
            else {
                continue;
            };
            if player_slot.is_none() || owner.map(|owner| owner.player_slot()) != player_slot {
                continue;
            }
            riders.clear();
            let mut take = |held: Option<&Riders>| {
                riders.extend(held.into_iter().flat_map(Riders::iter).filter_map(|rider| {
                    let unit_type = rider_types.get(index.get(rider.id)?).ok()?;
                    Some((rider.id, *unit_type))
                }));
            };
            // A network container lets out each rider of its player's network, by its
            // containers' order (04-capabilities/interaction.md, A container may share its riders
            // with its player's others).
            let networked = specs
                .as_deref()
                .filter(|specs| specs.get(unit_type).is_some_and(|spec| spec.network));
            if let (Some(specs), Some(owner)) = (networked, owner) {
                network.gather(members.iter(), specs, owner.player_slot());
                for container in network.entities() {
                    let held = units.get(container).ok().and_then(|unit| unit.9);
                    take(held);
                }
            } else {
                take(held_riders);
            }
            let held = PanelUnit {
                unit_type,
                slots,
                bars: player_bars.of(owner),
                queue,
                site,
                tags: tags.map_or_else(TagSet::default, |tags| tags.tags),
                riders: &riders,
            };
            if next.fill(unit, held, books, &looks) {
                break;
            }
        }
        // The cells of a panel made again this frame are the old ones until the frame's commands
        // apply, so their places name no shown button.
        let remade = *shown != *next;
        if remade {
            mem::swap(&mut *shown, &mut *next);
            let cells = (cells.iter().map(|(cell, _)| cell))
                .chain(queue_cells.iter().map(|(cell, _)| cell));
            shown.lay(&mut commands, cells, &home.cells, &looks, &names);
        }
        pressable.0.clear();
        let unit = shown.unit.and_then(|id| Some((id, index.get(id)?)));
        if let CellHome::Corner { root, .. } = home.cells
            && let Ok(mut root) = shows.get_mut(root)
        {
            root.set_if_neq(if unit.is_some() {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
        let Some((id, unit)) = unit else {
            return;
        };
        let Ok((owner, &unit_type, slots, queue, site, progress, carried, _, times, _, places)) =
            units.get(unit)
        else {
            return;
        };
        let now = tick.start();
        let hz = NonZeroU64::from(rate.hz()).get();
        let player_holds = |modifier| own.holds(modifier);
        let unit_holds = |modifier, source| {
            carried.is_some_and(|carried| carried.get(modifier, Some(source)).is_some())
        };
        let value = |button: Button| match button.does {
            Does::Action { slot, making, .. } => {
                let held = slots.and_then(|slots| slots.slot(slot));
                let ranked = held.and_then(|held| Some((book.get(held.action?)?, held.rank?)));
                let done = making.done(id, player_holds, unit_holds);
                let ready = |action: &Action| {
                    let time = times.and_then(|times| times.slot(slot));
                    let player = player_slot.and_then(|owner| cooldowns.of_player_slot(owner));
                    button::cast_ready(action, time, player, now)
                };
                match ranked {
                    _ if done => ButtonValue::Done,
                    Some((action, rank))
                        if matches!(making, Makes::Cast(_))
                            && let Some(ready) = ready(action)
                            && now < ready =>
                    {
                        let left = ready.since(now).map_or(0, Ticks::get);
                        ButtonValue::Cooling {
                            seconds: left.div_ceil(hz),
                            percent: button::ready_percent(left, action.values(rank).cooldown),
                        }
                    }
                    Some((action, rank)) => {
                        // A train and a build cost their player's price of what they make.
                        let made = match making {
                            Makes::Train => (held.and_then(|held| held.action))
                                .and_then(|action| queued.get(action)?.train())
                                .map(|train| train.unit_type),
                            Makes::Build(building) => Some(building),
                            Makes::Research(_) | Makes::Cast(_) => None,
                        };
                        let price = made.map_or(Price::FULL, |made| prices.of(owner, made));
                        ButtonValue::Costs {
                            costs: action.resource_cost(rank),
                            price,
                            seconds: action.values(rank).windup.get().div_ceil(hz),
                        }
                    }
                    None => ButtonValue::Nothing,
                }
            }
            Does::Command(_) | Does::Exit { .. } => ButtonValue::Nothing,
        };
        // A research an upgrade's conflict holds back, held or in its unit's own queue.
        let held_back = |button: Button| {
            let Does::Action { making, .. } = button.does else {
                return false;
            };
            making.held_back(&conflicts, unit_type, |spec| {
                let queued = queue.is_some_and(|queue| {
                    let mut entries = queue.entries().iter();
                    entries.any(|entry| {
                        let research = queued.get(entry.action).and_then(|made| made.research());
                        research == Some(spec)
                    })
                });
                queued || Makes::Research(spec).done(id, player_holds, unit_holds)
            })
        };
        pressable.0.extend(shown.buttons.iter().map(|&button| {
            !held_back(button)
                && button.meets(&requirements, |held| own.holds(held))
                && button
                    .within(|action| player_slot.is_none_or(|owner| limits.admits(owner, action)))
                && button.enabled(value(button), |costs| own.affords(costs))
                && button.has_place(&queued, places, queue)
        }));
        let mut tip = None;
        for (entity, cell) in cells.iter().filter(|_| !remade) {
            let enabled = pressable.0[cell.at];
            if let Ok(mut icon) = icons.get_mut(cell.face) {
                let tint = if enabled { Color::WHITE } else { DIMMED_ICON };
                if icon.color != tint {
                    icon.color = tint;
                }
            }
            if let Ok(mut color) = colors.get_mut(cell.face) {
                color.set_if_neq(TextColor(if enabled { TEXT } else { DIMMED }));
            }
            let button = shown.buttons[cell.at];
            if let (Some(clock), ProgressLook::Clock(color)) = (cell.clock, looks.progress()) {
                let percent = match value(button) {
                    ButtonValue::Cooling { percent, .. } => Some(percent),
                    ButtonValue::Costs { .. } | ButtonValue::Done | ButtonValue::Nothing => None,
                };
                ButtonClock::set(&mut clocks, clock, percent, color);
            }
            if hovered.0 == Some(entity) {
                tip = Some((button, value(button)));
            }
        }
        if let Ok((tooltip, mut shows)) = tooltips.single_mut() {
            line.clear();
            if let Some((button, value)) = tip {
                let name = button.name(&looks, &names);
                let tip = ButtonTip {
                    name,
                    key: button.key,
                    value,
                    description: button.description(&looks),
                };
                tip.write(&text, &mut line);
            }
            ui_style::set_text(&mut texts, tooltip, &line);
            shows.set_if_neq(if line.is_empty() {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            });
        }
        // The head's cell alone holds the bar or the clock of its progress.
        let percent =
            (queue.and_then(TrainQueue::head)).map(|head| button::head_percent(head, now));
        let head_cell = queue_cells.iter().find_map(|(_, cell)| cell.progress);
        match (looks.progress(), head_cell) {
            (_, None) => {}
            (ProgressLook::Bar, Some(bar)) => {
                if let Ok(mut bar) = bars.get_mut(bar) {
                    #[expect(
                        clippy::cast_precision_loss,
                        reason = "a share from 0 to 100 is exact in f32"
                    )]
                    let width = Val::Percent(percent.unwrap_or(0) as f32);
                    if bar.width != width {
                        bar.width = width;
                    }
                }
            }
            (ProgressLook::Clock(color), Some(clock)) => {
                ButtonClock::set(&mut clocks, clock, percent, color);
            }
        }
        let percent = (progress.zip(site.map(Site::time)))
            .map(|(progress, time)| button::site_percent(progress.get(), time));
        for mut row in &mut site_rows {
            if row.percent == percent {
                continue;
            }
            row.percent = percent;
            line.clear();
            match (&row.text, percent) {
                (_, None) => {}
                (LineText::Own, Some(percent)) => {
                    write!(line, "{percent}%").expect("a String takes any text");
                }
                (LineText::Mode(id), Some(percent)) => {
                    let sources = LayoutSources::of(&packages, &assets);
                    sources.write(id, &[(BarTexts::PERCENT, percent)], &mut line);
                }
            }
            ui_style::set_text(&mut texts, row.line, &line);
        }
    }

    /// Writes the player's amounts into the panel's line of them as they change, as Zero Hour
    /// writes its money's line only when its amount changes.
    fn show_funds(
        (own, setup): (OwnPlayer<'_, '_>, Res<'_, PanelSetup>),
        (mut home, packages, assets): (
            ResMut<'_, PanelHome>,
            Res<'_, ClientPackages>,
            Res<'_, AssetServer>,
        ),
        mut texts: Query<'_, '_, &mut Text>,
        (mut amounts, mut line): (Local<'_, Vec<i64>>, Local<'_, String>),
    ) {
        amounts.clear();
        amounts.extend(
            setup
                .resources
                .iter()
                .map(|resource| own.amount(resource.id)),
        );
        let funds = &mut home.funds;
        if funds.shown.as_ref() == Some(&*amounts) {
            return;
        }
        line.clear();
        match &funds.text {
            LineText::Own => {
                for (at, amount) in amounts.iter().enumerate() {
                    let gap = if at == 0 { "" } else { "  " };
                    write!(line, "{gap}{amount}").expect("a String takes any text");
                }
            }
            LineText::Mode(id) => {
                let args: Vec<(&str, i64)> = (setup.resources.iter())
                    .zip(amounts.iter())
                    .map(|(resource, &amount)| (resource.name.as_str(), amount))
                    .collect();
                LayoutSources::of(&packages, &assets).write(id, &args, &mut line);
            }
        }
        ui_style::set_text(&mut texts, funds.entity, &line);
        match &mut funds.shown {
            Some(shown) => shown.clone_from(&amounts),
            None => funds.shown = Some(amounts.clone()),
        }
    }

    /// A left click on a button presses it, when its player may.
    fn click(
        click: On<'_, '_, PointerClick>,
        cells: Query<'_, '_, &ButtonCell>,
        (shown, pressable): (Res<'_, Shown>, Res<'_, Pressable>),
        mut presses: Presses<'_, '_>,
    ) {
        if click.button != PointerButton::Primary {
            return;
        }
        let (Ok(cell), Some(unit)) = (cells.get(click.entity), shown.unit) else {
            return;
        };
        if pressable.0.get(cell.at) == Some(&true) {
            presses.press(unit, shown.buttons[cell.at]);
        }
    }

    /// A key with no modifier that went down, and that no act of the keys file does, presses the
    /// shown button of that key, the first in the order of their places, when its player may; one
    /// it may not takes the key and does nothing. A key a shown button takes is the panel's alone,
    /// as the frame's other readers see no press of it.
    fn press_keys(
        (mut keys, input): (ResMut<'_, ButtonInput<KeyCode>>, Res<'_, InputMap>),
        (shown, pressable): (Res<'_, Shown>, Res<'_, Pressable>),
        mut presses: Presses<'_, '_>,
    ) {
        let Some(unit) = shown.unit else {
            return;
        };
        let keyed = shown.keyed(|key| input.take_unbound(Chord::plain(key), &mut keys));
        for (at, button) in keyed {
            if pressable.0.get(at) == Some(&true) {
                presses.press(unit, button);
            }
        }
    }

    /// The cursor over a button's cell hovers it, and off it hovers nothing.
    fn hover(over: On<'_, '_, PointerOver>, mut hovered: ResMut<'_, Hovered>) {
        hovered.0 = Some(over.entity);
    }

    fn unhover(out: On<'_, '_, PointerOut>, mut hovered: ResMut<'_, Hovered>) {
        if hovered.0 == Some(out.entity) {
            hovered.0 = None;
        }
    }

    /// A left click off the UI gives the command its target, orders it and ends the aiming: on
    /// the ground, the point of a command that takes one; on a unit other than its caster, the
    /// unit of a cast that takes one, which a click that meets none leaves aiming. A right click
    /// or the drop chord ends it.
    fn aim(
        (buttons, keys, input): (
            Res<'_, ButtonInput<MouseButton>>,
            Res<'_, ButtonInput<KeyCode>>,
            Res<'_, InputMap>,
        ),
        pointer: Pointer<'_, '_>,
        (aiming, selection): (Res<'_, AimedCommand>, Res<'_, Selection>),
        (mut orders, mut voices): (ResMut<'_, PendingOrders>, MessageWriter<'_, SelectionVoice>),
        mut mode: ResMut<'_, NextState<InputMode>>,
    ) {
        if buttons.just_pressed(MouseButton::Right) || input.pressed(Act::DropBuild, &keys) {
            mode.set_if_different(InputMode::Select);
            return;
        }
        if !buttons.just_pressed(MouseButton::Left) || pointer.is_over_ui() {
            return;
        }
        match *aiming {
            AimedCommand::Point(command) => {
                let Some(ground) = pointer.ground() else {
                    return;
                };
                let (Some(to), Some(at)) =
                    (float_num::ground_point(ground), float_num::position(ground))
                else {
                    return;
                };
                if let Some(order) = command.order(to, at, &selection) {
                    orders.push(order);
                    // An attack move and a guard answer as a move does
                    // (`pickAndPlayUnitVoiceResponse`).
                    if matches!(command, PointCommand::AttackMove | PointCommand::Guard(_)) {
                        voices.write(SelectionVoice::Move);
                    }
                }
            }
            AimedCommand::Unit { unit, slot } => {
                let Some(under) = pointer.unit_under(slice::from_ref(&unit)) else {
                    return;
                };
                let target = ActionTarget::Unit(under.id);
                orders.push(Order::one(unit, OrdersDirective::Slot { slot, target }));
            }
        }
        mode.set_if_different(InputMode::Select);
    }

    /// Ends the aiming as the input's mode leaves `InputMode::Aim`.
    fn end_aiming(mut commands: Commands<'_, '_>) {
        commands.remove_resource::<AimedCommand>();
    }

    /// A left click on a cell of the queue cancels its entry.
    fn cancel_train(
        click: On<'_, '_, PointerClick>,
        cells: Query<'_, '_, &QueueCell>,
        shown: Res<'_, Shown>,
        orders: ResMut<'_, PendingOrders>,
    ) {
        if let Ok(cell) = cells.get(click.entity) {
            let place = cell.place;
            shown.order(&click, orders, ProductionDirective::CancelTrain { place });
        }
    }

    /// Moves the panel into the control bar's windows: its amounts into the bar's line of them, its
    /// cells into its windows, made again, and its tooltip over its window of buttons; its own
    /// panel despawned.
    fn move_in(
        (bar, mut home, shown): (Res<'_, BarHomes>, ResMut<'_, PanelHome>, Res<'_, Shown>),
        (looks, names): (Res<'_, PanelLooks>, Res<'_, NameTexts<ActionId>>),
        tooltip: Single<'_, '_, Entity, With<Tooltip>>,
        mut commands: Commands<'_, '_>,
    ) {
        let cells = CellHome::Bar(BarCells {
            panel: bar.panel,
            places: bar.places.clone(),
            queue: bar.queue.clone(),
            site: bar.site,
        });
        let CellHome::Corner { root, .. } = mem::replace(&mut home.cells, cells) else {
            unreachable!("the panel moves into the bar once");
        };
        home.funds = FundsLine {
            entity: bar.funds,
            text: LineText::Mode(bar.texts.funds.clone()),
            shown: None,
        };
        commands
            .entity(*tooltip)
            .insert((ChildOf(bar.panel), OVER_BAR));
        commands.entity(root).despawn();
        commands.entity(bar.site_text).insert(SiteRow {
            line: bar.site_text,
            text: LineText::Mode(bar.texts.site.clone()),
            percent: None,
        });
        commands.entity(bar.site_cancel).observe(Self::cancel_build);
        commands
            .entity(bar.beacon)
            .remove::<InteractionDisabled>()
            .observe(Self::click_beacon);
        shown.lay(&mut commands, iter::empty(), &home.cells, &looks, &names);
    }

    /// The beacon's key starts placing the player's beacon.
    fn place_beacon(mut presses: Presses<'_, '_>) {
        presses.place_beacon();
    }

    /// A left click on the bar's window of the beacon starts placing the player's beacon.
    fn click_beacon(click: On<'_, '_, PointerClick>, mut presses: Presses<'_, '_>) {
        if click.button == PointerButton::Primary {
            presses.place_beacon();
        }
    }

    /// A left click on a site's row cancels the site.
    fn cancel_build(
        click: On<'_, '_, PointerClick>,
        shown: Res<'_, Shown>,
        orders: ResMut<'_, PendingOrders>,
    ) {
        shown.order(&click, orders, ProductionDirective::CancelBuild);
    }
}

#[cfg(test)]
mod tests;
