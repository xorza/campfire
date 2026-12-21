use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use campfire_common::{Bytes32, PlayerSlot, Tick};
use campfire_host::{ClientFrame, InputLogged, Listening, MatchStarted, OrdersSent, ServerFrame};
use campfire_protocol::{Entropy, RelayUrl, ServerListing};
use campfire_relays::internals::TestRelay;
use campfire_relays::{NostrFilter, RelayReader};

use crate::binaries::Binaries;
use crate::error::CheckError;
use crate::log_tail::LogTail;
use crate::process::Process;
use crate::process_group::{POLL, ProcessGroup};
use crate::process_log::ProcessLog;
use crate::process_outcome::ProcessOutcome;

/// How long the server gets to listen, and then the whole match to end, before the check stops
/// what still runs, on a machine of `RunnerSpeed::Local`: a match of 11 s, with a restart its
/// clients notice in 5 s, ends in a few more.
const DEADLINE: Duration = Duration::from_secs(30);
/// How much longer CI's runners take: they run the suite 3.5 to 6 times slower than an M5, as
/// `source/.config/nextest.toml` records for its `ci` profile.
const CI_SCALE: u32 = 6;
/// The server's data directory, in the run's directory.
pub(crate) const SERVER_DATA: &str = "server-data";
/// The local client's data directory, in the run's directory; its local server's is `server`
/// under it.
pub(crate) const LOCAL_DATA: &str = "local-data";
/// The bot the check stops once the server logged the first order of every bot, and starts again
/// with its key file.
pub(crate) const RESTARTED: usize = 1;
/// The check stops the server once it logged an input of this stamp or a later one, which the
/// second orders of the scripts are, and starts it again on its data directory.
const SERVER_STOP: Tick = Tick::new(50);

/// A match of the real server and one bot per script, each a process on `127.0.0.1`, each
/// logging JSON to a file in the run's directory, the server listing its session on a relay of
/// the check's own, by whose listing the bots join; beside them, an impostor bot that pins the
/// wrong TLS key plays the first script.
#[derive(Debug)]
pub(crate) struct LanMatch<'a> {
    binaries: &'a Binaries,
    /// Where the logs, scripts and the session log go.
    dir: &'a Path,
    /// The mode package directory the server opens and the bots play.
    mode: &'a Path,
    /// The bots' order files.
    scripts: &'a [PathBuf],
    deadline: Duration,
    /// Each process's log, as the check read it while the process ran, so no line reads twice.
    logs: BTreeMap<Process, LogTail>,
}

/// How fast the machine that runs the check is, which sets its deadline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunnerSpeed {
    Local,
    /// One of CI's runners, `CI_SCALE` times slower.
    Ci,
}

/// How each process of a match ended: the server's first process and the one the check started
/// again after it, the bot `RESTARTED`'s first process among the bots, and the one the check
/// started again after it.
#[derive(Debug)]
pub(crate) struct Played {
    pub(crate) server: ProcessOutcome,
    pub(crate) server_again: ProcessOutcome,
    pub(crate) bots: Vec<ProcessOutcome>,
    pub(crate) rejoined: ProcessOutcome,
    pub(crate) impostor: ProcessOutcome,
    pub(crate) listed: SessionListings,
}

/// The listings of the session the relay gave: the first, which the bots joined by, and the last
/// it held once every process ended.
#[derive(Debug, Default)]
pub(crate) struct SessionListings {
    pub(crate) joined_by: Option<ServerListing>,
    pub(crate) last: Option<ServerListing>,
}

/// What the first server's start came to: it listened, or it ended as the outcome says.
#[derive(Debug)]
enum Listened {
    Yes(Listening),
    No(ProcessOutcome),
}

