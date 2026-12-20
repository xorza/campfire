use std::f32::consts::PI;
use std::time::Duration;

use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::query::Allow;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res, ResMut, SystemParam};
use bevy::math::{FloatExt, Vec3};
use bevy::time::Time;
use bevy::transform::components::Transform;
use campfire_common::Tick;
use campfire_mode::{
    CameraChange, CameraFacing, CameraPlace, CameraSpan, CameraSpot, Logged, MatchCamera, MatchCues,
};
use campfire_sim::{EntityIndex, MatchRate, SimTick, Unpredicted};

use crate::view::camera_rig::{CameraRig, CameraStage};
use crate::view::drawing::Drawing;
use crate::view::float_num::FloatNum;
use crate::view::ground_heights::GroundHeights;
use crate::view::homed::Homed;
use crate::view::view_clock::ViewClock;

/// The match's scene camera on this client (03-game-scripting.md, A scene moves the player's own
/// camera): how many of the match's changes it took, and what they move of the player's rig, each
/// part on its own, until it arrives or the player moves the rig; and how long the match ran before
/// the client held it, which its clock starts from, as a change may be older than the client.
#[derive(Resource, Debug, Default)]
pub(crate) struct SceneCamera {
    played: u64,
    tracks: CameraTracks,
    ran: Duration,
}

/// What moves a camera, by its parts.
#[derive(Debug, Default, PartialEq)]
struct CameraTracks {
    place: Option<PlaceTrack>,
    yaw: Option<YawTrack>,
    eye: Option<EyeTrack>,
    tilt: Option<TiltTrack>,
}

/// The pivot's way to a spot, its height on the way as its plane; over a unit it ends only as the
/// unit goes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PlaceTrack {
    from: Vec3,
    to: CameraSpot,
    span: TrackSpan,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct YawTrack {
    from: f32,
    to: YawEnd,
    span: TrackSpan,
}

/// What a camera turns to: by so many radians, or to face a spot, for a while past its span.
#[derive(Debug, Clone, Copy, PartialEq)]
enum YawEnd {
    By(f32),
    Facing { spot: CameraSpot, hold: Duration },
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct EyeTrack {
    from: f32,
    to: f32,
    span: TrackSpan,
}

/// The tilt's way, and its pitch's to the one at rest, which the tilt is a share of.
#[derive(Debug, Clone, Copy, PartialEq)]
struct TiltTrack {
    from: f32,
    to: f32,
    pitch_from: f32,
    pitch_to: f32,
    span: TrackSpan,
}

/// When a change begins, by the match's clock, how long it lasts, and the shares of it its speed
/// rises over and is even until, as Zero Hour's `ParabolicEase` eases one.
#[derive(Debug, Clone, Copy, PartialEq)]
struct TrackSpan {
    begun: Duration,
    lasts: Duration,
    rise: f32,
    even: f32,
}

/// The match's entity, with its cues from its spawn and its camera from its first change.
type MatchCameras<'w, 's> =
    Query<'w, 's, (Ref<'static, MatchCues>, Option<Ref<'static, MatchCamera>>), Allow<Unpredicted>>;

/// Where the spots a scene's camera goes to lie: the drawn units, and the ground.
#[derive(SystemParam, Debug)]
pub(crate) struct SceneSpots<'w, 's> {
    index: Res<'w, EntityIndex>,
    drawings: Query<'w, 's, &'static Drawing, Allow<Unpredicted>>,
    places: Query<'w, 's, &'static Transform>,
    heights: Option<Res<'w, GroundHeights>>,
}

impl SceneSpots<'_, '_> {
    /// The ground's height beneath `x` and `z`.
    fn ground(&self, x: f32, z: f32) -> f32 {
        (self.heights.as_deref()).map_or(0.0, |heights| heights.at(x, z))
    }

