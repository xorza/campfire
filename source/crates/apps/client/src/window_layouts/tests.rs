use std::mem;
use std::num::NonZeroU16;
use std::sync::Arc;

use bevy::app::{App, Update};
use bevy::asset::{AssetApp, AssetServer};
use bevy::camera::visibility::Visibility;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Local, Res, ResMut};
use bevy::ecs::world::World;
use bevy::image::Image;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::math::Vec2;
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::PointerButton;
use bevy::text::{EditableText, EditableTextFilter};
use bevy::text::{FontSize, TextColor, TextFont};
use bevy::ui::Checked;
use bevy::ui::widget::Text;
use bevy::ui::widget::{ImageNode, NodeImageMode, TextShadow};
use bevy::ui::{ComputedNode, InteractionDisabled, ScrollPosition, Selected, UiScale};
use bevy::ui::{Node, UiRect, Val};
use bevy::ui_widgets::{
    CheckboxPlugin, ListBoxPlugin, RadioGroupPlugin, SliderPlugin, SliderStep, SliderValue,
    TextInput, ValueChange,
};
use bevy::window::{PrimaryWindow, Window, WindowResolution};
use campfire_client_files::{
    ByState, CheckBox, ComboBox, EntryChars, EntryField, LayoutFile, LayoutWindow, ListBox,
    PanelIcon, PixelRect, RadioButton, ScrollBar, Slider, SliderBoxes, TextAlign,
    TextColor as TextColors, WindowDraw, WindowKind, WindowText,
};
use campfire_test_packages::TestMode;
use campfire_values::PackagePath;

use crate::client_packages::ClientPackages;
use crate::test_app;
use crate::window_layouts::WindowLayoutsPlugin;
use crate::window_layouts::drawn_layout::DrawnLayout;
use crate::window_layouts::drawn_list::DrawnRow;
use crate::window_layouts::drawn_window::{DrawnWindow, WindowFrame};
use crate::window_layouts::layout_sources::LayoutSources;
use crate::window_layouts::list_rows::{ListCell, ListRow, ListRows};
use crate::window_layouts::row_chosen::RowChosen;
use crate::window_layouts::row_taken::RowTaken;
use crate::window_layouts::window_state::WindowState;

fn rect(left: u16, top: u16, right: u16, bottom: u16) -> PixelRect {
    PixelRect::new(left, top, right, bottom).unwrap()
}

fn icon(left: u16, right: u16) -> PanelIcon {
    PanelIcon {
        texture: PackagePath::parse("art/buttons.ktx2").unwrap(),
        rect: rect(left, 0, right, 40),
    }
}

fn plain(parent: Option<u16>, rect: PixelRect) -> LayoutWindow {
    LayoutWindow {
        name: None,
        parent,
        rect,
        kind: WindowKind::Plain,
        draws: ByState::default(),
        text: None,
        hidden: false,
        disabled: false,
        passes: false,
    }
}

fn shade(red: u8) -> TextColors {
    TextColors {
        color: [red, 0, 0, 255],
        shadow: [0, 0, 0, 255],
    }
}

/// An 800 by 600 layout: a root filled red in a white border; a button of a bar of 8 pixel ends
/// whose highlight is a fill, centered text of 12 pixels; and a disabled text of 10 pixels 7 in
/// from its left, under the root.
fn layout() -> LayoutFile {
    let mut root = plain(None, rect(0, 0, 800, 600));
    root.draws.enabled = WindowDraw::Fill {
        color: [255, 0, 0, 255],
        border: [255; 4],
    };
    let mut button = plain(Some(0), rect(100, 500, 300, 540));
    button.kind = WindowKind::Button;
    let bar = WindowDraw::Bar {
        left: icon(0, 8),
        middle: icon(8, 16),
        right: icon(16, 24),
    };
    button.draws = ByState {
        enabled: bar.clone(),
        disabled: bar,
        hilite: WindowDraw::Fill {
            color: [0, 255, 0, 255],
            border: [0; 4],
        },
    };
    button.text = Some(WindowText {
        id: None,
        size: 12.0,
        align: TextAlign::Centered,
        shadow_offset: [1, 1],
        colors: ByState {
            enabled: shade(1),
            disabled: shade(2),
            hilite: shade(3),
        },
    });
    let mut text = plain(Some(0), rect(110, 20, 410, 60));
    text.disabled = true;
    text.text = Some(WindowText {
        id: None,
        size: 10.0,
        align: TextAlign::Left(7),
        shadow_offset: [1, 1],
        colors: ByState::default(),
    });
    let size = [800, 600].map(|edge| NonZeroU16::new(edge).unwrap());
    LayoutFile::new(size, vec![root, button, text]).unwrap()
}

