use std::num::NonZeroUsize;
use std::time::Duration;

use bevy::camera::visibility::Visibility;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{Added, Allow, Has};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, Res, ResMut};
use bevy::math::{Affine3A, Vec3};
use bevy::time::Time;
use bevy::transform::components::GlobalTransform;
use campfire_client_files::StageWhen;
use campfire_sim::Unpredicted;
use campfire_units::Life;
use campfire_values::UnitTags;

use crate::view::drawing::DrawingOf;
use crate::view::effects::EffectsPlugin;
use crate::view::effects::effect_book::EffectBook;
use crate::view::effects::effect_plays::EffectPlays;
use crate::view::effects::effect_plays::damage_play::{
    DamagePlay, EffectPlay, PlayedAt, StagePlayed,
};
use crate::view::effects::particle_run::{ParticleRun, SystemKey, SystemMove};
use crate::view::effects::state_run;
use crate::view::ghost::Ghost;
use crate::view::ground_heights::GroundHeights;
use crate::view::look_states::LookStates;
use crate::view::unit_looks::{Showing, UnitLooks};
use crate::view::unit_models::dressed::Dressed;
use crate::view::view_clock::ViewClock;
use crate::view::view_dice::ViewDice;

/// The effects each drawing of a look of damage plays (02-engine-core.md, A look plays effects by
/// its unit's damage): of each, its stage, what waits for its models, the systems its stage and
/// its spreads started and its stage's timed effects; and the dice their delays and nodes are
/// drawn of, which no sim reads. A drawing gone takes its systems along, their particles living
/// out their lives, so the drawings held are bounded by those drawn, and each one's systems and
/// timers by its look's effects.
#[derive(Resource, Debug)]
pub(crate) struct DamageRun {
    drawings: Vec<DamageDrawing>,
    dice: ViewDice,
    points: Vec<Vec3>,
}

/// A drawing of a look of damage: its root, its unit and its play's type; its stage, none before
/// its unit is first seen; how its stage was entered and whether its spreads start anew, each
/// waiting for its models; the spreads that ran as they last started; and what runs.
#[derive(Debug)]
struct DamageDrawing {
    root: Entity,
    unit: Entity,
    stage: Option<usize>,
    entered: Option<StageEntry>,
    respread: bool,
    held: u64,
    systems: Vec<StandingSystem>,
    spread: Vec<StandingSystem>,
    timers: Vec<StageTimer>,
}

/// How a unit's drawing entered its stage: its life fell into it from one less hurt, or it was
/// seen in it, or rose into it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StageEntry {
    Fell,
    Entered,
}

/// A system on a drawing, at its place in the frame of the drawing's root.
#[derive(Debug, Clone, Copy)]
struct StandingSystem {
    key: SystemKey,
    in_root: Vec3,
}

/// A timed effect of a stage: its place among the stage's effects, when it plays next, and its
/// place in its root's frame, drawn as its stage started.
#[derive(Debug, Clone, Copy)]
struct StageTimer {
    effect: usize,
    at: Duration,
    in_root: Vec3,
}

/// What a drawing's damage reads of it: its unit, its states, where its root stands, whether its
/// root is hidden, and whether it is a ghost in the fog.
type DamageDrawings<'w, 's> = Query<
    'w,
    's,
    (
        &'static DrawingOf,
        &'static LookStates,
        &'static GlobalTransform,
        &'static Visibility,
        Has<Ghost>,
    ),
>;

/// Where a drawing's nodes are found: its look's draws, the dressings of its models, and where
/// each node stands.
#[derive(Debug, Clone, Copy)]
struct DrawnNodes<'a, 'w, 's> {
    looks: &'a UnitLooks,
    dressed: &'a Query<'w, 's, &'static Dressed>,
    places: &'a Query<'w, 's, &'static GlobalTransform>,
}

/// What a drawing's effects play by: the effects' book, the particles, the ground's heights, the
/// time now, the dice their delays and nodes are drawn of, and the points of nodes found.
#[derive(Debug)]
struct DamageCx<'a> {
    book: &'a EffectBook,
    run: &'a mut ParticleRun,
    heights: Option<&'a GroundHeights>,
    now: Duration,
    dice: &'a mut ViewDice,
    points: &'a mut Vec<Vec3>,
}

/// A drawing as its effects find their places on it: its states, where its root stands, its
/// scale left out, and where its nodes are found.
#[derive(Debug, Clone, Copy)]
struct Drawn<'a, 'w, 's> {
    look: &'a LookStates,
    root: Affine3A,
    nodes: DrawnNodes<'a, 'w, 's>,
}

