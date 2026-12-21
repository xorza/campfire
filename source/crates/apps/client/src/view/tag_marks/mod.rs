use bevy::app::{App, Plugin, Startup, Update};
use bevy::ecs::change_detection::{DetectChanges, DetectChangesMut};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{Added, Allow, Changed, Or};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy::time::Time;
use campfire_interaction::Riders;
use campfire_names::MatchNames;
use campfire_sim::{EntityIndex, StableId, Unpredicted};
use campfire_values::{Tag, TagSet, UnitTags};

use crate::selection::marked_units::MarkedUnits;
use crate::view::drawing::{Drawing, DrawingOf};
use crate::view::match_colors::{MatchColors, Paint, Tint};
use crate::view::match_hud::MatchHud;
use crate::view::view_clock::ViewClock;
use crate::view::view_systems::{DrawSystems, ViewSystems};

/// Marks each drawn unit by the tags it holds, as the HUD file's tag marks say: tints its models,
/// faded in and out, and stills its clips; and flashes each unit as the player selects it, and
/// what rides it, as the HUD file's selection flash says (12-client.md, A tag marks its
/// unit; 12-client.md, A selection flashes its units).
#[derive(Debug)]
pub(crate) struct TagMarksPlugin;

/// The match's tag marks, each by its place among the HUD file's: its tag, none for a tag the
/// match lacks, which marks no unit; the seconds of its fade, and from one blink to the next, none
/// of one that does not blink; and whether it stills clips. Then the seconds of the selection
/// flash's fade, none for a HUD of no flash.
#[derive(Resource, Debug, Default)]
pub(crate) struct TagMarks {
    marks: Vec<ResolvedMark>,
    flash: Option<f32>,
}

#[derive(Debug, Clone, Copy)]
struct ResolvedMark {
    tag: Option<Tag>,
    fade_seconds: f32,
    blink_seconds: Option<f32>,
    stills: bool,
}

/// The drawings of the units that hold, or held within its fade, a marked tag, or flash, which a
/// frame's fade visits alone: each one's root, and how far each mark has faded in for it, from 0
/// to 1, or the share left to a mark's next blink, 1 as one comes and 0 for no more, a value of
/// each mark, by the marks' places, then the share of the flash left, for each root, in the roots'
/// order. A unit is listed once, so it holds a root of each drawn unit at most, sorted, so a
/// frame's new roots join in one merge however many there are.
#[derive(Resource, Debug, Default)]
struct FadingMarks {
    roots: Vec<Entity>,
    fades: Vec<f32>,
    /// The roots a frame lists, each with whether it flashes, a buffer kept between frames.
    joining: Vec<(Entity, bool)>,
}