/// An 800 by 600 layout of widgets under a plain root: a check box 100 by 20, its box an image
/// unchecked and another checked, its text past its box; three radio buttons, two of group 1
/// and one of group 2, each an image and another checked; a slider 90 wide from 15 to 61 of
/// boxes 6 wide 2 apart; and an entry field of 12 letters and digits.
fn widgets() -> LayoutFile {
    let root = plain(None, rect(0, 0, 800, 600));
    let mut check = plain(Some(0), rect(10, 10, 110, 30));
    let only = |draw: WindowDraw| ByState {
        enabled: draw,
        ..ByState::default()
    };
    check.kind = WindowKind::CheckBox(Box::new(CheckBox {
        unchecked: only(WindowDraw::Image(icon(0, 8))),
        checked: only(WindowDraw::Image(icon(8, 16))),
        inset: 3,
    }));
    check.text = Some(WindowText {
        id: None,
        size: 10.0,
        align: TextAlign::Left(20),
        shadow_offset: [1, 1],
        colors: ByState::default(),
    });
    let radio = |left: u16, group: u16| {
        let mut radio = plain(Some(0), rect(left, 40, left + 100, 60));
        radio.kind = WindowKind::RadioButton(Box::new(RadioButton {
            group,
            checked: WindowDraw::Image(icon(24, 32)),
        }));
        radio.draws = only(WindowDraw::Image(icon(16, 24)));
        radio
    };
    let mut slider = plain(Some(0), rect(10, 70, 100, 97));
    slider.kind = WindowKind::Slider(Box::new(Slider {
        least: 15,
        most: 61,
        thumb: [NonZeroU16::new(13).unwrap(), NonZeroU16::new(16).unwrap()],
        page_percent: 20,
        boxes: SliderBoxes {
            filled: icon(32, 38),
            empty: icon(38, 44),
            hilite: Some(icon(44, 50)),
            gap: 2,
        },
    }));
    let mut entry = plain(Some(0), rect(10, 100, 150, 124));
    entry.kind = WindowKind::EntryField(EntryField {
        most_chars: 12,
        chars: EntryChars::AlphaNumeric,
    });
    entry.draws = only(WindowDraw::Image(icon(50, 58)));
    entry.text = Some(WindowText {
        id: None,
        size: 10.0,
        align: TextAlign::Left(5),
        shadow_offset: [1, 1],
        colors: ByState::default(),
    });
    let windows = vec![
        root,
        check,
        radio(10, 1),
        radio(120, 1),
        radio(230, 2),
        slider,
        entry,
    ];
    let size = [800, 600].map(|edge| NonZeroU16::new(edge).unwrap());
    LayoutFile::new(size, windows).unwrap()
}

/// An 800 by 600 layout of lists under a plain root: a list box 400 by 100 of two columns, 25
/// and 75 percent, and a scroll bar 20 wide 2 in, of buttons 20 high and a thumb 21 high, each
/// an image and another highlighted; and a combo box 200 by 20 of a drop-down button 20 wide
/// whose list shows 5 rows at most; each of rows of 10 pixel text, 13 apart past their gap of 1,
/// 4 below the top; and a disabled copy of the list box.
fn lists() -> LayoutFile {
    let root = plain(None, rect(0, 0, 800, 600));
    let images = |left: u16| ByState {
        enabled: Some(icon(left, left + 4)),
        hilite: Some(icon(left + 4, left + 8)),
        ..ByState::default()
    };
    let selected = ByState {
        enabled: WindowDraw::Image(icon(0, 8)),
        ..ByState::default()
    };
    let list = ListBox {
        selected,
        columns: vec![25, 75],
        rows_top: 4,
        row_gap: 1,
        scroll_bar: Some(ScrollBar {
            width: 20,
            inset: 2,
            button_height: 20,
            thumb_height: 21,
            page_percent: 20,
            up: images(8),
            down: images(16),
            thumb: images(24),
        }),
        follows_end: true,
    };
    let text = WindowText {
        id: None,
        size: 10.0,
        align: TextAlign::Left(5),
        shadow_offset: [1, 1],
        colors: ByState::default(),
    };
    let mut list_box = plain(Some(0), rect(10, 200, 410, 300));
    list_box.kind = WindowKind::ListBox(Box::new(list.clone()));
    list_box.text = Some(text.clone());
    let disabled = LayoutWindow {
        disabled: true,
        kind: WindowKind::ListBox(Box::new(ListBox {
            follows_end: false,
            ..list.clone()
        })),
        ..list_box.clone()
    };
    let mut combo_box = plain(Some(0), rect(500, 200, 700, 220));
    combo_box.kind = WindowKind::ComboBox(Box::new(ComboBox {
        edit: ByState {
            enabled: WindowDraw::Image(icon(32, 40)),
            ..ByState::default()
        },
        button: images(40),
        button_width: 20,
        list: ListBox {
            columns: vec![100],
            follows_end: false,
            ..list
        },
        list_draws: ByState {
            enabled: WindowDraw::Image(icon(48, 56)),
            ..ByState::default()
        },
        most_shown: NonZeroU16::new(5).unwrap(),
    }));
    combo_box.text = Some(text);
    let size = [800, 600].map(|edge| NonZeroU16::new(edge).unwrap());
    LayoutFile::new(size, vec![root, list_box, combo_box, disabled]).unwrap()
}