impl Played {
    /// A match whose server never listened, or never listed its session, which ended as `server`
    /// says, of `bots` bots none of which started.
    fn unplayed(server: ProcessOutcome, bots: usize) -> Self {
        Self {
            server,
            server_again: ProcessOutcome::NotStarted,
            bots: vec![ProcessOutcome::NotStarted; bots],
            rejoined: ProcessOutcome::NotStarted,
            impostor: ProcessOutcome::NotStarted,
            listed: SessionListings::default(),
        }
    }
}

impl RunnerSpeed {
    /// A CI runner's speed when `ci`: whether `CI` is set, as the xtask reads it
    /// (02-engine-core.md, CI is read from `CI`).
    pub(crate) const fn of(ci: bool) -> Self {
        if ci { Self::Ci } else { Self::Local }
    }

    /// How long a match, or a verifier, gets before the check stops what still runs.
    pub(crate) const fn deadline(self) -> Duration {
        match self {
            Self::Local => DEADLINE,
            Self::Ci => DEADLINE.saturating_mul(CI_SCALE),
        }
    }
}

impl<'a> LanMatch<'a> {
    /// The match of `binaries` in `dir`, of the bots of `scripts` playing the mode in `mode`, at
    /// the deadline of `speed`.
    pub(crate) const fn new(
        binaries: &'a Binaries,
        dir: &'a Path,
        mode: &'a Path,
        scripts: &'a [PathBuf],
        speed: RunnerSpeed,
    ) -> Self {
        Self {
            binaries,
            dir,
            mode,
            scripts,
            deadline: speed.deadline(),
            logs: BTreeMap::new(),
        }
    }

    /// The log of `process` as far as it wrote it: the whole of one that ended.
    pub(crate) fn log(&mut self, process: Process) -> Result<&ProcessLog, CheckError> {
        self.tail(process).read()
    }

    fn tail(&mut self, process: Process) -> &mut LogTail {
        self.logs
            .entry(process)
            .or_insert_with(|| LogTail::new(process, self.dir))
    }

    /// Starts a relay and the server on a port the OS picks, listing its session there, waits
    /// until it listens and the relay gives its listing, by which the bots join; starts the
    /// impostor and waits until it ended, so its start shares the machine with no order; starts
    /// the bots; once the server logged the first order of every bot, stops bot `RESTARTED` and
    /// starts it again with its key file; once it logged an input stamped `SERVER_STOP` or later,
    /// stops the server and starts it again on its data directory and its port; and waits until
    /// every process ended or the deadline passed.
    pub(crate) fn play(&mut self) -> Result<Played, CheckError> {
        let deadline = Instant::now() + self.deadline;
        let mut children = ProcessGroup::default();
        let relay = TestRelay::start();
        let any_port = SocketAddr::from(([127, 0, 0, 1], 0));
        let mut server = self.server(any_port, relay.url());
        children.spawn(Process::Server, self.dir, &mut server)?;
        let listening = match self.listen(&mut children, deadline)? {
            Listened::Yes(listening) => listening,
            Listened::No(outcome) => return Ok(Played::unplayed(outcome, self.scripts.len())),
        };
        let Some(listing) = Self::listing(relay.url(), deadline) else {
            let outcome = children.stop(Process::Server)?;
            return Ok(Played::unplayed(outcome, self.scripts.len()));
        };
        let address = listing.fields().address;
        let tls_key = listing.fields().tls_key;
        let server_key = *listing.server_key();
        let tick_hz = listing.fields().tick_hz;
        let wrong = Bytes32::new(tls_key.as_bytes().map(|byte| !byte)).to_string();
        let tls_key = tls_key.to_string();
        // The bots' starts borrow what the match holds apart from its logs, which the waits read.
        let Self {
            binaries,
            dir,
            mode,
            scripts,
            ..
        } = *self;
        let bot = |key: Process, script: &Path, tls_key: &str| {
            let mut command = framed(&binaries.client);
            command
                .arg("join")
                .arg("--bot")
                .arg(script)
                .arg("--key")
                .arg(dir.join(format!("{}.nsec", key.file_stem())))
                .arg(mode)
                .arg(address.to_string())
                .arg(tls_key)
                .arg(server_key.to_string())
                .arg(tick_hz.to_string());
            command
        };
        let impostor = Process::Impostor;
        children.spawn(impostor, dir, &mut bot(impostor, &scripts[0], &wrong))?;
        while children.try_wait(impostor)?.is_none() && Instant::now() < deadline {
            thread::sleep(POLL);
        }
        for (index, script) in scripts.iter().enumerate() {
            let process = Process::Bot(index);
            children.spawn(process, dir, &mut bot(process, script, &tls_key))?;
        }
        if self.first_orders_logged(deadline)? {
            let restarted = Process::Bot(RESTARTED);
            let again = Process::Rejoined(RESTARTED);
            let mut command = bot(restarted, &scripts[RESTARTED], &tls_key);
            children.replace(restarted, again, dir, &mut command)?;
        }
        if self.logged_by(SERVER_STOP, deadline)? {
            let mut command = self.server(listening.address, relay.url());
            children.replace(Process::Server, Process::ServerAgain, dir, &mut command)?;
        }
        let mut ended = children.wait(deadline)?;
        let mut outcome = |process| ended.remove(&process).unwrap_or(ProcessOutcome::NotStarted);
        Ok(Played {
            server: outcome(Process::Server),
            server_again: outcome(Process::ServerAgain),
            bots: (0..self.scripts.len())
                .map(|bot| outcome(Process::Bot(bot)))
                .collect(),
            rejoined: outcome(Process::Rejoined(RESTARTED)),
            impostor: outcome(Process::Impostor),
            listed: SessionListings {
                joined_by: Some(listing),
                last: (relay.events().into_iter().rev())
                    .find_map(|event| ServerListing::from_event(event).ok()),
            },
        })
    }

