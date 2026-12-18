use bevy::camera::visibility::Visibility;
use bevy::color::Color;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::{Insert, Remove};
use bevy::ecs::observer::On;
use bevy::ecs::query::{Changed, Has, Or, With};
use bevy::ecs::system::{Commands, Query};
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::events::{PointerClick, PointerPress};
use bevy::picking::pointer::PointerButton;
use bevy::text::{FontSize, LineHeight, TextColor, TextFont, TextLayout};
use bevy::ui::widget::{Text, TextShadow};
use bevy::ui::{
    AlignItems, ComputedNode, FlexDirection, GlobalZIndex, InteractionDisabled, Node, Overflow,
    PositionType, ScrollPosition, Selected, UiRect, Val,
};
use bevy::ui_widgets::{
    ListBox as ListWidget, ListItem, ReselectListRow, ScrollArea, Slider as SliderWidget,
    SliderOrientation, SliderRange, SliderStep, SliderThumb, SliderValue, TrackClick, ValueChange,
    listbox_update_selection,
};
use campfire_client_files::{ComboBox, ListBox, ScrollBar, TextAlign, WindowText};

use crate::window_layouts::drawn_part::DrawnPart;
use crate::window_layouts::layout_sources::LayoutSources;
use crate::window_layouts::list_rows::ListRows;
use crate::window_layouts::row_chosen::RowChosen;
use crate::window_layouts::row_taken::RowTaken;
use crate::window_layouts::window_parts::WindowParts;
use crate::window_layouts::window_skins::{LooksWhen, SkinsOf};

/// A list box's or a combo box's list, on its window's entity: its rows' view, which scrolls, and
/// the look of its selected row; its columns' widths in percent of its rows'; its rows' text; its
/// rows' top and pitch, its width and its height, in the layout's pixels; its layout's scale as
/// it last fitted the list, 1 until its first fit, which sizes the rows spawned before it; its
/// scroll bar; a combo box's drop-down; whether its view follows its last row; and the entities of
/// its rows and of their cells' texts (02-engine-core.md, A list's rows are its screen's).
#[derive(Component, Debug)]
pub(crate) struct DrawnList {
    view: Entity,
    highlight: Entity,
    columns: Box<[u8]>,
    text: RowText,
    rows_top: f32,
    pitch: f32,
    width: f32,
    height: f32,
    scale: f32,
    scroll: Option<DrawnScroll>,
    drop_down: Option<DropDown>,
    follows_end: bool,
    rows: Vec<Entity>,
    texts: Vec<Entity>,
}

/// A list's rows' text: its font's size, its margin in from each column's left, and its shadow's
/// offset, in the layout's pixels, its shadow black, as `drawListBoxText` draws it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RowText {
    size: f32,
    margin: f32,
    shadow_offset: Vec2,
}

/// A list's scroll bar: its node, its buttons, its track, a vertical slider from 0 at its bottom
/// to 1 at its top, and its thumb; its sizes in the layout's pixels; and its thumb's share of its
/// track's height (02-engine-core.md, A list scrolls by a slider).
#[derive(Debug)]
struct DrawnScroll {
    bar: Entity,
    up: Entity,
    track: Entity,
    down: Entity,
    thumb: Entity,
    sizes: ScrollSizes,
    thumb_share: f32,
}

/// A scroll bar's width, its inset from its list's right, top and bottom, and its buttons' and
/// its thumb's heights, in the layout's pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ScrollSizes {
    width: f32,
    inset: f32,
    button_height: f32,
    thumb_height: f32,
}

/// A combo box's drop-down: its button; its node, below the combo box, hidden until a click opens
/// it; the most rows it shows; and the combo box's height in the layout's pixels.
#[derive(Debug)]
struct DropDown {
    button: Entity,
    popup: Entity,
    most_shown: u16,
    combo_height: f32,
}

/// A list's rows' view, on its entity: the list's window.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ListView {
    list: Entity,
}

