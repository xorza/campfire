use serde::{Deserialize, Serialize};

/// A client's word that it leaves the session: the server logs a player's leave at once, with no
/// grace period, and ends the link of any other, as a spectator's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaveMatch;
