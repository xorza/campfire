use bevy::ecs::change_detection::Mut;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::{Query, SystemParam};
use bevy::text::TextFont;
use bevy::ui::Node;
use bevy::ui::widget::{ImageNode, TextShadow};

/// What a window's fit sizes: the nodes of its windows and their parts, its tiles' images, and its
/// texts' fonts and shadows.
#[derive(SystemParam)]
pub(crate) struct WindowParts<'w, 's> {
    nodes: Query<'w, 's, &'static mut Node>,
    images: Query<'w, 's, &'static mut ImageNode>,
    texts: Query<'w, 's, (&'static mut TextFont, &'static mut TextShadow)>,
}

impl WindowParts<'_, '_> {
    /// The node of `entity`, none for an entity of none.
    pub(crate) fn node(&mut self, entity: Entity) -> Option<Mut<'_, Node>> {
        self.nodes.get_mut(entity).ok()
    }

    /// The image of `entity`, none for an entity of none.
    pub(crate) fn image(&mut self, entity: Entity) -> Option<Mut<'_, ImageNode>> {
        self.images.get_mut(entity).ok()
    }

    /// The font and the shadow of the text `entity`, none for an entity of no text.
    pub(crate) fn text(
        &mut self,
        entity: Entity,
    ) -> Option<(Mut<'_, TextFont>, Mut<'_, TextShadow>)> {
        self.texts.get_mut(entity).ok()
    }
}
