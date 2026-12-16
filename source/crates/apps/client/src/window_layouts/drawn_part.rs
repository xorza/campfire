use bevy::camera::visibility::Visibility;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::{Added, Changed, Or};
use bevy::ecs::system::{Commands, Query};
use bevy::picking::hover::Hovered;
use bevy::ui::Node;
use bevy::ui::widget::{ImageNode, NodeImageMode};
use campfire_client_files::{ByState, PanelIcon};

use crate::window_layouts::layout_sources::LayoutSources;
use crate::window_layouts::window_state::WindowState;

/// A part of a widget that the pointer highlights on its own and that draws an image of its own
/// in each state, none for a state that draws nothing, on its entity: a list's scroll buttons and
/// thumb, and a combo box's drop-down button, as the original makes each a window of its own
/// (shell.md, A widget is a kind of window).
#[derive(Component, Debug)]
pub(super) struct DrawnPart {
    looks: ByState<Option<ImageNode>>,
    disabled: bool,
}

impl DrawnPart {
    /// Spawns a part of `node` drawing `icons` as a child of `parent`, of its widget's state,
    /// `disabled` or not; gives its entity.
    pub(super) fn spawn(
        commands: &mut Commands<'_, '_>,
        icons: &ByState<Option<PanelIcon>>,
        node: Node,
        parent: Entity,
        disabled: bool,
        sources: LayoutSources<'_>,
    ) -> Entity {
        let look = |icon: &Option<PanelIcon>| {
            (icon.as_ref()).map(|icon| sources.image(icon, NodeImageMode::Stretch))
        };
        let part = Self {
            looks: ByState {
                enabled: look(&icons.enabled),
                disabled: look(&icons.disabled),
                hilite: look(&icons.hilite),
            },
            disabled,
        };
        let shown = (
            node,
            ImageNode::default(),
            Visibility::Hidden,
            Hovered::default(),
        );
        commands.spawn((shown, part, ChildOf(parent))).id()
    }

    /// Shows each part's image of its state, as it spawns and as the pointer comes over or leaves
    /// it.
    pub(super) fn show(mut parts: Query<'_, '_, ShownPart<'_>, Restyled>) {
        for (part, hovered, mut image, mut visibility) in &mut parts {
            let state = if part.disabled {
                WindowState::Disabled
            } else if hovered.get() {
                WindowState::Hilite
            } else {
                WindowState::Enabled
            };
            match state.of(&part.looks) {
                Some(look) => {
                    if image.image != look.image || image.rect != look.rect {
                        *image = look.clone();
                    }
                    visibility.set_if_neq(Visibility::Inherited);
                }
                None => {
                    visibility.set_if_neq(Visibility::Hidden);
                }
            }
        }
    }
}

/// What a part's show reads and writes: the part, its pointer's hover, its image and whether it
/// shows.
type ShownPart<'a> = (
    &'a DrawnPart,
    &'a Hovered,
    &'a mut ImageNode,
    &'a mut Visibility,
);

/// A part that spawned or whose pointer's hover changed.
type Restyled = Or<(Added<DrawnPart>, Changed<Hovered>)>;