/// A row of a list, on its entity: the list's window and its place among the rows, from the top.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DrawnRow {
    pub(super) list: Entity,
    pub(super) place: usize,
}

/// A scroll button of a list, on its entity: the list's rows' view, and the way a click scrolls
/// it, a row up or down.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct ScrollButton {
    view: Entity,
    way: ScrollWay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScrollWay {
    Up,
    Down,
}

/// The line height of a row's text, Bevy's own, in its font's size.
const ROW_LINE: f32 = 1.2;

impl DrawnList {
    /// Spawns the list of the list box `list` in its window `window`, its rows of `text`, its
    /// selected row's looks among its window's `skins`.
    pub(super) fn list_box(
        commands: &mut Commands<'_, '_>,
        list: &ListBox,
        text: &WindowText,
        window: ListWindow,
        skins: &mut SkinsOf<'_>,
    ) -> Self {
        let spawned = ListSpawn {
            list,
            text,
            window,
            frame: window.entity,
            drop_down: None,
        };
        Self::spawn(commands, spawned, skins)
    }

    /// Spawns the list of the combo box `combo` in its window `window`, its rows of `text`: its
    /// edit box and its drop-down button, then its drop-down, hidden, below it, drawn over the
    /// layout, which a click on the combo box opens and closes; its looks among its window's
    /// `skins` (02-engine-core.md, A combo box opens its list below).
    pub(super) fn combo_box(
        commands: &mut Commands<'_, '_>,
        combo: &ComboBox,
        text: &WindowText,
        window: ListWindow,
        skins: &mut SkinsOf<'_>,
    ) -> Self {
        let button_width = f32::from(combo.button_width).min(window.width);
        let edit_width = window.width - button_width;
        let edit_node = Node {
            position_type: PositionType::Absolute,
            width: percent(edit_width, window.width),
            height: Val::Percent(100.0),
            ..Node::default()
        };
        let edit = commands.spawn((edit_node, ChildOf(window.entity))).id();
        skins.add(commands, LooksWhen::Always, &combo.edit, edit);
        let button_node = Node {
            position_type: PositionType::Absolute,
            left: percent(edit_width, window.width),
            width: percent(button_width, window.width),
            height: Val::Percent(100.0),
            ..Node::default()
        };
        let button = DrawnPart::spawn(
            commands,
            &combo.button,
            button_node,
            window.entity,
            skins.sources(),
        );
        let popup_node = Node {
            position_type: PositionType::Absolute,
            top: Val::Percent(100.0),
            width: Val::Percent(100.0),
            ..Node::default()
        };
        let popup = commands
            .spawn((
                popup_node,
                Visibility::Hidden,
                GlobalZIndex(1),
                ChildOf(window.entity),
            ))
            .id();
        skins.add(commands, LooksWhen::Always, &combo.list_draws, popup);
        commands.entity(window.entity).observe(Self::toggle);
        let drop_down = DropDown {
            button,
            popup,
            most_shown: combo.most_shown.get(),
            combo_height: window.height,
        };
        let spawned = ListSpawn {
            list: &combo.list,
            text,
            window,
            frame: popup,
            drop_down: Some(drop_down),
        };
        Self::spawn(commands, spawned, skins)
    }

