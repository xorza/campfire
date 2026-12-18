use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use campfire_codec::{Json, JsonValue};
use campfire_protocol::NostrEvent;
use campfire_threads::{ThreadName, Worker, WorkerLock};
use serde::Serialize;
use tungstenite::{Message, WebSocket};

use campfire_protocol::RelayUrl;

/// A relay of the tests' own on the loopback, on a worker of its own: NIP-01's events, each
/// checked by its id and signature, an addressable one replacing an older one of its author, kind
/// and `d`, or one of its second of a higher id, an ephemeral one passed on and not held, and one
/// NIP-40 says expired refused; and NIP-01's subscriptions, each answered with the events it holds
/// that its filter takes, then each new one. Its drop closes it.
#[derive(Debug)]
pub struct TestRelay {
    url: RelayUrl,
    shared: Arc<WorkerLock<RelayState>>,
    #[expect(
        dead_code,
        reason = "held to join as the relay drops, after its drop closed it"
    )]
    worker: Worker,
}

/// What the relay holds, and whether its holder closed it.
#[derive(Debug, Default)]
struct RelayState {
    events: Vec<NostrEvent>,
    closed: bool,
}

/// A client's link to the relay, and its subscriptions by their ids.
#[derive(Debug)]
struct Connection {
    socket: WebSocket<TcpStream>,
    subscriptions: BTreeMap<String, Wanted>,
}

/// What a subscription's filter takes: its kinds, and for each tag letter its values.
#[derive(Debug, Clone)]
struct Wanted {
    kinds: Vec<u16>,
    tags: Vec<(String, Vec<String>)>,
}

/// How long a connection's read waits before the relay reads the next one.
const POLL: Duration = Duration::from_millis(1);

