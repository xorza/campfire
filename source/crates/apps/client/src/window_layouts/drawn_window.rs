use bevy::camera::visibility::Visibility;
use bevy::color::Color;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::{Insert, Remove};
use bevy::ecs::observer::On;
use bevy::ecs::query::{Changed, Has, Or, With};
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::InputFocus;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::hover::Hovered;
use bevy::text::{
    EditableText, EditableTextFilter, FontSize, Justify, TextColor, TextFont, TextLayout,
};
use bevy::ui::widget::{ImageNode, Text, TextShadow};
use bevy::ui::{
    AlignItems, Checked, InteractionDisabled, JustifyContent, Node, PositionType, Selected, Val,
};
use bevy::ui_widgets::{Checkbox, RadioButton, TextInput, checkbox_self_update};
use campfire_client_files::{
    ByState, LayoutWindow, PixelRect, TextAlign, TextColor as TextColors, WindowKind, WindowText,
};

use crate::window_layouts::drawn_list::{DrawnList, ListWindow};
use crate::window_layouts::drawn_slider::DrawnSlider;
use crate::window_layouts::layout_sources::LayoutSources;
use crate::window_layouts::list_rows::ListRows;
use crate::window_layouts::window_parts::WindowParts;
use crate::window_layouts::window_skins::{LooksWhen, SkinsOf, WindowSkins, srgba};
use crate::window_layouts::window_state::WindowState;

/// A window of a drawn layout, on its entity: its frame, whether the pointer highlights it, its
/// skins and its text (02-engine-core.md, What a window draws). Bevy's `InteractionDisabled`
/// beside it disables it, with its widget's parts.
#[derive(Component, Debug)]
pub(crate) struct DrawnWindow {
    frame: WindowFrame,
    hovers: bool,
    skins: WindowSkins,
    text: Option<DrawnText>,
}

/// A window's rectangle in its layout's pixels: its left and top edges from its parent's, or the
/// layout's for a root, and its width and height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WindowFrame {
    pub(crate) left: f32,
    pub(crate) top: f32,
    pub(crate) width: f32,
    pub(crate) height: f32,
}

/// A window's text: the child that shows it, its font's size and its shadow's offset in the
/// layout's pixels, its margin from the left, none for a centered text, and its colors in each
/// state.
#[derive(Debug)]
pub(crate) struct DrawnText {
    pub(crate) entity: Entity,
    size: f32,
    margin: Option<f32>,
    shadow_offset: Vec2,
    shades: ByState<TextShade>,
}

/// A text's color and its shadow's.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct TextShade {
    color: Color,
    shadow: Color,
}

impl DrawnWindow {
    /// Takes back every key's press while an entry field holds the focus, so what the player
    /// types there reaches no chord: Bevy's text input reads the keyboard's messages, which this
    /// leaves, not the keys' state (control-bar.md, Chat).
    pub(crate) fn hold_keys(
        focus: Res<'_, InputFocus>,
        fields: Query<'_, '_, (), With<EditableText>>,
        mut keys: ResMut<'_, ButtonInput<KeyCode>>,
    ) {
        if focus.get().is_some_and(|entity| fields.contains(entity)) {
            keys.reset_all();
        }
    }