    /// Spawns the parts of a list in its frame: its rows' view, Bevy's list box, its selected
    /// row's look under its rows, and its scroll bar; its rows and their places come as its
    /// screen gives them.
    fn spawn(
        commands: &mut Commands<'_, '_>,
        spawned: ListSpawn<'_>,
        skins: &mut SkinsOf<'_>,
    ) -> Self {
        let ListSpawn {
            list,
            text,
            window,
            frame,
            drop_down,
        } = spawned;
        let view_node = Node {
            position_type: PositionType::Absolute,
            flex_direction: FlexDirection::Column,
            overflow: Overflow::scroll_y(),
            ..Node::default()
        };
        let view = commands
            .spawn((
                view_node,
                ScrollArea,
                ListWidget,
                ListView {
                    list: window.entity,
                },
                ChildOf(frame),
            ))
            .observe(listbox_update_selection)
            .id();
        let highlight_node = Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            ..Node::default()
        };
        let highlight = commands
            .spawn((
                highlight_node,
                Visibility::Hidden,
                Pickable::IGNORE,
                ChildOf(view),
            ))
            .id();
        skins.add(commands, LooksWhen::Always, &list.selected, highlight);
        let scroll = (list.scroll_bar.as_ref())
            .map(|bar| DrawnScroll::spawn(commands, bar, view, frame, skins.sources()));
        let margin = match text.align {
            TextAlign::Left(margin) => f32::from(margin),
            TextAlign::Centered => 0.0,
        };
        Self {
            view,
            highlight,
            columns: list.columns.clone().into_boxed_slice(),
            text: RowText {
                size: text.size,
                margin,
                shadow_offset: Vec2::new(
                    f32::from(text.shadow_offset[0]),
                    f32::from(text.shadow_offset[1]),
                ),
            },
            rows_top: f32::from(list.rows_top),
            pitch: text.size * ROW_LINE + f32::from(list.row_gap),
            width: window.width,
            height: window.height,
            scale: 1.0,
            scroll,
            drop_down,
            follows_end: list.follows_end,
            rows: Vec::new(),
            texts: Vec::new(),
        }
    }

    /// Lays out each list's rows as its screen gives them, and once as it spawns: a combo box's
    /// drop-down as high as the rows it shows and its rows' top, its scroll bar shown when it
    /// holds more; its view, its rows, each a row's pitch high, the one its screen chose selected,
    /// and its scroll bar's parts in its height, their text at its layout's scale; and a list that
    /// follows its last row and showed it scrolled to the new last.
    pub(super) fn fill(
        mut lists: Query<'_, '_, FilledList<'_>, Changed<ListRows>>,
        mut nodes: Query<'_, '_, &mut Node>,
        mut views: Query<'_, '_, (&mut ScrollPosition, &ComputedNode), With<ListView>>,
        mut shown: Query<'_, '_, &mut Visibility>,
        mut commands: Commands<'_, '_>,
    ) {
        for (entity, mut list, rows, disabled) in &mut lists {
            let list = &mut *list;
            for row in list.rows.drain(..) {
                commands.entity(row).despawn();
            }
            list.texts.clear();
            let count = rows.len();
            if let Some(drop_down) = &list.drop_down {
                let shown_rows = count.min(usize::from(drop_down.most_shown));
                list.height = shown_rows as f32 * list.pitch + list.rows_top;
                let mut popup = nodes
                    .get_mut(drop_down.popup)
                    .expect("a drop-down is a node");
                popup.height = percent(list.height, drop_down.combo_height);
                if let Some(scroll) = &list.scroll {
                    let mut bar = shown.get_mut(scroll.bar).expect("a scroll bar is a node");
                    bar.set_if_neq(if count > usize::from(drop_down.most_shown) {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    });
                }
            }
            let bar_width = (list.scroll.as_ref())
                .map_or(0.0, |scroll| scroll.sizes.width + scroll.sizes.inset);
            let rows_width = (list.width - bar_width).max(0.0);
            let view_height = (list.height - list.rows_top).max(0.0);
            let mut view = nodes.get_mut(list.view).expect("a list's view is a node");
            view.top = percent(list.rows_top, list.height);
            view.width = percent(rows_width, list.width);
            view.height = percent(view_height, list.height);
            if list.follows_end && view_height > 0.0 {
                let (mut position, computed) =
                    views.get_mut(list.view).expect("a list's view scrolls");
                let size = computed.size().y * computed.inverse_scale_factor;
                let row = size * list.pitch / view_height;
                // The layout rounds its content to whole pixels, so a view at its last row
                // stands within half a row of the most it scrolls.
                if ScrollShare::of(&position, computed).most - position.y <= row / 2.0 {
                    position.y = (size * list.pitch * count as f32 / view_height - size).max(0.0);
                }
            }
            let mut highlight = nodes
                .get_mut(list.highlight)
                .expect("a list's selected row's look is a node");
            highlight.height = percent(list.pitch, view_height);
            let shadow = list.text.shadow_offset * list.scale;
            for (place, row) in rows.iter().enumerate() {
                let row_node = Node {
                    flex_direction: FlexDirection::Row,
                    flex_shrink: 0.0,
                    width: Val::Percent(100.0),
                    height: percent(list.pitch, view_height),
                    ..Node::default()
                };
                let drawn = DrawnRow {
                    list: entity,
                    place,
                };
                let row_entity = commands
                    .spawn((row_node, ListItem, drawn, ChildOf(list.view)))
                    .id();
                if disabled {
                    commands.entity(row_entity).insert(InteractionDisabled);
                }
                if rows.chosen() == Some(place) {
                    commands.entity(row_entity).insert(Selected);
                }
                for (cell, &column) in row.iter().zip(&list.columns) {
                    let column = f32::from(column);
                    let cell_node = Node {
                        width: Val::Percent(column),
                        height: Val::Percent(100.0),
                        align_items: AlignItems::Center,
                        overflow: Overflow::clip(),
                        padding: UiRect::left(percent(list.text.margin, rows_width)),
                        ..Node::default()
                    };
                    let cell_entity = commands.spawn((cell_node, ChildOf(row_entity))).id();
                    let text = commands
                        .spawn((
                            Text(cell.text.clone()),
                            TextFont::from_font_size(list.text.size * list.scale),
                            LineHeight::RelativeToFont(ROW_LINE),
                            TextLayout::no_wrap(),
                            TextColor(cell.color),
                            TextShadow {
                                offset: shadow,
                                color: Color::BLACK,
                            },
                            Pickable::IGNORE,
                            ChildOf(cell_entity),
                        ))
                        .id();
                    list.texts.push(text);
                }
                list.rows.push(row_entity);
            }
            if let Some(scroll) = &mut list.scroll {
                scroll.place(list.width, list.height, &mut nodes);
            }
        }
    }

    /// Sizes its rows' text at `scale` of its layout, the scale its later rows take.
    pub(super) fn fit(&mut self, scale: f32, parts: &mut WindowParts<'_, '_>) {
        self.scale = scale;
        for &text in &self.texts {
            if let Some((mut font, mut shadow)) = parts.text(text) {
                font.font_size = FontSize::Px(self.text.size * scale);
                shadow.offset = self.text.shadow_offset * scale;
            }
        }
    }

    /// Shows each list's selected row's look at its row, none when none is, as its rows or its
    /// selection change.
    pub(super) fn show_selected(
        lists: Query<'_, '_, &Self, Changed<Self>>,
        selected: Query<'_, '_, Has<Selected>>,
        mut nodes: Query<'_, '_, &mut Node>,
        mut shown: Query<'_, '_, &mut Visibility>,
    ) {
        for list in &lists {
            let place = list.selected(&selected);
            let mut highlight = shown
                .get_mut(list.highlight)
                .expect("a list's selected row's look is a node");
            highlight.set_if_neq(if place.is_some() {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
            if let Some(place) = place {
                let view_height = (list.height - list.rows_top).max(0.0);
                let mut node = nodes
                    .get_mut(list.highlight)
                    .expect("a list's selected row's look is a node");
                node.top = percent(place as f32 * list.pitch, view_height);
            }
        }
    }

    /// The place of its selected row among its rows, from the top, none when none is.
    pub(super) fn selected(&self, selected: &Query<'_, '_, Has<Selected>>) -> Option<usize> {
        (self.rows.iter()).position(|&row| selected.get(row).unwrap_or(false))
    }

    /// Sets each list's scroll bar's thumb and value to its rows' scroll, its top at the first
    /// row, as its rows scroll or its view or its rows' height change.
    pub(super) fn follow(
        views: Query<'_, '_, ScrolledView<'_>, Scrolled>,
        lists: Query<'_, '_, &Self>,
        values: Query<'_, '_, &SliderValue>,
        mut nodes: Query<'_, '_, &mut Node>,
        mut commands: Commands<'_, '_>,
    ) {
        for (view, position, computed) in &views {
            let Some(scroll) = lists
                .get(view.list)
                .ok()
                .and_then(|list| list.scroll.as_ref())
            else {
                continue;
            };
            let value = ScrollShare::of(position, computed).value;
            let slider = values.get(scroll.track).expect("a track is a slider");
            if slider.0 != value {
                commands.entity(scroll.track).insert(SliderValue(value));
            }
            let mut thumb = nodes.get_mut(scroll.thumb).expect("a thumb is a node");
            thumb.top = Val::Percent((1.0 - value) * (1.0 - scroll.thumb_share) * 100.0);
        }
    }

    /// Scrolls a list's rows to where a drag or a click puts its scroll bar's thumb.
    fn drag(
        change: On<'_, '_, ValueChange<f32>>,
        tracks: Query<'_, '_, &ScrollTrack>,
        mut views: Query<'_, '_, (&mut ScrollPosition, &ComputedNode)>,
    ) {
        let track = tracks.get(change.source).expect("a track scrolls its list");
        let (mut position, computed) = views.get_mut(track.view).expect("a list's view scrolls");
        let most = ScrollShare::of(&position, computed).most;
        position.y = (1.0 - change.value.clamp(0.0, 1.0)) * most;
    }

    /// Opens or closes a combo box's drop-down as a click on it, off its drop-down, comes.
    fn toggle(
        click: On<'_, '_, PointerClick>,
        lists: Query<'_, '_, (&Self, Has<InteractionDisabled>)>,
        parents: Query<'_, '_, &ChildOf>,
        mut shown: Query<'_, '_, &mut Visibility>,
    ) {
        let Ok((list, disabled)) = lists.get(click.entity) else {
            return;
        };
        let Some(drop_down) = &list.drop_down else {
            return;
        };
        let target = click.original_event_target();
        if disabled || within(target, drop_down.popup, &parents) {
            return;
        }
        let mut visibility = shown
            .get_mut(drop_down.popup)
            .expect("a drop-down is a node");
        let next = if *visibility == Visibility::Hidden {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        *visibility = next;
    }

    /// Closes each open drop-down a press off its combo box comes on, once, as the press first
    /// comes.
    pub(super) fn close_off(
        press: On<'_, '_, PointerPress>,
        lists: Query<'_, '_, (Entity, &Self)>,
        parents: Query<'_, '_, &ChildOf>,
        mut shown: Query<'_, '_, &mut Visibility>,
    ) {
        let target = press.original_event_target();
        if press.entity != target {
            return;
        }
        for (combo, list) in &lists {
            if let Some(drop_down) = &list.drop_down
                && !within(target, combo, &parents)
            {
                let mut visibility = shown
                    .get_mut(drop_down.popup)
                    .expect("a drop-down is a node");
                visibility.set_if_neq(Visibility::Hidden);
            }
        }
    }

    /// Closes a combo box's drop-down as a row of it is chosen, and tells a list's screen of its
    /// chosen row.
    pub(super) fn chosen(
        change: On<'_, '_, ValueChange<Entity>>,
        views: Query<'_, '_, &ListView>,
        lists: Query<'_, '_, &Self>,
        rows: Query<'_, '_, &DrawnRow>,
        mut shown: Query<'_, '_, &mut Visibility>,
        mut commands: Commands<'_, '_>,
    ) {
        Self::close(change.source, &views, &lists, &mut shown);
        if let Ok(&DrawnRow { list, place }) = rows.get(change.value) {
            commands.trigger(RowChosen {
                entity: list,
                place,
            });
        }
    }

    /// Disables a list's parts with its window: each of its rows, its scroll bar's and its
    /// drop-down's button, and closes its drop-down.
    pub(super) fn disable(
        disabled: On<'_, '_, Insert<InteractionDisabled>>,
        lists: Query<'_, '_, &Self>,
        mut parts: Query<'_, '_, &mut DrawnPart>,
        mut shown: Query<'_, '_, &mut Visibility>,
        mut commands: Commands<'_, '_>,
    ) {
        let Ok(list) = lists.get(disabled.entity) else {
            return;
        };
        for part in list.parts() {
            commands.entity(part).insert(InteractionDisabled);
            if let Ok(mut part) = parts.get_mut(part) {
                part.set_changed();
            }
        }
        if let Some(drop_down) = &list.drop_down {
            let mut visibility = shown
                .get_mut(drop_down.popup)
                .expect("a drop-down is a node");
            visibility.set_if_neq(Visibility::Hidden);
        }
    }

    /// Enables a list's parts with its window, as `disable` disables them.
    pub(super) fn enable(
        enabled: On<'_, '_, Remove<InteractionDisabled>>,
        lists: Query<'_, '_, &Self>,
        mut parts: Query<'_, '_, &mut DrawnPart>,
        mut commands: Commands<'_, '_>,
    ) {
        let Ok(list) = lists.get(enabled.entity) else {
            return;
        };
        for part in list.parts() {
            commands.entity(part).try_remove::<InteractionDisabled>();
            if let Ok(mut part) = parts.get_mut(part) {
                part.set_changed();
            }
        }
    }

    /// Its parts that take input: its rows, its scroll bar's buttons, track and thumb, and its
    /// drop-down's button.
    fn parts(&self) -> impl Iterator<Item = Entity> {
        let scroll = (self.scroll.iter())
            .flat_map(|scroll| [scroll.up, scroll.track, scroll.down, scroll.thumb]);
        let button = self.drop_down.as_ref().map(|drop_down| drop_down.button);
        (self.rows.iter().copied()).chain(scroll).chain(button)
    }

    /// Closes a combo box's drop-down as its selected row is chosen again.
    pub(super) fn rechosen(
        reselect: On<'_, '_, ReselectListRow>,
        views: Query<'_, '_, &ListView>,
        lists: Query<'_, '_, &Self>,
        mut shown: Query<'_, '_, &mut Visibility>,
    ) {
        Self::close(reselect.source, &views, &lists, &mut shown);
    }

    /// Closes the drop-down of the combo box whose rows' view is `view`; none for a list box.
    fn close(
        view: Entity,
        views: &Query<'_, '_, &ListView>,
        lists: &Query<'_, '_, &Self>,
        shown: &mut Query<'_, '_, &mut Visibility>,
    ) {
        let Ok(view) = views.get(view) else {
            return;
        };
        let list = lists.get(view.list).expect("a view's list is drawn");
        if let Some(drop_down) = &list.drop_down {
            let mut visibility = shown
                .get_mut(drop_down.popup)
                .expect("a drop-down is a node");
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}

/// A list as its rows fill it: its window, itself, its rows, and whether its window is disabled.
type FilledList<'a> = (
    Entity,
    &'a mut DrawnList,
    &'a ListRows,
    Has<InteractionDisabled>,
);

/// A list's window as its list spawns: its entity, and its width and height in the layout's
/// pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ListWindow {
    pub(super) entity: Entity,
    pub(super) width: f32,
    pub(super) height: f32,
}

/// What a list spawns of: its list, its window's text, which its rows take, its window, the node
/// it draws in, its window's or its drop-down's, and a combo box's drop-down.
#[derive(Debug)]
struct ListSpawn<'a> {
    list: &'a ListBox,
    text: &'a WindowText,
    window: ListWindow,
    frame: Entity,
    drop_down: Option<DropDown>,
}

/// A scroll bar's track, on its entity: its list's rows' view, which it scrolls.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct ScrollTrack {
    view: Entity,
}

