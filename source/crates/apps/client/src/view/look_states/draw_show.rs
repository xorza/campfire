use std::fmt::{self, Debug, Formatter};
use std::num::NonZeroUsize;

use bevy::animation::AnimationClip;
use bevy::animation::graph::AnimationGraph;
use bevy::asset::Assets;
use bevy::camera::visibility::Visibility;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::{Commands, Query};
use campfire_client_files::{AnimationMode, StartFrame};

use crate::view::clip_clock::{ClipClock, ClipStart};
use crate::view::drawing::Drawn;
use crate::view::look_clips::{ClipTiming, LookClip, LookClips};
use crate::view::match_colors::Paint;
use crate::view::unit_looks::condition_bits::ConditionBits;
use crate::view::unit_looks::look_model::{LookModel, ModelSpawn, NodeStock};
use crate::view::unit_looks::{DrawStates, Showing};
use crate::view::unit_models::Replaces;
use crate::view::unit_models::at_bone::AtBone;
use crate::view::view_dice::ViewDice;

/// A draw as a drawing shows it, as `W3DModelDraw` holds its current state and its next: what it
/// shows, a state or a transition, none before its first; the state it shows next, once what it
/// shows completes its clip; the models spawned of what it shows; the clip it plays; and whether
/// that clip moves.
#[derive(Debug, Clone, Default)]
pub(crate) struct DrawShow {
    showing: Option<Showing>,
    pending: Option<usize>,
    models: Vec<Entity>,
    play: Option<ClipPlay>,
    run: ClipRun,
}

/// Whether a draw's clip moves: `Moving` while a frame may pose its models anew; `Settling` for
/// the one frame its last pose is applied in, as its models' players play it still; and `Held`
/// once they stopped, which no frame poses until the draw shows anew or a model of it is dressed
/// (02-engine-core.md, A clip at rest is held).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ClipRun {
    #[default]
    Moving,
    Settling,
    Held,
}

/// A clip a draw plays: its clip, of its graph; its place among the clips of what the draw shows;
/// the meters its unit walks in one run of it, none for one of its own rate; its mode; its speed,
/// a factor of its rate; how it starts, until its timing loads; and its clock once it has.
#[derive(Debug, Clone)]
pub(crate) struct ClipPlay {
    pub(crate) clip: LookClip,
    at: usize,
    stride: Option<f32>,
    mode: AnimationMode,
    speed: f32,
    start: PlayStart,
    clock: Option<ClipClock>,
}

/// How a clip starts: at a frame its state names, or at the share of its frames the state before
/// it stood at.
#[derive(Debug, Clone, Copy, PartialEq)]
enum PlayStart {
    Frame(StartFrame),
    Kept(f32),
}

/// Where a draw's clip stands, as its models' players pose them: its clip, its timing and its
/// time in seconds; and its frame, by which its pivots are hidden.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ClipPose<'a> {
    pub(crate) clip: &'a LookClip,
    pub(crate) timing: &'a ClipTiming,
    pub(crate) seconds: f32,
    pub(crate) frame: u32,
}

/// What a change of what a draw shows reads and spawns through: the drawing's root, its models'
/// paint, the tested conditions its unit holds, the rounds its weapon groups' clips lack and what
/// its node holds, which show and hide its models' nodes, its dice, the scenes and clips loaded,
/// the clips' timings and their animations, the graphs, the asset server, the models waiting to
/// replace others, and the commands.
pub(crate) struct ShowCx<'a, 'w, 's> {
    pub(crate) root: Entity,
    pub(crate) paint: Paint,
    pub(crate) held: ConditionBits,
    pub(crate) lacks: &'a [u16],
    pub(crate) stock: Option<NodeStock>,
    pub(crate) dice: &'a mut ViewDice,
    pub(crate) spawn: ModelSpawn<'a>,
    pub(crate) clips: &'a mut LookClips,
    pub(crate) timings: &'a Assets<ClipTiming>,
    pub(crate) animations: &'a Assets<AnimationClip>,
    pub(crate) graphs: &'a mut Assets<AnimationGraph>,
    pub(crate) replacing: &'a Query<'a, 'a, &'static Replaces>,
    pub(crate) at_bones: &'a Query<'a, 'a, &'static AtBone>,
    pub(crate) commands: &'a mut Commands<'w, 's>,
}

