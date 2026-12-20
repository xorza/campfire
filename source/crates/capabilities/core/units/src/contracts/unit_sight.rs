use std::fmt::Debug;

use bevy_ecs::query::{QueryItem, ReadOnlyQueryData};
use campfire_declarations::{ClientForm, RoleForm, ServerForm};
use campfire_values::Team;

use crate::contracts::seen_by::SeenBy;

/// How a form of a system tells whether a team sees a unit: by the server's vision, `SeenBy`, or,
/// on a predicting client, by what the client holds, as the server sends it each unit its team
/// sees and no other (10-replication-audiences.md, Prediction reads only what its client holds).
pub trait UnitSight: RoleForm {
    /// What a query reads of a unit to tell.
    type Seen: ReadOnlyQueryData + Debug + 'static;

    /// Whether `team` sees the unit of `seen`; `None` when no vision stage has spoken of it, which
    /// the caller decides.
    fn sees(seen: QueryItem<'_, '_, Self::Seen>, team: Team) -> Option<bool>;
}

/// The server's sight: the teams the last Vision stage found see a unit.
impl UnitSight for ServerForm {
    type Seen = Option<&'static SeenBy>;

    fn sees(seen: Option<&SeenBy>, team: Team) -> Option<bool> {
        let teams = seen.and_then(|seen| seen.get())?;
        Some(teams.contains(team))
    }
}

/// A predicting client's sight: its team sees each unit it holds, and `SeenBy` stays the
/// server's.
impl UnitSight for ClientForm {
    type Seen = ();

    fn sees((): (), _: Team) -> Option<bool> {
        Some(true)
    }
}
