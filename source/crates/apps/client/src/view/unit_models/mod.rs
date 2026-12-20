use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use bevy::animation::{AnimatedBy, AnimationClip, AnimationPlayer, AnimationTargetId};
use bevy::app::{AnimationSystems, App, Plugin, PostUpdate, Startup, Update};
use bevy::asset::{AssetServer, Handle, LoadContext};
use bevy::camera::visibility::Visibility;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::name::Name;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Allow, Changed, With, Without};
use bevy::ecs::schedule::common_conditions::resource_changed;
use bevy::ecs::schedule::{IntoScheduleConfigs, SystemSet};
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::ecs::world::EntityWorldMut;
use bevy::gltf::GltfMaterial;
use bevy::gltf::extensions::{
    ErasedGltfExtensionHandler, GltfExtensionHandler, GltfExtensionHandlers,
};
use bevy::gltf::gltf::{Animation, Material, Mesh, Primitive};
use bevy::math::{Quat, Vec3};
use bevy::mesh::{Mesh3d, MeshTag};
use bevy::pbr::{MeshMaterial3d, StandardMaterial};
use bevy::transform::TransformSystems;
use bevy::transform::components::Transform;
use bevy::world_serialization::WorldInstanceReady;
use campfire_client_files::{
    AnimationExtras, Axle, ClientObject, MaterialExtras, SwayLook, WheelSide,
};
use campfire_combat::TurretAim;
use campfire_common::{DeclaredName, ErrorReport};
use campfire_declarations::ById;
use campfire_names::MatchNames;
use campfire_sim::Unpredicted;
use campfire_units::{TypeOriginBook, Variations};
use campfire_values::{PackageIndex, UnitTags, UnitType};
use serde::Deserialize;
use tracing::{error, warn};

use crate::view::client_data::ClientLoad;
use crate::view::drawing::{Drawing, DrawingOf};
use crate::view::drawing_sway::{DrawingSway, ObjectSway};
use crate::view::file_material::{FileBlend, FileMaterial, FileMaterialPlugin};
use crate::view::float_num::FloatNum;
use crate::view::ground_heights::GroundHeights;
use crate::view::look_clips::{ClipTiming, HiddenPivot};
use crate::view::match_colors::{MatchColors, Opacity, Paint};
use crate::view::model_scenes::ModelScenes;
use crate::view::node_mask::NodeMask;
use crate::view::unit_looks::look_model::{LookModel, LookNodes, ModelSource, ModelSpawn};
use crate::view::unit_looks::look_scenes::{LookScenes, NodePlace};
use crate::view::unit_looks::{LookTypes, UnitLooks};
use crate::view::unit_models::at_bone::{AtBone, BoneNode};
use crate::view::unit_models::dressed::{Dressed, NamedNodes};
use crate::view::unit_models::tire_nodes::{TireNode, TireNodes};
use crate::view::unit_models::turret_nodes::{TurretNode, TurretNodes};
use crate::view::view_dice::ViewDice;
use crate::view::wheel_pose::WheelPose;
use crate::view::worn::{ChangedWorn, Worn};

pub(crate) mod at_bone;
pub(crate) mod dressed;
pub(crate) mod tire_nodes;
pub(crate) mod turret_nodes;

/// Draws units and the map's client objects with their packages' models: loads each unit type's
/// models, each primitive in the file material of its glTF material and its extras, once for each
/// model as it loads, places each client object still, and dresses each model once its scene
/// spawns: the nodes its look hides hidden, the node its turret angle turns found, as a look's
/// hidden nodes are its own, and each mesh tagged with its paint, which it paints again as its
/// paint changes (02-engine-core.md, Material extras in a glTF extension;
/// 02-engine-core.md, Match colors in the one material).
#[derive(Debug)]
pub(crate) struct UnitModelsPlugin;

/// The root of a client object's drawing, which stands still where the map places it, of no unit.
#[derive(Component, Debug)]
pub(crate) struct StillObject;

/// The glTF loader's part that gives each primitive the file material of its glTF material, as a
/// model loads.
#[derive(Debug, Default, Clone)]
struct ExtrasHandler;