impl Debug for ShowCx<'_, '_, '_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ShowCx")
            .field("root", &self.root)
            .field("paint", &self.paint)
            .field("held", &self.held)
            .field("lacks", &self.lacks)
            .field("stock", &self.stock)
            .field("dice", &self.dice)
            .finish_non_exhaustive()
    }
}

/// A frame's step of a draw's clip: the seconds that passed, and the meters a second its drawing
/// walks, 0 for one that stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ClipStep {
    pub(crate) seconds: f32,
    pub(crate) speed: f32,
}

/// Whether a part of a unit that shows and hides its models' nodes changed since they were last
/// set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    Changed,
    Same,
}

/// What changed of a unit that shows and hides its models' nodes: the tested conditions it came
/// to hold or no longer holds, what its clips lack, and what its node holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Renode {
    pub(crate) held: ConditionBits,
    pub(crate) lacks: Change,
    pub(crate) stock: Change,
}

/// Whether a draw's clip rests after a frame's step, so no later frame moves it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClipRest {
    Moves,
    Rests,
}

/// What a draw showed as it starts what it shows: that, none before its first; and the share
/// of its frames its clip stood at, kept across states, none for a clip that keeps none.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Before {
    showing: Option<Showing>,
    kept: Option<f32>,
}

impl DrawShow {
    pub(crate) fn models(&self) -> &[Entity] {
        &self.models
    }

    /// Whether a frame may pose its models anew: its clip is not held.
    pub(crate) fn moves(&self) -> bool {
        self.run != ClipRun::Held
    }

    /// Has the next frame pose its models again, as a model of it dressed since its clip was held
    /// holds no pose of it.
    pub(crate) const fn wake(&mut self) {
        self.run = ClipRun::Moving;
    }

    /// What it shows, a state or a transition; none before its first.
    pub(crate) const fn showing(&self) -> Option<Showing> {
        self.showing
    }

    /// Its model at the place `place` among the models of what it shows, a state's or a
    /// transition's.
    pub(crate) fn shown_model(&self, place: u8) -> Option<Entity> {
        self.models.get(usize::from(place)).copied()
    }

    /// Its model at the place `place` among the models of the state it shows; none during a
    /// transition, whose models are its own.
    pub(crate) fn state_model(&self, place: u8) -> Option<Entity> {
        match self.showing {
            Some(Showing::State(_)) => self.models.get(usize::from(place)).copied(),
            Some(Showing::Transition(_)) | None => None,
        }
    }

    /// Shows and hides again the nodes of each model of what it shows of `draw` whose upgrades
    /// test a condition `renode` says changed, that shows the rounds of a clip when what its
    /// clips lack changed, or that shows its node's stock when what the node holds changed, by
    /// what its unit holds and lacks now.
    pub(crate) fn renode(&self, draw: &DrawStates, renode: Renode, cx: &mut ShowCx<'_, '_, '_>) {
        let Some(showing) = self.showing else {
            return;
        };
        for (model, &entity) in draw.shown(showing).models.iter().zip(&self.models) {
            let rounds = renode.lacks == Change::Changed && model.shows_rounds();
            let stock = renode.stock == Change::Changed && model.shows_stock();
            if !(model.upgraded() & renode.held).is_empty() || rounds || stock {
                cx.commands
                    .entity(entity)
                    .insert(model.held_nodes(cx.held, cx.lacks, cx.stock));
            }
        }
    }

    /// The meters the models of what it shows of `draw` rise by as their unit's site is built;
    /// none for what rises by none, or before it shows anything.
    pub(crate) fn rise(&self, draw: &DrawStates) -> Option<f32> {
        draw.shown(self.showing?).rise
    }

    /// The state it shows, or during a transition the state it goes to; none before its first.
    pub(crate) const fn state(&self) -> Option<usize> {
        match self.showing {
            Some(Showing::State(at)) => Some(at),
            Some(Showing::Transition(_)) => self.pending,
            None => None,
        }
    }