/// `count` rows of two cells, `row <n>` and `cell <n>`, each red.
fn rows(count: usize) -> ListRows {
    let red = Color::srgb(1.0, 0.0, 0.0);
    (0..count)
        .map(|at| {
            ListRow::from([
                ListCell {
                    text: format!("row {at}"),
                    color: red,
                },
                ListCell {
                    text: format!("cell {at}"),
                    color: red,
                },
            ])
        })
        .collect()
}

/// An app of the layouts' plugin, of a window 1600 by 900 logical pixels at two physical pixels
/// to one, that draws `layout()` as it starts.
fn drawn() -> App {
    drawn_of(layout)
}

/// An app of the layouts' plugin and Bevy's widgets', of a window 1600 by 900 logical pixels at
/// two physical pixels to one, that draws the layout `layout` gives as it starts.
fn drawn_of(layout: fn() -> LayoutFile) -> App {
    let mut app = test_app::view();
    app.init_asset::<Image>();
    app.add_plugins((
        WindowLayoutsPlugin,
        CheckboxPlugin,
        RadioGroupPlugin,
        SliderPlugin,
        ListBoxPlugin,
    ));
    // The slider's press reads the UI's scale, which the UI's plugin, not in the test, holds.
    app.init_resource::<UiScale>();
    app.insert_resource(ClientPackages::of(&Arc::new(TestMode::Lane.packages())));
    let resolution = WindowResolution::new(3200, 1800).with_scale_factor_override(2.0);
    let window = Window {
        resolution,
        ..Window::default()
    };
    app.world_mut().spawn((window, PrimaryWindow));
    app.add_systems(
        Update,
        move |assets: Res<'_, AssetServer>,
              packages: Res<'_, ClientPackages>,
              mut commands: Commands<'_, '_>,
              mut done: Local<'_, bool>| {
            if !*done {
                let sources = LayoutSources::of(&packages, &assets);
                DrawnLayout::spawn(&mut commands, &layout(), sources);
                *done = true;
            }
        },
    );
    app.update();
    app
}

/// The rows each list told its screen of: chosen, by its place, and taken, of none.
#[derive(Resource, Debug, Default)]
struct Told(Vec<(Entity, Option<usize>)>);

fn root(app: &mut App) -> (Entity, [Entity; 3]) {
    let (root, windows) = windows(app);
    (root, [0, 1, 2].map(|place| windows[place]))
}

/// The drawn layout's root and the entity of each of its windows.
fn windows(app: &mut App) -> (Entity, Vec<Entity>) {
    let world = app.world_mut();
    let mut layouts = world.query::<(Entity, &DrawnLayout)>();
    let (root, layout) = layouts.single(world).unwrap();
    (root, layout.windows().to_vec())
}

#[test]
fn a_window_s_frame_is_its_rectangle_from_its_parent_s_corner() {
    // A root at (0, 0): its own edges; a child of (100, 500)–(300, 540) under a parent at
    // (20, 30): 80 and 470 in, 200 by 40.
    assert_eq!(
        WindowFrame::of(rect(0, 0, 800, 600), None),
        WindowFrame {
            left: 0.0,
            top: 0.0,
            width: 800.0,
            height: 600.0,
        }
    );
    assert_eq!(
        WindowFrame::of(rect(100, 500, 300, 540), Some(rect(20, 30, 700, 590))),
        WindowFrame {
            left: 80.0,
            top: 470.0,
            width: 200.0,
            height: 40.0,
        }
    );
}

