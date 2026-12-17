use bevy_ecs::resource::Resource;
use campfire_declarations::{Book, BookCx, BookError, ById, ByIdBuilder};
use campfire_names::Filter;
use campfire_players::ResourceBook;
use campfire_units::UnitTypes;
use campfire_values::{ResourceId, Share, UnitType, UnknownName};

use crate::Production;
use crate::drop_off_data::DropOffData;
use crate::frame_point::FramePoint;
use crate::gather_dock::GatherDock;
use crate::node_data::{EmptyNode, NodeData};
use crate::resource_set::ResourceSet;

/// What each node type holds, what each drop-off type takes, where a worker docks at each type
/// that names a point, and where the waiting workers of each node type that names places stand:
/// package data, not state.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
#[component(immutable)]
pub struct NodeBook {
    pub nodes: ById<UnitType, NodeSpec>,
    pub drop_offs: ById<UnitType, ResourceSet>,
    pub docks: ById<UnitType, GatherDock>,
    pub waiting: ById<UnitType, Box<[FramePoint]>>,
}

/// What a node type holds, what becomes of its node once it runs out, and its crippling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeSpec {
    pub resource: ResourceId,
    pub empty: EmptyNode,
    pub cripple: Option<CrippleSpec>,
}

/// A node type's crippling as a match reads it (04-capabilities/production.md, A node may be
/// crippled): the share of its most life at or below which it is crippled, and the workers it kills
/// in their take as it crosses it, its filter among the match's tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrippleSpec {
    pub below: Share,
    pub kills: Filter,
}

impl NodeBook {
    /// The resource a node of `unit_type` holds; `None` for a type that is no node.
    pub(crate) fn resource(&self, unit_type: UnitType) -> Option<ResourceId> {
        self.nodes.get(unit_type).map(|node| node.resource)
    }

    /// Whether a node of `unit_type` stands once it runs out.
    pub(crate) fn stays(&self, unit_type: UnitType) -> bool {
        self.nodes
            .get(unit_type)
            .is_some_and(|node| node.empty == EmptyNode::Stays)
    }

    /// The crippling of a node of `unit_type`; none for a type that is no node, or one of no
    /// crippling.
    pub(crate) fn cripple(&self, unit_type: UnitType) -> Option<CrippleSpec> {
        self.nodes.get(unit_type)?.cripple
    }

    /// Where a worker docks at a unit of `unit_type`, none to dock at its body.
    pub fn dock(&self, unit_type: UnitType) -> Option<GatherDock> {
        self.docks.get(unit_type).copied()
    }

    /// The points of its frame the waiting workers of a node of `unit_type` stand at, in order;
    /// none for a node whose workers wait at it (04-capabilities/production.md, A node's workers
    /// wait at its places).
    pub(crate) fn waiting(&self, unit_type: UnitType) -> &[FramePoint] {
        self.waiting.get(unit_type).map_or(&[], |places| places)
    }

    /// Whether a unit of `unit_type` takes `resource` as a drop-off.
    pub fn takes(&self, unit_type: UnitType, resource: ResourceId) -> bool {
        self.drop_offs
            .get(unit_type)
            .is_some_and(|taken| taken.contains(resource))
    }
}

impl Book for NodeBook {
    const SCRIPTS_ONLY: bool = false;
}

impl NodeBook {
    /// The resource each node type that stands holds and what becomes of its node once it runs
    /// out, and its crippling, its filter among the match's tags, the resources each drop-off type
    /// takes, each type's dock, a node's before a drop-off's of a type that is both, and each node
    /// type's waiting places; an error
    /// for a resource the mode does not declare, or a tag the match does not have.
    pub fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let resources = cx.book_if::<ResourceBook>()?;
        let tags = cx.fact::<UnitTypes>()?.tags();
        let mut nodes = ByIdBuilder::default();
        let mut drop_offs = ByIdBuilder::default();
        let mut docks = ByIdBuilder::default();
        let mut waiting = ByIdBuilder::default();
        for unit in cx.standing() {
            let unknown = |name| unit.at().unknown(name);
            if let Some(node) = unit.data.section::<NodeData>() {
                let resource = Production::resource(resources, &node.resource).map_err(unknown)?;
                let empty = node.empty;
                let cripple = (node.cripple.as_ref())
                    .map(|cripple| {
                        let kills = Filter::resolve(&cripple.kills, tags).map_err(unknown)?;
                        Ok::<_, BookError>(CrippleSpec {
                            below: cripple.below,
                            kills,
                        })
                    })
                    .transpose()?;
                let spec = NodeSpec {
                    resource,
                    empty,
                    cripple,
                };
                nodes.set(unit.unit_type, spec);
                if !node.waiting.is_empty() {
                    waiting.set(unit.unit_type, node.waiting.clone().into_boxed_slice());
                }
            }
            let node_dock = unit.data.section::<NodeData>().and_then(|node| node.dock);
            if let Some(drop_off) = unit.data.section::<DropOffData>() {
                let taken = drop_off
                    .resources
                    .iter()
                    .map(|name| Production::resource(resources, name));
                let taken = taken.collect::<Result<ResourceSet, UnknownName>>();
                drop_offs.set(unit.unit_type, taken.map_err(unknown)?);
            }
            let drop_off_dock = unit
                .data
                .section::<DropOffData>()
                .and_then(|drop| drop.dock);
            if let Some(dock) = node_dock.or(drop_off_dock) {
                docks.set(unit.unit_type, dock);
            }
        }
        Ok(Self {
            nodes: nodes.build(),
            drop_offs: drop_offs.build(),
            docks: docks.build(),
            waiting: waiting.build(),
        })
    }
}
