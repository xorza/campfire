use bevy::app::{App, Plugin, Startup, Update};
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{Added, Allow, Changed, Or};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::time::Time;
use campfire_names::MatchNames;
use campfire_sim::Unpredicted;
use campfire_values::{Tag, TagSet, UnitTags};

use crate::view::drawing::{Drawing, DrawingOf};
use crate::view::match_colors::{MatchColors, Paint, Tint};
use crate::view::match_hud::MatchHud;
use crate::view::view_clock::ViewClock;
use crate::view::view_systems::{DrawSystems, ViewSystems};

/// Marks each drawn unit by the tags it holds, as the HUD file's tag marks say: tints its models,
/// faded in and out, and stills its clips (02-engine-core.md, A tag marks its unit).
#[derive(Debug)]
pub(crate) struct TagMarksPlugin;

/// The match's tag marks, each by its place among the HUD file's: its tag, none for a tag the
/// match lacks, which marks no unit; the seconds of its fade; and whether it stills clips.
#[derive(Resource, Debug, Default)]
pub(crate) struct TagMarks(Vec<ResolvedMark>);

#[derive(Debug, Clone, Copy)]
struct ResolvedMark {
    tag: Option<Tag>,
    fade_seconds: f32,
    stills: bool,
}

/// The drawings of the units that hold, or held within its fade, a marked tag, which a frame's
/// fade visits alone: each one's root, and how far each mark has faded in for it, from 0 to 1, a
/// value of each mark, by the marks' places, for each root, in the roots' order. A unit is
/// listed once, so it holds a root of each drawn unit at most.
#[derive(Resource, Debug, Default)]
struct FadingMarks {
    roots: Vec<Entity>,
    fades: Vec<f32>,
}

/// The units whose tags changed, or that were drawn, since the last frame, each with its drawing.
type Tagged<'w, 's> = Query<
    'w,
    's,
    (&'static UnitTags, &'static Drawing),
    (Or<(Changed<UnitTags>, Added<Drawing>)>, Allow<Unpredicted>),
>;

impl Plugin for TagMarksPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TagMarks>();
        app.init_resource::<FadingMarks>();
        app.add_systems(Startup, Self::resolve);
        app.add_systems(Update, Self::fade.after(DrawSystems).in_set(ViewSystems));
    }
}

impl TagMarksPlugin {
    /// Resolves the tag of each of the HUD file's marks by the match's names.
    fn resolve(
        hud: Option<Res<'_, MatchHud>>,
        names: Option<Res<'_, MatchNames>>,
        mut commands: Commands<'_, '_>,
    ) {
        let (Some(hud), Some(names)) = (hud, names) else {
            return;
        };
        let marks = hud.0.tag_marks.iter().map(|mark| {
            let tag = names.tags().named(mark.tag.as_str());
            if tag.is_none() {
                tracing::error!(
                    tag = mark.tag.as_str(),
                    "a tag mark names no tag of the match"
                );
            }
            #[expect(
                clippy::cast_precision_loss,
                reason = "a fade of a few seconds is exact in f32"
            )]
            let fade_seconds = mark.fade_ms as f32 / 1000.0;
            ResolvedMark {
                tag,
                fade_seconds,
                stills: mark.stills,
            }
        });
        commands.insert_resource(TagMarks(marks.collect()));
    }

    /// Fades each mark of each listed drawing in while its unit holds the mark's tag and out once
    /// it does not, and tints its models by the first mark faded in at all, at its step of the
    /// fade. A unit is listed as it takes a marked tag, or is drawn holding one, and goes once
    /// each of its marks faded out and it holds none, or its drawing went; no other drawing is
    /// read.
    fn fade(
        (marks, time): (Res<'_, TagMarks>, Res<'_, Time<ViewClock>>),
        mut fading: ResMut<'_, FadingMarks>,
        tagged: Tagged<'_, '_>,
        roots: Query<'_, '_, (&DrawingOf, Option<&Children>)>,
        units: Query<'_, '_, &UnitTags, Allow<Unpredicted>>,
        mut paints: Query<'_, '_, &mut Paint>,
    ) {
        let count = marks.0.len();
        if count == 0 {
            return;
        }
        for (tags, drawing) in &tagged {
            if marks.holds(tags.tags) && !fading.roots.contains(&drawing.root()) {
                fading.join(drawing.root(), count);
            }
        }
        if fading.roots.is_empty() {
            return;
        }
        let seconds = time.delta_secs();
        let fading = &mut *fading;
        let mut at = 0;
        while at < fading.roots.len() {
            let Ok((&DrawingOf(unit), models)) = roots.get(fading.roots[at]) else {
                fading.leave(at, count);
                continue;
            };
            let Ok(tags) = units.get(unit) else {
                at += 1;
                continue;
            };
            let fades = &mut fading.fades[at * count..(at + 1) * count];
            let tint = marks.step(fades, tags.tags, seconds);
            let mut models = paints.iter_many_mut(models.into_iter().flatten());
            while let Some(paint) = models.fetch_next() {
                if let Ok(paint) = paint {
                    paint
                        .map_unchanged(|paint| &mut paint.tint)
                        .set_if_neq(tint);
                }
            }
            if tint.is_none() && !marks.holds(tags.tags) {
                fading.leave(at, count);
            } else {
                at += 1;
            }
        }
    }
}