impl TestRelay {
    /// A relay on a free port of the loopback.
    pub fn start() -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("the loopback binds");
        listener
            .set_nonblocking(true)
            .expect("a listener turns nonblocking");
        let address = listener
            .local_addr()
            .expect("a bound listener has an address");
        let url = format!("ws://{address}")
            .parse()
            .expect("a loopback address");
        let shared = Arc::new(WorkerLock::new(RelayState::default()));
        let serving = Arc::clone(&shared);
        let worker = Worker::start(ThreadName::fixture("test-relay"), move || {
            Self::serve(&listener, &serving);
        });
        Self {
            url,
            shared,
            worker,
        }
    }

    pub const fn url(&self) -> &RelayUrl {
        &self.url
    }

    /// The events it holds, in the order it took them.
    pub fn events(&self) -> Vec<NostrEvent> {
        self.shared.lock().events.clone()
    }

    /// Serves `listener`'s connections until the relay closes.
    fn serve(listener: &TcpListener, shared: &WorkerLock<RelayState>) {
        let mut connections: Vec<Connection> = Vec::new();
        while !shared.lock().closed {
            match listener.accept() {
                Ok((tcp, _)) => connections.push(Self::accept(tcp)),
                Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                Err(error) => panic!("the test relay's listener fails: {error}"),
            }
            let mut published = Vec::new();
            connections.retain_mut(|connection| Self::read(connection, shared, &mut published));
            for event in &published {
                for connection in &mut connections {
                    Self::forward(connection, event);
                }
            }
            if connections.is_empty() {
                thread::sleep(POLL);
            }
        }
    }

    /// The WebSocket of `tcp`, a client's.
    fn accept(tcp: TcpStream) -> Connection {
        tcp.set_nonblocking(false).expect("a stream turns blocking");
        let socket = tungstenite::accept(tcp).expect("a test's client opens a WebSocket");
        (socket.get_ref().set_read_timeout(Some(POLL))).expect("a stream takes a timeout");
        Connection {
            socket,
            subscriptions: BTreeMap::new(),
        }
    }

    /// Reads one message of `connection` and answers it, an event it took into `published`;
    /// whether the connection lives on.
    fn read(
        connection: &mut Connection,
        shared: &WorkerLock<RelayState>,
        published: &mut Vec<NostrEvent>,
    ) -> bool {
        let text = match connection.socket.read() {
            Ok(Message::Text(text)) => text,
            Ok(_) => return true,
            Err(tungstenite::Error::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
            {
                return true;
            }
            Err(_) => return false,
        };
        let message: Vec<JsonValue> = Json::parse(text.as_str()).expect("a client's array");
        let kind: String = message[0].read().expect("a message's type");
        match kind.as_str() {
            "EVENT" => {
                let event: NostrEvent = message[1].read().expect("an event");
                let answer = Self::take(&mut shared.lock(), &event);
                if answer.is_ok() {
                    published.push(event.clone());
                }
                let reason = answer.err().unwrap_or_default();
                Self::send(connection, &("OK", event.id(), reason.is_empty(), reason));
            }
            "REQ" => {
                let subscription: String = message[1].read().expect("a subscription's id");
                let wanted = Self::wanted(&message[2]);
                let held = shared.lock().events.clone();
                for event in held.iter().filter(|event| wanted.takes(event)) {
                    Self::send(connection, &("EVENT", &subscription, event));
                }
                Self::send(connection, &("EOSE", &subscription));
                connection.subscriptions.insert(subscription, wanted);
            }
            "CLOSE" => {
                let subscription: String = message[1].read().expect("a subscription's id");
                connection.subscriptions.remove(&subscription);
            }
            other => panic!("a test's client sends no {other}"),
        }
        true
    }

    /// Takes `event` into `state`, or the reason it does not.
    fn take(state: &mut RelayState, event: &NostrEvent) -> Result<(), String> {
        if !event.id_holds() || !event.signature_holds() {
            return Err("invalid: bad id or signature".to_owned());
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("the clock is after 1970")
            .as_secs();
        if Self::expires(event).is_some_and(|expiry| expiry <= now) {
            return Err("invalid: event expired".to_owned());
        }
        if (30_000..40_000).contains(&event.kind()) {
            let same = |held: &NostrEvent| {
                held.kind() == event.kind()
                    && held.author() == event.author()
                    && Self::tag(held, "d") == Self::tag(event, "d")
            };
            // The newer is kept, and of one second the lower id, as NIP-01 says.
            let kept = |held: &NostrEvent| {
                (held.created_at(), Reverse(held.id().get()))
                    >= (event.created_at(), Reverse(event.id().get()))
            };
            if (state.events.iter()).any(|held| same(held) && kept(held)) {
                return Err("duplicate: a newer event is held".to_owned());
            }
            state.events.retain(|held| !same(held));
        }
        if !(20_000..30_000).contains(&event.kind()) {
            state.events.push(event.clone());
        }
        Ok(())
    }

    /// Sends `event` on each subscription of `connection` whose filter takes it.
    fn forward(connection: &mut Connection, event: &NostrEvent) {
        let takers: Vec<String> = (connection.subscriptions.iter())
            .filter(|(_, wanted)| wanted.takes(event))
            .map(|(subscription, _)| subscription.clone())
            .collect();
        for subscription in takers {
            Self::send(connection, &("EVENT", subscription, event));
        }
    }

    fn send(connection: &mut Connection, message: &impl Serialize) {
        // A client that went keeps no answer.
        connection
            .socket
            .send(Message::text(Json::write(message)))
            .ok();
    }

    /// What the filter `value` takes.
    fn wanted(value: &JsonValue) -> Wanted {
        let fields: BTreeMap<String, JsonValue> = value.read().expect("a filter's object");
        let mut wanted = Wanted {
            kinds: Vec::new(),
            tags: Vec::new(),
        };
        for (key, field) in fields {
            if key == "kinds" {
                wanted.kinds = field.read().expect("a filter's kinds");
            } else if let Some(letter) = key.strip_prefix('#') {
                wanted
                    .tags
                    .push((letter.to_owned(), field.read().expect("a tag's values")));
            } else {
                panic!("a test's filter holds no {key}");
            }
        }
        wanted
    }

    /// The first value of `event`'s first tag `name`, as a relay indexes it.
    fn tag<'a>(event: &'a NostrEvent, name: &str) -> Option<&'a str> {
        let tag =
            (event.tags().iter()).find(|tag| tag.first().is_some_and(|first| first == name))?;
        tag.get(1).map(String::as_str)
    }

    /// When NIP-40's tag of `event` says it expires, in Unix seconds.
    fn expires(event: &NostrEvent) -> Option<u64> {
        Self::tag(event, "expiration")?.parse().ok()
    }
}

impl Wanted {
    fn takes(&self, event: &NostrEvent) -> bool {
        let kind = self.kinds.is_empty() || self.kinds.contains(&event.kind());
        let tags = (self.tags.iter()).all(|(letter, values)| {
            TestRelay::tag(event, letter).is_some_and(|value| values.iter().any(|v| v == value))
        });
        kind && tags
    }
}

/// Closes the relay; its worker joins as it drops after.
impl Drop for TestRelay {
    fn drop(&mut self) {
        self.shared.lock_to_close().closed = true;
    }
}