/// What a selection's flash reads: the units by their ids, their drawings and their riders.
type Selected<'w, 's> = (
    Res<'w, EntityIndex>,
    Query<'w, 's, &'static Drawing, Allow<Unpredicted>>,
    Query<'w, 's, &'static Riders, Allow<Unpredicted>>,
);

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
        #[expect(
            clippy::cast_precision_loss,
            reason = "a fade of a few seconds is exact in f32"
        )]
        let seconds = |ms: u32| ms as f32 / 1000.0;
        let marks = hud.0.tag_marks.iter().map(|mark| {
            let tag = names.tags().named(mark.tag.as_str());
            if tag.is_none() {
                tracing::error!(
                    tag = mark.tag.as_str(),
                    "a tag mark names no tag of the match"
                );
            }
            ResolvedMark {
                tag,
                fade_seconds: seconds(mark.fade_ms),
                blink_seconds: mark.blink_ms.map(|ms| seconds(ms.get())),
                stills: mark.stills,
            }
        });
        let flash = hud.0.selection_flash.map(|flash| seconds(flash.fade_ms));
        commands.insert_resource(TagMarks {
            marks: marks.collect(),
            flash,
        });
    }

    /// Fades each mark of each listed drawing in while its unit holds the mark's tag and out once
    /// it does not, flashes each unit the player selected since the last frame and each of its
    /// riders whole at once, as Zero Hour's `Drawable::onSelected` flashes the drawable and the
    /// riders its container shows, and fades each flash out; and tints each listed drawing's models
    /// by its flash while it shows, else by the first mark faded in at all, at its step of the
    /// fade. A unit is listed as it takes a marked tag, is drawn holding one, or flashes, and goes
    /// once each of its marks and its flash faded out and it holds no marked tag, or its drawing
    /// went; no other drawing is read.
    fn fade(
        (marks, time, marked): (
            Res<'_, TagMarks>,
            Res<'_, Time<ViewClock>>,
            Option<Res<'_, MarkedUnits>>,
        ),
        (mut fading, mut flashed): (ResMut<'_, FadingMarks>, Local<'_, Vec<StableId>>),
        tagged: Tagged<'_, '_>,
        selected: Selected<'_, '_>,
        roots: Query<'_, '_, (&DrawingOf, Option<&Children>)>,
        units: Query<'_, '_, &UnitTags, Allow<Unpredicted>>,
        mut paints: Query<'_, '_, &mut Paint>,
    ) {
        let slots = marks.slots();
        if slots == 0 {
            return;
        }
        for (tags, drawing) in &tagged {
            if marks.holds(tags.tags) {
                fading.joining.push((drawing.root(), false));
            }
        }
        if let Some(marked) = marked.filter(|_| marks.flash.is_some())
            && marked.is_changed()
        {
            let (index, drawings, riders) = &selected;
            let new = marked.units().iter().copied();
            let new = new.filter(|unit| flashed.binary_search(unit).is_err());
            let units = new.filter_map(|unit| index.get(unit));
            let riding = |unit| riders.get(unit).into_iter().flat_map(Riders::iter);
            let riders = units.clone().flat_map(riding);
            let riders = riders.filter_map(|rider| index.get(rider.id));
            for drawing in units
                .chain(riders)
                .filter_map(|unit| drawings.get(unit).ok())
            {
                fading.joining.push((drawing.root(), true));
            }
            flashed.clear();
            flashed.extend_from_slice(marked.units());
        }
        fading.join(slots);
        if fading.roots.is_empty() {
            return;
        }
        let seconds = time.delta_secs();
        let fading = &mut *fading;
        let mut kept = 0;
        for at in 0..fading.roots.len() {
            let root = fading.roots[at];
            let Ok((&DrawingOf(unit), models)) = roots.get(root) else {
                continue;
            };
            // A unit the client no longer holds, or that holds no tags, holds no marked one.
            let tags = units.get(unit).map_or(TagSet::NONE, |tags| tags.tags);
            let fades = &mut fading.fades[at * slots..(at + 1) * slots];
            let tint = marks.step(fades, tags, seconds);
            let mut models = paints.iter_many_mut(models.into_iter().flatten());
            while let Some(paint) = models.fetch_next() {
                if let Ok(paint) = paint {
                    paint
                        .map_unchanged(|paint| &mut paint.tint)
                        .set_if_neq(tint);
                }
            }
            if tint.is_none() && !marks.holds(tags) {
                continue;
            }
            fading.roots[kept] = root;
            fading
                .fades
                .copy_within(at * slots..(at + 1) * slots, kept * slots);
            kept += 1;
        }
        fading.roots.truncate(kept);
        fading.fades.truncate(kept * slots);
    }
}

impl FadingMarks {
    /// Lists each root of the frame's `joining`, of `slots` fades, each of its marks and its flash
    /// faded out, unless it is listed, and flashes each that flashes, whole, its flash the last
    /// fade: the new roots sorted and merged into the list in one pass from its end.
    fn join(&mut self, slots: usize) {
        let Self {
            roots,
            fades,
            joining,
        } = self;
        joining.sort_unstable_by_key(|&(root, _)| root);
        joining.dedup_by(|later, kept| {
            let same = later.0 == kept.0;
            kept.1 |= same && later.1;
            same
        });
        joining.retain(|&(root, flashes)| match roots.binary_search(&root) {
            Ok(at) => {
                if flashes {
                    fades[(at + 1) * slots - 1] = 1.0;
                }
                false
            }
            Err(_) => true,
        });
        let (mut read, mut write) = (roots.len(), roots.len() + joining.len());
        roots.resize(write, Entity::PLACEHOLDER);
        fades.resize(write * slots, 0.0);
        for &(root, flashes) in joining.iter().rev() {
            while read > 0 && roots[read - 1] > root {
                read -= 1;
                write -= 1;
                roots[write] = roots[read];
                fades.copy_within(read * slots..(read + 1) * slots, write * slots);
            }
            write -= 1;
            roots[write] = root;
            let held = &mut fades[write * slots..(write + 1) * slots];
            held.fill(0.0);
            if flashes {
                held[slots - 1] = 1.0;
            }
        }
        debug_assert_eq!(read, write, "the old roots before the first new stay");
        joining.clear();
    }
}

