use campfire_mode::MatchResult;
use campfire_values::Team;

/// How the match ended for the client's team.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OwnResult {
    Victory,
    Defeat,
    Draw,
}

impl OwnResult {
    /// How `result` stands for the team `own`; `None` for a match someone won when the team is
    /// not known.
    pub(crate) fn of(result: MatchResult, own: Option<Team>) -> Option<Self> {
        match (result, own) {
            (MatchResult::Draw, _) => Some(Self::Draw),
            (MatchResult::Won(winner), Some(own)) if winner == own => Some(Self::Victory),
            (MatchResult::Won(_), Some(_)) => Some(Self::Defeat),
            (MatchResult::Won(_), None) => None,
        }
    }
}

#[cfg(test)]
mod tests;