    /// Asks `draw` to show its state `state`, as `W3DModelDraw::setModelState` does: no change
    /// for the state it shows of none next, or the one it shows next; the state shown next when
    /// it lets the shown one finish its clip; the transition between the two shown first, when
    /// both have keys and the draw has one of them; else the state at once.
    pub(crate) fn request(&mut self, draw: &DrawStates, state: usize, cx: &mut ShowCx<'_, '_, '_>) {
        let showing = Showing::State(state);
        let Some(shown) = self.showing else {
            self.show(draw, showing, cx);
            return;
        };
        if (shown == showing && self.pending.is_none()) || self.pending == Some(state) {
            return;
        }
        let key = match shown {
            Showing::State(at) => draw.states()[at].key,
            Showing::Transition(_) => None,
        };
        let wanted = &draw.states()[state];
        if shown != showing {
            if wanted.waits_for.is_some() && wanted.waits_for == key && !self.complete() {
                self.pending = Some(state);
                return;
            }
            if let (Some(from), Some(to)) = (key, wanted.key)
                && let Some(transition) = draw.transition(from, to)
            {
                self.pending = Some(state);
                self.show(draw, Showing::Transition(transition), cx);
                return;
            }
        }
        self.pending = None;
        self.show(draw, showing, cx);
    }

    /// Moves its clip by `step`, as `W3DModelDraw::doDrawModule` does before its model is drawn:
    /// once its clip completed, it shows the state it shows next, and then draws another idle
    /// clip, or starts again a clip of a state that says so; a clip of a stride takes the rate
    /// that walks it at its unit's speed; and a clip that just started stands at its start frame,
    /// which a frame draws before the clip moves, as `Set_Animation` starts it. Gives how its clip
    /// runs this frame: a clip that rests settles in its first frame at rest, and is held from
    /// the next.
    pub(crate) fn advance(
        &mut self,
        draw: &DrawStates,
        step: ClipStep,
        cx: &mut ShowCx<'_, '_, '_>,
    ) -> ClipRun {
        self.restart(draw, cx);
        self.run = match (self.step_clock(draw, step, cx), self.run) {
            (ClipRest::Moves, _) => ClipRun::Moving,
            (ClipRest::Rests, ClipRun::Moving) => ClipRun::Settling,
            (ClipRest::Rests, ClipRun::Settling | ClipRun::Held) => ClipRun::Held,
        };
        self.run
    }

    /// Once its clip completed, shows the state it shows next, and then draws another idle clip,
    /// or starts again a clip of a state that says so.
    fn restart(&mut self, draw: &DrawStates, cx: &mut ShowCx<'_, '_, '_>) {
        if self.complete() {
            if let Some(next) = self.pending.take() {
                self.request(draw, next, cx);
            }
            if let Some(shown) = self.showing
                && let Some(animation) = &draw.shown(shown).animation
                && (animation.idle || animation.restart)
            {
                let before = Before {
                    showing: Some(shown),
                    kept: None,
                };
                self.start_clip(draw, before, cx);
            }
        }
    }

    /// Moves its clip's clock by `step`, and says whether the clip then rests: no clip; or one
    /// whose animation loaded, so its pose is applied, that no later frame moves, as a manual
    /// clip, one of no speed and no stride, or one that completed with no state to show next and
    /// no clip to start again. A clip whose clock starts this frame moves, as a frame draws its
    /// start.
    fn step_clock(
        &mut self,
        draw: &DrawStates,
        step: ClipStep,
        cx: &mut ShowCx<'_, '_, '_>,
    ) -> ClipRest {
        let Some(play) = &mut self.play else {
            return ClipRest::Rests;
        };
        let Some(timing) = cx.timings.get(&play.clip.timing) else {
            return ClipRest::Moves;
        };
        if let Some(stride) = play.stride
            && step.speed > 0.0
        {
            play.speed = timing.walked(stride, step.speed);
        }
        let Some(clock) = &mut play.clock else {
            let start = play.start.clip_start(timing.frames, cx.dice);
            play.clock = Some(ClipClock::start(timing.frames, play.mode, start));
            return ClipRest::Moves;
        };
        clock.advance(step.seconds * timing.rate as f32 * play.speed);
        let stands = play.mode == AnimationMode::Manual;
        let ends = clock.is_complete() && self.pending.is_none() && {
            let shown = self.showing.expect("a clip plays of what its draw shows");
            let animation = draw.shown(shown).animation.as_ref();
            !animation.is_some_and(|animation| animation.idle || animation.restart)
        };
        if (stands || ends) && cx.animations.contains(play.clip.animation) {
            ClipRest::Rests
        } else {
            ClipRest::Moves
        }
    }