impl Plugin for UnitModelsPlugin {
    fn build(&self, app: &mut App) {
        FileMaterialPlugin::require(app);
        app.init_resource::<ModelScenes>();
        app.init_resource::<LookScenes>();
        // The glTF loader takes its handlers as it is finished, after every plugin's build.
        app.world_mut()
            .resource_mut::<GltfExtensionHandlers>()
            .0
            .write_blocking()
            .push(Box::new(ExtrasHandler));
        app.add_systems(
            Startup,
            (MatchColors::upload, (Self::load_looks, Self::place_objects)).chain(),
        );
        app.add_observer(Self::dress);
        app.add_systems(
            PostUpdate,
            (Self::turn_turrets, Self::turn_tires, Self::follow_bones)
                .chain()
                .after(AnimationSystems)
                .before(TransformSystems::Propagate),
        );
        app.add_systems(
            Update,
            (
                Self::redress.in_set(DressSystems),
                ObjectSway::sway,
                (Self::follow_wearers, Self::follow_hiding, Self::repaint).chain(),
                MatchColors::upload.run_if(resource_changed::<MatchColors>),
            ),
        );
    }
}

impl UnitModelsPlugin {
    /// Loads every unit type's models, once the match's types are known.
    fn load_looks(
        (origins, variations): (
            Res<'_, TypeOriginBook>,
            Option<Res<'_, ById<UnitType, Variations>>>,
        ),
        names: Res<'_, MatchNames>,
        load: Res<'_, ClientLoad>,
        (assets, mut loaded): (Res<'_, AssetServer>, ResMut<'_, ModelScenes>),
        mut scenes: ResMut<'_, LookScenes>,
        mut commands: Commands<'_, '_>,
    ) {
        let types = LookTypes {
            origins: &origins,
            variations: variations.as_deref(),
            names: &names,
        };
        let looks = UnitLooks::of(types, &load, &mut scenes);
        for model in looks.rest_models() {
            loaded.scene(scenes.path(model.scene), &assets);
        }
        commands.insert_resource(looks);
    }

    /// Places each of the map's client objects (09-zero-hour.md, The multiplayer rule for client
    /// objects): a root on the ground at its point, at its height above the heightmap, turned by
    /// its angle as a placed unit is, and its look's models over it in its conditions or else the
    /// map's, each at its scale, swaying of a look that sways, each by its own factors, drawn in
    /// the map's order from one seed; a look the mode's package lacks is logged, and its object
    /// not drawn.
    fn place_objects(
        (load, heights): (Res<'_, ClientLoad>, Option<Res<'_, GroundHeights>>),
        (assets, mut loaded): (Res<'_, AssetServer>, ResMut<'_, ModelScenes>),
        mut scenes: ResMut<'_, LookScenes>,
        mut commands: Commands<'_, '_>,
    ) {
        type Resolved<'a> =
            BTreeMap<(&'a DeclaredName, &'a [DeclaredName]), (Vec<LookModel>, Option<SwayLook>)>;
        let Some(looks) = load.packages.first().map(|package| &package.units) else {
            return;
        };
        let heights = heights.as_deref();
        // Each look's models resolve once in each set of conditions, for every object of it.
        let mut resolved = Resolved::new();
        let mut dice = ViewDice::new(Self::SWAY_SEED);
        for object in &load.objects.objects {
            let conditions = object.conditions.as_deref();
            let conditions = conditions.unwrap_or(&load.map_conditions);
            let (models, sway) = match resolved.entry((&object.look, conditions)) {
                Entry::Occupied(models) => models.into_mut(),
                Entry::Vacant(new) => {
                    let Some(look) = looks.objects().get(&object.look) else {
                        let look = object.look.as_str();
                        error!(look, "a client object's look is none of its package's");
                        continue;
                    };
                    let still = ModelSource::still(PackageIndex::MODE);
                    let models = LookModel::all(still, look.models_in(conditions), &mut scenes);
                    new.insert((models, look.sway))
                }
            };
            let placed = Self::placed(object, heights);
            let mut root = commands.spawn((StillObject, placed, Visibility::default()));
            if let Some(sway) = sway {
                let rest = placed.rotation;
                root.insert((ObjectSway { rest }, DrawingSway::new(sway, &mut dice)));
            }
            let root = root.id();
            let mut spawn = ModelSpawn {
                scenes: &scenes,
                loaded: &mut loaded,
                assets: &assets,
            };
            for model in models.iter() {
                let bundle = model.bundle(&mut spawn, Paint::default());
                commands.spawn((bundle, ChildOf(root)));
            }
        }
    }

