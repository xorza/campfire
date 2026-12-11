use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Allow, Has, With, Without};
use bevy_ecs::system::{Query, Res, SystemParam};
use campfire_declarations::ById;
use campfire_geometry::{Placed, Shape};
use campfire_math::Num;
use campfire_players::OnMatch;
use campfire_sim::{EntityIndex, Position, StableId, Unpredicted};
use campfire_units::{Body, Dead, Facing, Life};
use campfire_values::{Relations, TagSet, Team, UnitTags, UnitType};

use crate::dock_spec::DockSpec;
use crate::docker::Docker;
use crate::site::Site;
use crate::sold::Sold;

/// The docks as an order checks them: whether a unit docks at another. A client reads the units
/// it holds, the server's among them, and the dockers it predicts.
#[derive(SystemParam, Debug)]
pub struct Docking<'w, 's> {
    index: Res<'w, EntityIndex>,
    specs: Res<'w, ById<UnitType, DockSpec>>,
    relations: OnMatch<'w, 's, Relations>,
    dockers: Query<'w, 's, DockerParts, (With<Docker>, Without<Dead>)>,
    docks: Query<'w, 's, DockParts, (Without<Dead>, Allow<Unpredicted>)>,
}

/// A living docker as a dock reads it: its team, its tags and its life.
type DockerParts = (&'static Team, Option<&'static UnitTags>, &'static Life);

/// A living unit as a dock reads it: its type, where it stands, its facing, its body, its team,
/// and whether it is a site or sold.
type DockParts = (
    &'static UnitType,
    &'static Position,
    Option<&'static Facing>,
    Option<&'static Body>,
    &'static Team,
    Has<Site>,
    Has<Sold>,
);

/// A dock a docker docks at: the dock's `dock`, its entity, where a docker docks, its point where
/// it stands or its body for none (04-capabilities/production.md, A dock has its point), and its
/// body there, which a docker waits beside.
#[derive(Debug, Clone, Copy)]
pub struct DockAim<'a> {
    pub spec: &'a DockSpec,
    pub entity: Entity,
    pub place: Placed,
    pub body: Placed,
}

impl Docking<'_, '_> {
    /// The dock of the living docker of `docker` at `dock`: none when the docker is no living, hurt
    /// docker, or the dock no living unit of a `dock` that is no site and not sold and whose filter
    /// takes the docker, by how the dock's team regards the docker's and the docker's tags, as Zero
    /// Hour's `canGetRepairedAt` refuses a whole unit and a pad built or sold
    /// (04-capabilities/production.md, A dock mends one unit at a time).
    pub fn aim(&self, docker: Entity, dock: StableId) -> Option<DockAim<'_>> {
        let (&team, tags, life) = self.dockers.get(docker).ok()?;
        let entity = self.index.get(dock)?;
        let (&unit_type, &at, facing, body, &held_by, site, sold) = self.docks.get(entity).ok()?;
        let spec = self.specs.get(unit_type)?;
        let relation = self.relations.get().between(held_by, team);
        let tags = tags.map_or(TagSet::NONE, |tags| tags.tags);
        let hurt = !life.is_empty() && !life.is_whole();
        if !hurt || site || sold || !spec.filter.selects(relation, tags) {
            return None;
        }
        let at = at.get();
        let body = Placed::new(at, Body::shape_of(body));
        let place = spec.point.map_or(body, |point| {
            let angle = facing.map_or(Num::ZERO, |facing| facing.degrees());
            Placed::new(point.placed(at, angle), Shape::POINT)
        });
        Some(DockAim {
            spec,
            entity,
            place,
            body,
        })
    }
}
