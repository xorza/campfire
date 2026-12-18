use bevy::camera::visibility::Visibility;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{Added, Has};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, Res, ResMut};
use bevy::math::{Affine3A, Quat};
use bevy::transform::components::GlobalTransform;
use campfire_client_files::SystemBones;

use crate::view::effects::EffectsPlugin;
use crate::view::effects::effect_book::EffectBook;
use crate::view::effects::particle_run::{ParticleRun, SystemKey, SystemMove};
use crate::view::ghost::Ghost;
use crate::view::look_states::LookStates;
use crate::view::look_states::draw_show::DrawShow;
use crate::view::unit_looks::system_at::SystemAt;
use crate::view::unit_looks::{DrawStates, Showing, UnitLooks};
use crate::view::unit_models::dressed::Dressed;

/// The systems each drawing's draws run while they show a state or a transition that names them
/// (02-engine-core.md, A state runs systems at its bones): of each drawing of a look whose draws
/// run any, its root and, for each of its draws, what it shows and the systems it started there.
/// A drawing gone takes its systems along, their particles living out their lives, so the
/// drawings held are bounded by those drawn.
#[derive(Resource, Debug, Default)]
pub(crate) struct StateRun {
    drawings: Vec<StateDrawing>,
}

/// A drawing whose draws run systems: its root, and each of its draws, in its look's order.
#[derive(Debug)]
struct StateDrawing {
    root: Entity,
    draws: Vec<DrawSystems>,
}

/// A draw's systems: what it shows, none before its first, and the systems started there, none
/// until each model they stand on is dressed.
#[derive(Debug, Default)]
struct DrawSystems {
    showing: Option<Showing>,
    started: Option<Vec<StateSystem>>,
}

/// A system a draw started, and where it stands each frame.
#[derive(Debug, Clone, Copy)]
struct StateSystem {
    key: SystemKey,
    at: SystemStand,
}

/// Where a draw's system stands: at its unit's root; at a place in its root's frame, its node's
/// as it started, turned by its node's heading alone; or at its node each frame.
#[derive(Debug, Clone, Copy, PartialEq)]
enum SystemStand {
    Root,
    InRoot(Affine3A),
    Node(Entity),
}

/// What a drawing's systems read of it: its states, where its root stands, whether its root is
/// hidden, and whether it is a ghost in the fog.
type StateDrawings<'w, 's> = Query<
    'w,
    's,
    (
        &'static LookStates,
        &'static GlobalTransform,
        &'static Visibility,
        Has<Ghost>,
    ),
>;

/// Where a draw's systems are placed from: the dressings of its models, and where each node
/// stands.
#[derive(Debug, Clone, Copy)]
struct NodeReads<'a, 'w, 's> {
    dressed: &'a Query<'w, 's, &'static Dressed>,
    places: &'a Query<'w, 's, &'static GlobalTransform>,
}

impl StateRun {
    /// Holds the drawing `root` of `draws` draws, which start their systems as they show.
    fn add(&mut self, root: Entity, draws: usize) {
        let draws = (0..draws).map(|_| DrawSystems::default()).collect();
        self.drawings.push(StateDrawing { root, draws });
    }
}

impl DrawSystems {
    /// Destroys the systems it started, their particles living out their lives
    /// (`W3DModelDraw::stopClientParticleSystems`).
    fn destroy(&mut self, run: &mut ParticleRun) {
        for system in self.started.take().into_iter().flatten() {
            run.destroy(system.key);
        }
    }

    /// Starts the systems of what `show` shows of `draw`, once each model they stand on is
    /// dressed, at its node, or at its unit for a node its model lacks, as
    /// `recalcBonesForClientParticleSystems` starts them as the state's model is set; a draw
    /// whose systems stand where their nodes stood holds each at its place in `root`'s frame,
    /// turned by its node's heading alone.
    fn start(
        &mut self,
        (draw, show): (&DrawStates, &DrawShow),
        (book, run): (&EffectBook, &mut ParticleRun),
        root: &GlobalTransform,
        nodes: NodeReads<'_, '_, '_>,
    ) {
        let Some(showing) = self.showing else {
            return;
        };
        let systems = &draw.shown(showing).systems;
        let bones = draw.system_bones();
        let stand = |system: SystemAt| Self::stand(system, bones, show, root, nodes);
        if systems.iter().any(|&system| stand(system).is_none()) {
            return;
        }
        let started = systems.iter().map(|&system| {
            let at = stand(system).expect("each model of a system is dressed");
            let key = run.start(book, system.system, at.place(root, nodes.places));
            StateSystem { key, at }
        });
        self.started = Some(started.collect());
    }

