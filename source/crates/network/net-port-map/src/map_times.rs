use std::time::Duration;

/// How long each part of the port map waits (11-net-stack/port-map.md, A mapping asks for 7,200 s
/// and renews at 1/2 to 5/8 of what it got).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MapTimes {
    /// The lifetime each mapping asks for.
    pub(crate) lifetime: Duration,
    /// How long the map waits for its next turn when no router mapped the port.
    pub(crate) retry: Duration,
    /// How PCP and NAT-PMP send a request again.
    pub(crate) tries: Tries,
    /// How long a UPnP search waits for a router.
    pub(crate) search: Duration,
    /// How long a deletion waits for its answer.
    pub(crate) delete: Duration,
    /// The longest the map waits before it maps again once its gateway says it started again.
    pub(crate) restart: Duration,
}

/// How a request is sent again: `count` times, the first answer awaited `first`, each later one
/// twice the last, as RFC 6886 §3.1 and RFC 6887 §8.1.1 both do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Tries {
    pub(crate) first: Duration,
    pub(crate) count: u32,
}

impl MapTimes {
    /// A mapping of two hours, RFC 6886's recommended lifetime; a turn every 30 minutes while no
    /// router maps the port, as RFC 6887 §9 waits after a failure; RFC 6886's first wait of
    /// 250 ms, four tries, at most 3.75 s; a UPnP search of 3 s; a deletion of at most a second,
    /// which a server's exit waits for; and up to 5 s before the map asks a gateway that started
    /// again, as RFC 6887 §14.1.3 has each of its clients wait a random time of that length.
    pub(crate) const DEFAULT: Self = Self {
        lifetime: Duration::from_secs(7200),
        retry: Duration::from_mins(30),
        tries: Tries {
            first: Duration::from_millis(250),
            count: 4,
        },
        search: Duration::from_secs(3),
        delete: Duration::from_secs(1),
        restart: Duration::from_secs(5),
    };
}