#[test]
fn a_layout_is_placed_at_its_scaled_rectangles() {
    // 1600 by 900 fits 800 by 600 at 1.5, 1200 by 900, 200 in from the left.
    let mut app = drawn();
    let (root, [whole, button, text]) = root(&mut app);
    let world = app.world_mut();
    let node = |world: &mut World, entity| world.get::<Node>(entity).unwrap().clone();
    let placed = |node: &Node| [node.left, node.top, node.width, node.height];
    assert_eq!(
        placed(&node(world, root)),
        [200.0, 0.0, 1200.0, 900.0].map(Val::Px)
    );
    assert_eq!(
        placed(&node(world, whole)),
        [0.0, 0.0, 1200.0, 900.0].map(Val::Px)
    );
    // The button: 100 and 500 in, 200 by 40, each 1.5 times.
    assert_eq!(
        placed(&node(world, button)),
        [150.0, 750.0, 300.0, 60.0].map(Val::Px)
    );
    // The text 110 and 20 in, 300 by 40; its margin of 7, 10.5.
    let text_node = node(world, text);
    assert_eq!(placed(&text_node), [165.0, 30.0, 450.0, 60.0].map(Val::Px));
    assert_eq!(text_node.padding.left, Val::Px(10.5));
    // The root's fill: a border of 1.5 pixels.
    let drawn = |world: &mut World, entity| world.get::<Children>(entity).unwrap().to_vec();
    let fill = drawn(world, whole)[0];
    assert_eq!(
        world.get::<Node>(fill).unwrap().border,
        UiRect::all(Val::Px(1.5))
    );
    // The button's bar: its ends 8 × 1.5 = 12 wide, its middle's tiles at 1.5 of a layout's
    // pixel, 3 physical pixels to a texel; then its highlight's fill, then its text, 12 × 1.5 =
    // 18 pixels, its shadow 1.5 off.
    let [bar, highlight, line] = drawn(world, button)[..] else {
        panic!("a bar, a fill and a text");
    };
    let [left, middle, right] = drawn(world, bar)[..] else {
        panic!("three images");
    };
    for end in [left, right] {
        assert_eq!(world.get::<Node>(end).unwrap().width, Val::Px(12.0));
    }
    assert_eq!(
        world.get::<ImageNode>(middle).unwrap().image_mode,
        NodeImageMode::Tiled {
            tile_x: true,
            tile_y: false,
            stretch_value: 3.0,
        }
    );
    assert!(world.get::<Node>(highlight).is_some());
    assert_eq!(
        world.get::<TextFont>(line).unwrap().font_size,
        FontSize::Px(18.0)
    );
    assert_eq!(
        world.get::<TextShadow>(line).unwrap().offset,
        Vec2::splat(1.5)
    );
}

#[test]
fn a_button_shows_its_highlight_under_the_pointer_and_a_plain_window_does_not() {
    let mut app = drawn();
    let (_, [whole, button, disabled]) = root(&mut app);
    let children = |app: &mut App, entity| app.world().get::<Children>(entity).unwrap().to_vec();
    let [bar, highlight, line] = children(&mut app, button)[..] else {
        panic!("a bar, a fill and a text");
    };
    let shown = |app: &mut App, entity| *app.world().get::<Visibility>(entity).unwrap();
    let color = |app: &mut App| app.world().get::<TextColor>(line).unwrap().0;
    // At rest: the bar, in the enabled text's color.
    assert_eq!(shown(&mut app, bar), Visibility::Inherited);
    assert_eq!(shown(&mut app, highlight), Visibility::Hidden);
    assert_eq!(color(&mut app), Color::srgba_u8(1, 0, 0, 255));
    // Under the pointer: the highlight's fill, in the highlighted text's color.
    app.world_mut().entity_mut(button).insert(Hovered(true));
    app.update();
    assert_eq!(shown(&mut app, bar), Visibility::Hidden);
    assert_eq!(shown(&mut app, highlight), Visibility::Inherited);
    assert_eq!(color(&mut app), Color::srgba_u8(3, 0, 0, 255));
    // A plain window takes no highlight, and a disabled one draws disabled.
    let world = app.world();
    let window = |entity| world.get::<DrawnWindow>(entity).unwrap();
    assert_eq!(window(whole).state(false, true), WindowState::Enabled);
    assert_eq!(window(button).state(false, false), WindowState::Enabled);
    assert_eq!(window(disabled).state(true, true), WindowState::Disabled);
    assert!(world.get::<Hovered>(whole).is_none());
}

