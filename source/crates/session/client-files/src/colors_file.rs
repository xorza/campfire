use std::collections::BTreeMap;

use campfire_common::DeclaredName;
use campfire_values::{PackagePath, Team};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::client_file::{ClientFile, ClientFormat};
use crate::client_path;
use crate::error::ColorsFileError;

/// A mode's `client/colors.toml`: the color of each team, in sRGB of 8 bits a channel, by the
/// team's index, a team past the list taking the list's colors again from its first; and, in a
/// mode whose players pick their own, the color of each value of that choice; a mode of no file
/// takes the engine's teams' (02-engine-core.md, Match colors in the one material).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ColorsFile {
    teams: Vec<[u8; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    players: Option<PlayerColors>,
}

/// The colors the players pick: the choice of the mode's, and the color of each of its values. A
/// player that holds none of them wears its team's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerColors {
    pub choice: DeclaredName,
    pub values: BTreeMap<DeclaredName, [u8; 3]>,
}

impl ColorsFile {
    /// The most teams' colors a file gives.
    pub const MOST: usize = 256;

    /// Where a mode's package holds it.
    pub fn path() -> PackagePath {
        client_path::parse("client/colors.toml")
    }

    /// The teams' colors `teams` and the players' `players`; an error for no team's color, or for
    /// more than `MOST`.
    pub fn new(
        teams: Vec<[u8; 3]>,
        players: Option<PlayerColors>,
    ) -> Result<Self, ColorsFileError> {
        if teams.is_empty() {
            return Err(ColorsFileError::None);
        }
        if teams.len() > Self::MOST {
            return Err(ColorsFileError::TooMany(teams.len()));
        }
        Ok(Self { teams, players })
    }

    /// The teams' colors, from the first team's.
    pub fn teams(&self) -> &[[u8; 3]] {
        &self.teams
    }

    /// The place in the list of the color of `team`.
    pub fn place(&self, team: Team) -> usize {
        usize::from(team.get()) % self.teams.len()
    }

    /// The colors the players pick, none in a mode whose players wear their team's.
    pub const fn players(&self) -> Option<&PlayerColors> {
        self.players.as_ref()
    }
}

/// The engine's colors: blue, red and gray.
impl Default for ColorsFile {
    fn default() -> Self {
        Self {
            teams: vec![[64, 115, 242], [230, 64, 51], [153, 153, 153]],
            players: None,
        }
    }
}

/// A package's file is untrusted, so a list `new` refuses fails to read.
impl<'de> Deserialize<'de> for ColorsFile {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            teams: Vec<[u8; 3]>,
            players: Option<PlayerColors>,
        }
        let Fields { teams, players } = Fields::deserialize(deserializer)?;
        Self::new(teams, players).map_err(D::Error::custom)
    }
}

impl ClientFile for ColorsFile {
    const FORMAT: ClientFormat = ClientFormat::Toml;
}

#[cfg(test)]
mod tests {
    use campfire_codec::Toml;

    use super::*;

    #[test]
    fn a_team_takes_its_color_by_its_index_and_past_the_list_again_from_its_first() {
        let colors: ColorsFile = Toml::parse("teams = [[255, 198, 0], [221, 0, 0]]").unwrap();
        assert_eq!(colors.teams(), [[255, 198, 0], [221, 0, 0]]);
        assert_eq!(colors.players(), None);
        let places = [0, 1, 2, 5].map(|team| colors.place(Team::new(team)));
        assert_eq!(places, [0, 1, 0, 1]);
        // The players' own, by the value of the choice they pick.
        let name = |text: &str| DeclaredName::new(text).unwrap();
        let players = PlayerColors {
            choice: name("color"),
            values: BTreeMap::from([(name("gold"), [221, 226, 13])]),
        };
        let picked = ColorsFile::new(vec![[255, 198, 0]], Some(players)).unwrap();
        let text =
            "teams = [[255, 198, 0]]\n[players]\nchoice = \"color\"\nvalues.gold = [221, 226, 13]";
        assert_eq!(Toml::parse::<ColorsFile>(text).unwrap(), picked);
        for file in [colors, picked] {
            assert_eq!(
                Toml::parse::<ColorsFile>(&Toml::write(&file)).unwrap(),
                file
            );
        }
        // No team's color, more than 256, or a channel past 255, fails to read.
        let refusal = |text: &str| {
            let refused = Toml::parse::<ColorsFile>(text).unwrap_err();
            refused.message().to_owned()
        };
        assert_eq!(refusal("teams = []"), "it gives no team's color");
        let many = format!("teams = [{}]", vec!["[1, 2, 3]"; 257].join(", "));
        assert_eq!(refusal(&many), "it gives 257 teams' colors, more than 256");
        assert_eq!(
            ColorsFile::new(Vec::new(), None),
            Err(ColorsFileError::None)
        );
        assert_eq!(
            ColorsFile::new(vec![[1, 2, 3]; 257], None),
            Err(ColorsFileError::TooMany(257))
        );
        assert_eq!(
            refusal("teams = [[256, 0, 0]]"),
            "invalid value: integer `256`, expected u8"
        );
        assert_eq!(ColorsFile::default().teams().len(), 3);
    }
}
