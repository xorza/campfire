use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Allow, Has, Without};
use bevy_ecs::system::{Query, Res, SystemParam};
use campfire_declarations::ById;
use campfire_geometry::Placed;
use campfire_players::OnMatch;
use campfire_sim::{EntityIndex, Position, StableId, Unpredicted};
use campfire_units::{Body, Dead, Life, Owner};
use campfire_values::{Relations, TagSet, Team, UnitTags, UnitType};

use crate::repair_spec::RepairSpec;
use crate::site::Site;
use crate::sold::Sold;

/// The repairs as an order and a search check them: whether a unit repairs another. A client
/// reads the units it holds, the server's among them, and the repairers it predicts.
#[derive(SystemParam, Debug)]
pub struct Repairing<'w, 's> {
    index: Res<'w, EntityIndex>,
    specs: Res<'w, ById<UnitType, RepairSpec>>,
    relations: OnMatch<'w, 's, Relations>,
    repairers: Query<'w, 's, (&'static UnitType, &'static Team), Without<Dead>>,
    targets: Query<'w, 's, TargetParts, (Without<Dead>, Allow<Unpredicted>)>,
}

/// A living unit as a repair reads it: where it stands, its body, its team, its player, its tags,
/// its life, and whether it is a site or sold.
type TargetParts = (
    &'static Position,
    Option<&'static Body>,
    &'static Team,
    Option<&'static Owner>,
    Option<&'static UnitTags>,
    &'static Life,
    Has<Site>,
    Has<Sold>,
);

/// A unit a repairer repairs: the repairer's `repair`, the unit's entity, its body where it
/// stands, and its player.
#[derive(Debug, Clone, Copy)]
pub struct RepairAim<'a> {
    pub spec: &'a RepairSpec,
    pub entity: Entity,
    pub placed: Placed,
    pub owner: Option<Owner>,
}

impl Repairing<'_, '_> {
    /// The `repair` of the living unit of `repairer`'s type, none for a type of none.
    pub fn spec(&self, repairer: Entity) -> Option<&RepairSpec> {
        let (&unit_type, _) = self.repairers.get(repairer).ok()?;
        self.specs.get(unit_type)
    }

    /// The repair of `target` by the living unit of `repairer`: none when the repairer's type has
    /// no `repair`, or the target is not a living, hurt unit its targets select, by how the
    /// repairer's team regards the target's and the target's tags, that is no site and not sold, as
    /// Zero Hour's `canRepairObject` refuses a whole or an unfinished building
    /// (04-capabilities/production.md, Repair is a builder's own).
    pub fn aim(&self, repairer: Entity, target: StableId) -> Option<RepairAim<'_>> {
        let spec = self.spec(repairer)?;
        let (_, &team) = self.repairers.get(repairer).ok()?;
        let entity = self.index.get(target)?;
        let (&at, body, &held_by, owner, tags, life, site, sold) = self.targets.get(entity).ok()?;
        let relation = self.relations.get().between(team, held_by);
        let tags = tags.map_or(TagSet::NONE, |tags| tags.tags);
        let hurt = !life.is_empty() && !life.is_whole();
        (hurt && !site && !sold && spec.targets.selects(relation, tags)).then(|| RepairAim {
            spec,
            entity,
            placed: Placed::new(at.get(), Body::shape_of(body)),
            owner: owner.copied(),
        })
    }
}