    /// Where `spot` lies: a point on the ground beneath it, a unit where it is drawn; none for a
    /// unit the client draws none of.
    fn find(&self, spot: CameraSpot) -> Option<Vec3> {
        match spot {
            CameraSpot::Point(at) => {
                let [x, z] = [at.x, at.z].map(FloatNum::float);
                Some(Vec3::new(x, self.ground(x, z), z))
            }
            CameraSpot::Unit(id) => {
                let drawing = self.drawings.get(self.index.get(id)?).ok()?;
                let place = self.places.get(drawing.root()).ok()?;
                Some(place.translation)
            }
        }
    }
}

impl SceneCamera {
    /// Moves the player's rig by the changes the match made to the camera: each new one begins as
    /// the client first holds it, the latest of several now and those before it as many ticks
    /// earlier, and, as the client comes to hold the match, each at its own tick. A rig the player
    /// moved, or any other, since the last frame ends what moves it before that.
    pub(crate) fn direct(
        (time, rate, tick): (
            Res<'_, Time<ViewClock>>,
            Res<'_, MatchRate>,
            Res<'_, SimTick>,
        ),
        (cameras, spots): (MatchCameras<'_, '_>, SceneSpots<'_, '_>),
        (mut scene, mut rig): (ResMut<'_, Self>, ResMut<'_, CameraRig>),
        mut commands: Commands<'_, '_>,
    ) {
        let scene = &mut *scene;
        let pivot = rig.pivot();
        let ground = spots.ground(pivot.x, pivot.y);
        if rig.is_changed() && !rig.is_added() {
            scene.tracks = CameraTracks::default();
            if rig.is_staged() {
                rig.unstage(ground);
            }
        }
        let held = cameras.single().ok();
        let joined = held.as_ref().is_some_and(|(cues, _)| cues.is_added());
        if joined {
            *scene = Self {
                ran: rate.lasts(tick.start().since(Tick::ZERO).unwrap_or_default()),
                ..Self::default()
            };
        }
        let now = scene.ran + time.elapsed();
        let camera = held.and_then(|(_, camera)| camera.filter(DetectChanges::is_changed));
        if camera.is_none() && scene.tracks == CameraTracks::default() {
            return;
        }
        let mut stage = rig.stage(ground);
        let find = |spot| spots.find(spot);
        if let Some(camera) = camera {
            let log = camera.log();
            let latest = if joined {
                Some(tick.start())
            } else {
                log.since(scene.played).last().map(|given| given.tick)
            };
            for Logged { value, tick } in log.since(scene.played) {
                let ago = latest.and_then(|latest| latest.since(*tick));
                let ago = ago.map_or(Duration::ZERO, |ago| rate.lasts(ago));
                let at = ChangeAt {
                    begun: now.saturating_sub(ago),
                    rest: rig.rest_pitch(),
                    rate: *rate,
                };
                scene.tracks.step(at.begun, &mut stage, find);
                scene.tracks.take(value, &stage, &at, find);
            }
            scene.played = log.given();
            // The scene's camera stands where the match put it, not over the player's first unit.
            commands.insert_resource(Homed);
        }
        scene.tracks.step(now, &mut stage, find);
        rig.set_stage(stage);
    }
}

/// When a change begins, a camera's pitch at rest, and the match's rate.
#[derive(Debug, Clone, Copy)]
struct ChangeAt {
    begun: Duration,
    rest: f32,
    rate: MatchRate,
}

impl CameraTracks {
    /// Takes `change`, begun at `at`, of the camera that stands at `stage` then: each part it gives
    /// goes from there, in place of any that moved it, a spot being where `find` gives it.
    fn take(
        &mut self,
        change: &CameraChange,
        stage: &CameraStage,
        at: &ChangeAt,
        find: impl Fn(CameraSpot) -> Option<Vec3>,
    ) {
        let &CameraChange {
            place,
            facing,
            height,
            tilt,
            span,
        } = change;
        let span = TrackSpan::of(span, at);
        // A camera that goes to a place turns no further, and one that turns goes no further to a
        // place.
        match place {
            Some(place) => {
                self.yaw = self.yaw.filter(|_| place == CameraPlace::Stand);
                self.place = match place {
                    CameraPlace::Stand => None,
                    CameraPlace::Spot(to) => Some(PlaceTrack {
                        from: stage.pivot,
                        to,
                        span,
                    }),
                };
            }
            None if facing.is_some() => {
                let follows = |track: &PlaceTrack| matches!(track.to, CameraSpot::Unit(_));
                self.place = self.place.filter(follows);
            }
            None => {}
        }
        if let Some(facing) = facing {
            let from = stage.yaw;
            let to = match facing {
                CameraFacing::Yaw(yaw) => YawEnd::By(short_way(yaw.float().to_radians() - from)),
                CameraFacing::Turn(by) => YawEnd::By(by.float().to_radians()),
                CameraFacing::Toward {
                    spot: spot @ CameraSpot::Unit(_),
                    hold,
                } => YawEnd::Facing {
                    spot,
                    hold: at.rate.lasts(hold),
                },
                CameraFacing::Toward { spot, .. } => {
                    let seen_from = match place {
                        Some(CameraPlace::Spot(place)) => find(place),
                        Some(CameraPlace::Stand) | None => Some(stage.pivot),
                    };
                    let yaw = seen_from
                        .zip(find(spot))
                        .and_then(|(a, b)| facing_yaw(a, b));
                    YawEnd::By(yaw.map_or(0.0, |yaw| short_way(yaw - from)))
                }
            };
            self.yaw = Some(YawTrack { from, to, span });
        }
        if let Some(height) = height {
            self.eye = Some(EyeTrack {
                from: stage.eye,
                to: height.float(),
                span,
            });
        }
        if let Some(tilt) = tilt {
            self.tilt = Some(TiltTrack {
                from: stage.tilt,
                to: tilt.float(),
                pitch_from: stage.pitch,
                pitch_to: at.rest,
                span,
            });
        }
    }

