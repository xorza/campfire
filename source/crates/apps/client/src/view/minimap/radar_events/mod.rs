use std::f32::consts::TAU;

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::message::{Message, MessageWriter};
use bevy::ecs::query::{Allow, Changed, Or};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::math::{FloatExt, Vec2};
use campfire_client_files::{AttackMark, BeaconPulse, Minimap, RadarMark, RadarShown, RadarSpin};
use campfire_common::{Tick, Ticks};
use campfire_math::Num;
use campfire_mode::{Cue, MinimapMark};
use campfire_orders::Beacons;
use campfire_sim::{MatchRate, Position, SimTick, Unpredicted};
use campfire_units::{Life, Owner, StatusTags};
use campfire_values::{NameId, UnitType};

use crate::own_player::OwnPlayer;
use crate::view::camera_rig::CameraRig;
use crate::view::float_num::FloatNum;
use crate::view::minimap::{MinimapGround, MinimapView, line};
use crate::view::new_cues::NewCues;

/// The units whose status tags changed, any of which may have come a beacon.
type NewTags<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static StatusTags, &'static Position),
    (Changed<StatusTags>, Allow<Unpredicted>),
>;

/// The minimap's events (12-client.md, Radar events; 04-capabilities/control.md, Beacons): the
/// HUD's marks of an attack, of a beacon that comes and of a beacon's pulse, each none for no mark;
/// the attacks on its player's units, the beacons that came and the marks of the mode's scripts, up
/// to `MOST`, the oldest replaced, as Zero Hour's `Radar` keeps its `MAX_RADAR_EVENTS`; the place of
/// the last, which a key looks at however long ago it came; and the beacons the client holds, up to
/// `MOST`, which pulse.
#[derive(Resource, Debug)]
pub(crate) struct RadarEvents {
    attack: Option<AttackMark>,
    information: Option<RadarMark>,
    pulse: Option<BeaconPulse>,
    events: Vec<RadarEvent>,
    /// The place in `events` of the next event, once they are `MOST`.
    next: usize,
    last: Option<Vec2>,
    beacons: Vec<HeldBeacon>,
}

/// An event: where on the ground it came, the tick it came at, and what it marks.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RadarEvent {
    at: Vec2,
    tick: Tick,
    kind: EventKind,
}

/// What an event marks: an attack on a unit of the player's, or a beacon that came, or either as a
/// script marks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EventKind {
    Attack,
    Information,
}

/// A beacon the client holds: its entity, where on the ground it stands, and the tick the client
/// first held it at, from which it pulses.
#[derive(Debug, Clone, Copy, PartialEq)]
struct HeldBeacon {
    entity: Entity,
    at: Vec2,
    first: Tick,
}

/// The time a mark is drawn at: the tick, at the match's rate.
#[derive(Debug, Clone, Copy)]
pub(super) struct EventTime {
    pub(super) now: Tick,
    pub(super) rate: MatchRate,
}

/// An attack's event the minimap marked on a unit of the player's, which the announcer tells
/// (12-client.md, An announcement tells what its player's client sees).
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AttackMarked {
    pub(crate) unit: Entity,
}

/// On a unit of the player's: its life when its life last changed, which a drop from marks an
/// attack. In a sparse set, as it comes to a unit after its spawn.
#[derive(Component, Debug)]
#[component(storage = "SparseSet")]
pub(crate) struct LifeHeard(Num);

/// The corners of a mark's triangle, in turns of its spin, as `drawSingleGenericEvent` places them
/// with the ground's second axis up: on the minimap, whose rows go down, the same triangle.
const CORNERS: [f32; 3] = [0.0, -TAU / 3.0, TAU / 3.0];

impl RadarEvents {
    /// The most events kept, and the most beacons that pulse.
    const MOST: usize = 64;

    /// The events of a minimap of `look`'s marks, none yet.
    pub(super) fn new(look: &Minimap) -> Self {
        Self {
            attack: look.attack,
            information: look.information,
            pulse: look.pulse,
            events: Vec::with_capacity(Self::MOST),
            next: 0,
            last: None,
            beacons: Vec::with_capacity(Self::MOST),
        }
    }