    /// Where `system` stands, none while the model it stands on is not dressed.
    fn stand(
        system: SystemAt,
        bones: SystemBones,
        show: &DrawShow,
        root: &GlobalTransform,
        nodes: NodeReads<'_, '_, '_>,
    ) -> Option<SystemStand> {
        let Some(bone) = system.bone else {
            return Some(SystemStand::Root);
        };
        let Some(model) = show.shown_model(bone.model) else {
            return Some(SystemStand::Root);
        };
        let dressed = nodes.dressed.get(model).ok()?;
        let node = dressed.nodes_at(bone.node).first().copied();
        let Some(node) = node else {
            return Some(SystemStand::Root);
        };
        let Ok(at) = nodes.places.get(node) else {
            return Some(SystemStand::Root);
        };
        Some(match bones {
            SystemBones::Followed => SystemStand::Node(node),
            SystemBones::Placed => SystemStand::InRoot(heading_in(root, at)),
        })
    }
}

impl SystemStand {
    /// Where it stands now, its drawing's root at `root`; at the root for a node gone.
    fn place(
        self,
        root: &GlobalTransform,
        places: &Query<'_, '_, &'static GlobalTransform>,
    ) -> Affine3A {
        match self {
            Self::Root => unscaled(root),
            Self::InRoot(in_root) => unscaled(root) * in_root,
            Self::Node(node) => places.get(node).map_or_else(|_| unscaled(root), unscaled),
        }
    }
}

/// The place of `node` in the frame of `root`, at its node's point but turned by its heading
/// about the up axis alone, as `recalcBonesForClientParticleSystems` takes a bone's translation
/// and its `Get_Z_Rotation`, the turn of its x axis on the ground.
fn heading_in(root: &GlobalTransform, node: &GlobalTransform) -> Affine3A {
    let in_root = unscaled(root).inverse() * node.affine();
    let x = in_root.matrix3.x_axis;
    let heading = Quat::from_rotation_y((-x.z).atan2(x.x));
    Affine3A::from_rotation_translation(heading, in_root.translation.into())
}

/// `at` without its scale, as a system's place turns and moves it alone.
pub(super) fn unscaled(at: &GlobalTransform) -> Affine3A {
    let (_, rotation, translation) = at.to_scale_rotation_translation();
    Affine3A::from_rotation_translation(rotation, translation)
}

impl EffectsPlugin {
    /// Holds each new drawing whose draws run systems, then, for each drawing held, starts the
    /// systems of what each of its draws shows anew and destroys those of what it showed, places
    /// each where it stands, and stops it while its drawing is hidden or a ghost in the fog, as
    /// `doStartOrStopParticleSys` stops a hidden or fogged drawable's; a drawing gone destroys its
    /// systems (02-engine-core.md, A state runs systems at its bones).
    pub(super) fn run_states(
        (book, looks): (Res<'_, EffectBook>, Res<'_, UnitLooks>),
        (mut run, mut states): (ResMut<'_, ParticleRun>, ResMut<'_, StateRun>),
        added: Query<'_, '_, (Entity, &LookStates), Added<LookStates>>,
        drawings: StateDrawings<'_, '_>,
        (dressed, places): (
            Query<'_, '_, &'static Dressed>,
            Query<'_, '_, &'static GlobalTransform>,
        ),
    ) {
        for (root, look) in &added {
            let Some(shows) = look.shows(&looks) else {
                continue;
            };
            let (mut draws, mut runs) = (0, false);
            for (draw, _) in shows {
                draws += 1;
                runs |= draw.runs_systems();
            }
            if runs {
                states.add(root, draws);
            }
        }
        let nodes = NodeReads {
            dressed: &dressed,
            places: &places,
        };
        states.drawings.retain_mut(|drawing| {
            let Ok((look, root, visibility, ghost)) = drawings.get(drawing.root) else {
                for draw in &mut drawing.draws {
                    draw.destroy(&mut run);
                }
                return false;
            };
            let Some(shows) = look.shows(&looks) else {
                return true;
            };
            let hidden = *visibility == Visibility::Hidden || ghost;
            for (draw, (states, show)) in drawing.draws.iter_mut().zip(shows) {
                if draw.showing != show.showing() {
                    draw.destroy(&mut run);
                    draw.showing = show.showing();
                }
                if draw.started.is_none() {
                    draw.start((states, show), (&book, &mut run), root, nodes);
                }
                let Some(started) = &mut draw.started else {
                    continue;
                };
                started.retain(|system| {
                    let placed = run.place(system.key, system.at.place(root, &places));
                    if hidden {
                        run.stop(system.key);
                    } else {
                        run.resume(system.key);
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
    use bevy::math::Affine3A;

    use crate::view::effects::particle_run::ParticleRun;
    use crate::view::effects::state_run::StateRun;

    impl StateRun {
        pub(crate) fn drawings(&self) -> usize {
            self.drawings.len()
        }

        /// Where each system its drawings' draws started stands, of those alive in `run`.
        pub(crate) fn placed(&self, run: &ParticleRun) -> Vec<Affine3A> {
            let draws = self.drawings.iter().flat_map(|drawing| &drawing.draws);
            let started = draws.flat_map(|draw| draw.started.iter().flatten());
            started
                .filter_map(|system| run.placement(system.key))
                .collect()
        }
    }
}