#[test]
fn a_layouts_widgets_draw_their_parts_and_change_their_own_values() {
    let mut app = drawn_of(widgets);
    let (_, windows) = windows(&mut app);
    let [_, check, radio_a, radio_b, radio_c, slider, entry] = windows[..] else {
        panic!("seven windows");
    };
    let children = |app: &mut App, entity| app.world().get::<Children>(entity).unwrap().to_vec();
    let shown = |app: &mut App, entity| *app.world().get::<Visibility>(entity).unwrap();
    // The check box's box: 3 of its 20 down, 14 square, of its 100 by 20; then its text.
    let [square, _text] = children(&mut app, check)[..] else {
        panic!("a box and a text");
    };
    let node = app.world().get::<Node>(square).unwrap();
    assert_eq!(
        [node.left, node.top, node.width, node.height],
        [
            Val::Px(0.0),
            Val::Percent(3.0 / 20.0 * 100.0),
            Val::Percent(14.0 / 100.0 * 100.0),
            Val::Percent(14.0 / 20.0 * 100.0),
        ]
    );
    let [unchecked, checked] = children(&mut app, square)[..] else {
        panic!("the box unchecked and checked");
    };
    assert_eq!(shown(&mut app, unchecked), Visibility::Inherited);
    assert_eq!(shown(&mut app, checked), Visibility::Hidden);
    // A click checks it, and a second unchecks it, each showing its box of its check.
    test_app::click(&mut app, check, PointerButton::Primary);
    assert!(app.world().get::<Checked>(check).is_some());
    assert_eq!(shown(&mut app, unchecked), Visibility::Hidden);
    assert_eq!(shown(&mut app, checked), Visibility::Inherited);
    test_app::click(&mut app, check, PointerButton::Primary);
    assert!(app.world().get::<Checked>(check).is_none());
    assert_eq!(shown(&mut app, unchecked), Visibility::Inherited);
    assert_eq!(shown(&mut app, checked), Visibility::Hidden);
    // A radio button checks itself and unchecks the others of its group alone.
    let checks = |app: &mut App| {
        [radio_a, radio_b, radio_c].map(|radio| app.world().get::<Checked>(radio).is_some())
    };
    assert_eq!(checks(&mut app), [false; 3]);
    test_app::click(&mut app, radio_a, PointerButton::Primary);
    assert_eq!(checks(&mut app), [true, false, false]);
    test_app::click(&mut app, radio_c, PointerButton::Primary);
    assert_eq!(checks(&mut app), [true, false, true]);
    test_app::click(&mut app, radio_b, PointerButton::Primary);
    assert_eq!(checks(&mut app), [false, true, true]);
    // A checked radio button shows its checked look in place of its own.
    let [own, checked_look] = children(&mut app, radio_b)[..] else {
        panic!("its own look and its checked one");
    };
    assert_eq!(shown(&mut app, own), Visibility::Hidden);
    assert_eq!(shown(&mut app, checked_look), Visibility::Inherited);
    let [own, checked_look] = children(&mut app, radio_a)[..] else {
        panic!("its own look and its checked one");
    };
    assert_eq!(shown(&mut app, own), Visibility::Inherited);
    assert_eq!(shown(&mut app, checked_look), Visibility::Hidden);
    // The slider's row: its highlight's 12 boxes, hidden, then its 11 boxes, the first 1 in,
    // then its thumb; at its least value, none filled.
    let parts = children(&mut app, slider);
    assert_eq!(parts.len(), 1 + 11 + 1);
    let (hilite, boxes, thumb) = (parts[0], &parts[1..12], parts[12]);
    assert_eq!(children(&mut app, hilite).len(), 12);
    assert_eq!(shown(&mut app, hilite), Visibility::Hidden);
    let first = app.world().get::<Node>(boxes[0]).unwrap();
    assert_eq!(first.left, Val::Percent(1.0 / 90.0 * 100.0));
    let filled = |app: &mut App| {
        (boxes.iter())
            .filter(|&&entity| {
                let image = app.world().get::<ImageNode>(entity).unwrap();
                image.rect.map(|rect| rect.min.x) == Some(32.0)
            })
            .count()
    };
    assert_eq!(filled(&mut app), 0);
    // Its value 38, halfway, fills 6 and sets its thumb halfway along what its 13 leave of 90.
    app.world_mut().entity_mut(slider).insert(SliderValue(38.0));
    app.update();
    assert_eq!(filled(&mut app), 6);
    let left = app.world().get::<Node>(thumb).unwrap().left;
    assert_eq!(left, Val::Percent(0.5 * (1.0 - 13.0 / 90.0) * 100.0));
    // Under the pointer it shows its highlight's boxes.
    app.world_mut().entity_mut(slider).insert(Hovered(true));
    app.update();
    assert_eq!(shown(&mut app, hilite), Visibility::Inherited);
    // The entry field's text is Bevy's input, holding its 12 characters at most.
    let [_, input] = children(&mut app, entry)[..] else {
        panic!("its look and its input");
    };
    let world = app.world();
    assert!(world.get::<TextInput>(input).is_some());
    assert!(world.get::<EditableTextFilter>(input).is_some());
    assert_eq!(
        world.get::<EditableText>(input).unwrap().max_characters,
        Some(12)
    );
    // While it holds the focus, a key held reads as no press; with the focus elsewhere, it reads.
    let held = |app: &mut App, focus: Option<Entity>| {
        let world = app.world_mut();
        let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::KeyA);
        let mut focused = world.resource_mut::<InputFocus>();
        match focus {
            Some(entity) => focused.set(entity, FocusCause::Navigated),
            None => focused.clear(),
        }
        app.update();
        let keys = app.world().resource::<ButtonInput<KeyCode>>();
        (
            keys.pressed(KeyCode::KeyA),
            keys.just_pressed(KeyCode::KeyA),
        )
    };
    assert_eq!(held(&mut app, Some(input)), (false, false));
    assert_eq!(held(&mut app, Some(entry)), (true, true));
    assert_eq!(held(&mut app, None), (true, true));
}