    /// Spawns the window `window`, whose parent's rectangle is `parent_rect`, none for a root, as
    /// a child of `parent`, hidden when it starts hidden, passing the pointer when it passes: its
    /// skins, a check box's box, a slider's
    /// boxes, then its text, so its own children, spawned after, draw over them; a widget is made
    /// Bevy's widget of its kind, which takes no input when the window is disabled
    /// (02-engine-core.md, Widgets are Bevy's).
    pub(crate) fn spawn(
        commands: &mut Commands<'_, '_>,
        window: &LayoutWindow,
        parent_rect: Option<PixelRect>,
        parent: Entity,
        sources: LayoutSources<'_>,
    ) -> Entity {
        let justify = match window.text.as_ref().map(|text| text.align) {
            Some(TextAlign::Left(_)) => JustifyContent::FlexStart,
            Some(TextAlign::Centered) | None => JustifyContent::Center,
        };
        let node = Node {
            position_type: PositionType::Absolute,
            align_items: AlignItems::Center,
            justify_content: justify,
            ..Node::default()
        };
        let shown = if window.hidden {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        let entity = commands.spawn((node, shown, ChildOf(parent))).id();
        if window.passes {
            commands.entity(entity).insert(Pickable::IGNORE);
        }
        let hovers = window.kind.hovers();
        if hovers {
            commands.entity(entity).insert(Hovered::default());
        }
        let frame = WindowFrame::of(window.rect, parent_rect);
        let mut skins = SkinsOf::new(sources);
        let own = match window.kind {
            WindowKind::RadioButton(_) => LooksWhen::Unchecked,
            _ => LooksWhen::Always,
        };
        skins.add(commands, own, &window.draws, entity);
        match &window.kind {
            WindowKind::Plain | WindowKind::Button | WindowKind::EntryField(_) => {}
            WindowKind::CheckBox(check) => {
                let inset = f32::from(check.inset);
                let side = frame.height - 2.0 * inset;
                let node = Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Percent(inset / frame.height * 100.0),
                    width: Val::Percent(side / frame.width * 100.0),
                    height: Val::Percent(side / frame.height * 100.0),
                    ..Node::default()
                };
                let square = commands.spawn((node, ChildOf(entity))).id();
                skins.add(commands, LooksWhen::Unchecked, &check.unchecked, square);
                skins.add(commands, LooksWhen::Checked, &check.checked, square);
                commands
                    .entity(entity)
                    .insert(Checkbox)
                    .observe(checkbox_self_update);
            }
            WindowKind::RadioButton(radio) => {
                let checked = ByState {
                    enabled: radio.checked.clone(),
                    disabled: radio.checked.clone(),
                    hilite: radio.checked.clone(),
                };
                skins.add(commands, LooksWhen::Checked, &checked, entity);
                commands.entity(entity).insert(RadioButton);
            }
            WindowKind::Slider(slider) => {
                let drawn = DrawnSlider::spawn(commands, slider, window.rect, entity, sources);
                commands.entity(entity).insert(drawn);
            }
            WindowKind::ListBox(_) | WindowKind::ComboBox(_) => {
                let text = window
                    .text
                    .as_ref()
                    .expect("a list's layout gives its rows a text");
                let list_window = ListWindow {
                    entity,
                    width: frame.width,
                    height: frame.height,
                };
                let list = match &window.kind {
                    WindowKind::ComboBox(combo) => {
                        DrawnList::combo_box(commands, combo, text, list_window, &mut skins)
                    }
                    WindowKind::ListBox(list) => {
                        DrawnList::list_box(commands, list, text, list_window, &mut skins)
                    }
                    _ => unreachable!("the arm takes lists alone"),
                };
                commands.entity(entity).insert((list, ListRows::default()));
            }
        }
        // A list box's text is its rows', which its list draws.
        let text = (window.text.as_ref())
            .filter(|_| !matches!(window.kind, WindowKind::ListBox(_)))
            .map(|text| DrawnText::spawn(commands, text, &window.kind, entity, sources));
        commands.entity(entity).insert(Self {
            frame,
            hovers,
            skins: skins.finish(),
            text,
        });
        // Once its list is in place, which disables its parts with it.
        if window.disabled {
            commands.entity(entity).insert(InteractionDisabled);
        }
        entity
    }

    /// The window's text, none for a window of none.
    pub(crate) const fn text(&self) -> Option<&DrawnText> {
        self.text.as_ref()
    }

    /// Its rectangle in its layout's pixels, from its parent's left and top.
    pub(crate) const fn frame(&self) -> WindowFrame {
        self.frame
    }

    /// Moves the window to stand `left` and `top` of its parent's, in its layout's pixels, where
    /// its layout's next fit, which `DrawnLayout::refit` asks for, places it.
    pub(crate) const fn move_to(&mut self, left: f32, top: f32) {
        self.frame.left = left;
        self.frame.top = top;
    }

    /// The state the window draws, of one `disabled` or not, highlighted when `hovered` and the
    /// pointer highlights it.
    pub(crate) const fn state(&self, disabled: bool, hovered: bool) -> WindowState {
        if disabled {
            WindowState::Disabled
        } else if self.hovers && hovered {
            WindowState::Hilite
        } else {
            WindowState::Enabled
        }
    }