    /// Where its clip stands, its timing of `timings`; none before its timing loads.
    #[expect(
        clippy::cast_sign_loss,
        reason = "a clip's frame is never below 0, and W3D truncates it, as `Get_Bit((int)frame)`"
    )]
    pub(crate) fn pose<'a>(&'a self, timings: &'a Assets<ClipTiming>) -> Option<ClipPose<'a>> {
        let play = self.play.as_ref()?;
        let clock = play.clock.as_ref()?;
        let timing = timings.get(&play.clip.timing)?;
        Some(ClipPose {
            clip: &play.clip,
            timing,
            seconds: clock.frame() / timing.rate as f32,
            frame: clock.frame() as u32,
        })
    }

    /// Whether its clip completed, as `isAnimationComplete` says; not for no clip.
    fn complete(&self) -> bool {
        let clock = self.play.as_ref().and_then(|play| play.clock);
        clock.is_some_and(|clock| clock.is_complete())
    }

    /// Shows `showing` of `draw`: its models, then its clip, which keeps the share its clip
    /// before stood at when both keep frames across a group in common.
    fn show(&mut self, draw: &DrawStates, showing: Showing, cx: &mut ShowCx<'_, '_, '_>) {
        let before = Before {
            showing: self.showing,
            kept: self
                .showing
                .and_then(|before| draw.shown(before).animation.as_ref())
                .filter(|animation| animation.maintain != 0)
                .and(self.play.as_ref())
                .and_then(|play| play.clock)
                .map(|clock| clock.share()),
        };
        let none: &[LookModel] = &[];
        let old = before
            .showing
            .map_or(none, |before| &draw.shown(before).models);
        let all_kept = cx.swap(old, &draw.shown(showing).models, &mut self.models);
        self.showing = Some(showing);
        if draw.shown(showing).animation.is_none() && !all_kept {
            self.play = None;
        }
        self.start_clip(draw, before, cx);
    }

    /// Starts the clip of what it shows, as `W3DModelDraw::adjustAnimation` does, `before` the
    /// one it showed: one drawn of its clips, of idle clips another than the one it played; at
    /// its state's start, or at `kept`, the share the clip before stood at, when the two keep
    /// frames across a group in common; at a speed drawn from its range. What shows no clip plays
    /// on the clip it played.
    fn start_clip(&mut self, draw: &DrawStates, before: Before, cx: &mut ShowCx<'_, '_, '_>) {
        let Before {
            showing: before,
            kept,
        } = before;
        let shown = self.showing.expect("a clip starts as a draw shows");
        // What it shows now is posed anew, of a clip or of none: its models may be new.
        self.run = ClipRun::Moving;
        let Some(animation) = &draw.shown(shown).animation else {
            return;
        };
        // An animation of no clip plays none.
        let Some(count) = NonZeroUsize::new(animation.clips.len()) else {
            return;
        };
        let at = match (&self.play, before == Some(shown)) {
            _ if count.get() == 1 => 0,
            (Some(play), true) => loop {
                let at = cx.dice.below(count);
                if at != play.at {
                    break at;
                }
            },
            _ => cx.dice.below(count),
        };
        let maintained = before
            .filter(|&before| before != shown)
            .and_then(|before| draw.shown(before).animation.as_ref())
            .is_some_and(|previous| previous.maintain & animation.maintain != 0);
        let start = match (animation.start, kept) {
            (StartFrame::Natural, Some(share)) if maintained => PlayStart::Kept(share),
            (start, _) => PlayStart::Frame(start),
        };
        let file = &animation.clips[at];
        let [least, most] = animation.speed;
        self.play = Some(ClipPlay {
            clip: cx.clips.clip(&file.path, cx.spawn.assets, cx.graphs),
            at,
            stride: file.stride,
            mode: animation.mode,
            speed: cx.dice.between(least, most),
            start,
            clock: None,
        });
    }
}