#[test]
fn a_lists_rows_scroll_and_select_and_a_combo_box_opens_its_list_below() {
    let mut app = drawn_of(lists);
    let (root, windows) = windows(&mut app);
    let [_, list, combo, disabled] = windows[..] else {
        panic!("four windows");
    };
    let children = |app: &mut App, entity| app.world().get::<Children>(entity).unwrap().to_vec();
    let shown = |app: &mut App, entity| *app.world().get::<Visibility>(entity).unwrap();
    let node = |app: &mut App, entity| app.world().get::<Node>(entity).unwrap().clone();
    // The list box: its view 4 below its top, as wide as its 400 less its scroll bar and inset,
    // 23; then its scroll bar, 2 in from its right, top and bottom.
    let [view, bar] = children(&mut app, list)[..] else {
        panic!("a view and a scroll bar");
    };
    let percent = |length: f32, whole: f32| Val::Percent(length / whole * 100.0);
    let view_node = node(&mut app, view);
    assert_eq!(
        [view_node.top, view_node.width, view_node.height],
        [
            percent(4.0, 100.0),
            percent(378.0, 400.0),
            percent(96.0, 100.0)
        ]
    );
    let bar_node = node(&mut app, bar);
    assert_eq!(
        [bar_node.left, bar_node.top, bar_node.width, bar_node.height],
        [
            percent(378.0, 400.0),
            percent(2.0, 100.0),
            percent(20.0, 400.0),
            percent(96.0, 100.0)
        ]
    );
    // Its up button at its top, its track a pixel below, to a pixel above its down button, 20
    // above its bottom; its thumb 21 of the track's 96 - 40 - 2 = 54.
    let [up, track, down] = children(&mut app, bar)[..] else {
        panic!("its buttons and its track");
    };
    let place = |app: &mut App, entity| {
        let node = node(app, entity);
        [node.top, node.height]
    };
    assert_eq!(
        place(&mut app, up),
        [percent(0.0, 96.0), percent(20.0, 96.0)]
    );
    assert_eq!(
        place(&mut app, track),
        [percent(21.0, 96.0), percent(54.0, 96.0)]
    );
    assert_eq!(
        place(&mut app, down),
        [percent(76.0, 96.0), percent(20.0, 96.0)]
    );
    let [thumb] = children(&mut app, track)[..] else {
        panic!("its thumb");
    };
    assert_eq!(
        node(&mut app, thumb).height,
        Val::Percent(21.0 / 54.0 * 100.0)
    );
    assert_eq!(app.world().get::<SliderStep>(track).unwrap().0, 0.2);
    // Each button shows its own image, and its highlight's under the pointer.
    let image_left = |app: &mut App, entity| {
        let image = app.world().get::<ImageNode>(entity).unwrap();
        image.rect.map(|rect| rect.min.x)
    };
    assert_eq!(image_left(&mut app, up), Some(8.0));
    assert_eq!(shown(&mut app, up), Visibility::Inherited);
    app.world_mut().entity_mut(up).insert(Hovered(true));
    app.update();
    assert_eq!(image_left(&mut app, up), Some(12.0));
    // Its screen's three rows: each 13 of the view's 96 high, its cells 25 and 75 percent wide,
    // each text 5 in of the rows' 378, at 1.5 its size, the layout's scale to the window.
    app.world_mut().entity_mut(list).insert(rows(3));
    app.update();
    let [highlight, first, second, _] = children(&mut app, view)[..] else {
        panic!("the selected row's look and three rows");
    };
    assert_eq!(shown(&mut app, highlight), Visibility::Hidden);
    assert_eq!(node(&mut app, second).height, percent(13.0, 96.0));
    let cells = children(&mut app, second);
    let widths: Vec<Val> = cells
        .iter()
        .map(|&cell| node(&mut app, cell).width)
        .collect();
    assert_eq!(widths, [Val::Percent(25.0), Val::Percent(75.0)]);
    assert_eq!(node(&mut app, cells[1]).padding.left, percent(5.0, 378.0));
    let [text] = children(&mut app, cells[1])[..] else {
        panic!("a cell's text");
    };
    assert_eq!(app.world().get::<Text>(text).unwrap().0, "cell 1");
    assert_eq!(
        app.world().get::<TextFont>(text).unwrap().font_size,
        FontSize::Px(15.0)
    );
    assert_eq!(app.world().get::<DrawnRow>(second).unwrap().place, 1);
    // A click selects a row and shows its look there, then another's in its place.
    test_app::click(&mut app, second, PointerButton::Primary);
    assert!(app.world().get::<Selected>(second).is_some());
    assert_eq!(shown(&mut app, highlight), Visibility::Inherited);
    assert_eq!(node(&mut app, highlight).top, percent(13.0, 96.0));
    test_app::click(&mut app, first, PointerButton::Primary);
    assert!(app.world().get::<Selected>(second).is_none());
    assert_eq!(node(&mut app, highlight).top, percent(0.0, 96.0));
    // Each choice is told to the screen, and a double click takes the row beside its choice;
    // rows of a chosen one show it selected, and tell nothing.
    app.init_resource::<Told>();
    app.add_observer(
        |chosen: On<'_, '_, RowChosen>, mut told: ResMut<'_, Told>| {
            told.0.push((chosen.entity, Some(chosen.place)));
        },
    );
    app.add_observer(|taken: On<'_, '_, RowTaken>, mut told: ResMut<'_, Told>| {
        told.0.push((taken.entity, None));
    });
    let told = |app: &mut App| mem::take(&mut app.world_mut().resource_mut::<Told>().0);
    test_app::double_click(&mut app, second);
    assert_eq!(told(&mut app), [(list, Some(1)), (list, None)]);
    app.world_mut()
        .entity_mut(list)
        .insert(rows(3).chosen_at(2));
    app.update();
    let [_, _, _, third] = children(&mut app, view)[..] else {
        panic!("the selected row's look and three rows");
    };
    assert!(app.world().get::<Selected>(third).is_some());
    assert_eq!(node(&mut app, highlight).top, percent(26.0, 96.0));
    assert_eq!(told(&mut app), []);
    // The down button scrolls a row's 13 at the scale 1.5, the up button back, no further.
    let scrolled = |app: &mut App| app.world().get::<ScrollPosition>(view).unwrap().y;
    test_app::click(&mut app, down, PointerButton::Primary);
    assert_eq!(scrolled(&mut app), 19.5);
    test_app::click(&mut app, up, PointerButton::Primary);
    test_app::click(&mut app, up, PointerButton::Primary);
    assert_eq!(scrolled(&mut app), 0.0);
    // A view 50 high of rows 150, at half a logical pixel each: it scrolls 50 at most, so at 25
    // its thumb stands halfway, and its track at 0.25 scrolls it to 37.5.
    let computed = ComputedNode {
        size: Vec2::new(100.0, 100.0),
        content_size: Vec2::new(100.0, 200.0),
        inverse_scale_factor: 0.5,
        ..ComputedNode::default()
    };
    app.world_mut()
        .entity_mut(view)
        .insert((computed, ScrollPosition(Vec2::new(0.0, 25.0))));
    app.update();
    assert_eq!(app.world().get::<SliderValue>(track).unwrap().0, 0.5);
    assert_eq!(
        node(&mut app, thumb).top,
        Val::Percent(0.5 * (1.0 - 21.0 / 54.0) * 100.0)
    );
    app.world_mut().trigger(ValueChange {
        source: track,
        value: 0.25_f32,
        is_final: true,
    });
    app.update();
    assert_eq!(scrolled(&mut app), 37.5);
    // It follows its last row: rows that come while it shows another leave it where it is, and
    // those that come while it shows its last show theirs, of 9 rows each 13 of its view's 96,
    // its view 50 high: 50 * 9 * 13 / 96 - 50 = 10.9375.
    app.world_mut().entity_mut(list).insert(rows(4));
    app.update();
    assert_eq!(scrolled(&mut app), 37.5);
    (app.world_mut().entity_mut(view)).insert(ScrollPosition(Vec2::new(0.0, 50.0)));
    app.world_mut().entity_mut(list).insert(rows(9));
    app.update();
    assert_eq!(scrolled(&mut app), 10.9375);
    // The combo box: its edit box, its button, then its drop-down, hidden, below it.
    let [edit, button, popup, edit_text] = children(&mut app, combo)[..] else {
        panic!("its edit box, its button, its drop-down and its text");
    };
    assert_eq!(node(&mut app, edit).width, percent(180.0, 200.0));
    assert_eq!(node(&mut app, button).left, percent(180.0, 200.0));
    assert_eq!(shown(&mut app, popup), Visibility::Hidden);
    // Seven rows show five, 5 * 13 + 4 = 69 high of its 20, its scroll bar shown; three, three.
    let [_, combo_view, combo_bar] = children(&mut app, popup)[..] else {
        panic!("its look, its view and its scroll bar");
    };
    app.world_mut().entity_mut(combo).insert(rows(7));
    app.update();
    assert_eq!(node(&mut app, popup).height, percent(69.0, 20.0));
    assert_eq!(shown(&mut app, combo_bar), Visibility::Inherited);
    app.world_mut().entity_mut(combo).insert(rows(3));
    app.update();
    assert_eq!(node(&mut app, popup).height, percent(43.0, 20.0));
    assert_eq!(shown(&mut app, combo_bar), Visibility::Hidden);
    // A click opens it, a choice closes it and shows its first cell in the edit box.
    test_app::click(&mut app, edit, PointerButton::Primary);
    assert_eq!(shown(&mut app, popup), Visibility::Inherited);
    let combo_rows = children(&mut app, combo_view);
    test_app::click(&mut app, combo_rows[3], PointerButton::Primary);
    assert_eq!(shown(&mut app, popup), Visibility::Hidden);
    assert_eq!(app.world().get::<Text>(edit_text).unwrap().0, "row 2");
    // A press off it closes it; one in it does not.
    test_app::click(&mut app, button, PointerButton::Primary);
    assert_eq!(shown(&mut app, popup), Visibility::Inherited);
    test_app::press(&mut app, combo_rows[1], PointerButton::Primary);
    assert_eq!(shown(&mut app, popup), Visibility::Inherited);
    test_app::press(&mut app, root, PointerButton::Primary);
    assert_eq!(shown(&mut app, popup), Visibility::Hidden);
    // A disabled list neither selects nor scrolls.
    app.world_mut().entity_mut(disabled).insert(rows(3));
    app.update();
    let [view, bar] = children(&mut app, disabled)[..] else {
        panic!("a view and a scroll bar");
    };
    let [_, _, down] = children(&mut app, bar)[..] else {
        panic!("its buttons and its track");
    };
    let [_, _, second, _] = children(&mut app, view)[..] else {
        panic!("the selected row's look and three rows");
    };
    let selected = |app: &App| app.world().get::<Selected>(second).is_some();
    let scrolled = |app: &App| app.world().get::<ScrollPosition>(view).unwrap().y;
    told(&mut app);
    test_app::double_click(&mut app, second);
    assert!(!selected(&app));
    assert_eq!(told(&mut app), []);
    test_app::click(&mut app, down, PointerButton::Primary);
    assert_eq!(scrolled(&app), 0.0);
    // Its screen enables it, with its parts, and disables it again.
    (app.world_mut().entity_mut(disabled)).remove::<InteractionDisabled>();
    app.update();
    test_app::click(&mut app, second, PointerButton::Primary);
    assert!(selected(&app));
    test_app::click(&mut app, down, PointerButton::Primary);
    assert_eq!(scrolled(&app), 19.5);
    (app.world_mut().entity_mut(disabled)).insert(InteractionDisabled);
    app.update();
    test_app::click(&mut app, down, PointerButton::Primary);
    assert_eq!(scrolled(&app), 19.5);
    // A list that does not follow its last row stays at it as rows come.
    (app.world_mut().entity_mut(view)).insert((computed, ScrollPosition(Vec2::new(0.0, 50.0))));
    app.world_mut().entity_mut(disabled).insert(rows(9));
    app.update();
    assert_eq!(scrolled(&app), 50.0);
}
