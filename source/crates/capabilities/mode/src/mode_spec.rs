use std::collections::BTreeSet;
use std::sync::Arc;

use campfire_actions::ActionSlots;
use campfire_common::PlayerSlot;
use campfire_declarations::{ById, ByIdBuilder};
use campfire_names::Teams;
use campfire_navigation::Walker;
use campfire_production::TypeLimits;
use campfire_sim::StableId;
use campfire_units::{BodyForm, ScriptBook};
use campfire_values::{Names, Relations, Team, UnitType};

use crate::choice_specs::ChoiceSpecs;
use crate::map_player::MapPlayer;
use crate::mode_schema::ModeSchema;
use crate::mode_setup::ModeSetup;
use crate::mode_units::ModeUnits;
use crate::placed_unit::PlacedUnit;
use crate::roster::Roster;
use crate::tally_id::TallyId;
use crate::team_manifest::TeamManifest;

/// The mode's package data as a match runs it, names resolved: package data, not state. A restore
/// loads it from the packages, as a new match does.
#[derive(Debug)]
pub struct ModeSpec {
    pub(crate) schema: ModeSchema,
    pub(crate) roster: Roster,
    pub(crate) teams: Arc<Teams>,
    pub(crate) choices: ChoiceSpecs,
    /// The ranks of every loadout entry.
    pub(crate) loadout_ranks: u8,
    /// The unit types the mode spawns for a script's spawn.
    spawned: ById<UnitType, ()>,
    /// The bodies of the unit types, which a box's spawn tests its room by.
    bodies: ById<UnitType, BodyForm>,
    /// The kind of walker of each unit type that walks: one that does not stands, and blocks the
    /// pathing grid's cells as it spawns.
    walkers: ById<UnitType, Walker>,
    /// The slots each unit type spawns with, which a grant to a new unit counts from.
    slots: ById<UnitType, ActionSlots>,
    /// The units the map places from the start.
    pub(crate) placed: Vec<PlacedUnit>,
    /// The first of the ids the load set aside for `placed`, in their order.
    pub(crate) first: StableId,
    /// Whether the mode gives a `[bounty]`, whose share each player holds.
    pub(crate) bounty: bool,
    /// The tallies of gains, which no script pauses.
    pub(crate) gains: BTreeSet<TallyId>,
    /// How the teams regard each other as the match starts, and which friendly pairs share
    /// vision.
    pub relations: Relations,
    /// The most units of each key of the limits a player holds, of the session's picks.
    pub(crate) limits: TypeLimits,
}

/// What the mode's map gives its book: the teams' names, the units it places, how the teams
/// regard each other as the match starts, and the players it declares.
#[derive(Debug)]
pub struct MapStart {
    pub(crate) teams: Arc<Names<Team>>,
    pub(crate) placed: Vec<PlacedUnit>,
    /// The first of the ids the load set aside for `placed`, in their order.
    pub(crate) first: StableId,
    pub relations: Relations,
    pub(crate) players: Vec<MapPlayer>,
}

/// What the mode's book takes of the load beside its setup: what its map gives, the ranks of
/// every loadout entry, the scripts whose hooks its script defines, and the books of its types'
/// bodies and slots, which it shares.
#[derive(Debug)]
pub struct SpecLoad<'a> {
    pub start: MapStart,
    pub units: ModeUnits,
    pub loadout_ranks: u8,
    pub scripts: &'a ScriptBook,
    pub bodies: &'a ById<UnitType, BodyForm>,
    /// Each unit type's kind of walker, none in a match with no navigation.
    pub walkers: Option<&'a ById<UnitType, Walker>>,
    pub slots: &'a ById<UnitType, ActionSlots>,
    /// Whether the mode gives a `[bounty]`, whose share each player holds.
    pub bounty: bool,
    /// The tallies of gains, which no script pauses.
    pub gains: BTreeSet<TallyId>,
    /// The most units of each key of the limits a player holds, of the session's picks.
    pub limits: TypeLimits,
}

impl ModeSpec {
    /// The team of player `player_slot`; `None` for a player slot the session does not have.
    pub fn team_of(&self, player_slot: PlayerSlot) -> Option<Team> {
        self.teams.of(player_slot)
    }

    /// The book of `setup`, each player on the team its picks place it on, with what `load` gives.
    pub fn new(setup: ModeSetup<'_>, load: SpecLoad<'_>) -> Self {
        let SpecLoad {
            start,
            units,
            loadout_ranks,
            scripts,
            bodies,
            walkers,
            slots,
            bounty,
            gains,
            limits,
        } = load;
        let MapStart {
            teams,
            placed,
            first,
            relations,
            players,
        } = start;
        let player_slots = (setup.picks.teams.teams(setup.teams))
            .expect("the session checked its team picks against the teams");
        assert_eq!(
            player_slots.len(),
            usize::try_from(setup.players).expect("players fit usize"),
            "a team pick of each player slot"
        );
        if !players.is_empty() {
            let on = players.iter().map(|player| player.team);
            assert!(
                on.eq(player_slots.iter().copied()),
                "the session checked its players against the map's"
            );
        }
        let teams = Teams::new(
            teams,
            setup.teams.iter().map(TeamManifest::most),
            player_slots,
        );
        let mut spawned = ByIdBuilder::default();
        for &unit_type in &units.unit_types {
            spawned.set(unit_type, ());
        }
        Self {
            schema: ModeSchema::new(&setup.scripts, scripts, setup.data),
            roster: Roster::new(units.avatars, &units.loadout),
            teams: Arc::new(teams),
            choices: ChoiceSpecs::new(&setup.data.choices),
            loadout_ranks,
            spawned: spawned.build(),
            bodies: bodies.clone(),
            walkers: walkers.cloned().unwrap_or_default(),
            slots: slots.clone(),
            placed,
            first,
            bounty,
            gains,
            relations,
            limits,
        }
    }

    /// How many slots a unit of `unit_type` spawns with.
    pub(crate) fn spawn_slots(&self, unit_type: UnitType) -> usize {
        self.slots.get(unit_type).map_or(0, ActionSlots::len)
    }

    /// The body of a unit of `unit_type`, when it has one.
    pub(crate) fn body(&self, unit_type: UnitType) -> Option<BodyForm> {
        self.bodies.get(unit_type).copied()
    }

    /// Whether a unit of `unit_type` walks.
    pub(crate) fn walks(&self, unit_type: UnitType) -> bool {
        self.walkers.get(unit_type).is_some()
    }

    /// The kind of walker of a unit of `unit_type`, when it walks.
    pub(crate) fn walker(&self, unit_type: UnitType) -> Option<Walker> {
        self.walkers.get(unit_type).copied()
    }

    /// Whether the mode spawns units of `unit_type`: a projectile or an area type it does not, as
    /// only actions deliver its units.
    pub(crate) fn spawns(&self, unit_type: UnitType) -> bool {
        self.spawned.get(unit_type).is_some()
    }
}
