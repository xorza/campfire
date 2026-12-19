use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;

use campfire_common::DeclaredName;
use campfire_geometry::Bounds;
use campfire_math::{Num, Vec3};
use campfire_script::{
    DataNode, DataTree, IdNames, ScriptHandle, ScriptList, ScriptText, ScriptValue,
    plain_script_arg,
};
use campfire_sim::StableId;
use campfire_units::RegionBook;
use campfire_values::{NameId, Names, PathId};

use crate::map_player::MapPlayer;
use crate::map_unit::MapUnit;
use crate::marker::{Marker, MarkerInfo, MarkerRegion};
use crate::marker_spec::MarkerSpec;
use crate::marker_tag::MarkerTag;
use crate::placed_unit::PlacedUnit;

/// `ctx.map`: the map's paths, by name, its markers, in the map's order, with the tags they hold,
/// the units it places, the players it declares, its bounds, and its data file. A clone shares
/// them, as each `ctx.map` read gives one.
#[derive(Debug, Clone)]
pub(crate) struct GameMap(Rc<MapFields>);

/// The fields of a `GameMap`.
#[derive(Debug)]
struct MapFields {
    paths: ScriptList,
    markers: Box<[Marker]>,
    /// The units the map places, in the map's order.
    units: ScriptList,
    /// The names of the players it declares, in their player slots' order.
    players: ScriptList,
    /// The places in `markers` of the markers of each tag, a run for each tag in the order of
    /// the tags, each run in the map's order.
    by_tag: Box<[u32]>,
    /// Where each tag's run starts in `by_tag`, then where the last one ends.
    starts: Box<[u32]>,
    bounds: Bounds,
    data: Option<Arc<DataTree>>,
}

/// What a `GameMap` is made of: its markers, their params as scripts read them, whose regions are
/// among `regions` and whose tags among `tags`, as `GameMap::tag_names` makes them, the units it places, the players it
/// declares, its bounds and its data file.
#[derive(Debug, Clone)]
pub(crate) struct GameMapParts<'a> {
    pub(crate) markers: &'a [MarkerSpec],
    pub(crate) regions: &'a RegionBook,
    pub(crate) tags: &'a Names<MarkerTag>,
    pub(crate) placed: &'a [PlacedUnit],
    /// The first of the placed units' ids, which run in the map's order.
    pub(crate) first: StableId,
    pub(crate) players: &'a [MapPlayer],
    pub(crate) bounds: Bounds,
    /// The map's data file, when it has one.
    pub(crate) data: Option<Arc<DataTree>>,
}

impl GameMap {
    /// The tags of a map whose markers hold `tags`, with the mode's spawn tags among them, which
    /// a script may name on a map with no marker of one, as a mode names the markers it spawns at
    /// whatever map it plays: each once, sorted.
    pub(crate) fn tag_names<'n>(
        tags: impl IntoIterator<Item = &'n DeclaredName>,
    ) -> Names<MarkerTag> {
        let names: BTreeSet<&str> = tags.into_iter().map(DeclaredName::as_str).collect();
        Names::all_of(names).expect("each tag once, below the limit")
    }

    /// The map of `paths`, by name, and of `parts`.
    pub(crate) fn new(paths: impl Iterator<Item = ScriptText>, parts: GameMapParts<'_>) -> Self {
        let GameMapParts {
            markers,
            regions,
            tags,
            placed,
            first,
            players,
            bounds,
            data,
        } = parts;
        let mut held: Vec<(MarkerTag, u32)> = Vec::new();
        for (at, marker) in markers.iter().enumerate() {
            let at = u32::try_from(at).expect("markers fit u32");
            for tag in &marker.tags {
                held.push((tags.named(tag.as_str()).expect("a tag of the map"), at));
            }
        }
        held.sort_unstable();
        held.dedup();
        let mut starts = Vec::with_capacity(tags.len() + 1);
        starts.push(0);
        for tag in 0..tags.len() {
            let end = held.partition_point(|&(held, _)| held.index() <= tag);
            starts.push(u32::try_from(end).expect("markers fit u32"));
        }
        let markers = markers.iter().map(|marker| {
            let params = marker
                .params
                .iter()
                .map(|(name, param)| (name.as_str(), param.to_value()));
            Marker::new(MarkerInfo {
                name: marker.name.as_str().into(),
                position: marker.position,
                region: marker.region.map(|id| MarkerRegion {
                    id,
                    area: regions.get(id).expect("a region of the map").clone(),
                }),
                team: marker.team,
                params: params.collect(),
            })
        });
        Self(Rc::new(MapFields {
            paths: paths.map(ScriptValue::of).collect(),
            markers: markers.collect(),
            units: ((0..).zip(placed))
                .map(|(at, placed)| ScriptValue::of(MapUnit::of(first, at, placed)))
                .collect(),
            players: (players.iter())
                .map(|player| ScriptValue::of(ScriptText::from(&*player.name)))
                .collect(),
            by_tag: held.into_iter().map(|(_, at)| at).collect(),
            starts: starts.into_boxed_slice(),
            bounds,
            data,
        }))
    }

    /// The corner of its bounds of the least `x` and `z`, on the ground.
    pub(crate) fn min(&self) -> Vec3 {
        let [x, z] = self.0.bounds.min();
        Vec3::new(x, Num::ZERO, z)
    }

    /// The corner of its bounds of the most `x` and `z`, on the ground.
    pub(crate) fn max(&self) -> Vec3 {
        let [x, z] = self.0.bounds.max();
        Vec3::new(x, Num::ZERO, z)
    }

    /// The paths' names, by path.
    pub(crate) fn paths(&self) -> IdNames<PathId> {
        IdNames::of_list(self.0.paths.clone())
    }

    /// Its data file's table, `()` for a map of none.
    pub(crate) fn data(&self) -> ScriptValue {
        let data = self.0.data.as_ref();
        data.map_or(ScriptValue::UNIT, |tree| {
            ScriptValue::of(DataNode::root(Arc::clone(tree)))
        })
    }

    /// The units the map places, in the map's order.
    pub(crate) fn units(&self) -> ScriptList {
        self.0.units.clone()
    }

    /// The names of the players it declares, in their player slots' order.
    pub(crate) fn players(&self) -> ScriptList {
        self.0.players.clone()
    }

    /// The unit it places at `index` of its units; `()` past them, and for a negative index.
    pub(crate) fn unit(&self, index: i64) -> ScriptValue {
        let unit = usize::try_from(index)
            .ok()
            .and_then(|at| self.0.units.get(at));
        unit.cloned().unwrap_or(ScriptValue::UNIT)
    }

    /// The markers with tag `tag`, in the map's order.
    pub(crate) fn markers(&self, tag: MarkerTag) -> ScriptList {
        self.held(tag)
            .iter()
            .map(|&at| ScriptValue::of(self.0.markers[at as usize].clone()))
            .collect()
    }

    /// The places of the markers with tag `tag`, in the map's order.
    fn held(&self, tag: MarkerTag) -> &[u32] {
        let fields = &*self.0;
        &fields.by_tag[fields.starts[tag.index()] as usize..fields.starts[tag.index() + 1] as usize]
    }
}