    /// The seed of the dice the client objects' sways are drawn by.
    const SWAY_SEED: u64 = 0x5377_6179;

    /// Where `object` stands: its ground point, its height above the ground `heights` gives
    /// there, 0 on a map with none, and turned by its angle about the vertical.
    fn placed(object: &ClientObject, heights: Option<&GroundHeights>) -> Transform {
        let [x, z] = object.position.map(FloatNum::float);
        let beneath = heights.map_or(0.0, |heights| heights.at(x, z));
        let y = beneath + object.height.float();
        let turn = Quat::from_rotation_y(object.angle.float().to_radians());
        Transform::from_xyz(x, y, z).with_rotation(turn)
    }

    /// Turns the turret nodes of each model by the turret aim of its drawing's unit, as the sim
    /// last gave it, each frame once the clips posed the models, as a clip may pose a turret's
    /// node each frame (`TurretNodes::turn`).
    fn turn_turrets(
        mut models: Query<'_, '_, (&ChildOf, &mut TurretNodes)>,
        roots: Query<'_, '_, &DrawingOf>,
        aims: Query<'_, '_, &TurretAim, Allow<Unpredicted>>,
        mut nodes: Query<'_, '_, &mut Transform>,
    ) {
        for (root, mut turret) in &mut models {
            let unit = roots.get(root.parent()).map(|&DrawingOf(unit)| unit);
            if let Ok(&aim) = unit.and_then(|unit| aims.get(unit)) {
                turret.bypass_change_detection().turn(aim, &mut nodes);
            }
        }
    }

    /// Turns the tires of each model by the wheels its drawing's chassis gives it this frame, once
    /// the clips posed the models, as a clip may pose a tire's node each frame
    /// (`TireNodes::turn`); a drawing of no wheels turns none (02-engine-core.md, Tires need a
    /// chassis).
    fn turn_tires(
        mut models: Query<'_, '_, (&ChildOf, &mut TireNodes)>,
        poses: Query<'_, '_, &WheelPose>,
        mut nodes: Query<'_, '_, &mut Transform>,
    ) {
        for (root, mut tires) in &mut models {
            if let Ok(pose) = poses.get(root.parent()) {
                tires.bypass_change_detection().turn(pose, &mut nodes);
            }
        }
    }

    /// Paints the models of each unit whose owner or team changed in its new wearer's color, its
    /// guise's while it holds one.
    fn follow_wearers(
        units: Recolored<'_, '_>,
        roots: Query<'_, '_, &Children>,
        mut paints: Query<'_, '_, &mut Paint>,
    ) {
        for (worn, drawing) in &units {
            let Ok(models) = roots.get(drawing.root()) else {
                continue;
            };
            let wearer = worn.wearer();
            let mut models = paints.iter_many_mut(models);
            while let Some(paint) = models.fetch_next() {
                if let Ok(paint) = paint {
                    paint
                        .map_unchanged(|paint| &mut paint.wearer)
                        .set_if_neq(Some(wearer));
                }
            }
        }
    }

    /// Draws the models of each unit whose tags changed at half opacity while it hides, and whole
    /// once it does not (02-engine-core.md, A hiding unit draws translucent); a model spawned for a new
    /// state takes its unit's opacity as it spawns.
    fn follow_hiding(
        units: Retagged<'_, '_>,
        roots: Query<'_, '_, &Children>,
        mut paints: Query<'_, '_, &mut Paint>,
    ) {
        for (tags, drawing) in &units {
            let Ok(models) = roots.get(drawing.root()) else {
                continue;
            };
            let opacity = Opacity::of(tags.tags);
            let mut models = paints.iter_many_mut(models);
            while let Some(paint) = models.fetch_next() {
                if let Ok(paint) = paint {
                    paint
                        .map_unchanged(|paint| &mut paint.opacity)
                        .set_if_neq(opacity);
                }
            }
        }
    }

