//! What both ends of a link read off the wire format, below the modules that send and the ones
//! that receive.

/// The most message ids a reliable channel may have in flight, from its oldest unacked message to
/// its next id: the largest count of messages a channel's setup takes.
///
/// A receiver takes an id up to 32,767 past its own oldest undelivered one as new, and lags the
/// sender by the messages it received but has not delivered yet; half that range leaves the other
/// half for the lag, and keeps every id in flight distinct in the 65,536-id space.
pub(crate) const SEND_WINDOW: u16 = 16_384;

/// The top bit of a tick's first byte, set in the long form.
pub(crate) const LONG_TICK_MARK: u8 = 0x80;

/// The ticks the short form names apart: 2^15, of which a receiver reads the nearest to its own
/// largest.
pub(crate) const SHORT_TICK_WINDOW: u32 = 1 << 15;
