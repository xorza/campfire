use std::fmt;

use bevy::ecs::entity_disabling::Disabled;
use bevy::ecs::query::{Allow, Has};
use bevy::ecs::system::{Query, Res, SystemParam};
use bevy::math::Vec2;
use campfire_actions::ActionProgress;
use campfire_interaction::Riding;
use campfire_production::{Activity, ActivityParts, Builder, Docker, Gatherer, Repairer, Sold};
use campfire_sim::{EntityIndex, Position, StableId, Unpredicted};
use campfire_units::{Dead, Destination, Owner, TagBook};
use campfire_values::{TagSet, UnitType};

use crate::own_player::OwnPlayer;
use crate::view::float_num::FloatNum;

/// The player's own units as the selection's keys read them: those living and not sold, riders
/// among them, none before the match's tags come (02-engine-core.md, A key's set is the
/// player's own units in the world).
#[derive(SystemParam)]
pub(crate) struct OwnUnits<'w, 's> {
    own: OwnPlayer<'w, 's>,
    index: Res<'w, EntityIndex>,
    book: Option<Res<'w, TagBook>>,
    units: UnitParts<'w, 's>,
}

/// A unit of the player's own: its stable id, its type and the type's tags, whether it walks, the
/// unit it rides, its ground point, and whether it stands idle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct OwnUnit {
    pub(crate) id: StableId,
    pub(crate) unit_type: UnitType,
    pub(crate) tags: TagSet,
    pub(crate) walks: bool,
    pub(crate) rides: Option<StableId>,
    pub(crate) at: Vec2,
    pub(crate) idle: bool,
}

/// Each unit's parts the keys read: its stable id, its player, its type and its place; whether it
/// is sold or dead, and the unit it rides; and the parts of its activity, a walker's destination
/// among them.
type UnitParts<'w, 's> = Query<
    'w,
    's,
    (
        (
            &'static StableId,
            &'static Owner,
            &'static UnitType,
            &'static Position,
        ),
        (Has<Sold>, Has<Dead>, Option<&'static Riding>),
        (
            Option<&'static ActionProgress>,
            Option<&'static Destination>,
            Option<&'static Gatherer>,
            Option<&'static Builder>,
            Option<&'static Repairer>,
            Option<&'static Docker>,
        ),
    ),
    (Allow<Unpredicted>, Allow<Disabled>),
>;

/// A unit's parts as the query gives them.
type Parts<'a> = (
    (&'a StableId, &'a Owner, &'a UnitType, &'a Position),
    (bool, bool, Option<&'a Riding>),
    (
        Option<&'a ActionProgress>,
        Option<&'a Destination>,
        Option<&'a Gatherer>,
        Option<&'a Builder>,
        Option<&'a Repairer>,
        Option<&'a Docker>,
    ),
);

impl OwnUnits<'_, '_> {
    /// Each of the player's own units; none before it plays.
    pub(crate) fn iter(&self) -> impl Iterator<Item = OwnUnit> {
        self.units.iter().filter_map(|parts| self.own_unit(parts))
    }

    /// The unit of `id`, when it is one of the player's own.
    pub(crate) fn get(&self, id: StableId) -> Option<OwnUnit> {
        let parts = self.units.get(self.index.get(id)?).ok()?;
        self.own_unit(parts)
    }

    fn own_unit(&self, parts: Parts<'_>) -> Option<OwnUnit> {
        let ((&id, owner, &unit_type, position), (sold, dead, riding), activity) = parts;
        let book = self.book.as_deref()?;
        let own = Some(owner.player_slot()) == self.own.player_slot() && !sold && !dead;
        if !own {
            return None;
        }
        let (progress, destination, gatherer, builder, repairer, docker) = activity;
        // The server alone holds `AtWork`, which holds while a build or a repair order does, so
        // the client's parts give the same answer (02-engine-core.md, An idle worker is
        // production's idle).
        let parts = ActivityParts {
            progress,
            destination,
            at_work: None,
            gatherer,
            builder,
            repairer,
            docker,
        };
        let at = position.get();
        Some(OwnUnit {
            id,
            unit_type,
            tags: book.own(unit_type),
            walks: destination.is_some(),
            rides: riding.map(|riding| riding.container()),
            at: Vec2::new(at.x.float(), at.z.float()),
            idle: parts.activity() == Activity::Idle,
        })
    }

    /// The own tags of `unit_type`; none before the match's tags come.
    pub(crate) fn tags_of(&self, unit_type: UnitType) -> TagSet {
        self.book
            .as_deref()
            .map_or_else(TagSet::default, |book| book.own(unit_type))
    }
}

/// A system param holds borrows of the world, whose queries print nothing of use.
impl fmt::Debug for OwnUnits<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OwnUnits")
    }
}