    /// The first live listing a reader of `relay` gives, waiting until the deadline at most.
    fn listing(relay: &RelayUrl, deadline: Instant) -> Option<ServerListing> {
        let filter = NostrFilter {
            kinds: vec![ServerListing::KIND],
            tags: Vec::new(),
        };
        let mut reader = RelayReader::start(vec![relay.clone()], &filter, Entropy::System);
        while Instant::now() < deadline {
            let mut events = Vec::new();
            reader.drain(&mut events);
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("the clock is after 1970")
                .as_secs();
            let live = (events.into_iter())
                .filter_map(|event| ServerListing::from_event(event).ok())
                .find(|listing| listing.live(now));
            if live.is_some() {
                return live;
            }
            thread::sleep(POLL);
        }
        None
    }

    /// Waits until the first server among `children` listens, ends, or the deadline passed, when
    /// the check stops it.
    fn listen(
        &mut self,
        children: &mut ProcessGroup,
        deadline: Instant,
    ) -> Result<Listened, CheckError> {
        let mut seen = 0;
        loop {
            let log = self.tail(Process::Server);
            if let Some(listening) = log.read_past::<Listening>(&mut seen)?.into_iter().next() {
                return Ok(Listened::Yes(listening));
            }
            if Instant::now() >= deadline {
                return Ok(Listened::No(children.stop(Process::Server)?));
            }
            if let Some(outcome) = children.try_wait(Process::Server)? {
                return Ok(Listened::No(outcome));
            }
            thread::sleep(POLL);
        }
    }

    /// The server on its data directory, listening on `address`, listing its session on `relay`.
    fn server(&self, address: SocketAddr, relay: &RelayUrl) -> Command {
        let mut command = framed(&self.binaries.server);
        command
            .arg("--data")
            .arg(self.dir.join(SERVER_DATA))
            .arg("--relay")
            .arg(relay.as_str())
            .arg(self.mode)
            .arg(address.to_string());
        command
    }