    /// Tags each mesh of each model whose paint changed, once its scene spawned, each tag
    /// written in place; a model whose scene spawns after is tagged as it is dressed.
    fn repaint(
        models: Query<'_, '_, (Entity, &Paint), Changed<Paint>>,
        (children, mut tags): (Query<'_, '_, &Children>, Query<'_, '_, &mut MeshTag>),
        colors: Res<'_, MatchColors>,
    ) {
        for (model, &paint) in &models {
            let tag = colors.tag(paint);
            for node in children.iter_descendants(model) {
                if let Ok(mut held) = tags.get_mut(node) {
                    held.set_if_neq(tag.clone());
                }
            }
        }
    }

    /// Dresses the model whose scene spawned, in one walk of its nodes: each mesh takes its
    /// paint's tag, in place, and each node of a name its scene's looks name is placed; then the
    /// nodes its look hides are hidden, its pivots are given their player and their targets, and
    /// the nodes its unit's turret turns and its tires are found. A model that replaces the one of its draw's
    /// state before is shown, and that one goes.
    fn dress(
        ready: On<'_, '_, WorldInstanceReady>,
        models: Query<'_, '_, (&LookNodes, &Paint, Option<&Replaces>)>,
        (scenes, colors): (Res<'_, LookScenes>, Res<'_, MatchColors>),
        (children, names, meshes): (
            Query<'_, '_, &'static Children>,
            Query<'_, '_, &'static Name>,
            Query<'_, '_, (), With<Mesh3d>>,
        ),
        (mut tags, mut visibilities): (Query<'_, '_, &mut MeshTag>, Query<'_, '_, &mut Visibility>),
        transforms: Query<'_, '_, &Transform>,
        mut commands: Commands<'_, '_>,
    ) {
        let Ok((look_nodes, &paint, replaces)) = models.get(ready.entity) else {
            return;
        };
        if let Some(&Replaces(before)) = replaces {
            commands.entity(before).despawn();
            commands
                .entity(ready.entity)
                .remove::<Replaces>()
                .insert(Visibility::Inherited);
        }
        let tag = colors.tag(paint);
        let mut placed: Vec<(NodePlace, Entity)> = Vec::new();
        for node in children.iter_descendants(ready.entity) {
            if let Ok(mut held) = tags.get_mut(node) {
                held.set_if_neq(tag.clone());
            }
            let name = names.get(node).ok().map(Name::as_str);
            if let Some(at) = name.and_then(|name| scenes.place(look_nodes.scene, name)) {
                placed.push((at, node));
            }
        }
        let nodes = NamedNodes::of(scenes.names(look_nodes.scene).len(), &mut placed);
        let hidden: Vec<Entity> = nodes.of_mask(look_nodes.hide).collect();
        for &node in &hidden {
            if let Ok(mut visibility) = visibilities.get_mut(node) {
                visibility.set_if_neq(Visibility::Hidden);
            }
        }
        let tree = ModelTree {
            children: &children,
            names: &names,
            meshes: &meshes,
        };
        let pivots = tree.pivots(ready.entity);
        if let Some(pivots) = &pivots {
            commands
                .entity(pivots.player)
                .insert(AnimationPlayer::default());
            for (node, target) in tree.targets(pivots.player) {
                commands
                    .entity(node)
                    .insert((target, AnimatedBy(pivots.player)));
            }
        }
        // The first node of each name its turret turns, at rest.
        let at_rest = |at: Option<NodePlace>| {
            let &node = nodes.at(at?.index()).first()?;
            let rest = transforms.get(node).ok()?.rotation;
            Some(TurretNode::at_rest(node, rest))
        };
        let turret = TurretNodes {
            angle: at_rest(look_nodes.turret.angle),
            pitch: at_rest(look_nodes.turret.pitch),
        };
        // Every node of each name of a tire, at rest.
        let tires = look_nodes.tires.map(|tires| {
            let mut found = Vec::new();
            for axle in [Axle::Front, Axle::Rear] {
                for side in [WheelSide::Left, WheelSide::Right] {
                    let wheel = tires.wheels[WheelPose::wheel(axle, side)];
                    found.extend(nodes.of_mask(wheel).filter_map(|node| {
                        let &rest = transforms.get(node).ok()?;
                        Some(TireNode {
                            node,
                            axle,
                            side,
                            base: rest,
                            written: rest,
                        })
                    }));
                }
            }
            TireNodes {
                tires: found.into(),
                spin: tires.spin.float(),
                slide: tires.slide.float(),
            }
        });
        let mut model = commands.entity(ready.entity);
        model.insert(Dressed {
            hidden,
            pivots,
            nodes,
            hides: look_nodes.hide,
        });
        if turret.angle.is_some() || turret.pitch.is_some() {
            model.insert(turret);
        }
        if let Some(tires) = tires.filter(|tires| !tires.tires.is_empty()) {
            model.insert(tires);
        }
    }

