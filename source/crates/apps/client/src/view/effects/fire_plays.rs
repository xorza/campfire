use bevy::camera::visibility::Visibility;
use bevy::ecs::query::Allow;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::time::Time;
use bevy::transform::components::GlobalTransform;
use campfire_actions::{ActionProgress, AttackAim};
use campfire_sim::{EntityIndex, Position, Unpredicted};
use campfire_units::Owner;
use campfire_values::{Team, UnitType};

use crate::view::drawing::Drawing;
use crate::view::effects::EffectsPlugin;
use crate::view::effects::beam_run::{Beam, BeamRun};
use crate::view::effects::drawing_follows::DrawingFollows;
use crate::view::effects::effect_book::EffectBook;
use crate::view::effects::effect_plays::{EffectPlays, FireSoundPlay};
use crate::view::effects::muzzle_flashes::MuzzleFlashes;
use crate::view::effects::particle_run::{HeardAt, HeldAt, ParticleRun, SoundSource};
use crate::view::effects::tracer_run::TracerRun;
use crate::view::fire_seen::{DrawnShot, FireSeen, SeenShots, ShotFrom};
use crate::view::ground_heights::GroundHeights;
use crate::view::look_states::LookStates;
use crate::view::map_metric::{self, Lifts};
use crate::view::unit_looks::UnitLooks;
use crate::view::unit_models::dressed::Dressed;
use crate::view::view_clock::ViewClock;

/// A unit as its drawing fires its shot: its type and its drawing.
type Shooters<'w, 's> = Query<'w, 's, (&'static UnitType, &'static Drawing), Allow<Unpredicted>>;

/// A unit as its shot's effects play: its attack, and its player and its team, whose relation
/// says who hears its fire.
type Shooting<'w, 's> = Query<
    'w,
    's,
    (
        &'static ActionProgress,
        Option<&'static Owner>,
        &'static Team,
    ),
    Allow<Unpredicted>,
>;

/// What a shot's fire reads of its drawing: its sight, its look's states, and its models'
/// dressings.
type FiringParts<'w, 's> = (
    Query<'w, 's, &'static mut FireSeen>,
    Query<'w, 's, &'static LookStates>,
    Query<'w, 's, &'static Dressed>,
);

impl EffectsPlugin {
    /// Fires each shot the client saw from its unit's barrel, the next of those its type's state
    /// names for the shot's weapon slot, turned once a shot: shows the barrel's muzzle flash,
    /// triggers the shot as `ShotSeen`, and holds it for the frame's effects with where its fire
    /// plays, the node of the barrel's bone, or its unit's drawing for a barrel of none or a slot
    /// of no barrel, as the game's weapon plays one its draw does not (`Weapon.cpp`). In every
    /// mode: a match of no effects shows the flashes alone. A shot of a unit gone fires nothing.
    pub(super) fn fire(
        (looks, time): (Res<'_, UnitLooks>, Res<'_, Time<ViewClock>>),
        (mut shots, mut flashes): (ResMut<'_, SeenShots>, ResMut<'_, MuzzleFlashes>),
        shooters: Shooters<'_, '_>,
        (mut seen, states, dressed): FiringParts<'_, '_>,
        mut visibilities: Query<'_, '_, &mut Visibility>,
        mut commands: Commands<'_, '_>,
    ) {
        let now = time.elapsed();
        shots.fire(|shot| {
            let (&unit_type, drawing) = shooters.get(shot.unit).ok()?;
            let root = drawing.root();
            let mut fired = seen.get_mut(root).ok()?;
            commands.trigger(shot);
            let mut groups = looks.weapons(unit_type).iter();
            let group = groups.position(|group| group.contains(&shot.action));
            // The nodes of the barrel its shot leaves, as its model's dressing found them: none
            // during a transition or before its scene spawned, when the shot plays at its unit.
            let barrel = group.and_then(|group| {
                let slot = u8::try_from(group).ok()?;
                let barrels = states.get(root).ok()?.barrels(&looks, slot)?;
                let turn = fired.turns.turn(group, barrels.barrels.len());
                let model = dressed.get(barrels.model?).ok()?;
                Some(model.barrel(barrels.barrels[turn]))
            });
            if let Some(flash) = barrel.and_then(|barrel| barrel.flash) {
                flashes.show(flash.nodes, now + flash.time, &mut visibilities);
            }
            Some(DrawnShot {
                shot,
                root,
                at: barrel.and_then(|barrel| barrel.bone).unwrap_or(root),
            })
        });
    }

