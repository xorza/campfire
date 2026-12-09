use bevy_ecs::entity::Entity;
use bevy_ecs::system::{Commands, Query};
use campfire_host::JoinError;
use campfire_host::WatchTeams;
use campfire_net_messages::MessageReceiver;
use campfire_values::TeamSet;
use campfire_visibility::{SpectatorFog, Visibility};

use crate::sim_server::seat::{LobbySeat, Seat};
use crate::sim_server::viewer::Watching;

/// The links that watch the session with no player slot (10-replication-audiences.md, The host
/// admits spectators, and their fog is a setting): each joins by a signed answer, as a player does,
/// takes a place while the session admits one more, and watches as its view says. The log holds
/// nothing of them.
#[derive(Debug)]
pub(crate) struct Spectators;

impl Spectators {
    /// What a spectator watches that joins a session of `visibility` with `watching` spectators
    /// in it, and chose `teams`: every unit, or the views of the teams it chose together, which it
    /// may change, every team's for no team; an error when every place the session admits is
    /// taken.
    pub(crate) fn place(
        visibility: &Visibility,
        watching: usize,
        teams: TeamSet,
    ) -> Result<Watching, JoinError> {
        let watching = u32::try_from(watching).unwrap_or(u32::MAX);
        if watching >= visibility.max_spectators() {
            return Err(JoinError::NoSpectatorPlace);
        }
        Ok(match visibility.spectators() {
            SpectatorFog::All => Watching::Everything,
            SpectatorFog::Teams if teams == TeamSet::NONE => Watching::Teams(TeamSet::ALL),
            SpectatorFog::Teams => Watching::Teams(teams),
        })
    }

    /// How many links of `seats` watch, in the lobby or the match.
    pub(crate) fn count<'s>(seats: impl IntoIterator<Item = &'s Seat>) -> usize {
        seats
            .into_iter()
            .filter(|seat| seat.watching().is_some())
            .count()
    }

    /// Takes each spectator's choice of teams: one that watches teams' views watches those it
    /// names, at least one; one that sees every unit keeps it.
    pub(crate) fn choose_teams(
        mut links: Query<'_, '_, (Entity, &Seat, &mut MessageReceiver<WatchTeams>)>,
        mut commands: Commands<'_, '_>,
    ) {
        for (link, seat, mut receiver) in &mut links {
            let Some(WatchTeams(teams)) = receiver.receive().last() else {
                continue;
            };
            if teams == TeamSet::NONE {
                continue;
            }
            let chosen = Watching::Teams(teams);
            let seat = match seat {
                Seat::Lobby(LobbySeat::Spectator(Watching::Teams(_))) => {
                    Seat::Lobby(LobbySeat::Spectator(chosen))
                }
                Seat::Spectator(Watching::Teams(_)) => Seat::Spectator(chosen),
                _ => continue,
            };
            commands.entity(link).queue(seat);
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_values::Team;
    use campfire_visibility::{HostVisibility, ModeVisibility};

    use super::*;

    fn visibility(fog: &str, max_spectators: u32) -> Visibility {
        let host = HostVisibility {
            settings: vec![format!("spectators={fog}").parse().unwrap()],
            max_spectators: Some(max_spectators),
        };
        ModeVisibility::default().session(&host).unwrap()
    }

    #[test]
    fn a_spectator_takes_a_place_while_the_session_admits_one_and_watches_as_its_fog_says() {
        // Two places: the first two spectators watch, the third finds none; none in a session
        // that admits none. Where every unit shows, the teams a spectator chose change nothing.
        let all = visibility("all", 2);
        let west = TeamSet::from([Team::new(0)]);
        let everything = Ok(Watching::Everything);
        assert_eq!(Spectators::place(&all, 0, TeamSet::ALL), everything);
        assert_eq!(Spectators::place(&all, 1, west), everything);
        assert_eq!(
            Spectators::place(&all, 2, TeamSet::ALL),
            Err(JoinError::NoSpectatorPlace)
        );
        assert_eq!(
            Spectators::place(&Visibility::DEFAULT, 0, TeamSet::ALL),
            Err(JoinError::NoSpectatorPlace)
        );
        // The teams' views: those it chose together, every team's for none.
        let teams = visibility("teams", 1);
        let watching = |teams| Ok(Watching::Teams(teams));
        assert_eq!(Spectators::place(&teams, 0, west), watching(west));
        assert_eq!(
            Spectators::place(&teams, 0, TeamSet::ALL),
            watching(TeamSet::ALL)
        );
        assert_eq!(
            Spectators::place(&teams, 0, TeamSet::NONE),
            watching(TeamSet::ALL)
        );
    }
}
