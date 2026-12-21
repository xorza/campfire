use std::fmt::Write as _;

use bevy::app::{App, Plugin, Startup, Update};
use bevy::camera::visibility::Visibility;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Allow, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::{not, resource_added, resource_exists};
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut, Single};
use bevy::picking::events::PointerClick;
use bevy::picking::pointer::PointerButton;
use bevy::text::TextColor;
use bevy::ui::widget::Text;
use bevy::ui::{Display, InteractionDisabled, Node};
use campfire_capabilities::{Directive, Order};
use campfire_client_files::PerksFile;
use campfire_common::DeclaredName;
use campfire_mode::MatchPicks;
use campfire_players::{OrderUnits, PlayerRows};
use campfire_progression::{
    BarredPerk, Learner, PerkBar, PerkBook, PlayerExperience, PlayerPerks, PlayerPoints,
    ProgressionDirective,
};
use campfire_session::PendingOrders;
use campfire_sim::Unpredicted;
use campfire_values::PerkId;

use crate::client_packages::ClientPackages;
use crate::engine_text::{EngineArg, EngineMessage, EngineText};
use crate::input_map::{Act, InputMap};
use crate::own_player::OwnPlayer;
use crate::ui_style::{self, Corner, DIMMED, Panel, PanelFunds, PanelRow, PanelRows, TEXT};
use crate::view::bar_homes::{BarHomes, BarSystems};
use crate::view::client_data::MatchPerks;
use crate::view::view_systems::ViewSystems;

/// The panel of perks, as Zero Hour's general's promotions: the perks chord, G of the engine's,
/// opens and closes it; it shows the own player's rank, its progress and its points above, then
/// each page of perks of its pick of the perks file's choice, its perks in their places' order,
/// each with its cost; a perk it may learn now is bright, one it holds says so, and any other is
/// dimmed; a click learns it (12-client.md, The perk panel by a choice).
#[derive(Debug)]
pub(crate) struct PerkPanelPlugin;

/// A row of the panel: the perk it learns, and its lines of name and state.
#[derive(Component, Debug)]
struct PerkRow {
    perk: PerkId,
    name: Entity,
    state: Entity,
}

/// The panel's rows are laid: `PerkPanelPlugin::lay` inserts it once the player's pick is known,
/// and runs only without it.
#[derive(Resource, Debug)]
struct Laid;

/// What a perk is to its player now: one it may learn for its cost, one it holds, one it may not
/// learn yet or ever, or one its panel shows not (04-capabilities/progression.md, A perk may be
/// barred).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PerkState {
    Learnable(u32),
    Held,
    Locked,
    Hidden,
}

/// What the panel reads of each player: its experience, its points and its perks.
type PlayerProgress<'w, 's> = (
    PlayerRows<'w, 's, PlayerExperience>,
    PlayerRows<'w, 's, PlayerPoints>,
    PlayerRows<'w, 's, PlayerPerks>,
);

/// The lines the panel writes, their colors, and its rows.
type RowLines<'w, 's> = (
    Query<'w, 's, &'static mut Text>,
    Query<'w, 's, &'static mut TextColor>,
    Query<'w, 's, (&'static PerkRow, &'static mut Node)>,
);

impl Plugin for PerkPanelPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, Self::spawn);
        app.add_systems(
            Update,
            (
                Self::move_in
                    .run_if(resource_added::<BarHomes>)
                    .after(BarSystems),
                Panel::<Self>::toggle.run_if(InputMap::on(&[Act::Perks])),
                Self::lay.run_if(not(resource_exists::<Laid>)),
                Self::show.run_if(resource_exists::<Laid>),
            )
                .chain()
                .after(ViewSystems),
        );
    }
}

impl PerkPanelPlugin {
    fn spawn(mut commands: Commands<'_, '_>) {
        Panel::<Self>::spawn(&mut commands, Corner::TopRight, 280.0);
    }

    /// Has the control bar's window of the perks, enabled, open and close the panel as its key
    /// does (12-client.md, The HUD's parts draw in the bar's windows).
    fn move_in(homes: Res<'_, BarHomes>, mut commands: Commands<'_, '_>) {
        commands
            .entity(homes.perks)
            .remove::<InteractionDisabled>()
            .observe(Self::press);
    }

    /// A left click on the bar's window of the perks opens or closes the panel.
    fn press(
        click: On<'_, '_, PointerClick>,
        panel: Single<'_, '_, &mut Visibility, With<Panel<Self>>>,
    ) {
        if click.button == PointerButton::Primary {
            Panel::<Self>::toggle(panel);
        }
    }

    /// Lays the own player's rows, once its pick is known: the perks of the pages of its value
    /// of the file's choice.
    fn lay(
        own: OwnPlayer<'_, '_>,
        picks: Query<'_, '_, &MatchPicks, Allow<Unpredicted>>,
        held: Res<'_, ClientPackages>,
        perks: Res<'_, MatchPerks>,
        book: Res<'_, PerkBook>,
        rows: Single<'_, '_, Entity, With<PanelRows<Self>>>,
        mut commands: Commands<'_, '_>,
    ) {
        let (Some(file), Some(player_slot)) = (perks.0.as_ref(), own.player_slot()) else {
            return;
        };
        let choices = &held.packages.data().choices;
        let picks = picks.single().ok();
        let Some(value) = picks.and_then(|picks| picks.value(choices, player_slot, &file.choice))
        else {
            return;
        };
        for perk in Self::laid(file, value, &book) {
            let name = book.names().name(perk).unwrap_or_default();
            let PanelRow { row, name, value } = PanelRow::spawn(&mut commands, *rows, name);
            commands
                .entity(row)
                .insert(PerkRow {
                    perk,
                    name,
                    state: value,
                })
                .observe(Self::learn);
        }
        commands.insert_resource(Laid);
    }