impl PlayStart {
    /// The start of a clip of `frames` frames, a random frame drawn of `dice`.
    fn clip_start(self, frames: u32, dice: &mut ViewDice) -> ClipStart {
        match self {
            Self::Frame(StartFrame::Natural) => ClipStart::Natural,
            Self::Frame(StartFrame::First) => ClipStart::First,
            Self::Frame(StartFrame::Last) => ClipStart::Last,
            Self::Frame(StartFrame::Random) => {
                let frames = usize::try_from(frames).expect("a u32 fits usize");
                // A clip of no frame starts at its first, the only place it has.
                NonZeroUsize::new(frames).map_or(ClipStart::First, |frames| {
                    ClipStart::At(u32::try_from(dice.below(frames)).expect("below a u32"))
                })
            }
            Self::Kept(share) => ClipStart::Kept(share),
        }
    }
}

impl ShowCx<'_, '_, '_> {
    /// Spawns `after`, the models of what a draw shows now, in place of `before`, those of what it
    /// showed, the entities of which `models` holds: a model of the same scene as the one at its
    /// place before is kept and takes its new hidden nodes, and any other is spawned, shown at
    /// once at a place of no model before, else hidden to replace the one before as it is
    /// dressed, or the one that one replaces when that one is not shown yet; a model at a place
    /// the new state has none goes, and the one it replaces with it. Whether every model was
    /// kept.
    fn swap(
        &mut self,
        before: &[LookModel],
        after: &[LookModel],
        models: &mut Vec<Entity>,
    ) -> bool {
        let cx = self;
        let mut spawned_any = false;
        let mut next = Vec::with_capacity(after.len());
        for (at, model) in after.iter().enumerate() {
            let old = models.get(at).copied();
            let kept = old.filter(|_| {
                before
                    .get(at)
                    .is_some_and(|before| before.same_model(model))
            });
            if let Some(kept) = kept {
                let mut kept_model = cx.commands.entity(kept);
                kept_model.insert(model.held_nodes(cx.held, cx.lacks, cx.stock));
                // A model at a bone follows the state's first model: one kept keeps the node
                // it found, and a new host is searched once it is dressed.
                if let (Some(bone), Some(&host)) = (model.bone, next.first())
                    && !cx.at_bones.get(kept).is_ok_and(|at| at.follows(host))
                {
                    kept_model.insert(AtBone::new(host, bone, model.scale));
                }
                next.push(kept);
                continue;
            }
            spawned_any = true;
            // A model not shown yet goes now, and the new one replaces what it replaced.
            let replaced = old.map(|old| match cx.replacing.get(old) {
                Ok(&Replaces(shown)) => {
                    cx.commands.entity(old).despawn();
                    shown
                }
                Err(_) => old,
            });
            let bundle = model.bundle(&mut cx.spawn, cx.paint);
            let mut spawned = cx.commands.spawn((bundle, Drawn, ChildOf(cx.root)));
            if let (Some(bone), Some(&host)) = (model.bone, next.first()) {
                spawned.insert(AtBone::new(host, bone, model.scale));
            }
            let upgraded = !(model.upgraded() & cx.held).is_empty();
            if upgraded || model.shows_rounds() || model.shows_stock() {
                spawned.insert(model.held_nodes(cx.held, cx.lacks, cx.stock));
            }
            if let Some(shown) = replaced {
                spawned.insert((Visibility::Hidden, Replaces(shown)));
            }
            next.push(spawned.id());
        }
        for &gone in models.get(after.len()..).unwrap_or_default() {
            if let Ok(&Replaces(shown)) = cx.replacing.get(gone) {
                cx.commands.entity(shown).despawn();
            }
            cx.commands.entity(gone).despawn();
        }
        *models = next;
        !spawned_any
    }
}

#[cfg(test)]
pub(crate) mod reach_in {
    use super::*;

    impl DrawShow {
        pub(crate) const fn pending(&self) -> Option<usize> {
            self.pending
        }

        pub(crate) const fn run(&self) -> ClipRun {
            self.run
        }

        /// The place of the clip it plays among what it shows, and that clip's frame, none
        /// before its timing loads.
        pub(crate) fn playing(&self) -> Option<(usize, Option<f32>)> {
            let play = self.play.as_ref()?;
            Some((play.at, play.clock.map(|clock| clock.frame())))
        }
    }
}