/// What a list's scroll bar follows of its rows' view: its list, its scroll and its size.
type ScrolledView<'a> = (&'a ListView, &'a ScrollPosition, &'a ComputedNode);

/// A view whose scroll or size changed.
type Scrolled = Or<(Changed<ScrollPosition>, Changed<ComputedNode>)>;

/// What a list's rows' view scrolls: the share of its scroll from its bottom, 1 at its top, and
/// the most it scrolls, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ScrollShare {
    value: f32,
    most: f32,
}

impl ScrollShare {
    /// The share of a view of `computed` scrolled to `position`: 1, at its top, for a view whose
    /// rows fit.
    fn of(position: &ScrollPosition, computed: &ComputedNode) -> Self {
        let size = computed.size().y * computed.inverse_scale_factor;
        let content = computed.content_size().y * computed.inverse_scale_factor;
        let most = (content - size).max(0.0);
        let value = if most > 0.0 {
            1.0 - (position.y / most).clamp(0.0, 1.0)
        } else {
            1.0
        };
        Self { value, most }
    }
}

impl DrawnScroll {
    /// Spawns the scroll bar `bar` of the list whose rows' view is `view` in `frame`, its parts'
    /// places as its list's rows lay out.
    fn spawn(
        commands: &mut Commands<'_, '_>,
        bar: &ScrollBar,
        view: Entity,
        frame: Entity,
        sources: LayoutSources<'_>,
    ) -> Self {
        let absolute = Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            ..Node::default()
        };
        let bar_entity = commands.spawn((absolute.clone(), ChildOf(frame))).id();
        let button = |commands: &mut Commands<'_, '_>, icons, way| {
            let part = DrawnPart::spawn(commands, icons, absolute.clone(), bar_entity, sources);
            commands
                .entity(part)
                .insert(ScrollButton { view, way })
                .observe(ScrollButton::press);
            part
        };
        let up = button(commands, &bar.up, ScrollWay::Up);
        let track = commands
            .spawn((
                absolute.clone(),
                SliderWidget {
                    track_click: TrackClick::Step,
                    orientation: SliderOrientation::Vertical,
                },
                SliderRange::new(0.0, 1.0),
                SliderValue(1.0),
                SliderStep(f32::from(bar.page_percent) / 100.0),
                ScrollTrack { view },
                ChildOf(bar_entity),
            ))
            .observe(DrawnList::drag)
            .id();
        let thumb = DrawnPart::spawn(commands, &bar.thumb, absolute.clone(), track, sources);
        commands.entity(thumb).insert(SliderThumb);
        let down = button(commands, &bar.down, ScrollWay::Down);
        Self {
            bar: bar_entity,
            up,
            track,
            down,
            thumb,
            sizes: ScrollSizes {
                width: f32::from(bar.width),
                inset: f32::from(bar.inset),
                button_height: f32::from(bar.button_height),
                thumb_height: f32::from(bar.thumb_height),
            },
            thumb_share: 0.0,
        }
    }

    /// Places its parts in a list `width` by `height`: itself `inset` in from the list's right,
    /// top and bottom; its up button at its top, its down button at its bottom, and its track
    /// between them, a pixel from each, as `GadgetListboxCreateScrollbar` places them; and its
    /// thumb's height in its track.
    fn place(&mut self, width: f32, height: f32, nodes: &mut Query<'_, '_, &mut Node>) {
        let ScrollSizes {
            width: bar_width,
            inset,
            button_height,
            thumb_height,
        } = self.sizes;
        let bar_height = (height - 2.0 * inset).max(0.0);
        let track_height = (bar_height - 2.0 * button_height - 2.0).max(0.0);
        let mut set = |entity: Entity, top: f32, part_height: f32| {
            let mut node = nodes
                .get_mut(entity)
                .expect("a scroll bar's part is a node");
            node.top = percent(top, bar_height);
            node.height = percent(part_height, bar_height);
        };
        set(self.up, 0.0, button_height);
        set(self.track, button_height + 1.0, track_height);
        set(self.down, bar_height - button_height, button_height);
        let mut bar = nodes.get_mut(self.bar).expect("a scroll bar is a node");
        bar.left = percent(width - inset - bar_width, width);
        bar.top = percent(inset, height);
        bar.width = percent(bar_width, width);
        bar.height = percent(bar_height, height);
        self.thumb_share = if track_height > 0.0 {
            (thumb_height / track_height).min(1.0)
        } else {
            1.0
        };
        let mut thumb = nodes.get_mut(self.thumb).expect("a thumb is a node");
        thumb.height = Val::Percent(self.thumb_share * 100.0);
    }
}