    /// Stands each model drawn at a bone where its host's node stands this frame, its animation and
    /// its turret's turn applied: the place and the turn of the node in its unit's drawing, through
    /// each of its parents up to its host, at the model's own scale alone, as a bone's transform in
    /// the original is rigid, its model's scale moving its pivots alone (02-engine-core.md, A
    /// model may be drawn at another's bone). The node is the first its host's dressing found of
    /// its name's place, taken once: one whose host's scene has not spawned, or holds no such
    /// node, which is logged once, stays as it is, and one whose host went is left for its draw
    /// to remove.
    fn follow_bones(
        mut attached: Query<'_, '_, (&mut AtBone, &mut Transform)>,
        nodes: Query<'_, '_, (&Transform, Option<&ChildOf>), Without<AtBone>>,
        (dressed, looks, scenes): (
            Query<'_, '_, &Dressed>,
            Query<'_, '_, &LookNodes>,
            Res<'_, LookScenes>,
        ),
    ) {
        for (mut at_bone, mut transform) in &mut attached {
            let host = at_bone.host;
            if at_bone.node == BoneNode::Waiting
                && let Ok(dressed) = dressed.get(host)
            {
                let found = dressed.nodes_at(at_bone.bone).first();
                at_bone.node = found.map_or_else(
                    || {
                        let scene = looks.get(host).map(|nodes| nodes.scene);
                        let bone = scene.map(|scene| &*scenes.names(scene)[at_bone.bone.index()]);
                        warn!(bone = ?bone.ok(), "a model stands at a bone its host's scene lacks");
                        BoneNode::Missing
                    },
                    |&node| BoneNode::At(node),
                );
            }
            let BoneNode::At(mut node) = at_bone.node else {
                continue;
            };
            let mut placed = Transform::IDENTITY;
            let followed = loop {
                let Ok((local, parent)) = nodes.get(node) else {
                    break false;
                };
                placed = local.mul_transform(placed);
                if node == host {
                    break true;
                }
                let Some(parent) = parent else {
                    break false;
                };
                node = parent.parent();
            };
            if followed {
                let scaled = placed.with_scale(Vec3::splat(at_bone.scale));
                transform.set_if_neq(scaled);
            }
        }
    }

    /// Hides again the nodes of each dressed model whose hidden nodes changed, as a shot or a new
    /// state of the same model gives them: each node of a name it hid and no longer hides shown,
    /// and each of a name it now hides hidden, by the nodes its dressing found of each name, in
    /// place: no command, no walk of its scene and no allocation.
    fn redress(
        mut models: Query<'_, '_, (&LookNodes, &mut Dressed), Changed<LookNodes>>,
        mut visibilities: Query<'_, '_, &mut Visibility>,
    ) {
        for (look_nodes, mut dressed) in &mut models {
            let changed = dressed.hides.changed(look_nodes.hide);
            if changed == NodeMask::default() {
                continue;
            }
            let dressed = &mut *dressed;
            for at in changed.iter() {
                let visibility = if look_nodes.hide.contains(at) {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
                for &node in dressed.nodes.at(at) {
                    if let Ok(mut held) = visibilities.get_mut(node) {
                        held.set_if_neq(visibility);
                    }
                }
            }
            dressed.hides = look_nodes.hide;
            dressed.hidden.clear();
            dressed
                .hidden
                .extend(dressed.nodes.of_mask(look_nodes.hide));
        }
    }
}

impl ModelTree<'_, '_, '_> {
    /// Whether `node` is a node of a mesh, a sub-object, as the glTF loader spawns each of its
    /// primitives a child of it.
    fn is_mesh(&self, node: Entity) -> bool {
        self.children
            .get(node)
            .is_ok_and(|children| children.iter().any(|&child| self.meshes.contains(child)))
    }