    /// Moves `stage` to where its tracks stand it at `now`, and drops each that arrived, or whose
    /// unit `find` gives none of.
    fn step(
        &mut self,
        now: Duration,
        stage: &mut CameraStage,
        find: impl Fn(CameraSpot) -> Option<Vec3>,
    ) {
        self.place = self.place.filter(|track| {
            let Some(to) = find(track.to) else {
                return false;
            };
            stage.pivot = track.from.lerp(to, track.span.share(now));
            matches!(track.to, CameraSpot::Unit(_)) || !track.span.is_over(now)
        });
        self.yaw = self.yaw.filter(|track| {
            let share = track.span.share(now);
            match track.to {
                YawEnd::By(by) => {
                    stage.yaw = track.from + by * share;
                    !track.span.is_over(now)
                }
                YawEnd::Facing { spot, hold } => {
                    let Some(to) = find(spot) else {
                        return false;
                    };
                    if let Some(yaw) = facing_yaw(stage.pivot, to) {
                        stage.yaw = track.from + short_way(yaw - track.from) * share;
                    }
                    !track.span.is_over(now.saturating_sub(hold))
                }
            }
        });
        self.eye = self.eye.filter(|track| {
            stage.eye = track.from.lerp(track.to, track.span.share(now));
            !track.span.is_over(now)
        });
        self.tilt = self.tilt.filter(|track| {
            let share = track.span.share(now);
            stage.tilt = track.from.lerp(track.to, share);
            stage.pitch = track.pitch_from.lerp(track.pitch_to, share);
            !track.span.is_over(now)
        });
    }
}

impl TrackSpan {
    /// `span` from where `at` begins it.
    fn of(span: CameraSpan, at: &ChangeAt) -> Self {
        let [lasts, ease_in, ease_out] =
            [span.lasts, span.ease_in, span.ease_out].map(|ticks| at.rate.lasts(ticks));
        let share = |part: Duration| {
            if lasts.is_zero() {
                0.0
            } else {
                part.div_duration_f32(lasts)
            }
        };
        Self {
            begun: at.begun,
            lasts,
            rise: share(ease_in),
            even: 1.0 - share(ease_out),
        }
    }

    fn is_over(self, now: Duration) -> bool {
        now >= self.begun + self.lasts
    }

    /// The share of its way a change went by `now`: its speed rises evenly from none over its
    /// `rise`, stays, and falls evenly to none from its `even` on.
    fn share(self, now: Duration) -> f32 {
        if self.is_over(now) {
            return 1.0;
        }
        let Self { rise, even, .. } = self;
        let t = now.saturating_sub(self.begun).div_duration_f32(self.lasts);
        // The way of a speed of 1 between the ends, each end's speed half of it on average, over
        // twice that of the whole span.
        let whole = 1.0 + even - rise;
        if t < rise {
            t * t / (rise * whole)
        } else if t <= even {
            (rise + 2.0 * (t - rise)) / whole
        } else {
            let left = 1.0 - t;
            1.0 - left * left / ((1.0 - even) * whole)
        }
    }
}

/// `turn`, in radians, the short way round: above −π, up to π.
fn short_way(turn: f32) -> f32 {
    PI - (PI - turn).rem_euclid(2.0 * PI)
}

/// The yaw that looks from `from` to `to` over the ground, as a rig's; none from a place to itself,
/// closer than 0.1 m, as Zero Hour turns toward none.
fn facing_yaw(from: Vec3, to: Vec3) -> Option<f32> {
    let way = to - from;
    (way.x.hypot(way.z) >= 0.1).then(|| (-way.x).atan2(-way.z))
}

#[cfg(test)]
mod tests;
