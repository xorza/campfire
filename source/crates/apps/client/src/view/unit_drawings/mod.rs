use std::collections::BTreeMap;

use bevy::asset::{Assets, Handle};
use bevy::camera::visibility::Visibility;
use bevy::ecs::bundle::Bundle;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::entity_disabling::Disabled;
use bevy::ecs::lifecycle::{Add, Remove, RemovedComponents};
use bevy::ecs::observer::On;
use bevy::ecs::query::{Added, Allow, Changed, Has, Or, With, Without};
use bevy::ecs::system::{Commands, EntityCommands, Local, Query, Res, ResMut};
use bevy::math::{Quat, Vec3};
use bevy::mesh::{Mesh, Mesh3d, Meshable};
use bevy::pbr::{MeshMaterial3d, StandardMaterial};
use bevy::shape::{Capsule3d, Cuboid};
use bevy::time::Time;
use bevy::transform::components::Transform;
use campfire_actions::{ActionProgress, AttackAim, SlotTimes};
use campfire_combat::DefenseShots;
use campfire_host::ReceivedTick;
use campfire_sim::{EntityIndex, Position, Unpredicted};
use campfire_units::{Avatar, Body, BodyUnit, Dead, Facing, MoveStep, Variation};
use campfire_values::UnitType;

use crate::view::drawing::{Drawing, DrawingOf, Drawn, Undrawn};
use crate::view::drawing_sway::DrawingSway;
use crate::view::dying::{DyingDrawing, DyingPose};
use crate::view::effects::chassis_run::ChassisPose;
use crate::view::fire_seen::FireSeen;
use crate::view::float_num::FloatNum;
use crate::view::footprint::Footprint;
use crate::view::ghost::LeavesGhost;
use crate::view::glide::state_track::StateStop;
use crate::view::glide::{Follows, FrameClocks, Glide, Spot};
use crate::view::ground_decals::{GroundDecals, ShownDecal};
use crate::view::look::{Condition, Look, Pose, ShapeKind, UnitShape};
use crate::view::look_states::LookStates;
use crate::view::map_metric::{self, Lifts};
use crate::view::match_colors::MatchColors;
use crate::view::palette::Palette;
use crate::view::shot_heading::ShotHeading;
use crate::view::unit_looks::UnitLooks;
use crate::view::view_clock::ViewClock;
use crate::view::view_dice::ViewDice;
use crate::view::worn::Worn;

/// What a root's glide moves: its glide and its transform, whether it turns as its unit faces, a
/// shot's heading, its chassis's pose, its dying, and its sway in the breeze.
type GlidedRoot = (
    &'static Glide,
    &'static mut Transform,
    Has<Turns>,
    Option<&'static ShotHeading>,
    Option<&'static ChassisPose>,
    Option<&'static DyingDrawing>,
    Option<&'static DrawingSway>,
);

/// Draws each unit: a root on the ground, which glides between the places the sim gives its unit,
/// and over it its type's models or the figure of its shape, which leans as its unit attacks and
/// lies as it dies; the unit's despawn takes its drawing along.
#[derive(Debug)]
pub(crate) struct UnitDrawings;

/// On a drawing's root that turns as its unit faces: one of models, which turn whole; a figure
/// leans by its own rotation, and turns none.
#[derive(Component, Debug)]
pub(super) struct Turns;

/// On the figure of a drawing: the child of its root that wears the mesh, and leans and lies down.
#[derive(Component, Debug)]
pub(super) struct Figure;

/// The units not drawn yet, projectiles, areas and units whose drawings were torn off apart:
/// where each stands, its team, whether it
/// walks, whether it is a player's avatar, whether it is dead, whether the client only receives
/// it, else it is the client's own, which it predicts, its body, its type, the way it faces, its
/// sight of its shots and its guise, which it is drawn as.
type NewUnits<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Position,
        Worn,
        Has<MoveStep>,
        Has<Avatar>,
        Has<Dead>,
        Has<Unpredicted>,
        Option<&'static Body>,
        &'static UnitType,
        Option<&'static Variation>,
        Option<&'static Facing>,
        Option<&'static SlotTimes>,
        Option<&'static DefenseShots>,
    ),
    (
        With<BodyUnit>,
        Without<Drawing>,
        Without<Undrawn>,
        Allow<Unpredicted>,
    ),