impl TagMarks {
    /// The fades each listed drawing holds: one of each mark, and one of the flash.
    fn slots(&self) -> usize {
        self.marks.len() + usize::from(self.flash.is_some())
    }

    /// Whether `tags` hold the tag of a mark.
    fn holds(&self, tags: TagSet) -> bool {
        self.marks
            .iter()
            .any(|mark| mark.tag.is_some_and(|tag| tags.contains(tag)))
    }

    /// Whether a unit of `tags` holds the tag of a mark that stills its clips, as Zero Hour pauses
    /// a disabled object's animations as it is disabled.
    pub(crate) fn stills(&self, tags: TagSet) -> bool {
        (self.marks.iter())
            .any(|mark| mark.stills && mark.tag.is_some_and(|tag| tags.contains(tag)))
    }

    /// Moves each of `fades`, of `slots`, by `seconds` of a unit of `tags`: each mark's in while it
    /// holds its mark's tag, out while it does not, each over its fade, or through its blinks; and
    /// the flash's out over its fade. Gives the tint of the flash while it shows, else of the first
    /// mark that shows at all, at its step, its share rounded up to the colors' steps, or none.
    fn step(&self, fades: &mut [f32], tags: TagSet, seconds: f32) -> Option<Tint> {
        debug_assert_eq!(
            fades.len(),
            self.slots(),
            "a fade of each mark and the flash"
        );
        let (marked, flash) = fades.split_at_mut(self.marks.len());
        let mut tint = None;
        for (at, (mark, fade)) in (0..=u8::MAX).zip(self.marks.iter().zip(marked)) {
            let held = mark.tag.is_some_and(|tag| tags.contains(tag));
            let shown = mark.advance(fade, held, seconds);
            if tint.is_none() && shown > 0.0 {
                tint = Some(Tint::Mark {
                    mark: at,
                    step: Self::step_of(shown),
                });
            }
        }
        let (Some(fade_seconds), Some(left)) = (self.flash, flash.first_mut()) else {
            return tint;
        };
        let shown = *left;
        let moved = if fade_seconds > 0.0 {
            seconds / fade_seconds
        } else {
            1.0
        };
        *left = (*left - moved).max(0.0);
        if shown > 0.0 {
            let mark = u8::try_from(self.marks.len()).expect("a mark's place fits u8");
            tint = Some(Tint::Mark {
                mark,
                step: Self::step_of(shown),
            });
        }
        tint
    }

    /// The step of the colors' fade that `shown`, a share above 0 and at most 1, rounds up to.
    fn step_of(shown: f32) -> u8 {
        let steps = f32::from(MatchColors::FADE_STEPS);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a share from 0 to 1 of 30 steps, rounded up"
        )]
        let step = (shown * steps).ceil() as u8;
        step.clamp(1, MatchColors::FADE_STEPS) - 1
    }
}

impl ResolvedMark {
    /// Moves `fade` by `seconds` of a unit that holds the mark's tag when `held`, and gives the
    /// share of the mark's tint that shows.
    fn advance(&self, fade: &mut f32, held: bool, seconds: f32) -> f32 {
        let share = |of: f32| if of > 0.0 { seconds / of } else { 1.0 };
        let Some(blink) = self.blink_seconds else {
            let moved = share(self.fade_seconds);
            *fade = if held { *fade + moved } else { *fade - moved }.clamp(0.0, 1.0);
            return *fade;
        };
        // A blink comes whole in the frame the unit takes the tag, and after each span of the
        // blinks while it holds it; the last one fades out as any.
        if *fade > 0.0 {
            *fade -= share(blink);
            if *fade <= 0.0 && held {
                *fade = 1.0 - (-*fade).fract();
            }
        } else if held {
            *fade = 1.0;
        }
        let passed = (1.0 - *fade) * blink;
        let shown = if *fade > 0.0 && passed < self.fade_seconds {
            1.0 - passed / self.fade_seconds
        } else {
            0.0
        };
        if shown == 0.0 && !held {
            *fade = 0.0;
        }
        shown
    }
}

#[cfg(test)]
mod tests;