impl ScrollButton {
    /// Scrolls its list's rows a row's pitch, at its layout's scale, its way, but in a disabled
    /// list; Bevy keeps the scroll within its rows.
    fn press(
        click: On<'_, '_, PointerClick>,
        buttons: Query<'_, '_, (&Self, Has<InteractionDisabled>)>,
        views: Query<'_, '_, &ListView>,
        lists: Query<'_, '_, &DrawnList>,
        mut positions: Query<'_, '_, &mut ScrollPosition>,
    ) {
        let (button, disabled) = buttons.get(click.entity).expect("a scroll button is one");
        if disabled {
            return;
        }
        let view = views
            .get(button.view)
            .expect("a scroll button's view is one");
        let list = lists.get(view.list).expect("a view's list is drawn");
        let step = list.pitch * list.scale;
        let mut position = positions
            .get_mut(button.view)
            .expect("a list's view scrolls");
        position.y = match button.way {
            ScrollWay::Up => (position.y - step).max(0.0),
            ScrollWay::Down => position.y + step,
        };
    }
}

impl DrawnRow {
    /// Marks a row's list to show its selection again as the row is selected.
    pub(super) fn select(
        selected: On<'_, '_, Insert<Selected>>,
        rows: Query<'_, '_, &Self>,
        mut lists: Query<'_, '_, &mut DrawnList>,
    ) {
        Self::mark(selected.entity, &rows, &mut lists);
    }

