use std::sync::Arc;

use bevy_ecs::resource::Resource;
use campfire_common::PlayerSlot;
use campfire_values::{
    Allegiance, DamageKind, NameId, NameKey, NameTable, Names, ResourceId, Scalar, Tag, Team,
    UnitType,
};

use crate::kind_names::{KindNames, KindTexts};
use crate::tag_names::TagNames;
use crate::teams::Teams;

/// The names of the match: its packages' names, one table for each kind of id its modules
/// declare, found by the id's type, the tags and each unit type's params, which the build makes
/// once from the declarations alone; and the session's teams and their players, which the mode's
/// load adds. What a check of the match reads as a plain resource, and what the script view
/// derives the names its scripts read from. An immutable resource, whose parts each copy shares
/// (02-engine-core.md, One declaration feeds the load and the match).
#[derive(Resource, Debug, Default, Clone)]
#[component(immutable)]
pub struct MatchNames {
    package: Arc<PackageNames>,
    /// The match's teams; none before a mode sets them, when any team and any player is.
    teams: Option<Arc<Teams>>,
}

/// The names of the match's packages.
#[derive(Debug, Default)]
struct PackageNames {
    tables: KindNames,
    tags: TagNames,
    /// Each unit type's params, one run per type, in the order of the types.
    params: Arc<NameTable<Scalar>>,
}

impl MatchNames {
    /// The names the build made: `tables`, a table for each kind of id its modules declare, the
    /// tags `tags`, whose table is among them, and each unit type's params `params`.
    pub fn new(tables: KindNames, tags: TagNames, params: Arc<NameTable<Scalar>>) -> Self {
        let held = tables.table::<Tag>();
        assert!(
            held.is_some_and(|held| Arc::ptr_eq(held, tags.names())),
            "the tags' names are the declared table of tags"
        );
        Self {
            package: Arc::new(PackageNames {
                tables,
                tags,
                params,
            }),
            teams: None,
        }
    }

    /// These names with the session's `teams`, as the mode's load gives them, once: their names
    /// are the declared table of teams.
    #[must_use]
    pub fn with_teams(&self, teams: Arc<Teams>) -> Self {
        assert!(self.teams.is_none(), "a match's teams are set once");
        let held = self.package.tables.table::<Team>();
        assert!(
            held.is_some_and(|held| Arc::ptr_eq(held, teams.names())),
            "the teams' names are the declared table of teams"
        );
        Self {
            package: Arc::clone(&self.package),
            teams: Some(teams),
        }
    }

