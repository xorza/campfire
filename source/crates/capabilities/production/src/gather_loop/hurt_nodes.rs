use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Changed, Without};
use bevy_ecs::system::{Query, Res, SystemParam};
use campfire_players::OnMatch;
use campfire_sim::{EntityIndex, StableId};
use campfire_units::{Dead, Life};
use campfire_values::{Relations, Team, UnitTags, UnitType};

use crate::gatherer::{GatherStep, Gatherer};
use crate::node::Node;
use crate::node_book::NodeBook;

/// What the crippling of the nodes reads (04-capabilities/production.md, A node may be crippled):
/// the nodes whose life changed since its last run, and the holders it may kill, those in their
/// take.
#[derive(SystemParam, Debug)]
pub(crate) struct HurtNodes<'w, 's> {
    book: Res<'w, NodeBook>,
    index: Res<'w, EntityIndex>,
    relations: OnMatch<'w, 's, Relations>,
    nodes: Query<
        'w,
        's,
        (
            Entity,
            &'static StableId,
            &'static UnitType,
            &'static Life,
            &'static Team,
            &'static Node,
        ),
        (Changed<Life>, Without<Dead>),
    >,
    holders: Query<
        'w,
        's,
        (
            &'static Team,
            Option<&'static UnitTags>,
            Option<&'static Gatherer>,
        ),
        Without<Dead>,
    >,
}

/// A node whose crippling changed: its entity and id, whether it is crippled now, and the holder
/// its crippling kills.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CrippleChange {
    pub(crate) entity: Entity,
    pub(crate) id: StableId,
    pub(crate) crippled: bool,
    pub(crate) kills: Option<StableId>,
}

impl HurtNodes<'_, '_> {
    /// Fills `changes` with each node of a type of crippling whose life crossed its share since
    /// the last run, by stable id: one crippled now kills its holder in its take when its filter
    /// selects it, by how the node's team regards the holder's, and the holder's tags; a holder
    /// that goes to take it from its waiting place is no docker yet.
    pub(crate) fn read_into(&self, changes: &mut Vec<CrippleChange>) {
        changes.clear();
        let relations = self.relations.get();
        changes.extend(self.nodes.iter().filter_map(
            |(entity, &id, &unit_type, life, &team, node)| {
                let cripple = self.book.cripple(unit_type)?;
                let crippled = cripple.below.covers(life.current(), life.max());
                if crippled == node.crippled() {
                    return None;
                }
                let kills =
                    node.holder().filter(|&holder| {
                        if !crippled {
                            return false;
                        }
                        let holder = self
                            .index
                            .get(holder)
                            .and_then(|at| self.holders.get(at).ok());
                        holder.is_some_and(|(&holder_team, tags, gatherer)| {
                            let relation = relations.between(team, holder_team);
                            let tags = tags.map_or_default(|tags| tags.tags);
                            let taking =
                                gatherer.and_then(|gatherer| gatherer.order()).is_some_and(
                                    |order| matches!(order.step, GatherStep::Gathering { .. }),
                                );
                            taking && cripple.kills.selects(relation, tags)
                        })
                    });
                Some(CrippleChange {
                    entity,
                    id,
                    crippled,
                    kills,
                })
            },
        ));
        changes.sort_unstable_by_key(|change| change.id);
    }
}
