use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Allow, With, Without};
use bevy_ecs::system::{Query, Res, SystemParam};
use campfire_declarations::ById;
use campfire_players::OnMatch;
use campfire_production::{HeldPlaces, MadeAt, Sold};
use campfire_sim::{EntityIndex, StableId, Unpredicted};
use campfire_units::{Dead, Life, Unfinished};
use campfire_values::{Relation, Relations, TagSet, Team, UnitTags, UnitType};

use crate::airfield_spec::AirfieldSpec;
use crate::field_dock::FieldDock;
use crate::sortie::Sortie;

/// The airfields as an order to dock checks them: whether a flier may dock at one to heal. A
/// client reads the units it holds, the server's among them, and the fliers it predicts.
#[derive(SystemParam, Debug)]
pub struct FieldDocking<'w, 's> {
    index: Res<'w, EntityIndex>,
    airfields: Res<'w, ById<UnitType, AirfieldSpec>>,
    relations: OnMatch<'w, 's, Relations>,
    dockers: Query<'w, 's, DockerParts, (With<FieldDock>, Without<Dead>)>,
    fields: Query<'w, 's, FieldParts, FieldsStanding>,
}

/// A living flier as an airfield reads it: its team, its tags, its life, its sortie and where it
/// was made, for a jet.
type DockerParts = (
    &'static Team,
    Option<&'static UnitTags>,
    &'static Life,
    Option<&'static Sortie>,
    Option<&'static MadeAt>,
);

/// An airfield as a flier docks at it: its type, its team and its places.
type FieldParts = (
    &'static UnitType,
    &'static Team,
    Option<&'static HeldPlaces>,
);

/// The airfields that stand built and unsold, a client's unpredicted ones among them.
type FieldsStanding = (
    Without<Dead>,
    Without<Unfinished>,
    Without<Sold>,
    Allow<Unpredicted>,
);

impl FieldDocking<'_, '_> {
    /// Whether the living flier of `docker` may dock at `field` to heal: a hurt one whose tags and
    /// team the airfield's `docks` selects, by how the airfield's team regards the flier's, of a
    /// living airfield built and unsold, as Zero Hour's `canGetRepairedAt` takes a hurt aircraft
    /// above the ground at an allied airfield; a jet in the air, of a team that regards the
    /// airfield's as friendly, at its own airfield or one with a free place it takes, as `JetAIUpdate::doLandingCommand` reserves
    /// one (04-capabilities/airfields.md, A hurt aircraft lands at its airfield to heal).
    pub fn aim(&self, docker: Entity, field: StableId) -> bool {
        let Ok((&team, tags, life, sortie, made)) = self.dockers.get(docker) else {
            return false;
        };
        let Some((&field_type, &held_by, held)) = self
            .index
            .get(field)
            .and_then(|entity| self.fields.get(entity).ok())
        else {
            return false;
        };
        let Some(docks) = self.airfields.get(field_type).and_then(|spec| spec.docks) else {
            return false;
        };
        let relation = self.relations.get().between(held_by, team);
        let tags = tags.map_or(TagSet::NONE, |tags| tags.tags);
        let hurt = !life.is_empty() && !life.is_whole();
        if !hurt || !docks.selects(relation, tags) {
            return false;
        }
        sortie.is_none_or(|sortie| {
            let own = made.is_some_and(|made| made.producer() == field);
            let free = held.and_then(HeldPlaces::free).is_some();
            let allied = self.relations.get().between(team, held_by) == Relation::Friendly;
            sortie.flies() && allied && (own || free)
        })
    }
}
