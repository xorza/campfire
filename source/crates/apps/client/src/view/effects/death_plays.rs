use bevy::ecs::entity::Entity;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::{Allow, Has};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy::time::Time;
use bevy::transform::components::GlobalTransform;
use campfire_host::ReceivedTick;
use campfire_sim::Unpredicted;
use campfire_units::Dead;

use crate::view::drawing::{Drawing, TearOff, Undrawn};
use crate::view::dying::DyingDrawing;
use crate::view::effects::drawing_follows::DrawingFollows;
use crate::view::effects::effect_book::{EffectBook, ListId};
use crate::view::effects::effect_plays::EffectPlays;
use crate::view::effects::fall_run::{FallFrom, FallRun, FallStart};
use crate::view::effects::particle_run::ParticleRun;
use crate::view::effects::seen_deaths::{DeathStep, DeathUnderWay, SeenDeaths, UnitNow};
use crate::view::effects::type_way::TypeWay;
use crate::view::effects::wreck_run::{WreckPlay, WreckRun};
use crate::view::effects::{EffectsPlugin, WreckSpawns};
use crate::view::glide::{FrameClocks, Glide};
use crate::view::ground_heights::GroundHeights;
use crate::view::view_clock::ViewClock;

/// The deaths under way: each a death whose start played and whose middle or end is still to.
#[derive(Resource, Debug, Default)]
pub(super) struct DeathsUnderWay(Vec<DeathUnderWay>);

/// What a death's phases are played by: the drawn ground's heights, the match's clock and
/// the frame's clocks a drawing glides on, and the server's state the client holds.
type DeathTimes<'w> = (
    Option<Res<'w, GroundHeights>>,
    Res<'w, Time<ViewClock>>,
    FrameClocks<'w>,
    Res<'w, ReceivedTick>,
);

/// What a death reads of its unit and its drawing: whether the unit is dead, where the drawing
/// stands, and its glide, which an aircraft's fall starts from.
type DeathParts<'w, 's> = (
    Query<'w, 's, Has<Dead>, Allow<Unpredicted>>,
    Query<'w, 's, &'static GlobalTransform>,
    Query<'w, 's, &'static Glide>,
);

/// The runs a death's play writes: the particles, the wrecks, the falls, the systems that follow
/// a drawing, and the deaths under way.
type DeathRuns<'w> = (
    ResMut<'w, ParticleRun>,
    ResMut<'w, WreckRun>,
    ResMut<'w, FallRun>,
    ResMut<'w, DrawingFollows>,
    ResMut<'w, DeathsUnderWay>,
);

/// What a death's play keeps between its frames: the units that live again this frame, and the
/// drawings this frame tears off their units.
type DeathScratch<'s> = (Local<'s, Vec<Entity>>, Local<'s, Vec<TearOff>>);

impl EffectsPlugin {
    /// Gives a unit that lives again its drawing back, standing, in a match of no effects too.
    pub(super) fn redraw_revived(
        mut revived: RemovedComponents<'_, '_, Dead>,
        units: Query<'_, '_, (Has<Dead>, Option<&Drawing>), Allow<Unpredicted>>,
        mut commands: Commands<'_, '_>,
    ) {
        for unit in revived.read() {
            let Ok((false, drawing)) = units.get(unit) else {
                continue;
            };
            commands.entity(unit).remove::<Undrawn>();
            if let Some(drawing) = drawing {
                commands.entity(drawing.root()).try_remove::<DyingDrawing>();
            }
        }
    }