    /// Waits until the server logged an input stamped `stamp` or later, or the deadline passed;
    /// whether it did.
    fn logged_by(&mut self, stamp: Tick, deadline: Instant) -> Result<bool, CheckError> {
        let mut seen = 0;
        while Instant::now() < deadline {
            let logged = self
                .tail(Process::Server)
                .read_past::<InputLogged>(&mut seen)?;
            if logged.iter().any(|input| input.stamp >= stamp) {
                return Ok(true);
            }
            thread::sleep(POLL);
        }
        Ok(false)
    }

    /// Waits until every bot learned its player slot and the server logged its first input, as
    /// `first_orders_in` reads them, or the deadline passed; whether it did.
    fn first_orders_logged(&mut self, deadline: Instant) -> Result<bool, CheckError> {
        let mut player_slots: Vec<Option<PlayerSlot>> = vec![None; self.scripts.len()];
        let mut seen_bots = vec![0; player_slots.len()];
        let mut seen_server = 0;
        let (mut seen_sent, mut sent) = (0, Vec::new());
        let mut logged = Vec::new();
        while Instant::now() < deadline {
            for (bot, (player_slot, seen)) in
                player_slots.iter_mut().zip(&mut seen_bots).enumerate()
            {
                if player_slot.is_none() {
                    *player_slot = self
                        .tail(Process::Bot(bot))
                        .read_past::<MatchStarted>(seen)?
                        .first()
                        .map(|started| started.player_slot);
                }
            }
            logged.extend(
                self.tail(Process::Server)
                    .read_past::<InputLogged>(&mut seen_server)?,
            );
            sent.extend(
                self.tail(Process::Bot(RESTARTED))
                    .read_past::<OrdersSent>(&mut seen_sent)?,
            );
            if let Some(player_slots) = player_slots.iter().copied().collect::<Option<Vec<_>>>()
                && first_orders_in(&player_slots, &logged, &sent)
            {
                return Ok(true);
            }
            thread::sleep(POLL);
        }
        Ok(false)
    }

    /// Plays a client bot of the first script alone on a local server with no network, a server
    /// bot of the second in player slot 1, and waits until it ended or the deadline passed.
    pub(crate) fn play_local(&self) -> Result<ProcessOutcome, CheckError> {
        let deadline = Instant::now() + self.deadline;
        let mut children = ProcessGroup::default();
        let mut client = framed(&self.binaries.client);
        client
            .arg("local")
            .arg("--data")
            .arg(self.dir.join(LOCAL_DATA))
            .arg("--server-orders")
            .arg(format!("1={}", self.scripts[1].display()))
            .arg("--bot")
            .arg(&self.scripts[0])
            .arg("--key")
            .arg(
                self.dir
                    .join(format!("{}.nsec", Process::Local.file_stem())),
            )
            .arg(self.mode);
        children.spawn(Process::Local, self.dir, &mut client)?;
        let mut ended = children.wait(deadline)?;
        Ok(ended.remove(&Process::Local).expect("the local client ran"))
    }
}

/// What each process's JSON file holds beyond its own file filter: the start of every frame of
/// the server and of each client, which their filters leave out, so a failed order shows when
/// each end ran each frame between its send, its receipt and its tick. It names the targets the
/// events log at, so a move of an event moves its directive.
fn log_extra() -> String {
    format!(
        "{}=trace,{}=trace",
        ServerFrame::TARGET,
        ClientFrame::TARGET
    )
}

/// Whether the server logged, in `logged`, an input of each of `player_slots`, the bots' in order,
/// and bot `RESTARTED` logged, in `sent`, that it sent the first of its own. The bots' scripts give
/// their first orders one tick, which each bot stamps by its own clock, a tick apart at times: a
/// first order still on its way would share the machine with the restarted bot's new process as
/// it starts, and could miss its stamp tick; and a wait past it would reach the bots' next orders,
/// as the server's stop does, and lose the restarted bot's next send with both its ends. The bot
/// logs its send after the server can log the input, so a stop before its own line would lose a
/// send it made.
fn first_orders_in(
    player_slots: &[PlayerSlot],
    logged: &[InputLogged],
    sent: &[OrdersSent],
) -> bool {
    let every = (player_slots.iter())
        .all(|&player_slot| logged.iter().any(|input| input.player_slot == player_slot));
    let first = (logged.iter())
        .filter(|input| input.player_slot == player_slots[RESTARTED])
        .map(|input| input.stamp)
        .min();
    every && first.is_some_and(|first| sent.iter().any(|orders| orders.stamp == first))
}