impl DamageRun {
    pub(crate) const fn new(seed: u64) -> Self {
        Self {
            drawings: Vec::new(),
            dice: ViewDice::new(seed),
            points: Vec::new(),
        }
    }
}

impl DamageCx<'_> {
    /// A delay drawn of `delay_ms`, its least and its most, each millisecond as likely.
    fn delay(&mut self, [least, most]: [u32; 2]) -> Duration {
        let span = usize::try_from(most - least).expect("a u32 fits usize");
        let drawn = self
            .dice
            .below(NonZeroUsize::new(span + 1).expect("a span + 1 is above 0"));
        let drawn = u32::try_from(drawn).expect("a draw below a u32's span fits it");
        Duration::from_millis(u64::from(least + drawn))
    }

    /// The point in its root's frame an effect at `at` plays at on `drawn`: its offset; its
    /// node's, of the first model that holds it; or one drawn of its nodes'; at the root for a
    /// node no model holds, as the original plays at its object's origin.
    fn point(&mut self, at: &PlayedAt, drawn: Drawn<'_, '_, '_>) -> Vec3 {
        let names = match at {
            PlayedAt::Unit(offset) => return *offset,
            PlayedAt::Node(name) => std::slice::from_ref(name),
            PlayedAt::AnyOf(names) => names,
        };
        self.points.clear();
        drawn
            .nodes
            .points(drawn.look, drawn.root, names, self.points);
        let first = (self.points.first().copied()).filter(|_| matches!(at, PlayedAt::Node(_)));
        first
            .or_else(|| self.dice.pick(self.points).copied())
            .unwrap_or(Vec3::ZERO)
    }

    /// Plays `play` at `in_root` of a root at `root`: a list at its point, unturned, as
    /// `FXList::doFXPos` plays one of no matrix; a system at its point on the drawing, which it
    /// gives back.
    fn play(&mut self, play: StagePlayed, in_root: Vec3, root: Affine3A) -> Option<StandingSystem> {
        match play {
            StagePlayed::List(list) => {
                let at = Affine3A::from_translation(root.transform_point3(in_root));
                let ground = EffectsPlugin::ground(self.heights);
                self.run.play(self.book, list, at, ground);
                None
            }
            StagePlayed::System(system) => {
                let at = root * Affine3A::from_translation(in_root);
                let key = self.run.start(self.book, system, at);
                Some(StandingSystem { key, in_root })
            }
        }
    }
}

impl DamageDrawing {
    /// Destroys the systems its stage started, its stage's timers with them.
    fn end_stage(&mut self, run: &mut ParticleRun) {
        for system in self.systems.drain(..) {
            run.destroy(system.key);
        }
        self.timers.clear();
    }

    /// Destroys the systems its spreads started.
    fn end_spreads(&mut self, run: &mut ParticleRun) {
        for system in self.spread.drain(..) {
            run.destroy(system.key);
        }
    }

    /// Starts its stage `stage` of `play`, entered by `entry`: plays each effect that plays as a
    /// life falls into it, if it fell, and times each later one from now, its place drawn now,
    /// as `BoneFXUpdate::initTimes` times its bones' effects as its state starts.
    fn enter(
        &mut self,
        (play, stage, entry): (&DamagePlay, usize, StageEntry),
        drawn: Drawn<'_, '_, '_>,
        cx: &mut DamageCx<'_>,
    ) {
        for (at, effect) in play.effects(stage).iter().enumerate() {
            match effect.when {
                StageWhen::Falls if entry == StageEntry::Fell => {
                    let point = cx.point(&effect.at, drawn);
                    self.systems.extend(cx.play(effect.play, point, drawn.root));
                }
                StageWhen::Falls => {}
                StageWhen::After { delay_ms } | StageWhen::Every { delay_ms } => {
                    let in_root = cx.point(&effect.at, drawn);
                    let at_time = cx.now + cx.delay(delay_ms);
                    self.timers.push(StageTimer {
                        effect: at,
                        at: at_time,
                        in_root,
                    });
                }
            }
        }
    }

