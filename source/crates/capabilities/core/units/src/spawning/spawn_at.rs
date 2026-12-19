use bevy_ecs::bundle::{Bundle, NoBundleEffect};
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_declarations::{EntityKind, EntityParts, SpawnCore, SpawnParts};
use campfire_math::{Num, Vec3};
use campfire_names::MatchNames;
use campfire_sim::{Position, StableId};
use campfire_values::{Allegiance, UnitType};

use crate::kind::avatar::Avatar;
use crate::kind::owner::Owner;
use crate::kind::unit_entity::UnitEntity;
use crate::spawning::new_unit_states::NewUnitStates;
use crate::spawning::variation::Variation;
use crate::state::unit_state_book::UnitStateBook;
use crate::state::unit_states::UnitStates;
use crate::types::tag_book::TagBook;

/// What a unit spawns as, a delivery among them: the id it takes, its unit type, its side, whose
/// owner, if it has one, may field it on its team, where, the angle in degrees it faces and a box
/// body turns by, which a circle ignores, and its variation, when its spawn takes a given one in
/// place of a draw. Its type gives it its tags and its script state. Every spawn of a unit goes
/// through `spawn`, the mode's spawner's and a delivery's alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpawnAt {
    pub id: StableId,
    pub unit_type: UnitType,
    pub side: Allegiance,
    pub position: Vec3,
    pub angle: Num,
    pub variation: Option<Variation>,
}

impl SpawnAt {
    /// Spawns the unit, of the kind `kind` marks, in `world`, in one move between archetypes:
    /// with the kind's marker, `parts`, which hold no part of the unit's own, its id, place,
    /// type, team and owner, its script state, its mark as an avatar when its type is one, and
    /// the parts the modules declare for every unit and for its kind, but those of `parts`. Its
    /// script state starts at its type's defaults, but what a call wrote to it before it spawned,
    /// which `NewUnitStates` holds (02-engine-core.md, A unit spawns in one write).
    pub fn spawn<K: EntityKind, B: Bundle<Effect: NoBundleEffect>>(
        self,
        world: &mut World,
        kind: K,
        parts: B,
    ) -> Entity {
        let Self {
            id,
            unit_type,
            side: Allegiance { team, owner },
            position,
            angle,
            variation,
        } = self;
        // A capability that takes the team of one unit and the owner of another spawns a pair
        // only the next restore would refuse, so every spawn holds the rule, in every build.
        let names = world.resource::<MatchNames>();
        assert!(names.has_team(team), "a unit's team is one of the match's");
        if let Some(player_slot) = owner {
            assert!(
                names.fields(player_slot, team),
                "a unit stands on its owner's team or on one of no player"
            );
        }
        let mut states = UnitStates::initial(world.resource::<UnitStateBook>(), unit_type);
        world.resource_mut::<NewUnitStates>().take(id, &mut states);
        let avatar = world
            .get_resource::<TagBook>()
            .is_some_and(|book| book.is_avatar(unit_type));
        // Given, as a map's placement gives it, or drawn once, as its stream opens once for its
        // unit in a tick, before the write, which gives each part the one variation
        // (04-capabilities/00-overview.md, A placement may give its variation).
        debug_assert!(
            variation.is_none_or(|variation| variation.fits(world, unit_type)),
            "a given variation is one of its type's"
        );
        let variation = variation.or_else(|| Variation::draw(world, id, unit_type));
        // The write takes the parts by their components, which it finds registered.
        world.register_bundle::<(K, B)>();
        let mut unit = world.spawn_empty();
        SpawnParts::give(&mut unit, |writer| {
            // A part of `parts` that is one of the unit's own is pushed twice, which the writer
            // refuses.
            writer.push(kind);
            writer.push_bundle(parts);
            writer.push(id);
            writer.push(Position::from(position));
            writer.push(unit_type);
            writer.push(team);
            if let Some(player_slot) = owner {
                writer.push(Owner::new(player_slot));
            }
            states.push_into(writer);
            if avatar {
                writer.push(Avatar);
            }
            let core = Some(SpawnCore {
                position,
                unit_type,
                angle,
                variation: variation.map(Variation::get),
            });
            EntityParts::<UnitEntity>::push(writer, core);
            EntityParts::<K>::push(writer, core);
        });
        unit.id()
    }
}