    /// Marks an attack on each of the player's units whose life dropped since it last changed, of
    /// a type the minimap shows, but within the mark's quiet after the last, over the whole map,
    /// as retail Zero Hour's `tryEvent` keeps it, each mark written to `marked`, as
    /// `tryUnderAttackEvent` tells EVA of the event it made; a unit that becomes the player's hears
    /// its life from then on.
    #[expect(
        clippy::type_complexity,
        reason = "a Bevy query names its data and its filters in one type"
    )]
    pub(super) fn hear(
        (own, view, rate, tick): (
            OwnPlayer<'_, '_>,
            Res<'_, MinimapView>,
            Res<'_, MatchRate>,
            Res<'_, SimTick>,
        ),
        mut units: Query<
            '_,
            '_,
            (
                Entity,
                &Life,
                &Position,
                &UnitType,
                &Owner,
                Option<&mut LifeHeard>,
            ),
            (Or<(Changed<Life>, Changed<Owner>)>, Allow<Unpredicted>),
        >,
        (mut events, mut marked): (ResMut<'_, Self>, MessageWriter<'_, AttackMarked>),
        mut commands: Commands<'_, '_>,
    ) {
        let Some(mark) = events.attack else {
            return;
        };
        let own = own.player_slot();
        let quiet = rate.window(u64::from(mark.quiet_ms));
        for (unit, life, position, &unit_type, owner, heard) in &mut units {
            let current = life.current();
            let Some(mut heard) = heard else {
                if Some(owner.player_slot()) == own {
                    commands.entity(unit).insert(LifeHeard(current));
                }
                continue;
            };
            let dropped = current < heard.0;
            heard.0 = current;
            let shown = view.shown.get(unit_type.index()) != Some(&RadarShown::Never);
            if dropped && shown && Some(owner.player_slot()) == own {
                let at = position.get();
                let at = Vec2::new(at.x.float(), at.z.float());
                let now = tick.start();
                if !events.is_quiet(now, quiet) {
                    events.push(RadarEvent {
                        at,
                        tick: now,
                        kind: EventKind::Attack,
                    });
                    marked.write(AttackMarked { unit });
                }
            }
        }
    }

    /// Holds each beacon the client comes to hold, a unit whose status tags hold the beacon's tag,
    /// marking where it came with the information's mark, the last event, as Zero Hour's
    /// `onPlaceBeacon` makes a `RADAR_EVENT_INFORMATION` for its player and its allies, who alone
    /// hold it (04-capabilities/control.md, Beacons); and lets go of each that left, or whose tag
    /// went. Past `MOST` beacons a new one neither marks nor pulses.
    pub(super) fn hear_beacons(
        tick: Res<'_, SimTick>,
        changed: NewTags<'_, '_>,
        held: Query<'_, '_, &StatusTags, Allow<Unpredicted>>,
        mut events: ResMut<'_, Self>,
    ) {
        let beacon = |tags: &StatusTags| tags.get().contains(Beacons::TAG.tag());
        let stands = |at: &HeldBeacon| held.get(at.entity).is_ok_and(beacon);
        if !events.beacons.iter().all(stands) {
            events.beacons.retain(stands);
        }
        for (entity, tags, position) in &changed {
            let known = events.beacons.iter().any(|at| at.entity == entity);
            if known || !beacon(tags) || events.beacons.len() == Self::MOST {
                continue;
            }
            let at = position.get();
            let at = Vec2::new(at.x.float(), at.z.float());
            let now = tick.start();
            events.beacons.push(HeldBeacon {
                entity,
                at,
                first: now,
            });
            if events.information.is_some() {
                events.push(RadarEvent {
                    at,
                    tick: now,
                    kind: EventKind::Information,
                });
            }
        }
    }

    /// Marks each place a new cue of the match's marks, by the HUD's mark of its kind, the last
    /// event (03-game-scripting.md, A cue plays once), as `Radar::createEvent` makes one for every
    /// player; it neither waits for an attack's quiet nor is told by the announcer.
    pub(super) fn hear_cues(
        (tick, mut cues): (Res<'_, SimTick>, NewCues<'_, '_>),
        mut events: ResMut<'_, Self>,
    ) {
        for cue in cues.read() {
            let Cue::Mark { mark, at } = cue else {
                continue;
            };
            let kind = match mark {
                MinimapMark::Attack => EventKind::Attack,
                MinimapMark::Information => EventKind::Information,
            };
            if events.mark_of(kind).is_some() {
                events.push(RadarEvent {
                    at: Vec2::new(at.x.float(), at.z.float()),
                    tick: tick.start(),
                    kind,
                });
            }
        }
    }

    /// Moves the camera to the last event.
    pub(super) fn view_last(events: Res<'_, Self>, mut rig: ResMut<'_, CameraRig>) {
        if let Some(last) = events.last {
            rig.look_at(last);
        }
    }

    /// Whether an attack's event came less than `quiet` before `now`.
    fn is_quiet(&self, now: Tick, quiet: Ticks) -> bool {
        self.events.iter().any(|event| {
            event.kind == EventKind::Attack && now.since(event.tick).is_none_or(|ago| ago < quiet)
        })
    }

    /// The mark of an event of `kind`.
    fn mark_of(&self, kind: EventKind) -> Option<RadarMark> {
        match kind {
            EventKind::Attack => self.attack.map(|attack| attack.mark),
            EventKind::Information => self.information,
        }
    }

    fn push(&mut self, event: RadarEvent) {
        if self.events.len() < Self::MOST {
            self.events.push(event);
        } else {
            self.events[self.next] = event;
            self.next = (self.next + 1) % Self::MOST;
        }
        self.last = Some(event.at);
    }

    /// Whether a mark shows at `time`: an event's that lives, or a pulse's, while a beacon stands.
    pub(super) fn shows(&self, time: EventTime) -> bool {
        let lives = |event: &RadarEvent| {
            self.mark_of(event.kind)
                .is_some_and(|mark| time.age_ms(event.tick) < mark.life_ms as f32)
        };
        self.events.iter().any(lives) || (self.pulse.is_some() && !self.beacons.is_empty())
    }

    /// Draws on `texels`, the minimap of `ground`, the mark of each event that shows at `time`, and
    /// the pulse of each beacon held, its mark again each `every_ms` from when the client first
    /// held it, as `BeaconClientUpdate` makes it.
    pub(super) fn draw(&self, texels: &mut [u8], ground: &MinimapGround, time: EventTime) {
        for event in &self.events {
            if let Some(mark) = self.mark_of(event.kind) {
                Self::draw_mark(texels, ground, mark, event.at, time.age_ms(event.tick));
            }
        }
        let Some(pulse) = self.pulse else {
            return;
        };
        let every = pulse.every_ms.get() as f32;
        for beacon in &self.beacons {
            let age = time.age_ms(beacon.first);
            if age >= every {
                Self::draw_mark(texels, ground, pulse.mark, beacon.at, age % every);
            }
        }
    }

    /// Draws `mark` round `at`, `age_ms` after it came, as `drawSingleGenericEvent` and
    /// `drawSingleBeaconEvent` draw it: nothing past its life; else a triangle whose corners stand
    /// its radius from `at`, turning as its spin turns, each side shading from the first color to
    /// the second along its part within the minimap, laid over the minimap by its alpha, which
    /// fades over the mark's last `fade_ms`.
    #[expect(
        clippy::cast_sign_loss,
        reason = "a color laid over another by an alpha within 0 and 1 stands between two bytes"
    )]
    fn draw_mark(
        texels: &mut [u8],
        ground: &MinimapGround,
        mark: RadarMark,
        at: Vec2,
        age_ms: f32,
    ) {
        let (life, fade) = (mark.life_ms as f32, mark.fade_ms as f32);
        if age_ms >= life {
            return;
        }
        let [start, least] = mark.radius.map(f32::from);
        let cell = ground.frame.size / ground.side as f32;
        let [first, second] = mark.colors.map(|color| color.map(f32::from));
        let radius = (start * (1.0 - age_ms / mark.shrink_ms.get() as f32)).max(least);
        let turned = TAU * age_ms / mark.turn_ms.get() as f32;
        let turned = match mark.spin {
            RadarSpin::Clockwise => turned,
            RadarSpin::Counterclockwise => -turned,
        };
        let corners = CORNERS.map(|corner| {
            let angle = turned + corner;
            at + Vec2::new(angle.cos(), angle.sin()) * radius * cell
        });
        let faded = if fade > 0.0 {
            ((life - age_ms) / fade).min(1.0)
        } else {
            1.0
        };
        for side in 0..3 {
            let ends = ground
                .frame
                .clip(ground.side, corners[side], corners[(side + 1) % 3]);
            let Some([from, to]) = ends else {
                continue;
            };
            line(texels, ground.side, from, to, |texel, share| {
                let color: [f32; 4] =
                    std::array::from_fn(|channel| first[channel].lerp(second[channel], share));
                let alpha = color[3] / 255.0 * faded;
                // Laid over what the overlay holds, each color multiplied by its alpha: whole of
                // its own color at its alpha, and of what lies under at what that leaves.
                let over = [color[0], color[1], color[2], 255.0];
                for (drawn, &over) in texel.iter_mut().zip(&over) {
                    *drawn = f32::from(*drawn).lerp(over, alpha).round() as u8;
                }
            });
        }
    }
}

impl EventTime {
    /// How long before it an event of `tick` came, in milliseconds; 0 for one after it, as a
    /// rollback winds the tick back.
    fn age_ms(self, tick: Tick) -> f32 {
        let ago = self.now.since(tick).unwrap_or(Ticks::ZERO);
        ago.get() as f32 * 1000.0 / self.rate.hz().get() as f32
    }
}

#[cfg(test)]
mod tests;