>;

/// The drawn units the client only receives whose sim place or facing changed.
type MovedUnits<'w, 's> = Query<
    'w,
    's,
    (&'static Position, Option<&'static Facing>, &'static Drawing),
    (Or<(Changed<Position>, Changed<Facing>)>, With<Unpredicted>),
>;

/// How far a unit in its attack's windup leans towards its target, in radians.
const LEAN: f32 = 0.35;

/// The living units with actions, each with the attack it may be in.
type Attackers<'w, 's> =
    Query<'w, 's, (&'static Drawing, &'static ActionProgress), (Without<Dead>, Allow<Unpredicted>)>;

/// The living units whose actions changed, each with the attack it may now be in.
type Started<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static ActionProgress),
    (Changed<ActionProgress>, Without<Dead>, Allow<Unpredicted>),
>;

impl UnitDrawings {
    /// Gives each unit the client received a drawing at its place: a root at its height above the
    /// ground, and over it its type's models, turned the way it faces, or the figure of its
    /// shape, posed as the unit lives or lies dead.
    #[expect(
        clippy::too_many_arguments,
        reason = "a system takes each resource and query it reads"
    )]
    pub(super) fn draw_new(
        palette: Res<'_, Palette>,
        newest: Res<'_, ReceivedTick>,
        units: NewUnits<'_, '_>,
        looks: Res<'_, UnitLooks>,
        (lifts, colors, decals): (
            Lifts<'_>,
            Res<'_, MatchColors>,
            Option<Res<'_, GroundDecals>>,
        ),
        mut meshes: ResMut<'_, Assets<Mesh>>,
        mut capsules: Local<'_, BTreeMap<[u32; 2], Handle<Mesh>>>,
        mut cuboids: Local<'_, BTreeMap<[u32; 3], Handle<Mesh>>>,
        mut commands: Commands<'_, '_>,
    ) {
        let heights = lifts.get();
        for (
            unit,
            &position,
            worn,
            walks,
            avatar,
            dead,
            received,
            body,
            &unit_type,
            variation,
            facing,
            times,
            shots,
        ) in &units
        {
            let Some(follows) = Follows::of(received, *newest) else {
                continue;
            };
            let unit_type = worn.type_drawn(unit_type);
            let at = map_metric::ground(position, heights);
            let variation = variation.copied();
            match looks.draws(unit_type, variation) {
                // A look of no draws draws nothing: its drawing has no shape to point at, ring or
                // gauge, only the place its unit stands.
                Some(draws) if draws.is_empty() => {
                    let spot = Spot {
                        point: at,
                        yaw: 0.0,
                    };
                    let root = (
                        DrawingOf(unit),
                        Transform::from_translation(at),
                        Visibility::default(),
                        Glide::rest(spot, follows),
                    );
                    Self::spawn_root(&mut commands, root, (times, shots));
                    continue;
                }
                // Its states pick and spawn its models.
                Some(draws) => {
                    let spot = Spot {
                        point: at,
                        yaw: yaw(facing),
                    };
                    let shape = UnitShape::of(ShapeKind::of(avatar, walks), body, draws.top());
                    let root = (
                        DrawingOf(unit),
                        Turns,
                        Transform::from_translation(at)
                            .with_rotation(Quat::from_rotation_y(spot.yaw)),
                        Visibility::default(),
                        Glide::rest(spot, follows),
                        shape,
                        LookStates::new(unit_type, variation, draws, unit.to_bits()),
                    );
                    let mut drawing = Self::spawn_root(&mut commands, root, (times, shots));
                    if !walks {
                        drawing.insert(LeavesGhost);
                    }
                    // Its factors drawn by its unit, so a drawing of it drawn again sways alike.
                    if let Some(sway) = looks.sway(unit_type) {
                        let mut dice = ViewDice::new(unit.to_bits());
                        drawing.insert(DrawingSway::new(sway, &mut dice));
                    }
                    // The decal of its power's attack, hidden until it attacks the ground.
                    if let Some(sized) = decals.as_ref().and_then(|decals| decals.attack(unit_type))
                    {
                        drawing.insert(ShownDecal { sized, at: None });
                    }
                    continue;
                }
                None => {}
            }
            let shape = UnitShape::of(ShapeKind::of(avatar, walks), body, None);
            let mesh = match shape.footprint {
                Footprint::Circle(_) => capsules
                    .entry([shape.radius.to_bits(), shape.length().to_bits()])
                    .or_insert_with(|| {
                        meshes.add(Capsule3d::new(shape.radius, shape.length()).mesh())
                    }),
                Footprint::Box { half, .. } => {
                    let size = [2.0 * half[0], shape.height, 2.0 * half[1]];
                    cuboids.entry(size.map(f32::to_bits)).or_insert_with(|| {
                        meshes.add(Cuboid::new(size[0], size[1], size[2]).mesh())
                    })
                }
            };
            let alive = if received {
                &palette.worn[colors.place(worn.wearer())]
            } else {
                &palette.own
            };
            let figure = commands.spawn((Figure, Drawn, Mesh3d(mesh.clone()))).id();
            let look = Look {
                figure,
                alive: alive.clone(),
            };
            let Pose {
                material,
                transform,
            } = look.pose(shape, Condition::of(dead), &palette.dead);
            commands.entity(figure).insert((material, transform));
            let root = (
                DrawingOf(unit),
                Transform::from_translation(at),
                Visibility::default(),
                Glide::rest(
                    Spot {
                        point: at,
                        yaw: 0.0,
                    },
                    follows,
                ),
                look,
                shape,
            );
            Self::spawn_root(&mut commands, root, (times, shots)).add_child(figure);
        }
    }

    /// Spawns the root of a drawing of `parts`, whole: with its sight of its unit's shots, of a
    /// unit of slots at `times` or of defenses' last shots `shots`, so nothing gives it one later.
    fn spawn_root<'a>(
        commands: &'a mut Commands<'_, '_>,
        parts: impl Bundle,
        (times, shots): (Option<&SlotTimes>, Option<&DefenseShots>),
    ) -> EntityCommands<'a> {
        if times.is_none() && shots.is_none() {
            commands.spawn(parts)
        } else {
            commands.spawn((parts, FireSeen::new(times, shots)))
        }
    }

    /// Leans each living unit in its attack's windup towards its target, kept as its attack
    /// starts, and stands it upright again as the attack ends; a figure's pose changes only when
    /// its lean does. A unit that dies leaves the leaning ones, its pose then its death's.
    pub(super) fn lean(
        index: Res<'_, EntityIndex>,
        (started, attackers): (Started<'_, '_>, Attackers<'_, '_>),
        drawn: Query<'_, '_, &Drawing, Allow<Unpredicted>>,
        roots: Query<'_, '_, (&Transform, Option<&Look>, &UnitShape), Without<Figure>>,
        mut figures: Query<'_, '_, &mut Transform, With<Figure>>,
        mut leaning: Local<'_, Vec<Entity>>,
    ) {
        // The leaning units, in order, each once.
        for (unit, progress) in &started {
            if progress.attacking().is_some()
                && let Err(at) = leaning.binary_search(&unit)
            {
                leaning.insert(at, unit);
            }
        }
        leaning.retain(|&unit| {
            let Ok((drawing, progress)) = attackers.get(unit) else {
                return false;
            };
            let attacking = progress.attacking();
            // A unit its models draw has no figure to lean, nor a target to look up.
            let Ok((root, Some(look), shape)) = roots.get(drawing.root()) else {
                return attacking.is_some();
            };
            let Ok(mut figure) = figures.get_mut(look.figure) else {
                return attacking.is_some();
            };
            let aim = attacking
                .and_then(AttackAim::unit)
                .and_then(|target| index.get(target))
                .and_then(|target| drawn.get(target).ok())
                .and_then(|target| roots.get(target.root()).ok())
                .map(|(transform, _, _)| transform.translation);
            let lean = aim.map_or(Quat::IDENTITY, |to| lean_toward(root.translation, to));
            let rotation = lean * shape.footprint.upright();
            if figure.rotation != rotation {
                figure.rotation = rotation;
            }
            attacking.is_some()
        });
    }

    /// Poses each unit whose death or return to life the client learned this frame as it stands
    /// now, dead or alive: a rollback across a predicted death both takes `Dead` away and gives
    /// it back in one frame, and the unit's present state is what it shows.
    pub(super) fn mourn(
        palette: Res<'_, Palette>,
        died: Query<'_, '_, Entity, (Added<Dead>, Allow<Unpredicted>)>,
        mut revived: RemovedComponents<'_, '_, Dead>,
        units: Query<'_, '_, (&Drawing, Has<Dead>), Allow<Unpredicted>>,
        roots: Query<'_, '_, (&Look, &UnitShape)>,
        mut figures: Query<
            '_,
            '_,
            (&mut MeshMaterial3d<StandardMaterial>, &mut Transform),
            With<Figure>,
        >,
        mut touched: Local<'_, Vec<Entity>>,
    ) {
        touched.clear();
        touched.extend(died.iter().chain(revived.read()));
        touched.sort_unstable();
        touched.dedup();
        for &unit in &*touched {
            let Ok((drawing, dead)) = units.get(unit) else {
                continue;
            };
            let Ok((look, &shape)) = roots.get(drawing.root()) else {
                continue;
            };
            let Ok((mut material, mut transform)) = figures.get_mut(look.figure) else {
                continue;
            };
            let pose = look.pose(shape, Condition::of(dead), &palette.dead);
            *material = pose.material;
            *transform = pose.transform;
        }
    }

    /// Gives each predicted unit's drawing the unit's place and facing after the tick, in every
    /// tick the client runs, a rollback's included, so the last two ticks it draws between are
    /// the ones that hold now.
    pub(super) fn step(
        units: Query<'_, '_, (&Position, Option<&Facing>, &Drawing)>,
        lifts: Lifts<'_>,
        mut roots: Query<'_, '_, &mut Glide>,
    ) {
        let heights = lifts.get();
        for (&position, facing, drawing) in &units {
            if let Ok(mut glide) = roots.get_mut(drawing.root()) {
                glide.tick(Spot {
                    point: map_metric::ground(position, heights),
                    yaw: yaw(facing),
                });
            }
        }
    }

    /// Adds each received unit's new sim place and facing to its drawing's track, at the tick of
    /// the newest state the client holds, after a stop at its last spot through the newest it held
    /// the frame before, as the unit stood until then (12-client.md, A received unit is
    /// drawn on the interpolation timeline).
    pub(super) fn follow(
        (newest, mut held): (Res<'_, ReceivedTick>, Local<'_, ReceivedTick>),
        clocks: FrameClocks<'_>,
        units: MovedUnits<'_, '_>,
        lifts: Lifts<'_>,
        mut roots: Query<'_, '_, &mut Glide>,
    ) {
        let before = std::mem::replace(&mut *held, *newest).get();
        let Some(tick) = newest.get() else {
            return;
        };
        let clock = clocks.get();
        let heights = lifts.get();
        for (&position, facing, drawing) in &units {
            if let Ok(mut glide) = roots.get_mut(drawing.root()) {
                let spot = Spot {
                    point: map_metric::ground(position, heights),
                    yaw: yaw(facing),
                };
                glide.receive(StateStop { tick, spot }, before, clock);
            }
        }
    }

    /// Places each root, the one writer of its transform: along its glide, by the frame's clocks
    /// as they run now, at any speed of a local match, lifted by its chassis or moved by its
    /// dying's pose from there; turned by its chassis past its heading, a shot's along its flight
    /// and a unit's by its yaw, or else by its heading or its yaw, its dying's tilt and, while it
    /// lives, its sway at the time drawn
    /// (12-client.md, A glide is the one writer of its root's transform; 12-client.md, A drawing sways in the breeze).
    pub(super) fn glide(
        time: Res<'_, Time<ViewClock>>,
        clocks: FrameClocks<'_>,
        mut roots: Query<'_, '_, GlidedRoot>,
    ) {
        let now = time.elapsed();
        let clock = clocks.get();
        for (glide, mut transform, turns, heading, chassis, dying, sway) in &mut roots {
            let spot = glide.at(clock);
            let pose = dying.map_or(DyingPose::STILL, |dying| dying.pose(now));
            let lift = chassis.map_or(0.0, |chassis| chassis.height);
            let point = spot.point + pose.offset + Vec3::Y * lift;
            // A drawing at rest keeps its transform, unchanged, until it glides again.
            if transform.translation != point {
                transform.translation = point;
            }
            let yaw = || Quat::from_rotation_y(spot.yaw);
            // A drawing sways while it lives, as a toppled tree's falls instead.
            let sway = sway.filter(|_| dying.is_none());
            let rotation = if let Some(chassis) = chassis {
                heading.map_or_else(yaw, |heading| heading.turn) * chassis.turn
            } else if turns || heading.is_some() || dying.is_some() || sway.is_some() {
                // A root that turns none, its figure facing for it, leans by its dying's tilt
                // alone, as long as it dies.
                let facing = match heading {
                    Some(heading) => heading.turn,
                    None if turns => yaw(),
                    None => Quat::IDENTITY,
                };
                let rest = pose.tilt * facing;
                sway.map_or(rest, |sway| sway.turn(rest, now))
            } else {
                // A root nothing turns keeps the turn it was spawned with, as a shot's of no
                // model its stand-in's.
                continue;
            };
            if transform.rotation != rotation {
                transform.rotation = rotation;
            }
        }
    }

    /// Hides the drawing of a unit that leaves the world, as a rider does (12-client.md, The
    /// client orders entries by the right click).
    pub(super) fn hide(
        added: On<'_, '_, Add<Disabled>>,
        units: Query<'_, '_, &Drawing, (Allow<Disabled>, Allow<Unpredicted>)>,
        mut shown: Query<'_, '_, &mut Visibility>,
    ) {
        Self::show_drawing(added.entity, Visibility::Hidden, &units, &mut shown);
    }

    /// Shows again the drawing of a unit that comes back into the world.
    pub(super) fn unhide(
        removed: On<'_, '_, Remove<Disabled>>,
        units: Query<'_, '_, &Drawing, (Allow<Disabled>, Allow<Unpredicted>)>,
        mut shown: Query<'_, '_, &mut Visibility>,
    ) {
        Self::show_drawing(removed.entity, Visibility::Inherited, &units, &mut shown);
    }

    /// Sets the drawing of `unit`, of `units`, to `visibility`, for a unit drawn.
    fn show_drawing(
        unit: Entity,
        visibility: Visibility,
        units: &Query<'_, '_, &Drawing, (Allow<Disabled>, Allow<Unpredicted>)>,
        shown: &mut Query<'_, '_, &mut Visibility>,
    ) {
        let root = units.get(unit).map(Drawing::root);
        if let Ok(mut root) = root.and_then(|root| shown.get_mut(root)) {
            root.set_if_neq(visibility);
        }
    }
}

/// The turn that leans a standing drawing at `from` by `LEAN` towards `to` on the ground plane:
/// about the horizontal axis square to the way to `to`, so its top moves towards `to`. No lean
/// when the two stand on one spot.
fn lean_toward(from: Vec3, to: Vec3) -> Quat {
    let way = Vec3::new(to.x - from.x, 0.0, to.z - from.z).normalize_or_zero();
    Quat::from_axis_angle(
        Vec3::Y.cross(way).normalize_or(Vec3::X),
        LEAN * way.length(),
    )
}

/// The yaw a drawing turns by, in radians, of a unit facing `facing`; none for one that faces
/// none.
fn yaw(facing: Option<&Facing>) -> f32 {
    facing.map_or(0.0, |facing| facing.degrees().float().to_radians())
}

#[cfg(test)]
mod tests;
