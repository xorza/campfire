use std::collections::BTreeMap;

use bevy::asset::AssetServer;
use bevy::ecs::bundle::Bundle;
use bevy::ecs::component::Component;
use bevy::gltf::GltfAssetLabel;
use bevy::math::Vec3;
use bevy::transform::components::Transform;
use bevy::world_serialization::WorldAssetRoot;
use campfire_client_files::{ClientModel, TireLook};
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::PackageIndex;

use crate::view::match_colors::Paint;
use crate::view::model_scenes::ModelScenes;
use crate::view::node_mask::NodeMask;
use crate::view::package_source::PackageAssets;
use crate::view::unit_looks::Known;
use crate::view::unit_looks::condition_bits::ConditionBits;
use crate::view::unit_looks::look_scenes::{LookScenes, NodePlace, SceneId};
use crate::view::wheel_pose::WheelPose;

/// A model a look is drawn with, by places in the names of its scene, no name of its own: its
/// scene, the factor it is drawn at, the nodes its state hides, the node it stands at, the nodes
/// its unit's turret turns, its tires, the nodes its upgrades show and hide, those that show its
/// clips' rounds, those of each box of its unit's node, and those its look's damage names.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LookModel {
    pub(crate) scene: SceneId,
    pub(crate) scale: f32,
    hide: NodeMask,
    /// The node it stands at, of the scene of the first model of its list; none for one drawn
    /// at its unit.
    pub(crate) bone: Option<NodePlace>,
    turret: TurretAt,
    tires: Option<TiresAt>,
    upgrades: Box<[ModelUpgrade]>,
    rounds: Box<[ClipNodes]>,
    stock: Box<[NodeMask]>,
    /// The place of each name of its look's damage nodes, by the name's place among them, none
    /// past the names its scene holds (02-engine-core.md, A look plays effects by its unit's
    /// damage).
    damage: Box<[Option<NodePlace>]>,
}

/// What a unit's node holds: what is left of it, and what its type holds at most, above 0
/// (02-engine-core.md, A model shows its node's stock).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NodeStock {
    left: u32,
    most: u32,
}

/// The nodes of a model's scene its unit's turret turns: by its angle and by its pitch, each if
/// it has one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct TurretAt {
    pub(crate) angle: Option<NodePlace>,
    pub(crate) pitch: Option<NodePlace>,
}

/// The tires of a model's scene (02-engine-core.md, A look's tires turn as its unit drives): the
/// nodes of each wheel, by its place among a `WheelPose`'s, the radians a tire spins a metre, and
/// those its rear spins more a step it slides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TiresAt {
    pub(crate) wheels: [NodeMask; 4],
    pub(crate) spin: Num,
    pub(crate) slide: Num,
}

/// The nodes that show a clip's rounds, of the weapon group of its slot: each round's.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ClipNodes {
    slot: u8,
    rounds: Box<[NodeMask]>,
}

/// The nodes of a look's model a condition shows and hides while its unit holds it, over those
/// its state hides (09-zero-hour.md, An upgrade's look is a tag).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ModelUpgrade {
    when: Known,
    show: NodeMask,
    hide: NodeMask,
}

/// Where a look's models come from: their package, the nodes they turn by their unit's turret,
/// their tires, their package's conditions, which their upgrades name, none for models no unit
/// draws, and the names of the nodes its damage plays at.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ModelSource<'a> {
    pub(super) package: PackageIndex,
    pub(super) turret: TurretNames<'a>,
    pub(super) tires: Option<&'a TireLook>,
    pub(super) known: Option<&'a BTreeMap<DeclaredName, Known>>,
    pub(super) damage: &'a [&'a str],
}

/// The names of the nodes a look turns by its unit's turret: by its angle and by its pitch, each
/// if it has one.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TurretNames<'a> {
    angle: Option<&'a str>,
    pitch: Option<&'a str>,
}

/// What a drawn model needs once its scene is spawned: its scene, whose names its nodes are
/// found by, the nodes it hides, as a mask over them, the nodes its unit's turret turns, and its
/// tires.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LookNodes {
    pub(crate) scene: SceneId,
    pub(crate) hide: NodeMask,
    pub(crate) turret: TurretAt,
    pub(crate) tires: Option<TiresAt>,
}

/// What a model spawns through: the looks' scenes, the scenes loaded, and the asset server.
#[derive(Debug)]
pub(crate) struct ModelSpawn<'a> {
    pub(crate) scenes: &'a LookScenes,
    pub(crate) loaded: &'a mut ModelScenes,
    pub(crate) assets: &'a AssetServer,
}

impl<'a> TurretNames<'a> {
    pub(crate) const fn of(angle: Option<&'a str>, pitch: Option<&'a str>) -> Self {
        Self { angle, pitch }
    }
}

