use campfire_common::EnumAll;
use campfire_net_payload::AppCode;
use serde::{Deserialize, Serialize};

use campfire_host::Dismissed;

/// Why Campfire ends a link, which the stack carries as an `AppCode` and the peer reads back
/// (08-sessions.md, A link's end is a type).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, EnumAll)]
#[repr(u32)]
pub enum CloseCode {
    /// The player left the match.
    Left = AppCode::FIRST,
    /// A newer login of the player took the player slot.
    Superseded,
    /// The server refused the player's input message.
    InputRefused,
    /// The server's copy of the player's chain is not the client's.
    ChainRewritten,
    /// The session's terms do not fit the client, which cannot play it.
    SessionRefused,
    /// The client sent no answer to the server's offer within its window.
    Unanswered,
    /// The server refused the client's join, which its log names.
    JoinRefused,
    /// The server's match start names a player slot or a team the session does not hold.
    StartUnfit,
    /// The server's copy of the player's chain ends before the window the client keeps.
    ChainForgotten,
}

impl CloseCode {
    pub const fn app(self) -> AppCode {
        AppCode::new(self as u32)
    }

    /// The code a peer closed with, when it names one of Campfire's.
    pub fn of(code: AppCode) -> Option<Self> {
        Self::ALL.into_iter().find(|close| close.app() == code)
    }
}

/// The code a dismissed link closes with.
impl From<Dismissed> for CloseCode {
    fn from(dismissed: Dismissed) -> Self {
        match dismissed {
            Dismissed::Superseded => Self::Superseded,
            Dismissed::JoinRefused => Self::JoinRefused,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_code_reads_back_as_itself_and_no_other_number_reads() {
        for close in CloseCode::ALL {
            assert_eq!(CloseCode::of(close.app()), Some(close));
        }
        // Nine codes from 16: 16 to 24.
        let numbers: Vec<u64> = CloseCode::ALL.map(|close| close.app().get()).to_vec();
        assert_eq!(numbers, [16, 17, 18, 19, 20, 21, 22, 23, 24]);
        assert_eq!(CloseCode::of(AppCode::new(25)), None);
        assert_eq!(CloseCode::of(AppCode::ENDED), None);
    }
}
