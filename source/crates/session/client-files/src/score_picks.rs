use std::collections::{BTreeMap, BTreeSet};

use campfire_common::DeclaredName;
use campfire_values::{Relation, TextId};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::error::EndFileError;
use crate::panel_icon::PanelIcon;

/// What the score screen shows of each player's pick of the choice `choice`: the icon of each
/// value, which a row's icon window shows of its player's, as Zero Hour's shows each player's
/// faction; and, if it gives them, the sides a map's own players are summed by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScorePicks {
    pub choice: DeclaredName,
    pub icons: BTreeMap<DeclaredName, PanelIcon>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sides: Option<ScoreSides>,
}

/// The rows of a map that declares its players: the client's own player's, named `player`, then
/// one of each group a player is of, its counts their sums, in the groups' order
/// (04-capabilities/games.md, A map's players are summed by side).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScoreSides {
    player: TextId,
    groups: Vec<SideGroup>,
}

/// The players a row sums: those the client's own player's team regards as `relation`, of one of
/// `picks`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SideGroup {
    pub name: TextId,
    pub relation: Relation,
    pub picks: BTreeSet<DeclaredName>,
}

impl ScoreSides {
    /// The own player's row named `player`, then `groups`; an error for a pick two groups of one
    /// relation take, whose player two rows would count.
    pub fn new(player: TextId, groups: Vec<SideGroup>) -> Result<Self, EndFileError> {
        for (at, group) in groups.iter().enumerate() {
            let before = (groups[..at].iter()).filter(|before| before.relation == group.relation);
            for before in before {
                if let Some(pick) = before.picks.intersection(&group.picks).next() {
                    return Err(EndFileError::PickTwice(pick.clone()));
                }
            }
        }
        Ok(Self { player, groups })
    }

    pub const fn player(&self) -> &TextId {
        &self.player
    }

    pub fn groups(&self) -> &[SideGroup] {
        &self.groups
    }
}

/// A package's file is untrusted, so sides `new` refuses fail to read.
impl<'de> Deserialize<'de> for ScoreSides {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            player: TextId,
            groups: Vec<SideGroup>,
        }
        let Fields { player, groups } = Fields::deserialize(deserializer)?;
        Self::new(player, groups).map_err(D::Error::custom)
    }
}

#[cfg(test)]
pub(crate) mod samples {
    use campfire_values::PackagePath;

    use super::*;
    use crate::pixel_rect::PixelRect;

    pub(super) fn group(relation: Relation, picks: &[&str]) -> SideGroup {
        SideGroup {
            name: TextId::new("allies").unwrap(),
            relation,
            picks: picks.iter().map(|pick| name(pick)).collect(),
        }
    }

    pub(super) fn name(text: &str) -> DeclaredName {
        DeclaredName::new(text).unwrap()
    }

    /// Picks of `faction`: an icon of America's, and a group of its friendly sides.
    pub(crate) fn picks() -> ScorePicks {
        let icon = PanelIcon {
            texture: PackagePath::parse("client/textures/sides.ktx2").unwrap(),
            rect: PixelRect::new(0, 0, 32, 32).unwrap(),
        };
        let player = TextId::new("player").unwrap();
        let groups = vec![group(Relation::Friendly, &["america"])];
        ScorePicks {
            choice: name("faction"),
            icons: [(name("america"), icon)].into(),
            sides: Some(ScoreSides::new(player, groups).unwrap()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::samples::{group, name};
    use super::*;

    #[test]
    fn a_player_is_of_one_group_at_most() {
        let sides = |groups| ScoreSides::new(TextId::new("player").unwrap(), groups);
        let friends = group(Relation::Friendly, &["america", "gla"]);
        let foes = group(Relation::Hostile, &["america", "gla"]);
        // A pick of two relations is two groups of players; of one relation, two rows of one.
        assert_eq!(
            sides(vec![friends.clone(), foes.clone()]).unwrap().groups(),
            [friends.clone(), foes.clone()]
        );
        assert_eq!(
            sides(vec![
                friends,
                foes,
                group(Relation::Hostile, &["china", "gla"])
            ]),
            Err(EndFileError::PickTwice(name("gla")))
        );
    }
}
