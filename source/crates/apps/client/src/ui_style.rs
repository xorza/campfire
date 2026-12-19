//! The look the panels and the inventory bar share: their colors, their font, the write of a line
//! of text, and the one widget of a panel and its rows.

use std::marker::PhantomData;

use bevy::camera::visibility::Visibility;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, Single};
use bevy::text::{TextColor, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{BackgroundColor, FlexDirection, Node, PositionType, UiRect, Val};

/// A line's color, bright, and dimmed, as an item the avatar cannot buy now is.
pub(crate) const TEXT: Color = Color::srgb(0.95, 0.92, 0.85);
pub(crate) const DIMMED: Color = Color::srgb(0.45, 0.45, 0.45);
/// A panel's background.
pub(crate) const BACK: Color = Color::srgba(0.05, 0.05, 0.08, 0.85);
const FONT_SIZE: f32 = 16.0;

/// The font of every line.
pub(crate) fn font() -> TextFont {
    TextFont::from_font_size(FONT_SIZE)
}

/// Sets the text of `entity` to `line`, only when it differs, so an unchanged line lays out
/// nothing again.
pub(crate) fn set_text(texts: &mut Query<'_, '_, &mut Text>, entity: Entity, line: &str) {
    if let Ok(mut text) = texts.get_mut(entity)
        && text.0 != line
    {
        line.clone_into(&mut text.0);
    }
}

/// Marks the root of a panel, which a letterbox takes out of the view, as `HideControlBar` does the
/// control bar.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct PanelRoot;

/// On the root of a panel of the window, hidden as it spawns, which the systems of `P`, its
/// plugin, find it by, as they find its line of the player's amounts by `PanelFunds<P>` and the
/// holder of its rows by `PanelRows<P>`.
#[derive(Component, Debug)]
pub(crate) struct Panel<P: 'static>(PhantomData<fn() -> P>);

/// On the line of the player's amounts of the panel of `P`.
#[derive(Component, Debug)]
pub(crate) struct PanelFunds<P: 'static>(PhantomData<fn() -> P>);

/// On the holder of the rows of the panel of `P`.
#[derive(Component, Debug)]
pub(crate) struct PanelRows<P: 'static>(PhantomData<fn() -> P>);

/// The corner of the window a panel stands in, 12 px in from its edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Corner {
    TopRight,
    BottomRight,
}

/// A row of a panel: the row, and its lines of name and of value.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PanelRow {
    pub(crate) row: Entity,
    pub(crate) name: Entity,
    pub(crate) value: Entity,
}

/// The nodes of a panel as it spawns: its root, its line of amounts and the holder of its rows.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PanelNodes {
    pub(crate) root: Entity,
    pub(crate) funds: Entity,
    pub(crate) rows: Entity,
}

/// How far a panel stands in from the window's edges, in pixels.
const PANEL_INSET: f32 = 12.0;

impl<P: Send + Sync + 'static> Panel<P> {
    /// Spawns the panel of `P`, `width` pixels wide in the window's `corner`; its nodes.
    pub(crate) fn spawn(commands: &mut Commands<'_, '_>, corner: Corner, width: f32) -> PanelNodes {
        let inset = Val::Px(PANEL_INSET);
        let (top, bottom) = match corner {
            Corner::TopRight => (inset, Val::Auto),
            Corner::BottomRight => (Val::Auto, inset),
        };
        let root = Node {
            position_type: PositionType::Absolute,
            right: inset,
            top,
            bottom,
            width: Val::Px(width),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(Val::Px(8.0)),
            row_gap: Val::Px(4.0),
            ..Node::default()
        };
        let root = commands
            .spawn((
                root,
                BackgroundColor(BACK),
                Visibility::Hidden,
                PanelRoot,
                Self(PhantomData),
            ))
            .id();
        let funds = commands
            .spawn((
                Text::default(),
                font(),
                TextColor(TEXT),
                ChildOf(root),
                PanelFunds::<P>(PhantomData),
            ))
            .id();
        let rows = Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(2.0),
            ..Node::default()
        };
        let rows = commands
            .spawn((rows, ChildOf(root), PanelRows::<P>(PhantomData)))
            .id();
        PanelNodes { root, funds, rows }
    }

    /// Shows the panel of `P` when it is hidden, and hides it when it shows.
    pub(crate) fn toggle(mut panel: Single<'_, '_, &mut Visibility, With<Self>>) {
        **panel = if **panel == Visibility::Hidden {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

impl PanelRow {
    /// A row of the panel's `rows`, of a line of `name` and an empty line of value.
    pub(crate) fn spawn(commands: &mut Commands<'_, '_>, rows: Entity, name: &str) -> Self {
        let line = Node {
            flex_direction: FlexDirection::Row,
            column_gap: Val::Px(12.0),
            ..Node::default()
        };
        let row = commands.spawn((line, ChildOf(rows))).id();
        let mut cell = |text: Text| {
            commands
                .spawn((text, font(), TextColor(TEXT), ChildOf(row)))
                .id()
        };
        let name = cell(Text::new(name));
        let value = cell(Text::default());
        Self { row, name, value }
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;
    use bevy::ecs::world::World;

    use super::*;

    #[derive(Debug)]
    struct Shown;

    #[test]
    fn a_toggle_shows_a_hidden_panel_and_hides_a_shown_one() {
        // The panel is hidden as it spawns.
        let mut world = World::new();
        world
            .run_system_once(|mut commands: Commands<'_, '_>| {
                Panel::<Shown>::spawn(&mut commands, Corner::TopRight, 280.0);
            })
            .unwrap();
        let shown = |world: &mut World| {
            let mut panel = world.query_filtered::<&Visibility, With<Panel<Shown>>>();
            *panel.single(world).unwrap() != Visibility::Hidden
        };
        assert!(!shown(&mut world));
        for open in [true, false] {
            world.run_system_once(Panel::<Shown>::toggle).unwrap();
            assert_eq!(shown(&mut world), open);
        }
    }
}
