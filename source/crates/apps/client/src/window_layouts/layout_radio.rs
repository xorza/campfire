use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query};
use bevy::ui::Checked;
use bevy::ui_widgets::ValueChange;

/// A radio button of a drawn layout, on its window's entity: the layout's root and its group,
/// whose one button is checked at a time (02-engine-core.md, Radio buttons choose by group).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LayoutRadio {
    pub(crate) layout: Entity,
    pub(crate) group: u16,
}

impl LayoutRadio {
    /// Checks the radio button a click checks, and unchecks the others of its group in its
    /// layout.
    pub(crate) fn check(
        change: On<'_, '_, ValueChange<bool>>,
        radios: Query<'_, '_, (Entity, &Self)>,
        mut commands: Commands<'_, '_>,
    ) {
        let Ok((_, &own)) = radios.get(change.source) else {
            return;
        };
        if !change.value {
            return;
        }
        for (entity, &radio) in &radios {
            if radio != own {
                continue;
            }
            if entity == change.source {
                commands.entity(entity).insert(Checked);
            } else {
                commands.entity(entity).remove::<Checked>();
            }
        }
    }
}
