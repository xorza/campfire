use campfire_codec::Json;
use campfire_mode::MatchResult;
use campfire_values::Team;
use serde::{Deserialize, Serialize};

/// How the match ended for the client's team.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum OwnResult {
    Victory,
    Defeat,
    Draw,
}

/// The line a match writes the program that started it, as its end reaches it: how it ended for
/// the client's team, so a shell plays a campaign's next mission on its victory (campaign.md, A
/// mission's end reaches the shell).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OutcomeLine {
    outcome: OwnResult,
}

impl OwnResult {
    /// The most bytes of a match's output the shell reads, far past the one line of its outcome.
    pub(crate) const OUTPUT_LEN_MAX: u64 = 4096;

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

    /// Its line of a match's output, ended by its newline.
    pub(crate) fn line(self) -> String {
        let mut line = Json::write(&OutcomeLine { outcome: self });
        line.push('\n');
        line
    }

    /// The outcome of a match's `output`, by its last line; none of an output whose last line
    /// tells none, as a match its player left before its end writes.
    pub(crate) fn of_output(output: &[u8]) -> Option<Self> {
        let text = str::from_utf8(output).ok()?;
        let last = text.lines().rev().find(|line| !line.trim().is_empty())?;
        Json::parse::<OutcomeLine>(last)
            .ok()
            .map(|line| line.outcome)
    }
}

#[cfg(test)]
mod tests;
