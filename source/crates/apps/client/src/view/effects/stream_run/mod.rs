use std::collections::VecDeque;
use std::num::NonZeroUsize;

use bevy::ecs::entity::Entity;
use bevy::ecs::resource::Resource;
use bevy::math::Vec3;
use campfire_projectiles::{Flight, Projectile};
use campfire_sim::StableId;
use campfire_values::ActionId;

use crate::view::effects::effect_plays::StreamPlay;
use crate::view::effects::particle_quads::GroupQuads;

/// The streams the match's projectiles draw (02-engine-core.md, A stream is a look of its
/// shots): each the shots of one source and one action, in the order fired, a hole between two of
/// different aims, as `ProjectileStreamUpdate` keeps them, and the quads of each of their
/// textures' groups.
#[derive(Resource, Debug)]
pub(crate) struct StreamRun {
    streams: Vec<Stream>,
    groups: Vec<GroupQuads>,
    points: Vec<Option<Vec3>>,
}

/// A stream: whose shots it holds, of which action, what its last shot aimed at, how it draws,
/// and its shots' drawings' roots, the oldest first, a hole none.
#[derive(Debug)]
struct Stream {
    source: StableId,
    action: ActionId,
    aim: ShotAim,
    play: StreamPlay,
    shots: VecDeque<Option<Entity>>,
}

/// What a shot aimed at, which a stream breaks at as it changes: a unit, a point, or a way, of a
/// line that aimed at no unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShotAim {
    Unit(StableId),
    Point(campfire_math::Vec3),
    Way(campfire_math::Vec3),
}

/// A shot a stream takes in: its drawing's root, its projectile, and how its type's stream draws.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StreamShot<'a> {
    pub(crate) root: Entity,
    pub(crate) projectile: &'a Projectile,
    pub(crate) play: StreamPlay,
}

/// What a stream's strip is drawn for: where the camera stands, which each strip faces, and the
/// seconds the match's view has run, which its texture scrolls by.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StreamView {
    pub(crate) eye: Vec3,
    pub(crate) seconds: f64,
}

impl StreamRun {
    /// The entries a stream holds at most, its holes among them, `MAX_PROJECTILE_STREAM`: past
    /// them, the oldest goes.
    const ENTRIES: usize = 20;

    /// No stream yet, in `groups` groups of textures.
    pub(crate) fn new(groups: usize) -> Self {
        Self {
            streams: Vec::new(),
            groups: vec![GroupQuads::default(); groups],
            points: Vec::with_capacity(Self::ENTRIES),
        }
    }

    /// Adds `shot` after the last of its source's stream of its action, a hole before it when it
    /// aims at other than the last, as `ProjectileStreamUpdate::addProjectile`; a shot of no stream
    /// yet starts one.
    pub(crate) fn add(&mut self, shot: StreamShot<'_>) {
        let projectile = shot.projectile;
        let source = projectile.source();
        let action = projectile.action();
        let aim = ShotAim::of(projectile.flight());
        let held = self
            .streams
            .iter_mut()
            .find(|stream| stream.source == source && stream.action == action);
        if let Some(stream) = held {
            if stream.aim != aim {
                stream.push(None);
                stream.aim = aim;
            }
            stream.push(Some(shot.root));
        } else {
            let mut shots = VecDeque::with_capacity(Self::ENTRIES);
            shots.push_back(Some(shot.root));
            self.streams.push(Stream {
                source,
                action,
                aim,
                play: shot.play,
                shots,
            });
        }
    }

