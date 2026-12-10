use bevy::asset::AssetPath;
use bevy::ecs::resource::Resource;
use bevy::platform::collections::HashMap;
use tracing::error;

use crate::view::node_mask::NodeMask;

/// A model file the looks draw, by its place among `LookScenes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct SceneId(u32);

/// A name's place in its scene's list, below `NodeMask::MOST`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct NodePlace(u8);

/// A model file and the names the looks name in it, each at its place.
#[derive(Debug)]
struct LookScene {
    path: AssetPath<'static>,
    names: Vec<Box<str>>,
}

/// Each model file the looks draw, once, with every node name any state, upgrade, round, barrel,
/// flash, bone or turret of any look names in it: a name is resolved once, as the looks load, to
/// its place in its file's list, and a spawned model finds its nodes of each place once, as it
/// is dressed. A name's place never moves: a list only grows, and only as the looks load
/// (02-engine-core.md, A scene's node names are resolved at the looks' load).
#[derive(Resource, Debug, Default)]
pub(crate) struct LookScenes {
    scenes: Vec<LookScene>,
    by_path: HashMap<AssetPath<'static>, SceneId>,
}

impl NodePlace {
    pub(crate) fn index(self) -> usize {
        usize::from(self.0)
    }
}

impl LookScenes {
    /// The scene of the model file at `path`, added when new.
    pub(super) fn scene(&mut self, path: AssetPath<'static>) -> SceneId {
        if let Some(&scene) = self.by_path.get(&path) {
            return scene;
        }
        let at = u32::try_from(self.scenes.len()).expect("a package's files fit u32");
        let scene = SceneId(at);
        self.by_path.insert(path.clone(), scene);
        self.scenes.push(LookScene {
            path,
            names: Vec::new(),
        });
        scene
    }

    /// The place of `name` in the list of `scene`, added when new; none, logged, for a name past
    /// the `NodeMask::MOST` a list holds.
    pub(super) fn node(&mut self, scene: SceneId, name: &str) -> Option<NodePlace> {
        if let Some(at) = self.place(scene, name) {
            return Some(at);
        }
        let LookScene { path, names } = &mut self.scenes[scene.index()];
        let Ok(at) = u8::try_from(names.len()) else {
            error!(model = %path, node = name, "a model names more nodes than its look holds");
            return None;
        };
        names.push(name.into());
        Some(NodePlace(at))
    }

    /// The mask of `names` in `scene`, each placed as `node` places it.
    pub(super) fn mask(&mut self, scene: SceneId, names: &[String]) -> NodeMask {
        let placed = names.iter().filter_map(|name| self.node(scene, name));
        NodeMask::of(placed.map(NodePlace::index))
    }

    pub(crate) fn path(&self, scene: SceneId) -> &AssetPath<'static> {
        &self.scenes[scene.index()].path
    }

    /// The names the looks name in `scene`, each at its place.
    pub(crate) fn names(&self, scene: SceneId) -> &[Box<str>] {
        &self.scenes[scene.index()].names
    }

    /// The place of `name` in the list of `scene`, none for a name no look names in it: a search
    /// of at most `NodeMask::MOST` names, run once a node as a model is dressed.
    pub(crate) fn place(&self, scene: SceneId, name: &str) -> Option<NodePlace> {
        let at = self
            .names(scene)
            .iter()
            .position(|placed| **placed == *name)?;
        Some(NodePlace(
            u8::try_from(at).expect("a list holds at most 256 names"),
        ))
    }
}

impl SceneId {
    fn index(self) -> usize {
        usize::try_from(self.0).expect("a u32 fits usize")
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use super::*;

    impl LookScenes {
        /// The scene of the file at `path`, each of `names` placed in it in order, as a test or
        /// a bench that loads no look names them.
        pub(crate) fn naming(&mut self, path: &str, names: &[&str]) -> SceneId {
            let scene = self.scene(AssetPath::parse(path).into_owned());
            for name in names {
                self.node(scene, name);
            }
            scene
        }
    }
}