    /// Whether `self` and `other` are the same names, of one build with the same teams, as a
    /// reader that derives its own from them knows it need not again.
    pub fn same(&self, other: &Self) -> bool {
        let teams = match (&self.teams, &other.teams) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, Some(_)) | (Some(_), None) => false,
        };
        Arc::ptr_eq(&self.package, &other.package) && teams
    }

    /// The names of the ids of type `I`; none for a kind no module declares.
    pub fn table<I: NameId + 'static>(&self) -> Option<&Names<I>> {
        self.package.tables.table::<I>().map(|names| &**names)
    }

    /// The tables of the names of each kind of id.
    pub fn tables(&self) -> &KindNames {
        &self.package.tables
    }

    /// Each table's names, by the type of its ids, in the order the modules declare them, as the
    /// script view makes its strings of them.
    pub fn texts(&self) -> impl Iterator<Item = KindTexts<'_>> {
        self.package.tables.texts()
    }

    /// The id of type `I` named `key`.
    pub fn named<I: NameId + 'static>(&self, key: impl NameKey<I::Scope>) -> Option<I> {
        self.table::<I>()?.named(key)
    }

    /// How many ids of type `I` the match names; none for a kind no module declares.
    pub fn count<I: NameId + 'static>(&self) -> usize {
        self.table::<I>().map_or(0, Names::len)
    }

    /// The match's tags.
    pub fn tags(&self) -> &TagNames {
        &self.package.tags
    }

    /// The param `name` of `unit_type`, if its type declares one.
    pub fn param_named(&self, unit_type: UnitType, name: &str) -> Option<Scalar> {
        let params = &self.package.params;
        let run = unit_type.index();
        let at = params.named(run, name)?;
        Some(params.values(run)[at])
    }

    /// The match's teams; none before a mode sets them.
    pub fn teams(&self) -> Option<&Teams> {
        self.teams.as_deref()
    }

    /// Whether `kind` is one of the mode's damage kinds; any is, before a mode names them.
    pub fn has_damage_kind(&self, kind: DamageKind) -> bool {
        let kinds = self.table::<DamageKind>();
        kinds.is_none_or(|kinds| kinds.is_empty() || kinds.has(kind))
    }

    /// Whether `team` is one of the mode's teams; any team is before a mode sets them, as every
    /// mode has one at the least.
    pub fn has_team(&self, team: Team) -> bool {
        self.teams()
            .is_none_or(|teams| team.index() < teams.count())
    }

    /// Whether `player_slot` is a player of the session; any slot is before a mode sets the teams.
    pub fn has_player(&self, player_slot: PlayerSlot) -> bool {
        self.teams()
            .is_none_or(|teams| teams.of(player_slot).is_some())
    }

    /// Whether `player_slot` is a player of `team`; any slot is of any team before a mode sets the
    /// teams.
    pub fn plays_for(&self, player_slot: PlayerSlot, team: Team) -> bool {
        self.teams()
            .is_none_or(|teams| teams.of(player_slot) == Some(team))
    }

    /// Whether a unit of `player_slot` may stand on `team`, as `Teams::fields` says; any may before
    /// a mode sets the teams.
    pub fn fields(&self, player_slot: PlayerSlot, team: Team) -> bool {
        self.teams()
            .is_none_or(|teams| teams.fields(player_slot, team))
    }

    /// Whether `allegiance` is one of the match's: a team of the mode's, and an owner whose units
    /// may stand on it.
    pub fn has_allegiance(&self, allegiance: Allegiance) -> bool {
        self.has_team(allegiance.team)
            && allegiance
                .owner
                .is_none_or(|player_slot| self.fields(player_slot, allegiance.team))
    }

    /// Whether a player's `resources` amounts make one of each resource the mode declares; any do
    /// before a mode sets the teams.
    pub fn fits_resources(&self, resources: usize) -> bool {
        self.teams.is_none() || resources == self.count::<ResourceId>()
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::sync::Arc;

    use bevy_ecs::world::World;
    use campfire_values::{
        FilterData, MatchScope, NameId, NameTable, Named, Names, Scalar, UnknownName,
    };

    use crate::filter::Filter;
    use crate::match_names::{MatchNames, PackageNames};
    use crate::tag_names::TagNames;
    use crate::teams::Teams;

    /// A copy of the names, which a test's change makes before it changes its own.
    impl Clone for PackageNames {
        fn clone(&self) -> Self {
            Self {
                tables: self.tables.clone(),
                tags: self.tags.clone(),
                params: Arc::clone(&self.params),
            }
        }
    }

    impl MatchNames {
        /// Changes the names `world` holds by `change`, which reads the rest of `world`: a test's
        /// change of the names of a book it changed, made on a copy put in their place, as the
        /// names are immutable.
        pub fn amend(world: &mut World, change: impl FnOnce(&World, &mut Self)) {
            let mut names = world.resource::<Self>().clone();
            change(world, &mut names);
            world.insert_resource(names);
        }

        /// Puts in the names of the ids of type `I`, in place of those it held, as a test that
        /// gives its match names of its own does.
        pub fn set_table<I: NameId + Named + 'static>(&mut self, names: Arc<Names<I>>)
        where
            Names<I>: Send + Sync,
            I::Scope: MatchScope,
        {
            Arc::make_mut(&mut self.package).tables.set(names);
        }

        /// Puts in the tags `tags` and their table, as a test that gives its match tags of its
        /// own does.
        pub fn set_tags(&mut self, tags: TagNames) {
            let package = Arc::make_mut(&mut self.package);
            package.tables.set(Arc::clone(tags.names()));
            package.tags = tags;
        }

        /// Puts in each unit type's params, as a test that gives its match types of its own does.
        pub fn set_params(&mut self, params: Arc<NameTable<Scalar>>) {
            Arc::make_mut(&mut self.package).params = params;
        }

        /// Puts in the teams `teams` and their table, as a test that seats players of its own
        /// does.
        pub fn set_teams(&mut self, teams: Arc<Teams>) {
            self.set_table(Arc::clone(teams.names()));
            self.teams = Some(teams);
        }

        /// The run-time form of `filter`, its tag among those of the match's unit types.
        pub fn resolve_filter(&self, filter: &FilterData) -> Result<Filter, UnknownName> {
            Filter::resolve(filter, self.tags())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{self, AssertUnwindSafe};

    use super::*;

    /// The names of a build that declares no tag and the teams `teams`.
    fn built(teams: &Arc<Names<Team>>) -> MatchNames {
        let tags = TagNames::new(&[]);
        let mut tables = KindNames::default();
        tables.set(Arc::clone(tags.names()));
        tables.set(Arc::clone(teams));
        MatchNames::new(tables, tags, Arc::default())
    }

    /// The message of the panic `run` raises.
    fn panic_of(run: impl FnOnce() -> MatchNames) -> &'static str {
        let caught = panic::catch_unwind(AssertUnwindSafe(run)).unwrap_err();
        caught.downcast_ref::<&str>().copied().unwrap()
    }

    #[test]
    fn the_teams_join_the_build_once_and_only_of_its_declared_table() {
        let declared = Arc::new(Names::<Team>::unique(["north", "south"]));
        let names = built(&declared);
        let teams = Arc::new(Teams::new(
            Arc::clone(&declared),
            [1, 1],
            vec![Team::new(0), Team::new(1)],
        ));
        let seated = names.with_teams(Arc::clone(&teams));
        // The seated names share the build's tables and are other names than the build's, which
        // a copy of them is not; of the 2 teams, team 1 is one and team 2 is not.
        assert!(Arc::ptr_eq(&seated.package, &names.package));
        assert!(!seated.same(&names));
        assert!(seated.same(&seated.clone()));
        assert!(names.has_team(Team::new(2)));
        assert!(seated.has_team(Team::new(1)));
        assert!(!seated.has_team(Team::new(2)));
        // A table of the same names that another build made, and a second set, each panic.
        let other = Arc::new(Names::<Team>::unique(["north", "south"]));
        let foreign = Arc::new(Teams::new(other, [1, 1], vec![Team::new(0), Team::new(1)]));
        assert_eq!(
            panic_of(|| names.with_teams(foreign)),
            "the teams' names are the declared table of teams"
        );
        assert_eq!(
            panic_of(|| seated.with_teams(teams)),
            "a match's teams are set once"
        );
    }
}