plain_script_arg!(GameMap);

impl ScriptHandle for GameMap {
    const NAME: &'static str = "Map";
    const TITLE: &'static str = "Map, `ctx.map`";
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use campfire_math::Vec3;

    use crate::game_map::GameMap;
    use crate::internals::MarkerOf;
    use crate::marker_tag::MarkerTag;

    impl GameMap {
        /// The point of the first marker of `tag`, in the map's order, whose param `of.param` is
        /// the text `of.value`; none for no such marker, or one of no point.
        pub(crate) fn point_of(&self, tag: MarkerTag, of: MarkerOf<'_>) -> Option<Vec3> {
            let named = self.held(tag).iter().find_map(|&at| {
                let info = self.0.markers[at as usize].info();
                let param = info.params.get(of.param)?.into_text()?;
                (param.as_str() == of.value).then_some(info)
            })?;
            named.position
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use campfire_common::DeclaredName;
    use campfire_geometry::Bounds;
    use campfire_math::{Num, Vec3};
    use campfire_script::ScriptText;
    use campfire_sim::IdAllocator;
    use campfire_units::RegionBook;

    use crate::game_map::{GameMap, GameMapParts};
    use crate::marker_spec::MarkerSpec;

    #[test]
    fn the_markers_of_a_tag_are_in_the_maps_order() {
        let name = |text: &str| DeclaredName::new(text).unwrap();
        let marker = |at: &str, tags: &[&str]| MarkerSpec {
            name: name(at),
            tags: tags.iter().map(|tag| name(tag)).collect(),
            position: None,
            region: None,
            team: None,
            params: BTreeMap::new(),
        };
        // `spawn` on markers 0 and 2, `camp` on 1 and 2, `exit` on 3 once though it names it
        // twice; marker 4 holds no tag.
        let markers = [
            marker("a", &["spawn"]),
            marker("b", &["camp"]),
            marker("c", &["spawn", "camp"]),
            marker("d", &["exit", "exit"]),
            marker("e", &[]),
        ];
        // `start`, a spawn tag no marker holds, is a tag too, of no marker.
        let spawn_tags = ["spawn", "start"].map(|tag| DeclaredName::new(tag).unwrap());
        let marked = markers.iter().flat_map(|marker| &marker.tags);
        let tags = GameMap::tag_names(marked.chain(&spawn_tags));
        let parts = GameMapParts {
            markers: &markers,
            regions: &RegionBook::default(),
            tags: &tags,
            placed: &[],
            first: IdAllocator::default().allocate(),
            players: &[],
            bounds: Bounds::new([Num::int(-2), Num::ZERO], [Num::int(4), Num::int(6)]).unwrap(),
            data: None,
        };
        let map = GameMap::new(std::iter::empty::<ScriptText>(), parts);
        // Its corners lie on the ground.
        assert_eq!(map.min(), Vec3::new(Num::int(-2), Num::ZERO, Num::ZERO));
        assert_eq!(map.max(), Vec3::new(Num::int(4), Num::ZERO, Num::int(6)));
        assert_eq!(
            tags.texts().collect::<Vec<_>>(),
            ["camp", "exit", "spawn", "start"]
        );
        assert!(map.held(tags.named("start").unwrap()).is_empty());
        let held = |tag: &str| map.held(tags.named(tag).unwrap());
        assert_eq!(held("camp"), [1, 2]);
        assert_eq!(held("exit"), [3]);
        assert_eq!(held("spawn"), [0, 2]);
        assert_eq!(map.markers(tags.named("spawn").unwrap()).len(), 2);
    }
}