impl NodeStock {
    /// The stock of `left` of `most`; none for a most of 0, of which no share is drawn.
    pub(crate) const fn of(left: u32, most: u32) -> Option<Self> {
        if most == 0 {
            None
        } else {
            Some(Self { left, most })
        }
    }

    /// How many of `boxes` boxes it shows: `⌈boxes × left / most⌉`, at most `boxes`, as
    /// `W3DSupplyDraw::updateDrawModuleSupplyStatus` rounds its share up.
    pub(crate) fn shown(self, boxes: usize) -> usize {
        let boxes_u64 = u64::try_from(boxes).expect("a model's boxes fit a u64");
        let shown = (boxes_u64 * u64::from(self.left)).div_ceil(u64::from(self.most));
        usize::try_from(shown).map_or(boxes, |shown| shown.min(boxes))
    }
}

impl ModelSource<'_> {
    /// The source of models of the package at `package` no unit draws, of no turret and no
    /// tire, whose upgrades none holds, and of no damage.
    pub(crate) const fn still(package: PackageIndex) -> Self {
        Self {
            package,
            turret: TurretNames::of(None, None),
            tires: None,
            known: None,
            damage: &[],
        }
    }
}

impl LookModel {
    /// What a drawing's child of this model holds: its scene, which loads through `spawn` the
    /// first time it is drawn, its nodes, its scale and `paint`.
    pub(crate) fn bundle(&self, spawn: &mut ModelSpawn<'_>, paint: Paint) -> impl Bundle {
        let path = spawn.scenes.path(self.scene);
        (
            WorldAssetRoot(spawn.loaded.scene(path, spawn.assets)),
            self.nodes(self.hide),
            Transform::from_scale(Vec3::splat(self.scale)),
            paint,
        )
    }

    /// Its nodes for a unit that holds the tested conditions `held`, whose weapon groups' clips
    /// lack `lacks` rounds, by the groups' places, and whose node holds `stock`: those its state
    /// hides, then shown and hidden by each upgrade whose condition it holds, in order, as Zero
    /// Hour's `updateSubObjects` sets an upgrade's sub-objects over a state's; then the first
    /// rounds of each clip as many as it lacks hidden, and the rest shown, as
    /// `doHideShowProjectileObjects` sets them over both (02-engine-core.md, A model shows its
    /// clip's rounds); then the boxes past those its stock shows hidden, and the rest shown, none
    /// changed for a unit of no stock (02-engine-core.md, A model shows its node's stock).
    pub(crate) fn held_nodes(
        &self,
        held: ConditionBits,
        lacks: &[u16],
        stock: Option<NodeStock>,
    ) -> LookNodes {
        let mut hide = self.hide;
        for upgrade in self
            .upgrades
            .iter()
            .filter(|upgrade| upgrade.when.holds(held))
        {
            hide = hide.minus(upgrade.show).union(upgrade.hide);
        }
        for clip in &*self.rounds {
            let lacked = lacks.get(usize::from(clip.slot)).copied().unwrap_or(0);
            for (round, &nodes) in (0_u16..).zip(&clip.rounds) {
                hide = if round < lacked {
                    hide.union(nodes)
                } else {
                    hide.minus(nodes)
                };
            }
        }
        if let Some(stock) = stock {
            let shown = stock.shown(self.stock.len());
            for (place, &nodes) in self.stock.iter().enumerate() {
                hide = if place < shown {
                    hide.minus(nodes)
                } else {
                    hide.union(nodes)
                };
            }
        }
        self.nodes(hide)
    }

    /// Its nodes, hiding `hide`.
    const fn nodes(&self, hide: NodeMask) -> LookNodes {
        LookNodes {
            scene: self.scene,
            hide,
            turret: self.turret,
            tires: self.tires,
        }
    }

    /// Whether it shows the rounds of a clip.
    pub(crate) fn shows_rounds(&self) -> bool {
        !self.rounds.is_empty()
    }

    /// The place in its scene of its look's damage node at `at` among their names, none for a
    /// name its scene holds no place for.
    pub(crate) fn damage_node(&self, at: usize) -> Option<NodePlace> {
        self.damage.get(at).copied().flatten()
    }

    /// Whether it shows its unit's node's stock.
    pub(crate) fn shows_stock(&self) -> bool {
        !self.stock.is_empty()
    }

    /// The bits of the tested conditions its upgrades show and hide its nodes by.
    pub(crate) fn upgraded(&self) -> ConditionBits {
        let tested = self
            .upgrades
            .iter()
            .filter_map(|upgrade| match upgrade.when {
                Known::Tested(bit) => Some(ConditionBits::bit(bit)),
                Known::Held | Known::Lacked => None,
            });
        tested.fold(ConditionBits::NONE, |bits, bit| bits | bit)
    }