impl FadingMarks {
    /// Lists `root`, each of its `count` marks faded out.
    fn join(&mut self, root: Entity, count: usize) {
        self.roots.push(root);
        self.fades.resize(self.roots.len() * count, 0.0);
    }

    /// Takes the root at `at` and its `count` fades off the list, the last root in its place.
    fn leave(&mut self, at: usize, count: usize) {
        debug_assert_eq!(
            self.fades.len(),
            self.roots.len() * count,
            "a fade of each mark"
        );
        self.roots.swap_remove(at);
        let last = self.roots.len();
        self.fades
            .copy_within(last * count..(last + 1) * count, at * count);
        self.fades.truncate(last * count);
    }
}

impl TagMarks {
    /// Whether `tags` hold the tag of a mark.
    fn holds(&self, tags: TagSet) -> bool {
        self.0
            .iter()
            .any(|mark| mark.tag.is_some_and(|tag| tags.contains(tag)))
    }

    /// Whether a unit of `tags` holds the tag of a mark that stills its clips, as Zero Hour pauses
    /// a disabled object's animations as it is disabled.
    pub(crate) fn stills(&self, tags: TagSet) -> bool {
        (self.0.iter()).any(|mark| mark.stills && mark.tag.is_some_and(|tag| tags.contains(tag)))
    }

    /// Moves each of `fades` by `seconds` of a unit of `tags`: in while it holds its mark's tag,
    /// out while it does not, each over its fade; and gives the tint of the first faded in at all,
    /// at its step, the fade's share rounded up to the colors' steps, none when none is.
    fn step(&self, fades: &mut [f32], tags: TagSet, seconds: f32) -> Option<Tint> {
        debug_assert_eq!(fades.len(), self.0.len(), "a fade of each mark");
        let mut tint = None;
        for (at, (mark, fade)) in (0..=u8::MAX).zip(self.0.iter().zip(fades.iter_mut())) {
            let held = mark.tag.is_some_and(|tag| tags.contains(tag));
            let moved = if mark.fade_seconds > 0.0 {
                seconds / mark.fade_seconds
            } else {
                1.0
            };
            *fade = if held { *fade + moved } else { *fade - moved }.clamp(0.0, 1.0);
            if tint.is_none() && *fade > 0.0 {
                let steps = f32::from(MatchColors::FADE_STEPS);
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a share from 0 to 1 of 30 steps, rounded up"
                )]
                let step = (*fade * steps).ceil() as u8;
                tint = Some(Tint::Mark {
                    mark: at,
                    step: step.clamp(1, MatchColors::FADE_STEPS) - 1,
                });
            }
        }
        tint
    }
}

#[cfg(test)]
mod tests;