    /// Marks a row's list to show its selection again as the row is no longer selected.
    pub(super) fn deselect(
        deselected: On<'_, '_, Remove<Selected>>,
        rows: Query<'_, '_, &Self>,
        mut lists: Query<'_, '_, &mut DrawnList>,
    ) {
        Self::mark(deselected.entity, &rows, &mut lists);
    }

    /// Tells a list's screen of a row double-clicked, but in a disabled list.
    pub(super) fn take(
        click: On<'_, '_, PointerClick>,
        rows: Query<'_, '_, (&Self, Has<InteractionDisabled>)>,
        mut commands: Commands<'_, '_>,
    ) {
        if let Ok((row, false)) = rows.get(click.entity)
            && click.button == PointerButton::Primary
            && click.count == 2
        {
            commands.trigger(RowTaken { entity: row.list });
        }
    }

    fn mark(row: Entity, rows: &Query<'_, '_, &Self>, lists: &mut Query<'_, '_, &mut DrawnList>) {
        if let Ok(row) = rows.get(row)
            && let Ok(mut list) = lists.get_mut(row.list)
        {
            list.set_changed();
        }
    }
}

/// Whether `entity` is `ancestor` or under it.
fn within(entity: Entity, ancestor: Entity, parents: &Query<'_, '_, &ChildOf>) -> bool {
    entity == ancestor
        || parents
            .iter_ancestors(entity)
            .any(|above| above == ancestor)
}

/// `length` as a percent of `whole`, none of a whole of none.
fn percent(length: f32, whole: f32) -> Val {
    if whole > 0.0 {
        Val::Percent(length / whole * 100.0)
    } else {
        Val::Percent(0.0)
    }
}