    /// Draws the window in every state with `image` alone, in place of its skins, as a screen
    /// shows a picture of its own in it.
    pub(crate) fn draw_image(
        &mut self,
        commands: &mut Commands<'_, '_>,
        window: Entity,
        image: ImageNode,
    ) {
        self.skins.draw_image(commands, window, image);
    }

    /// Spawns a node, hidden, over the window's own look and under its text and its child windows,
    /// which a screen draws a picture of its own in, at its place of the window `window`.
    pub(crate) fn add_picture(&self, commands: &mut Commands<'_, '_>, window: Entity) -> Entity {
        let node = Node {
            position_type: PositionType::Absolute,
            ..Node::default()
        };
        let picture = commands
            .spawn((node, ImageNode::default(), Visibility::Hidden))
            .id();
        (commands.entity(window)).insert_children(self.skins.count(), &[picture]);
        picture
    }

    /// Colors the window's text `color` in every state, its shadows kept, as a screen colors a
    /// player's line in its color.
    pub(crate) fn color_text(&mut self, color: Color) {
        if let Some(text) = &mut self.text {
            for shade in [
                &mut text.shades.enabled,
                &mut text.shades.disabled,
                &mut text.shades.hilite,
            ] {
                shade.color = color;
            }
        }
    }

    /// Sizes the window and its parts at `scale` of its layout, its tiles at `scale_factor` of
    /// the window's physical pixels to a logical one, as a tile counts the physical pixels it
    /// covers.
    pub(crate) fn fit(
        &self,
        window: Entity,
        scale: f32,
        scale_factor: f32,
        parts: &mut WindowParts<'_, '_>,
    ) {
        let px = |length: f32| Val::Px(length * scale);
        if let Some(mut node) = parts.node(window) {
            let WindowFrame {
                left,
                top,
                width,
                height,
            } = self.frame;
            node.left = px(left);
            node.top = px(top);
            node.width = px(width);
            node.height = px(height);
            node.padding.left = px(self
                .text
                .as_ref()
                .and_then(|text| text.margin)
                .unwrap_or(0.0));
        }
        self.skins.fit(scale, scale_factor, parts);
        if let Some(text) = &self.text
            && let Some((mut font, mut shadow)) = parts.text(text.entity)
        {
            font.font_size = FontSize::Px(text.size * scale);
            shadow.offset = text.shadow_offset * scale;
        }
    }

    /// Shows each window's skins and text colors of its state, checked or not, and a slider's
    /// highlight, as it spawns, changes, is checked or disabled, or the pointer comes over or
    /// leaves it.
    pub(crate) fn show(
        windows: Query<'_, '_, ShownWindow<'_>, Restyled>,
        mut shown: Query<'_, '_, &mut Visibility>,
        mut texts: Query<'_, '_, (&mut TextColor, &mut TextShadow)>,
    ) {
        for (window, disabled, hovered, checked, slider) in &windows {
            let state = window.state(disabled, hovered.is_some_and(Hovered::get));
            window.skins.show(state, checked, &mut shown);
            if let Some(slider) = slider {
                slider.show_hilite(state == WindowState::Hilite, &mut shown);
            }
            if let Some(text) = &window.text
                && let Ok((mut color, mut shadow)) = texts.get_mut(text.entity)
            {
                let shade = state.of(&text.shades);
                color.set_if_neq(TextColor(shade.color));
                if shadow.color != shade.shadow {
                    shadow.color = shade.shadow;
                }
            }
        }
    }

    /// Shows each combo box's selected row's first cell in its edit box, its window's text, as its
    /// rows or its selection change; a list box's window holds no text of its own
    /// (02-engine-core.md, A combo box opens its list below).
    pub(super) fn show_choice(
        lists: Query<'_, '_, (&Self, &DrawnList, &ListRows), Changed<DrawnList>>,
        selected: Query<'_, '_, Has<Selected>>,
        mut texts: Query<'_, '_, &mut Text>,
    ) {
        for (window, list, rows) in &lists {
            let Some(text) = &window.text else {
                continue;
            };
            let mut shown = texts
                .get_mut(text.entity)
                .expect("a combo box's text is one");
            let first = (list.selected(&selected).and_then(|place| rows.get(place)))
                .and_then(|row| row.iter().next())
                .map_or("", |cell| cell.text.as_str());
            if shown.0 != first {
                first.clone_into(&mut shown.0);
            }
        }
    }