    /// Starts each spread of `play` its unit's tags run: at most its most, each at a node drawn
    /// once of those found, as `ActiveBody::createParticleSystems` draws its bones.
    fn spread(&mut self, play: &DamagePlay, drawn: Drawn<'_, '_, '_>, cx: &mut DamageCx<'_>) {
        for (bit, spread) in (0..).zip(play.spreads()) {
            if self.held & (1 << bit) == 0 {
                continue;
            }
            cx.points.clear();
            drawn
                .nodes
                .points(drawn.look, drawn.root, &spread.nodes, cx.points);
            let count = NonZeroUsize::from(spread.most).get().min(cx.points.len());
            for at in 0..count {
                let left = NonZeroUsize::new(cx.points.len() - at).expect("a point is left");
                cx.points.swap(at, at + cx.dice.below(left));
                let in_root = cx.points[at];
                let played = cx.play(StagePlayed::System(spread.system), in_root, drawn.root);
                self.spread.extend(played);
            }
        }
    }

    /// Plays each timed effect of its stage `effects` whose time came, again after a delay
    /// drawn anew for one that plays after each.
    fn play_timed(&mut self, effects: &[EffectPlay], root: Affine3A, cx: &mut DamageCx<'_>) {
        let mut at = 0;
        while at < self.timers.len() {
            let timer = self.timers[at];
            if timer.at > cx.now {
                at += 1;
                continue;
            }
            let effect = &effects[timer.effect];
            self.systems
                .extend(cx.play(effect.play, timer.in_root, root));
            match effect.when {
                StageWhen::Every { delay_ms } => {
                    self.timers[at].at = cx.now + cx.delay(delay_ms);
                    at += 1;
                }
                StageWhen::Falls | StageWhen::After { .. } => {
                    self.timers.swap_remove(at);
                }
            }
        }
    }
}

impl DrawnNodes<'_, '_, '_> {
    /// Whether each draw of `look` shows a state, not a transition, each of whose models is
    /// dressed, as the original finds a damage's bones in the models of the state its logic
    /// holds (`getPristineBonePositionsForConditionState`); a look of no draws is ready.
    fn ready(&self, look: &LookStates) -> bool {
        let Some(shows) = look.shows(self.looks) else {
            return true;
        };
        shows.into_iter().all(|(draw, show)| {
            let Some(showing @ Showing::State(_)) = show.showing() else {
                return false;
            };
            let models = draw.shown(showing).models.len();
            (0..models).all(|at| {
                let model = u8::try_from(at).ok().and_then(|at| show.state_model(at));
                model.is_some_and(|model| self.dressed.contains(model))
            })
        })
    }

    /// Adds to `points` the points, in the frame of `root`, of the nodes of `names` of each
    /// model each draw of `look` shows, each model's in their order up to the first it lacks, as
    /// `getPristineBonePositionsForConditionState` takes a prefix's numbers up to the first
    /// missing, at most as many as `names`.
    fn points(&self, look: &LookStates, root: Affine3A, names: &[usize], points: &mut Vec<Vec3>) {
        let Some(shows) = look.shows(self.looks) else {
            return;
        };
        let from_root = root.inverse();
        let start = points.len();
        for (draw, show) in shows {
            let Some(showing @ Showing::State(_)) = show.showing() else {
                continue;
            };
            for (at, model) in (0..=u8::MAX).zip(&draw.shown(showing).models) {
                let Some(dressed) = show
                    .state_model(at)
                    .and_then(|entity| self.dressed.get(entity).ok())
                else {
                    continue;
                };
                for &name in names {
                    if points.len() - start == names.len() {
                        return;
                    }
                    let node = model
                        .damage_node(name)
                        .and_then(|place| dressed.nodes_at(place).first().copied());
                    let Some(place) = node.and_then(|node| self.places.get(node).ok()) else {
                        break;
                    };
                    points.push(from_root.transform_point3(place.translation()));
                }
            }
        }
    }
}