    /// Drops from each stream's front its holes and the shots `place` gives no place of, and a
    /// stream of none left, as `ProjectileStreamUpdate::cullFrontOfList`; then writes each
    /// group's quads of its streams: of each, its newest entries up to its shots, each run of two
    /// shots or more between its holes and its gone shots one strip through their places, as
    /// `W3DProjectileStreamDraw::doDrawModule` makes its lines. A strip faces `view`'s eye, its
    /// width across, two vertices a shot, its texture's `u` 0 and 1 across and its `v` the shot's
    /// place along the strip times its tiles, scrolled by its scroll a second, white and opaque,
    /// and two triangles between each shot and the next (`SegLineRendererClass`'s
    /// `TILED_TEXTURE_MAP`).
    pub(crate) fn build(&mut self, view: StreamView, place: impl Fn(Entity) -> Option<Vec3>) {
        for group in &mut self.groups {
            group.positions.clear();
            group.uvs.clear();
            group.colors.clear();
            group.indices.clear();
        }
        self.streams.retain_mut(|stream| {
            while let Some(&front) = stream.shots.front() {
                if front.and_then(&place).is_some() {
                    break;
                }
                stream.shots.pop_front();
            }
            !stream.shots.is_empty()
        });
        let points = &mut self.points;
        for stream in &self.streams {
            let play = stream.play;
            let drawn = play
                .shots
                .map_or(stream.shots.len(), |most| NonZeroUsize::from(most).get());
            let skipped = stream.shots.len().saturating_sub(drawn);
            points.clear();
            points.extend(
                stream
                    .shots
                    .iter()
                    .skip(skipped)
                    .map(|shot| shot.and_then(&place)),
            );
            let scroll = (f64::from(play.scroll) * view.seconds).rem_euclid(1.0);
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a fraction of 1 that a texture's coordinate holds"
            )]
            let scroll = scroll as f32;
            let group = &mut self.groups[play.group];
            for run in points.split(Option::is_none) {
                if run.len() < 2 {
                    continue;
                }
                Self::strip(group, run, play, view.eye, scroll);
            }
        }
    }

    /// Writes into `group` the strip through `run`, places of two shots or more, as `build`
    /// draws one, its texture scrolled by `scroll`.
    fn strip(
        group: &mut GroupQuads,
        run: &[Option<Vec3>],
        play: StreamPlay,
        eye: Vec3,
        scroll: f32,
    ) {
        let first = u32::try_from(group.positions.len()).expect("a group's vertices fit u32");
        let at = |index: usize| run[index].expect("a run holds no hole");
        let last = run.len() - 1;
        for index in 0..=last {
            let point = at(index);
            let along = at(index.min(last - 1) + 1) - at(index.max(1) - 1);
            let side = along.cross(eye - point).normalize_or_zero() * (play.width * 0.5);
            #[expect(
                clippy::cast_precision_loss,
                reason = "a stream's shots number at most `ENTRIES`"
            )]
            let v = index as f32 * play.tiles + scroll;
            for (end, u) in [(point - side, 0.0), (point + side, 1.0)] {
                group.positions.push(end.to_array());
                group.uvs.push([u, v]);
                group.colors.push([1.0; 4]);
            }
        }
        let shots = u32::try_from(run.len()).expect("a run's shots fit u32");
        for index in 0..shots - 1 {
            let left = first + 2 * index;
            let [right, next_left, next_right] = [left + 1, left + 2, left + 3];
            group
                .indices
                .extend_from_slice(&[left, right, next_left, next_left, right, next_right]);
        }
    }

    /// The quads of the group `group`, which its mesh takes and gives its last frame's for.
    pub(crate) fn group_mut(&mut self, group: usize) -> &mut GroupQuads {
        &mut self.groups[group]
    }
}

impl Stream {
    /// Puts `entry` after its last, its oldest gone once it holds `StreamRun::ENTRIES`.
    fn push(&mut self, entry: Option<Entity>) {
        if self.shots.len() == StreamRun::ENTRIES {
            self.shots.pop_front();
        }
        self.shots.push_back(entry);
    }
}

impl ShotAim {
    /// What a shot of `flight` aimed at: its unit, if one, else its point, or of a line, its way.
    const fn of(flight: Flight) -> Self {
        match flight {
            Flight::Homing { target } => Self::Unit(target),
            Flight::Line {
                aimed: Some(unit), ..
            }
            | Flight::Curve {
                aimed: Some(unit), ..
            }
            | Flight::Steered {
                aimed: Some(unit), ..
            }
            | Flight::Fall {
                aimed: Some(unit), ..
            } => Self::Unit(unit),
            Flight::Curve { to, .. } | Flight::Steered { to, .. } | Flight::Fall { to, .. } => {
                Self::Point(to)
            }
            Flight::Line { direction, .. } => Self::Way(direction),
        }
    }
}

#[cfg(test)]
mod tests;