    /// Plays each shot its drawing fired this frame: its fire's sound at its unit's drawing, or a
    /// loop of it the drawing holds that long past the shot (02-engine-core.md, A loop is held),
    /// its fire effect where the shot fired, the systems it attaches following the drawing, the
    /// tracers it shoots toward the shot's end, as the beam's (02-engine-core.md, A tracer is a
    /// streak toward the target), its hit of a weapon of no projectile at its target's drawing
    /// (02-engine-core.md, A shot's effect at its barrel), and its beam from where it fired to its
    /// target's drawing, or to the ground its attack aims at (02-engine-core.md, A beam is a look
    /// of its shot). A slot's shot aims at what its unit's attack aims at, a defense's at the unit
    /// it struck; a target the client does not hold is struck by no hit and drawn no beam.
    pub(super) fn play_fires(
        (book, plays, time): (
            Res<'_, EffectBook>,
            Res<'_, EffectPlays>,
            Res<'_, Time<ViewClock>>,
        ),
        (mut run, mut follows, mut beams, mut tracers_run): (
            ResMut<'_, ParticleRun>,
            ResMut<'_, DrawingFollows>,
            ResMut<'_, BeamRun>,
            ResMut<'_, TracerRun>,
        ),
        (shots, index, heights, lifts): (
            Res<'_, SeenShots>,
            Res<'_, EntityIndex>,
            Option<Res<'_, GroundHeights>>,
            Lifts<'_>,
        ),
        (shooting, drawn): (
            Shooting<'_, '_>,
            Query<'_, '_, &Drawing, Allow<Unpredicted>>,
        ),
        places: Query<'_, '_, &GlobalTransform>,
    ) {
        let ground = Self::ground(heights.as_deref());
        for &DrawnShot { shot, root, at } in shots.fired() {
            let Some(plays) = plays.of_action(shot.action) else {
                continue;
            };
            let Ok((progress, owner, &team)) = shooting.get(shot.unit) else {
                continue;
            };
            let source = Some(SoundSource {
                owner: owner.map(|owner| owner.player_slot()),
                team,
            });
            match plays.fire_sound {
                Some(FireSoundPlay {
                    sound,
                    held: Some(held),
                }) => run.hold(HeldAt {
                    sound,
                    holder: root,
                    source,
                    until: time.elapsed() + held,
                }),
                Some(FireSoundPlay { sound, held: None }) => {
                    if let Ok(place) = places.get(root) {
                        run.hear(HeardAt {
                            sound,
                            at: place.translation(),
                            source,
                            follows: None,
                        });
                    }
                }
                None => {}
            }
            let aim = match shot.from {
                ShotFrom::Slot(_) => progress.attacking(),
                ShotFrom::Defense(target) => Some(AttackAim::Enemy(target)),
            };
            let target = aim
                .and_then(AttackAim::unit)
                .and_then(|target| index.get(target));
            let target = target.and_then(|target| drawn.get(target).ok());
            let target = target.and_then(|drawing| {
                let root = drawing.root();
                Some((root, places.get(root).ok()?.translation()))
            });
            let end = match (aim, target) {
                (_, Some((root, end))) => Some((Some(root), end)),
                (Some(AttackAim::Ground(point)), None) => {
                    Some((None, map_metric::ground(Position::from(point), lifts.get())))
                }
                _ => None,
            };
            if let (Some(fire), Ok(place)) = (plays.fire, places.get(at)) {
                run.play(&book, fire, place.affine(), &ground);
                if let Ok(root_at) = places.get(root) {
                    follows.follow_last(&run, root, root_at.affine());
                }
                if let Some((_, end)) = end {
                    let tracers = book.list_tracers(fire);
                    tracers_run.shoot(tracers, place.translation(), end, book.step());
                }
            }
            if let (Some(hit), Some((target, _))) = (plays.hit, target)
                && let Ok(place) = places.get(target)
            {
                run.play(&book, hit, place.affine(), &ground);
            }
            let Some(play) = plays.beam else {
                continue;
            };
            if let Some((to, end)) = end {
                beams.add(Beam {
                    from: at,
                    to,
                    end,
                    shot: time.elapsed(),
                    play,
                });
            }
        }
    }
}