    /// The pivots of the model at `model`: the first node of its scene below its scene's root
    /// that is no mesh and holds others, the root pivot of its hierarchy, and each pivot below it
    /// of its own mesh nodes; none for a model of no such node, a mesh alone.
    fn pivots(&self, model: Entity) -> Option<ModelPivots> {
        let roots = self.children.get(model).into_iter().flatten();
        let tops = roots.flat_map(|&root| self.children.get(root).into_iter().flatten());
        let player = tops
            .copied()
            .find(|&top| !self.is_mesh(top) && self.children.get(top).is_ok())?;
        let mut meshes = Vec::new();
        for pivot in std::iter::once(player).chain(self.children.iter_descendants(player)) {
            if self.is_mesh(pivot) {
                continue;
            }
            let own: Vec<Entity> = self
                .children
                .get(pivot)
                .into_iter()
                .flatten()
                .copied()
                .filter(|&child| self.is_mesh(child))
                .collect();
            if let (false, Ok(name)) = (own.is_empty(), self.names.get(pivot)) {
                meshes.push(PivotMeshes {
                    pivot: name.as_str().to_owned(),
                    meshes: own,
                });
            }
        }
        Some(ModelPivots { player, meshes })
    }

    /// Each pivot of the hierarchy rooted at `root`, `root` itself first, with its animation
    /// target, which Bevy's glTF loader hashes of the names of the nodes from `root` down to it.
    /// The walk goes depth first, so the path holds a node's ancestors as it comes to it.
    fn targets(&self, root: Entity) -> Vec<(Entity, AnimationTargetId)> {
        let mut targets = Vec::new();
        let mut path: Vec<&str> = Vec::new();
        let mut below = vec![(root, 0)];
        while let Some((node, depth)) = below.pop() {
            let Ok(name) = self.names.get(node) else {
                continue;
            };
            path.truncate(depth);
            path.push(name.as_str());
            for &child in self.children.get(node).into_iter().flatten() {
                if !self.is_mesh(child) {
                    below.push((child, depth + 1));
                }
            }
            targets.push((node, AnimationTargetId::from_iter(&path)));
        }
        targets
    }
}

impl ExtrasHandler {
    /// The extras of `material`, which its extension holds; none for a material of no extras, and
    /// none, logged, for extras that do not read.
    fn extras_of(material: &Material<'_>) -> Option<MaterialExtras> {
        let value = material.extension_value(MaterialExtras::EXTENSION)?;
        MaterialExtras::deserialize(value)
            .map_err(
                |error| error!(error = %ErrorReport::of(&error), "a material's extras do not read"),
            )
            .ok()
    }

    /// The label of the file material of the glTF material of `label`.
    fn file_label(label: &str) -> String {
        format!("{label}/file")
    }
}

impl GltfExtensionHandler for ExtrasHandler {
    fn dyn_clone(&self) -> Box<dyn ErasedGltfExtensionHandler> {
        Box::new(Self)
    }

    /// Adds the file material of a glTF material, of the material as Bevy reads it and its
    /// extras, or the extras of its alpha mode for a material of none.
    fn on_material(
        &mut self,
        load_context: &mut LoadContext<'_>,
        gltf_material: &Material<'_>,
        _material: Handle<GltfMaterial>,
        material_asset: &GltfMaterial,
        material_label: &str,
    ) {
        let extras =
            Self::extras_of(gltf_material).unwrap_or_else(|| FileBlend::plain(material_asset));
        let file = FileBlend::material(material_asset, extras);
        load_context.add_labeled_asset(Self::file_label(material_label), file);
    }