/// A command of `executable`, a server or a client, whose JSON file holds each frame's start
/// beyond its own file filter.
fn framed(executable: &Path) -> Command {
    let mut command = Command::new(executable);
    command.env("CAMPFIRE_LOG_FILTER_EXTRA", log_extra());
    command
}

#[cfg(test)]
mod tests {
    use campfire_log::internals::capture_named;
    use campfire_log::{LogEvent, LogLine};
    use campfire_protocol::InputSeq;
    use tracing::trace;

    use super::*;

    #[test]
    fn the_extra_filter_keeps_each_frames_start_and_reads_it_back() {
        // A server frame of tick 20 and a client frame of tick 21 log under the filter and read
        // back; an event at Trace of another target does not log.
        let (server, client) = (
            ServerFrame {
                tick: Tick::new(20),
            },
            ClientFrame {
                tick: Tick::new(21),
            },
        );
        let lines = capture_named(&log_extra(), || {
            server.log();
            trace!("a frame of no check");
            client.log();
        });
        assert_eq!(lines.len(), 2, "{lines:?}");
        let read = |line: &str| LogLine::parse(line).unwrap();
        let server_read = read(&lines[0]).read::<ServerFrame>().unwrap();
        let client_read = read(&lines[1]).read::<ClientFrame>().unwrap();
        assert_eq!((server_read, client_read), (Some(server), Some(client)));
    }

    #[test]
    fn the_restart_waits_for_every_bots_first_order_whatever_its_stamp() {
        // Bot 0 plays player slot 1 and bot `RESTARTED`, 1, player slot 0, as on a macOS runner of
        // CI run 49950538805: both scripts order at tick 20, which bot 1 stamped 21 and bot 0 20.
        // Once the server logged both and bot 1 logged its send, the restart is due; with bot 0's
        // order still on its way, or bot 1's send unlogged, it is not; nor is it with bot 0's and
        // only bot 1's next order logged.
        let (zero, one) = (PlayerSlot::new(0), PlayerSlot::new(1));
        let input = |player_slot, seq, stamp| InputLogged {
            player_slot,
            seq: InputSeq::new(seq),
            stamp: Tick::new(stamp),
            tick: Tick::new(stamp),
            next_tick: Tick::new(stamp),
        };
        let sent = |stamp| OrdersSent {
            player_slot: zero,
            seq: InputSeq::new(0),
            stamp: Tick::new(stamp),
            orders: 1,
        };
        let slots = [one, zero];
        let both = [input(zero, 0, 21), input(one, 0, 20)];
        assert!(first_orders_in(&slots, &both, &[sent(21)]));
        assert!(!first_orders_in(&slots, &both[..1], &[sent(21)]));
        assert!(!first_orders_in(&slots, &both, &[]));
        assert!(!first_orders_in(&slots, &[input(one, 0, 20)], &[sent(51)]));
        assert!(!first_orders_in(&slots, &both, &[sent(51)]));
    }

    #[test]
    fn a_ci_runner_scales_the_deadline() {
        // 30 s on a machine of its own, 6 × 30 s = 180 s on CI's runners, which set `CI`.
        for (ci, speed, deadline) in [
            (false, RunnerSpeed::Local, 30),
            (true, RunnerSpeed::Ci, 180),
        ] {
            let read = RunnerSpeed::of(ci);
            assert_eq!(read, speed);
            assert_eq!(read.deadline(), Duration::from_secs(deadline));
        }
    }
}