    /// Whether `other` is the same spawned model, drawn as it is but for its hidden nodes: its
    /// scene at its scale, at its bone, turning its turret's nodes and its tires, so what a
    /// dressing found of one holds for the other.
    pub(crate) fn same_model(&self, other: &Self) -> bool {
        self.scene == other.scene
            && self.scale == other.scale
            && self.bone == other.bone
            && self.turret == other.turret
            && self.tires == other.tires
    }

    /// The models `models` of `source`, each name of each placed in its scene of `scenes`: a
    /// model at a bone names a node of the first model's scene, and a turret's nodes and its
    /// tires are of a model that stands at no bone; a model of none of its tires turns none.
    pub(crate) fn all(
        source: ModelSource<'_>,
        models: &[ClientModel],
        scenes: &mut LookScenes,
    ) -> Vec<Self> {
        let ModelSource {
            package,
            turret,
            tires,
            known,
            damage,
        } = source;
        let scene_of = |scenes: &mut LookScenes, model: &ClientModel| {
            let file = PackageAssets::asset_path(package, &model.model);
            scenes.scene(GltfAssetLabel::Scene(0).from_asset(file))
        };
        let host = models.first().map(|first| scene_of(scenes, first));
        models
            .iter()
            .map(|model| {
                let scene = scene_of(scenes, model);
                let hide = scenes.mask(scene, &model.hide);
                let upgrades = (model.upgrades.iter())
                    .map(|upgrade| ModelUpgrade {
                        when: known
                            .and_then(|known| known.get(&upgrade.condition))
                            .copied()
                            .unwrap_or(Known::Lacked),
                        show: scenes.mask(scene, &upgrade.show),
                        hide: scenes.mask(scene, &upgrade.hide),
                    })
                    .collect();
                let rounds = (model.rounds.iter())
                    .map(|clip| ClipNodes {
                        slot: clip.slot,
                        rounds: (clip.rounds.iter())
                            .map(|round| scenes.mask(scene, round))
                            .collect(),
                    })
                    .collect();
                let stock = (model.stock.iter())
                    .map(|nodes| scenes.mask(scene, nodes))
                    .collect();
                let mut turned = |name: Option<&str>| {
                    let name = name.filter(|_| model.bone.is_none())?;
                    scenes.node(scene, name)
                };
                let turret = TurretAt {
                    angle: turned(turret.angle),
                    pitch: turned(turret.pitch),
                };
                let tires = tires.filter(|_| model.bone.is_none()).map(|tires| {
                    let mut wheels = [NodeMask::default(); 4];
                    for tire in &tires.nodes {
                        let Some(at) = scenes.node(scene, &tire.node) else {
                            continue;
                        };
                        let wheel = &mut wheels[WheelPose::wheel(tire.axle, tire.side)];
                        *wheel = wheel.union(NodeMask::of([at.index()]));
                    }
                    TiresAt {
                        wheels,
                        spin: tires.spin,
                        slide: tires.slide,
                    }
                });
                let bone = model.bone.as_deref().zip(host);
                Self {
                    scene,
                    scale: model.scale.get(),
                    hide,
                    bone: bone.and_then(|(bone, host)| scenes.node(host, bone)),
                    turret,
                    tires,
                    upgrades,
                    rounds,
                    stock,
                    damage: (damage.iter())
                        .map(|name| scenes.node(scene, name))
                        .collect(),
                }
            })
            .collect()
    }
}

#[cfg(test)]
pub(crate) mod reach_in {
    use super::*;

    impl LookModel {
        /// Its nodes at rest, as its bundle holds them.
        pub(crate) const fn rest_nodes(&self) -> LookNodes {
            self.nodes(self.hide)
        }
    }

    impl LookNodes {
        /// The nodes of `scene` that hide the places `hide` and turn no turret.
        pub(crate) fn hiding(scene: SceneId, hide: &[usize]) -> Self {
            Self {
                scene,
                hide: NodeMask::of(hide.iter().copied()),
                turret: TurretAt::default(),
                tires: None,
            }
        }

        /// The names of the nodes it hides, in their places' order.
        pub(crate) fn hidden(self, scenes: &LookScenes) -> Vec<&str> {
            let names = scenes.names(self.scene);
            self.hide.iter().map(|at| &*names[at]).collect()
        }

        /// The names of the nodes its turret turns, by its angle and by its pitch.
        pub(crate) fn turned(self, scenes: &LookScenes) -> [Option<&str>; 2] {
            let names = scenes.names(self.scene);
            [self.turret.angle, self.turret.pitch].map(|at| Some(&*names[at?.index()]))
        }

        /// The names of the nodes of each of its tires' wheels, by their places; none of no tire.
        pub(crate) fn wheel_names(self, scenes: &LookScenes) -> Option<[Vec<&str>; 4]> {
            let names = scenes.names(self.scene);
            let tires = self.tires?;
            Some(
                tires
                    .wheels
                    .map(|wheel| wheel.iter().map(|at| &*names[at]).collect()),
            )
        }
    }
}
