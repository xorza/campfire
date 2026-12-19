use campfire_common::DeclaredName;
use campfire_values::TextId;

/// The player slots of a game, `MAX_PLAYER_SLOTS`: the starts a map may name, from
/// `Player_1_Start`, and the players of a skirmish, each its own team, as the original's default
/// skirmish holds them (09-zero-hour.md, Eight teams, one player each by default).
pub(crate) const SLOTS: u8 = 8;

/// The named sides a map holds, `MAX_PLAYER_COUNT` past the neutral one, each a player of a team
/// of its own on a map no skirmish plays (campaign.md, A side is a player of its own team).
pub(crate) const SIDES: u8 = 15;

/// The teams a mission's script gives its map's teams that regard another, or that another regards,
/// otherwise than their players do: `MD_USA03` takes 39, the most of a map of the game
/// (campaign.md, A map's team that regards apart is a team of its own).
pub(crate) const APART: u8 = 48;

/// A team of the imported mode: a player's own, from 1 to `SIDES`, the first `SLOTS` a skirmish's;
/// one of the `APART` of no player, from 1; or the neutral team every placed object of no side
/// stands on (09-zero-hour.md, Eight teams, one player each by default).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImportTeam {
    Player(u8),
    Apart(u8),
    Neutral,
}

impl ImportTeam {
    /// Every team, the players' in their slots' order, then the neutral one, then those apart.
    pub(crate) fn all() -> impl Iterator<Item = Self> {
        Self::players().chain([Self::Neutral]).chain(Self::apart())
    }

    /// The teams apart, in their order.
    pub(crate) fn apart() -> impl Iterator<Item = Self> {
        (1..=APART).map(Self::Apart)
    }

    /// The players' teams, in their order.
    pub(crate) fn players() -> impl Iterator<Item = Self> {
        (1..=SIDES).map(Self::Player)
    }

    /// The players a skirmish's host may put on it, as a lobby's team holds them: up to every
    /// player of a skirmish on a skirmish's, one side's on a side's alone, and none on another.
    pub(crate) fn most(self) -> u32 {
        match self {
            Self::Player(slot) if slot <= SLOTS => u32::from(SLOTS),
            Self::Player(_) => 1,
            Self::Apart(_) | Self::Neutral => 0,
        }
    }

    /// The player slots a skirmish of it opens by default: one on each of a skirmish's teams.
    pub(crate) const fn player_slots(self) -> u32 {
        match self {
            Self::Player(slot) if slot <= SLOTS => 1,
            Self::Player(_) | Self::Apart(_) | Self::Neutral => 0,
        }
    }

    /// Its name in the mode: `player_<slot>`, `apart_<place>` or `neutral`.
    pub(crate) fn name(self) -> DeclaredName {
        let name = match self {
            Self::Player(slot) => format!("player_{slot}"),
            Self::Apart(place) => format!("apart_{place}"),
            Self::Neutral => String::from("neutral"),
        };
        DeclaredName::new(&name).expect("a team's name is a declared name")
    }

    /// The id of the text of its name: `team-player-<slot>`, `team-apart-<place>` or
    /// `team-neutral`.
    pub(crate) fn text_id(self) -> TextId {
        let id = match self {
            Self::Player(slot) => format!("team-player-{slot}"),
            Self::Apart(place) => format!("team-apart-{place}"),
            Self::Neutral => String::from("team-neutral"),
        };
        TextId::new(&id).expect("a team's text id is a message id")
    }

    /// The text of its name, as the mode's language file writes it.
    pub(crate) fn text(self) -> String {
        match self {
            Self::Player(slot) => format!("Player {slot}"),
            Self::Apart(place) => format!("Apart {place}"),
            Self::Neutral => String::from("Neutral"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_team_has_its_name_and_its_text_those_apart_last() {
        let names: Vec<String> = ImportTeam::all()
            .map(|team| team.name().to_string())
            .collect();
        // 15 sides' teams, the neutral one and 48 apart.
        assert_eq!(names.len(), 15 + 1 + 48);
        assert_eq!(
            [0, 7, 8, 14, 15, 16, 63].map(|at: usize| names[at].as_str()),
            [
                "player_1",
                "player_8",
                "player_9",
                "player_15",
                "neutral",
                "apart_1",
                "apart_48"
            ]
        );
        // A skirmish's eight teams open a player slot each and hold its eight players; a side's
        // team past them opens none and holds its one; one apart and the neutral one hold none.
        let teams = [
            ImportTeam::Player(1),
            ImportTeam::Player(8),
            ImportTeam::Player(9),
            ImportTeam::Apart(1),
            ImportTeam::Neutral,
        ];
        let counts = teams.map(|team| [team.player_slots(), team.most()]);
        assert_eq!(counts, [[1, 8], [1, 8], [0, 1], [0, 0], [0, 0]]);
        let texts = [
            ImportTeam::Player(3),
            ImportTeam::Apart(3),
            ImportTeam::Neutral,
        ];
        assert_eq!(
            texts.map(|team| format!("{} {}", team.text_id().as_str(), team.text())),
            [
                "team-player-3 Player 3",
                "team-apart-3 Apart 3",
                "team-neutral Neutral"
            ]
        );
    }
}
