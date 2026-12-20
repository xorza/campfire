//! The match's fade over the world's view (03-game-scripting.md, A fade is the match's).

use bevy::app::{App, Plugin, Startup, Update};
use bevy::asset::{Assets, embedded_asset};
use bevy::camera::visibility::Visibility;
use bevy::ecs::change_detection::{DetectChanges, DetectChangesMut, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::query::Allow;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::picking::Pickable;
use bevy::ui::{GlobalZIndex, Node, PositionType, Val};
use bevy::ui_render::UiMaterialPlugin;
use bevy::ui_render::ui_material::MaterialNode;
use campfire_common::{Tick, Ticks};
use campfire_mode::{FadeBlend, MatchFade};
use campfire_sim::{MatchRate, SimTick, Unpredicted};

use crate::view::float_num::FloatNum;
use crate::view::new_cues::NewCues;
use crate::view::screen_fade::fade_material::FadeMaterial;
use crate::view::view_systems::ViewSystems;

mod fade_material;

/// Draws the match's fade over the world's view, under every node of the HUD, as
/// `W3DStatusCircle` draws it over the 3D scene: a gray of the fade's level each tick, by its
/// blend; a saturating fade in two passes.
#[derive(Debug)]
pub(crate) struct ScreenFadePlugin;

/// The fade the client shows: the tick it steps the match's fade from, and whether it drew any
/// the last frame.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShownFade {
    begun: Tick,
    drawn: bool,
}

/// A pass of the fade's: the second draws only a saturating fade's.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FadePass {
    second: bool,
}

/// What a pass of the fade draws: its blend and the level of its gray.
#[derive(Debug, Clone, Copy, PartialEq)]
struct FadeLook {
    blend: FadeBlend,
    level: f32,
}

/// Under every node of the HUD, which stand at 0 and above.
const UNDER_HUD: GlobalZIndex = GlobalZIndex(i32::MIN);

impl Plugin for ScreenFadePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "fade.wesl");
        app.add_plugins(UiMaterialPlugin::<FadeMaterial>::default());
        app.insert_resource(ShownFade {
            begun: Tick::ZERO,
            drawn: false,
        });
        app.add_systems(Startup, Self::spawn);
        app.add_systems(Update, Self::draw.after(ViewSystems));
    }
}

impl ScreenFadePlugin {
    /// Spawns the fade's two passes over the whole window, hidden, which no pointer picks.
    fn spawn(mut materials: ResMut<'_, Assets<FadeMaterial>>, mut commands: Commands<'_, '_>) {
        for second in [false, true] {
            let material = materials.add(FadeMaterial::new(FadeBlend::Add, 0.0));
            commands.spawn((
                FadePass { second },
                MaterialNode(material),
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..Node::default()
                },
                UNDER_HUD,
                Pickable::IGNORE,
                Visibility::Hidden,
            ));
        }
    }

    /// Draws the match's fade at the client's tick, from the tick `ShownFade::begun` gives as the
    /// client first holds it: each pass shows its look, or hides of none; a pass whose look stays
    /// as it was is left as it was.
    pub(crate) fn draw(
        (tick, rate): (Res<'_, SimTick>, Res<'_, MatchRate>),
        fades: Query<'_, '_, Ref<'_, MatchFade>, Allow<Unpredicted>>,
        mut shown: ResMut<'_, ShownFade>,
        mut passes: Query<'_, '_, (&FadePass, &MaterialNode<FadeMaterial>, &mut Visibility)>,
        mut materials: ResMut<'_, Assets<FadeMaterial>>,
    ) {
        let now = tick.start();
        let fade = fades.single().ok();
        if let Some(fade) = fade.as_ref().filter(|fade| fade.is_changed()) {
            let back = rate.window(NewCues::JOINED_MS);
            shown.begun = ShownFade::begun(fade, fade.is_added(), now, back);
        }
        let look = fade.and_then(|fade| FadeLook::of(&fade, shown.begun, now));
        shown.drawn = look.is_some();
        for (pass, node, mut visibility) in &mut passes {
            let look = look.filter(|look| !pass.second || look.blend == FadeBlend::Saturate);
            let Some(look) = look else {
                visibility.set_if_neq(Visibility::Hidden);
                continue;
            };
            visibility.set_if_neq(Visibility::Inherited);
            let material = FadeMaterial::new(look.blend, look.level);
            if materials.get(&node.0) != Some(&material)
                && let Some(mut held) = materials.get_mut(&node.0)
            {
                *held = material;
            }
        }
    }
}

impl ShownFade {
    /// The tick the client steps `fade` from, which it first holds at its tick `now`: `now`, as
    /// the client sees a fade a while after the server set it, so it shows the whole of a short
    /// one; but its start, the server's tick, for one it first holds at its join or after a load,
    /// `joined`, that began more than `back` ago, so a late joiner sees only what is left of it, as
    /// it hears only the cues of the last second (03-game-scripting.md, A cue plays once).
    fn begun(fade: &MatchFade, joined: bool, now: Tick, back: Ticks) -> Tick {
        let late = joined && now.since(fade.start).is_some_and(|since| since > back);
        if late { fade.start } else { now }
    }

    /// Whether the match's fade is drawn over the world.
    pub(crate) const fn is_drawn(self) -> bool {
        self.drawn
    }
}

impl FadeLook {
    /// What the fade `fade` shows at the client's tick `now`, the client first holding it at its
    /// tick `begun`: its level as many ticks from its start as `now` is from `begun`; none past
    /// its end.
    fn of(fade: &MatchFade, begun: Tick, now: Tick) -> Option<Self> {
        let since = now.since(begun)?;
        let level = fade.level(fade.start.after(since))?;
        Some(Self {
            blend: fade.blend,
            level: level.float(),
        })
    }
}

#[cfg(test)]
mod tests;