    /// Plays each death as it starts, where its unit's drawing stood as the unit died, the unit
    /// despawned since or not: the dies of its kind whose test its unit's tags passed
    /// (02-engine-core.md, A death plays by its kind), then the way it took (04-capabilities/combat.md,
    /// A death takes a way of its type). The way tears an aircraft's drawing off its unit and falls
    /// it, playing its fall's start, or plays a jet's ground death on the ground (02-engine-core.md,
    /// An aircraft's death falls as a wreck); starts its drawing's dying motion, from now
    /// (02-engine-core.md, A dying look may sink, collapse or fall); and plays its phases
    /// (02-engine-core.md, A death plays its phases): its start, its middle once the client holds
    /// the server's state of its tick, and its end as its unit decays, each where its drawing
    /// stands then, or stood last; a unit that leaves the client's sight first plays no more of it
    /// (04-capabilities/combat.md, A death's decay reaches its clients). A rollback across a
    /// predicted death, which takes `Dead` away and gives it back in one frame from a unit that
    /// stays, plays none again, and a unit that lives again plays no more of its death.
    pub(super) fn play_deaths(
        (book, plays): (Res<'_, EffectBook>, Res<'_, EffectPlays>),
        (mut run, mut wrecks, mut falls, mut follows, mut under_way): DeathRuns<'_>,
        (heights, time, clocks, received): DeathTimes<'_>,
        (mut deaths, mut revived): (ResMut<'_, SeenDeaths>, RemovedComponents<'_, '_, Dead>),
        (units, places, glides): DeathParts<'_, '_>,
        (mut back, mut torn): DeathScratch<'_>,
        mut spawns: WreckSpawns<'_, '_>,
    ) {
        back.clear();
        back.extend(revived.read());
        back.sort_unstable();
        let ground = Self::ground(heights.as_deref());
        let now = time.elapsed();
        let clock = clocks.get();
        for death in deaths.played(&back, |unit| units.contains(unit)) {
            let plays = plays.of_type(death.unit_type);
            let (Some(plays), Some(demise)) =
                (plays.and_then(|plays| plays.death.as_ref()), death.demise)
            else {
                continue;
            };
            for die in plays.dies(demise.kind, death.tags) {
                if !die.effects.is_empty() {
                    run.play_one(&book, &die.effects, death.place, &ground);
                    follows.follow_last(&run, death.root, death.place);
                }
                wrecks.throw_one(&die.wrecks, death.place, &ground, |scene, place| {
                    spawns.spawn(scene, place)
                });
            }
            let Some(taken) = demise.way else {
                continue;
            };
            let Some(play) = plays.way(taken.id) else {
                continue;
            };
            let way = TypeWay {
                unit_type: death.unit_type,
                way: taken.id,
            };
            if let Some(dying) = play.dying {
                let dying = dying.start(death.root, now);
                spawns.commands.entity(death.root).try_insert(dying);
            }
            if let (Some(fall), Ok(glide)) = (&play.fall, glides.get(death.root)) {
                let from = FallFrom {
                    root: death.root,
                    way,
                    at: death.place,
                    velocity: glide.velocity(clock),
                };
                let below = ground(death.place.translation.x, death.place.translation.z);
                let moment = match falls.start(from, fall, below) {
                    FallStart::Falls(moment) => {
                        torn.push(TearOff {
                            unit: death.unit,
                            root: death.root,
                        });
                        moment
                    }
                    FallStart::OnGround(moment) => moment,
                };
                run.play_one(&book, &moment.lists, death.place, &ground);
                wrecks.throw_one(&moment.wrecks, death.place, &ground, |scene, place| {
                    spawns.spawn(scene, place)
                });
            }
            if !play.start.is_empty() {
                run.play_one(&book, &play.start, death.place, &ground);
                follows.follow_last(&run, death.root, death.place);
            }
            wrecks.throw_one(&play.wrecks[0], death.place, &ground, |scene, place| {
                spawns.spawn(scene, place)
            });
            let [_, middle_wrecks, end_wrecks] = &play.wrecks;
            let later = !(play.middle.is_empty() && middle_wrecks.is_empty());
            if !later && play.end.is_empty() && end_wrecks.is_empty() {
                continue;
            }
            under_way.0.push(DeathUnderWay {
                death,
                way,
                middle: later.then_some(taken.middle),
            });
        }
        under_way.0.retain_mut(|under| {
            let Some(play) = plays.of_way(under.way) else {
                return false;
            };
            let unit = match units.get(under.death.unit) {
                Ok(true) => UnitNow::Dead,
                Ok(false) => UnitNow::Living,
                Err(_) => under.went(received.get()),
            };
            let place = places
                .get(under.death.root)
                .ok()
                .map(GlobalTransform::affine);
            let step = under.step(unit, place, received.get());
            let at = under.death.place;
            let mut phase = |lists: &[ListId], throws: &[Vec<WreckPlay>]| {
                run.play_one(&book, lists, at, &ground);
                wrecks.throw_one(throws, at, &ground, |scene, place| {
                    spawns.spawn(scene, place)
                });
            };
            match step {
                DeathStep::Waits => true,
                DeathStep::Ends => false,
                DeathStep::Middle => {
                    phase(&play.middle, &play.wrecks[1]);
                    true
                }
                DeathStep::End => {
                    if under.middle.take().is_some() {
                        phase(&play.middle, &play.wrecks[1]);
                    }
                    phase(&play.end, &play.wrecks[2]);
                    false
                }
            }
        });
        for tear in torn.drain(..) {
            spawns.commands.queue(tear);
        }
    }
}

#[cfg(test)]
pub(super) mod reach_in {
    use super::*;

    impl DeathsUnderWay {
        pub(in crate::view::effects) const fn len(&self) -> usize {
            self.0.len()
        }
    }
}
