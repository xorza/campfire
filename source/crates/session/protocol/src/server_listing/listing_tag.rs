/// A tag of a server's listing that carries one of its fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListingTag {
    /// NIP-01's `d`, which makes the listing addressable: its session's id.
    Session,
    /// The mode's fingerprint, under a letter a relay indexes.
    Mode,
    /// NIP-40's tag, in Unix seconds.
    Expiration,
    Address,
    TlsKey,
    TickHz,
    Release,
    Map,
    PlayerSlots,
    Open,
    Phase,
    /// A player slot a player holds; one of each.
    Player,
    /// A player slot a bot holds; one of each.
    Bot,
}

impl ListingTag {
    /// The tag's name, as the event writes it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Session => "d",
            Self::Mode => "f",
            Self::Expiration => "expiration",
            Self::Address => "address",
            Self::TlsKey => "tls_key",
            Self::TickHz => "tick_hz",
            Self::Release => "release",
            Self::Map => "map",
            Self::PlayerSlots => "player_slots",
            Self::Open => "open",
            Self::Phase => "phase",
            Self::Player => "player",
            Self::Bot => "bot",
        }
    }
}