    /// Marks a window to show again as it is checked or disabled.
    pub(crate) fn recheck(
        checked: On<'_, '_, Insert<(Checked, InteractionDisabled)>>,
        mut windows: Query<'_, '_, &mut Self>,
    ) {
        if let Ok(mut window) = windows.get_mut(checked.entity) {
            window.set_changed();
        }
    }

    /// Marks a window to show again as it is no longer checked or disabled.
    pub(crate) fn uncheck(
        unchecked: On<'_, '_, Remove<(Checked, InteractionDisabled)>>,
        mut windows: Query<'_, '_, &mut Self>,
    ) {
        if let Ok(mut window) = windows.get_mut(unchecked.entity) {
            window.set_changed();
        }
    }
}

/// What a window's show reads: the window, whether it is disabled, its pointer's hover, whether it
/// is checked, and its slider's parts, for a slider.
type ShownWindow<'a> = (
    &'a DrawnWindow,
    Has<InteractionDisabled>,
    Option<&'a Hovered>,
    Has<Checked>,
    Option<&'a DrawnSlider>,
);

/// A window whose look or whose pointer's hover changed, as its check marks its look.
type Restyled = Or<(Changed<DrawnWindow>, Changed<Hovered>)>;

impl WindowFrame {
    /// The frame of a window of `rect` under a parent of `parent`, none for a root.
    pub(crate) fn of(rect: PixelRect, parent: Option<PixelRect>) -> Self {
        let [left, top, right, bottom] = rect.edges().map(f32::from);
        let [origin_left, origin_top] = parent.map_or([0.0; 2], |parent| {
            let [left, top, _, _] = parent.edges().map(f32::from);
            [left, top]
        });
        Self {
            left: left - origin_left,
            top: top - origin_top,
            width: right - left,
            height: bottom - top,
        }
    }
}

impl DrawnText {
    /// Spawns `text` in the window `window` of the kind `kind`: an entry field's, Bevy's text
    /// input, empty, holding its most characters of its set, focused by a click; another's, its
    /// package's text, none for a text its screen gives.
    fn spawn(
        commands: &mut Commands<'_, '_>,
        text: &WindowText,
        kind: &WindowKind,
        window: Entity,
        sources: LayoutSources<'_>,
    ) -> Self {
        let shade = |colors: TextColors| TextShade {
            color: srgba(colors.color),
            shadow: srgba(colors.shadow),
        };
        let justify = match text.align {
            TextAlign::Centered => Justify::Center,
            TextAlign::Left(_) => Justify::Left,
        };
        let shown = (
            TextFont::from_font_size(text.size),
            TextLayout::justify(justify),
            TextColor(srgba(text.colors.enabled.color)),
            TextShadow::default(),
            ChildOf(window),
        );
        let entity = if let WindowKind::EntryField(field) = kind {
            let editable = EditableText {
                max_characters: Some(usize::from(field.most_chars)),
                ..EditableText::default()
            };
            let chars = field.chars;
            let node = Node {
                flex_grow: 1.0,
                ..Node::default()
            };
            let filter = EditableTextFilter::new(move |char| chars.takes(char));
            (commands.spawn((shown, node, TextInput, editable, filter))).id()
        } else {
            let line = (text.id.as_ref()).map_or_else(String::new, |id| sources.text(id));
            commands.spawn((shown, Text(line))).id()
        };
        Self {
            entity,
            size: text.size,
            margin: match text.align {
                TextAlign::Centered => None,
                TextAlign::Left(margin) => Some(f32::from(margin)),
            },
            shadow_offset: Vec2::new(
                f32::from(text.shadow_offset[0]),
                f32::from(text.shadow_offset[1]),
            ),
            shades: ByState {
                enabled: shade(text.colors.enabled),
                disabled: shade(text.colors.disabled),
                hilite: shade(text.colors.hilite),
            },
        }
    }
}
