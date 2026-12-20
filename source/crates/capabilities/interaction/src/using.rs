use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Allow, With, Without};
use bevy_ecs::system::{Query, Res, SystemParam};
use campfire_actions::{ActionProgress, ActionSlots, SlotTimes};
use campfire_declarations::ById;
use campfire_players::OnMatch;
use campfire_sim::{EntityIndex, StableId, Unpredicted};
use campfire_units::{Dead, Life, Owner};
use campfire_values::{ActionId, Relations, TagSet, Team, UnitTags, UnitType};

use crate::Interaction;
use crate::enter_spec::EnterSpec;
use crate::rider_size::RiderSize;
use crate::use_slot::UseSlot;
use crate::use_spec::UseSpecs;

/// The uses as an order checks them: whether a unit may use an object, and with which slot and
/// action. A client reads the objects it holds, the server's among them, and the users it
/// predicts.
#[derive(SystemParam, Debug)]
pub struct Using<'w, 's> {
    index: Res<'w, EntityIndex>,
    specs: Res<'w, ById<UnitType, UseSpecs>>,
    entries: Res<'w, ById<UnitType, EnterSpec>>,
    sizes: Res<'w, ById<UnitType, RiderSize>>,
    slots: Res<'w, ById<UnitType, UseSlot>>,
    relations: OnMatch<'w, 's, Relations>,
    objects: Objects<'w, 's>,
    users: Users<'w, 's>,
}

/// A living unit's type, team, player and tags, whether a client predicts it or not.
type Objects<'w, 's> = Query<
    'w,
    's,
    (
        &'static UnitType,
        &'static Team,
        Option<&'static Owner>,
        Option<&'static UnitTags>,
    ),
    (Without<Dead>, Allow<Unpredicted>),
>;

/// A living unit's type, team, tags, slots, player and life, of those that hold their slots' times
/// and progress beside their id, as the use order writes them: a client may hold a unit's slots
/// before their times, which only its owner receives.
type Users<'w, 's> = Query<
    'w,
    's,
    (
        &'static UnitType,
        &'static Team,
        Option<&'static UnitTags>,
        &'static ActionSlots,
        Option<&'static Owner>,
        Option<&'static Life>,
    ),
    (
        Without<Dead>,
        With<StableId>,
        With<SlotTimes>,
        With<ActionProgress>,
    ),
>;

/// A use a unit may start: its use slot, and the object's action that slot runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnitUse {
    pub slot: u8,
    pub action: ActionId,
}

impl Using<'_, '_> {
    /// The use of the living unit `object` by the living unit of `user`: the first of the object
    /// type's uses that its tags open and whose users select the user, by how the object's team
    /// regards the user's and the user's tags; none when there is none, or the user's type has no
    /// `uses` or no slot of its use kind (04-capabilities/interaction.md, A type may hold several
    /// uses).
    pub fn of(&self, user: Entity, object: StableId) -> Option<UnitUse> {
        let (specs, slots) = (&self.specs, &self.slots);
        let object = self.objects.get(self.index.get(object)?).ok()?;
        let (&object_type, &object_team, _, object_tags) = object;
        let specs = specs.get(object_type)?;
        let (&user_type, &team, tags, held, ..) = self.users.get(user).ok()?;
        let kind = slots.get(user_type)?.kind();
        let relation = self.relations.get().between(object_team, team);
        let tags = tags.map_or_else(TagSet::default, |tags| tags.tags);
        let object_tags = object_tags.map_or_else(TagSet::default, |tags| tags.tags);
        let spec = specs.first(object_tags, relation, tags)?;
        Some(UnitUse {
            slot: held.first_of(kind)?,
            action: spec.action(),
        })
    }

    /// The entry of the living unit `container` by the living unit of `rider`: none when the
    /// container's type has no `enter`, the container's tags do not open it, the rider's no `uses`
    /// or no size, the container's riders' filters do not select the rider, the container is
    /// another player's and no empty building, or it heals and the rider is whole
    /// (04-capabilities/interaction.md, A container may heal its riders whole). Whether the
    /// container takes it, its room among it, its resolve tests (04-capabilities/interaction.md, An
    /// entry is an action of the container's; 04-capabilities/interaction.md, A bunker is an entry
    /// a tag opens).
    pub fn entry(&self, rider: Entity, container: StableId) -> Option<UnitUse> {
        let (&container_type, &container_team, held_by, container_tags) =
            self.objects.get(self.index.get(container)?).ok()?;
        let container_tags = container_tags.map_or_else(TagSet::default, |tags| tags.tags);
        let spec = self.entries.get(container_type);
        let spec = spec.filter(|spec| spec.opens(container_tags))?;
        let (&rider_type, &team, tags, held, owner, life) = self.users.get(rider).ok()?;
        let player = |owner: Option<&Owner>| owner.map(|owner| owner.player_slot());
        let holding = container_tags.contains(Interaction::HOLDING.tag());
        if !spec.sides(player(held_by), holding, player(owner)) || !spec.takes_life(life) {
            return None;
        }
        self.sizes.get(rider_type)?;
        let kind = self.slots.get(rider_type)?.kind();
        let relation = self.relations.get().between(container_team, team);
        let tags = tags.map_or_else(TagSet::default, |tags| tags.tags);
        if !spec.admits(relation, tags) {
            return None;
        }
        Some(UnitUse {
            slot: held.first_of(kind)?,
            action: spec.action,
        })
    }
}