    /// Shows the own player's perks while the panel is open: each row's state, with the rank,
    /// its progress and the points above.
    fn show(
        panel: Single<'_, '_, &Visibility, With<Panel<Self>>>,
        own: OwnPlayer<'_, '_>,
        book: Res<'_, PerkBook>,
        (experience, points, holdings): PlayerProgress<'_, '_>,
        funds: Single<'_, '_, Entity, With<PanelFunds<Self>>>,
        (mut texts, mut colors, mut perk_rows): RowLines<'_, '_>,
        (text, mut line, mut xp): (Res<'_, EngineText>, Local<'_, String>, Local<'_, String>),
    ) {
        let Some(player_slot) = own.player_slot() else {
            return;
        };
        if **panel == Visibility::Hidden {
            return;
        }
        let experience = experience
            .of_player_slot(player_slot)
            .map(PlayerExperience::get);
        let rank = experience.and_then(|experience| experience.iter().next());
        let points = points
            .of_player_slot(player_slot)
            .map(|points| points.get());
        line.clear();
        if let Some(rank) = rank {
            xp.clear();
            write!(xp, "{}", rank.xp).expect("a String takes any text");
            let level = EngineArg::Count(u64::from(rank.level.get()));
            let rank = [("level", level), ("xp", EngineArg::Text(&xp))];
            text.write(EngineMessage::Rank, &rank, &mut line);
            line.push_str(" · ");
        }
        let shown = points.unwrap_or(0);
        let shown = [("points", EngineArg::Count(u64::from(shown)))];
        text.write(EngineMessage::Points, &shown, &mut line);
        ui_style::set_text(&mut texts, *funds, &line);
        let held = holdings.of_player_slot(player_slot);
        let learner = Learner {
            perks: held.map_or(&[], PlayerPerks::get),
            barred: held.map_or(&[], PlayerPerks::barred),
            points,
            experience,
        };
        for (row, mut node) in &mut perk_rows {
            let state = Self::state(&book, row.perk, learner);
            let display = if state == PerkState::Hidden {
                Display::None
            } else {
                Display::Flex
            };
            if node.display != display {
                node.display = display;
            }
            line.clear();
            match state {
                PerkState::Learnable(cost) => {
                    write!(line, "{cost}").expect("a String takes any text");
                }
                PerkState::Held => text.write(EngineMessage::Held, &[], &mut line),
                PerkState::Locked | PerkState::Hidden => {}
            }
            ui_style::set_text(&mut texts, row.state, &line);
            let color = if state == PerkState::Locked {
                DIMMED
            } else {
                TEXT
            };
            for line in [row.name, row.state] {
                if let Ok(mut held) = colors.get_mut(line) {
                    held.set_if_neq(TextColor(color));
                }
            }
        }
    }

    /// The perks of the pages of `value` in `file`, page after page, each page's in its places'
    /// order, as `book` names them; a perk the book lacks left out.
    fn laid(file: &PerksFile, value: &DeclaredName, book: &PerkBook) -> Vec<PerkId> {
        let mut laid = Vec::new();
        for page in file.pages(value) {
            let mut places: Vec<_> = page.places.iter().collect();
            places.sort_by_key(|place| place.place);
            laid.extend(
                places
                    .into_iter()
                    .filter_map(|place| book.names().named(place.perk.as_str())),
            );
        }
        laid
    }

    /// What `perk` of `book` is to a player that holds `held`.
    fn state(book: &PerkBook, perk: PerkId, held: Learner<'_>) -> PerkState {
        if held.perks.binary_search(&perk).is_ok() {
            return PerkState::Held;
        }
        let hidden = |barred: &BarredPerk| barred.perk == perk && barred.shown == PerkBar::Hidden;
        if held.barred.iter().any(hidden) {
            return PerkState::Hidden;
        }
        book.learn_cost(perk, held)
            .map_or(PerkState::Locked, PerkState::Learnable)
    }

    /// The order that learns `perk`: one of no units, which its player carries out.
    fn order(perk: PerkId) -> Order {
        Order {
            units: OrderUnits::NONE,
            directive: Directive::from(ProgressionDirective::LearnPerk { perk }),
        }
    }

    /// A left click on a row learns its perk.
    fn learn(
        click: On<'_, '_, PointerClick>,
        rows: Query<'_, '_, &PerkRow>,
        mut orders: ResMut<'_, PendingOrders>,
    ) {
        if click.button != PointerButton::Primary {
            return;
        }
        if let Ok(row) = rows.get(click.entity) {
            orders.push(Self::order(row.perk));
        }
    }
}

#[cfg(test)]
mod tests;
