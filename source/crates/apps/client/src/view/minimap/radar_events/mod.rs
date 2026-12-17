use std::f32::consts::TAU;

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{Allow, Changed, Or};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::math::{FloatExt, Vec2};
use campfire_client_files::{AttackMark, RadarShown};
use campfire_common::{Tick, Ticks};
use campfire_math::Num;
use campfire_sim::{MatchRate, Position, SimTick, Unpredicted};
use campfire_units::{Life, Owner};
use campfire_values::{NameId, UnitType};

use crate::own_player::OwnPlayer;
use crate::view::camera_rig::CameraRig;
use crate::view::float_num::FloatNum;
use crate::view::minimap::{MinimapGround, MinimapView, line};

/// The minimap's events (control-bar.md, Radar events): the HUD's mark of an attack, none for no
/// mark; the attacks on its player's units, up to `MOST`, the oldest replaced, as Zero Hour's
/// `Radar` keeps its `MAX_RADAR_EVENTS`; and the place of the last, which a key looks at however
/// long ago it came.
#[derive(Resource, Debug)]
pub(crate) struct RadarEvents {
    mark: Option<AttackMark>,
    events: Vec<RadarEvent>,
    /// The place in `events` of the next event, once they are `MOST`.
    next: usize,
    last: Option<Vec2>,
}

/// An event: where on the ground it came, and the tick it came at.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RadarEvent {
    at: Vec2,
    tick: Tick,
}

/// The time a mark is drawn at: the tick, at the match's rate.
#[derive(Debug, Clone, Copy)]
pub(super) struct EventTime {
    pub(super) now: Tick,
    pub(super) rate: MatchRate,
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
    /// The most events kept.
    const MOST: usize = 64;

    pub(super) fn new(mark: Option<AttackMark>) -> Self {
        Self {
            mark,
            events: Vec::with_capacity(Self::MOST),
            next: 0,
            last: None,
        }
    }

    /// Marks an attack on each of the player's units whose life dropped since it last changed, of
    /// a type the minimap shows, but within the mark's quiet after the last, over the whole map,
    /// as retail Zero Hour's `tryEvent` keeps it; a unit that becomes the player's hears its life
    /// from then on.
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
        mut events: ResMut<'_, Self>,
        mut commands: Commands<'_, '_>,
    ) {
        let Some(mark) = events.mark else {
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
                    events.push(RadarEvent { at, tick: now });
                }
            }
        }
    }

    /// Moves the camera to the last event.
    pub(super) fn view_last(events: Res<'_, Self>, mut rig: ResMut<'_, CameraRig>) {
        if let Some(last) = events.last {
            rig.look_at(last);
        }
    }

    /// Whether an event came less than `quiet` before `now`.
    fn is_quiet(&self, now: Tick, quiet: Ticks) -> bool {
        self.events
            .iter()
            .any(|event| now.since(event.tick).is_none_or(|ago| ago < quiet))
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

    /// Whether a mark shows at `time`.
    pub(super) fn shows(&self, time: EventTime) -> bool {
        self.mark.is_some_and(|mark| {
            let life = mark.life_ms as f32;
            self.events
                .iter()
                .any(|event| time.age_ms(event.tick) < life)
        })
    }

    /// Draws the mark of each event that shows at `time` on `texels`, the minimap of `ground`, as
    /// `drawSingleGenericEvent` draws it: a triangle whose corners stand the mark's radius from the
    /// event, turning clockwise, each side shading from the first color to the second along its
    /// part within the minimap, laid over the minimap by its alpha, which fades over the mark's
    /// last `fade_ms`.
    #[expect(
        clippy::cast_sign_loss,
        reason = "a color laid over another by an alpha within 0 and 1 stands between two bytes"
    )]
    pub(super) fn draw(&self, texels: &mut [u8], ground: &MinimapGround, time: EventTime) {
        let Some(mark) = self.mark else {
            return;
        };
        let [start, least] = mark.radius.map(f32::from);
        let (life, fade) = (mark.life_ms as f32, mark.fade_ms as f32);
        let cell = ground.frame.size / ground.side as f32;
        let [first, second] = mark.colors.map(|color| color.map(f32::from));
        for event in &self.events {
            let age = time.age_ms(event.tick);
            if age >= life {
                continue;
            }
            let radius = (start * (1.0 - age / mark.shrink_ms.get() as f32)).max(least);
            let turned = TAU * age / mark.turn_ms.get() as f32;
            let corners = CORNERS.map(|corner| {
                let angle = turned + corner;
                event.at + Vec2::new(angle.cos(), angle.sin()) * radius * cell
            });
            let faded = if fade > 0.0 {
                ((life - age) / fade).min(1.0)
            } else {
                1.0
            };
            for at in 0..3 {
                let ends = ground
                    .frame
                    .clip(ground.side, corners[at], corners[(at + 1) % 3]);
                let Some([from, to]) = ends else {
                    continue;
                };
                line(texels, ground.side, from, to, |texel, share| {
                    let color: [f32; 4] =
                        std::array::from_fn(|channel| first[channel].lerp(second[channel], share));
                    let alpha = color[3] / 255.0 * faded;
                    for (drawn, &over) in texel.iter_mut().zip(&color[..3]) {
                        *drawn = f32::from(*drawn).lerp(over, alpha).round() as u8;
                    }
                });
            }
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