impl EffectsPlugin {
    /// Holds each new drawing of a type whose look plays by its damage, then, for each drawing
    /// held, finds its unit's stage by its life and the spreads its tags run: a stage changed
    /// destroys the systems of the stage it leaves and starts the one it enters, playing what
    /// plays as its life falls into it and timing what plays later, as `TransitionDamageFX` and
    /// `BoneFXUpdate` play theirs; a stage changed, or the spreads its tags run, starts its
    /// spreads anew, as `ActiveBody::updateBodyParticleSystems` does; each start waits for its
    /// drawing's models. It plays each timed effect as its time comes, places each system on its
    /// drawing, and stops them while it is hidden or a ghost in the fog; a drawing gone destroys
    /// its systems (02-engine-core.md, A look plays effects by its unit's damage).
    pub(super) fn run_damage(
        (book, plays, looks): (
            Res<'_, EffectBook>,
            Res<'_, EffectPlays>,
            Res<'_, UnitLooks>,
        ),
        (mut run, mut damage, time): (
            ResMut<'_, ParticleRun>,
            ResMut<'_, DamageRun>,
            Res<'_, Time<ViewClock>>,
        ),
        heights: Option<Res<'_, GroundHeights>>,
        added: Query<'_, '_, (Entity, &DrawingOf, &LookStates), Added<LookStates>>,
        drawings: DamageDrawings<'_, '_>,
        units: Query<'_, '_, (Option<&Life>, &UnitTags), Allow<Unpredicted>>,
        (dressed, places): (
            Query<'_, '_, &'static Dressed>,
            Query<'_, '_, &'static GlobalTransform>,
        ),
    ) {
        let damage = &mut *damage;
        for (root, unit, look) in &added {
            let plays = plays.of_type(look.unit_type());
            if plays.is_some_and(|plays| plays.damage.is_some()) {
                damage.drawings.push(DamageDrawing {
                    root,
                    unit: unit.0,
                    stage: None,
                    entered: None,
                    respread: false,
                    held: 0,
                    systems: Vec::new(),
                    spread: Vec::new(),
                    timers: Vec::new(),
                });
            }
        }
        let nodes = DrawnNodes {
            looks: &looks,
            dressed: &dressed,
            places: &places,
        };
        let DamageRun {
            drawings: held,
            dice,
            points,
        } = damage;
        let mut cx = DamageCx {
            book: &book,
            run: &mut run,
            heights: heights.as_deref(),
            now: time.elapsed(),
            dice,
            points,
        };
        held.retain_mut(|drawing| {
            let Ok((_, look, root, visibility, ghost)) = drawings.get(drawing.root) else {
                drawing.end_stage(cx.run);
                drawing.end_spreads(cx.run);
                return false;
            };
            let play = plays
                .of_type(look.unit_type())
                .and_then(|plays| plays.damage.as_ref())
                .expect("a drawing held is of a look of damage");
            if let Ok((life, tags)) = units.get(drawing.unit) {
                let stage = play.stage(life.map(|life| [life.current(), life.max()]));
                if drawing.stage != Some(stage) {
                    drawing.end_stage(cx.run);
                    let fell = drawing.stage.is_some_and(|before| stage > before);
                    drawing.entered = Some(if fell {
                        StageEntry::Fell
                    } else {
                        StageEntry::Entered
                    });
                    drawing.stage = Some(stage);
                    drawing.respread = true;
                }
                let held = play.spreads_held(tags.tags);
                if held != drawing.held {
                    drawing.held = held;
                    drawing.respread = true;
                }
            }
            let Some(stage) = drawing.stage else {
                return true;
            };
            let drawn = Drawn {
                look,
                root: state_run::unscaled(root),
                nodes,
            };
            if (drawing.entered.is_some() || drawing.respread) && nodes.ready(look) {
                if let Some(entry) = drawing.entered.take() {
                    drawing.enter((play, stage, entry), drawn, &mut cx);
                }
                if std::mem::take(&mut drawing.respread) {
                    drawing.end_spreads(cx.run);
                    drawing.spread(play, drawn, &mut cx);
                }
            }
            drawing.play_timed(play.effects(stage), drawn.root, &mut cx);
            let hidden = *visibility == Visibility::Hidden || ghost;
            for systems in [&mut drawing.systems, &mut drawing.spread] {
                systems.retain(|system| {
                    let at = drawn.root * Affine3A::from_translation(system.in_root);
                    let placed = cx.run.place(system.key, at);
                    if hidden {
                        cx.run.stop(system.key);
                    } else {
                        cx.run.resume(system.key);
                    }
                    placed == SystemMove::Moved
                });
            }
            true
        });
    }
}

#[cfg(test)]
pub(crate) mod reach_in {
    use crate::view::effects::damage_run::DamageRun;

    impl DamageRun {
        /// The drawings it holds, and the systems their stages and their spreads run.
        pub(crate) fn counts(&self) -> [usize; 3] {
            let drawings = self.drawings.iter();
            let stages = drawings.clone().map(|drawing| drawing.systems.len()).sum();
            let spreads = drawings.map(|drawing| drawing.spread.len()).sum();
            [self.drawings.len(), stages, spreads]
        }
    }
}