    /// Adds the timing of an animation's clip, of its extension: its frames, their rate, and the
    /// frames each pivot is hidden in, by the name of the node its tracks move; an animation of
    /// no extension has none, and one whose extension does not read is logged.
    fn on_animation(
        &mut self,
        load_context: &mut LoadContext<'_>,
        gltf_animation: &Animation<'_>,
        _animation_clip: &mut AnimationClip,
    ) {
        let Some(value) = gltf_animation.extension_value(AnimationExtras::EXTENSION) else {
            return;
        };
        let extras = match AnimationExtras::deserialize(value) {
            Ok(extras) => extras,
            Err(error) => {
                error!(error = %ErrorReport::of(&error), "an animation's extras do not read");
                return;
            }
        };
        let node_name = |index: u32| {
            let channels = gltf_animation.channels();
            let mut nodes = channels.map(|channel| channel.target().node());
            let node =
                nodes.find(|node| u32::try_from(node.index()).is_ok_and(|at| at == index))?;
            node.name().map(str::to_owned)
        };
        let hidden = extras
            .hidden
            .into_iter()
            .filter_map(|frames| {
                Some(HiddenPivot {
                    pivot: node_name(frames.node)?,
                    runs: frames.runs,
                })
            })
            .collect();
        let timing = ClipTiming {
            frames: extras.frames,
            rate: extras.rate,
            hidden,
        };
        load_context.add_labeled_asset(
            format!("Animation{}/timing", gltf_animation.index()),
            timing,
        );
    }

    /// Draws a primitive by its file material, in place of the standard material Bevy's own part
    /// gives it, and gives it the tag of no paint, in its scene, which its model's dressing and
    /// each change of its paint then write in place, with no move of its entity between tables.
    fn on_spawn_mesh_and_material(
        &mut self,
        load_context: &mut LoadContext<'_>,
        _primitive: &Primitive<'_>,
        _mesh: &Mesh<'_>,
        _material: &Material<'_>,
        entity: &mut EntityWorldMut<'_>,
        material_label: &str,
    ) {
        let file: Handle<FileMaterial> =
            load_context.get_label_handle(Self::file_label(material_label));
        entity
            .remove::<MeshMaterial3d<StandardMaterial>>()
            .insert((MeshMaterial3d(file), MeshTag::new(0)));
    }
}

/// The units whose team changed, each with its drawing.
type Recolored<'w, 's> = Query<'w, 's, (Worn, &'static Drawing), (ChangedWorn, Allow<Unpredicted>)>;

/// The units whose tags changed since the last frame, each with its drawing.
type Retagged<'w, 's> =
    Query<'w, 's, (&'static UnitTags, &'static Drawing), (Changed<UnitTags>, Allow<Unpredicted>)>;

/// On a model spawned hidden for a new state: the model of the state before, which goes as this
/// one is dressed and shown.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Replaces(pub(crate) Entity);

/// The systems that hide again the nodes of the kept models whose hidden nodes changed, after the
/// looks pick their states and before a shot shows its muzzle flash over them.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct DressSystems;

/// A model's pivots, as its scene spawned them: the root of its hierarchy, which its clips' player
/// plays on, and each pivot's own mesh nodes, those of its sub-objects on it, by the pivot's name,
/// of each pivot of any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ModelPivots {
    pub(crate) player: Entity,
    pub(crate) meshes: Vec<PivotMeshes>,
}

/// A pivot's own mesh nodes, by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PivotMeshes {
    pub(crate) pivot: String,
    pub(crate) meshes: Vec<Entity>,
}

/// The tree of a spawned model's nodes, as a dressing reads it.
#[derive(Debug, Clone, Copy)]
struct ModelTree<'q, 'w, 's> {
    children: &'q Query<'w, 's, &'static Children>,
    names: &'q Query<'w, 's, &'static Name>,
    meshes: &'q Query<'w, 's, (), With<Mesh3d>>,
}

#[cfg(feature = "internals")]
pub(crate) mod bench;

#[cfg(test)]
mod tests;
