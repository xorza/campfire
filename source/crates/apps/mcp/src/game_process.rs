use std::collections::BTreeMap;
use std::io::{self, Write as _};
use std::mem;
use std::process::Child;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::thread;
use std::time::{Duration, Instant};

use campfire_codec::Json;
use campfire_common::ErrorReport;
use campfire_console::{
    ConsoleAsk, ConsoleEvent, ConsoleOpening, EventLevel, Output, Reply, Request, RequestId,
};
use campfire_threads::Worker;
use tracing::{info, warn};

use crate::child_input::{ChildInput, InputRefusal};
use crate::error::GameFailure;
use crate::event_ring::EventRing;
use crate::game_command::{Asked, GameCommand};
use crate::game_end::GameEnd;
use crate::game_event::GameEvent;
use crate::game_limits::GameLimits;
use crate::line_reader::{LineError, LineReader, PipeLine};
use crate::line_tail::LineTail;
use crate::process_exit::ProcessExit;

/// A game's process and all of its state, owned by the one thread that runs it: its input, the
/// calls it has not answered, the latest events of its log, and its stop (02-engine-core.md, A
/// game is one thread). Its pipes are each read or written on a thread of their own, which send it
/// what they read, so a game that reads or writes nothing delays neither its stop nor its other
/// pipes.
#[derive(Debug)]
pub(crate) struct GameProcess {
    child: Child,
    input: ChildInput,
    /// The threads that read its output and its standard error, left to the process's exit.
    _readers: [Worker; 2],
    events: Receiver<GameEvent>,
    /// The output pipes that give lines still.
    pipes_open: u8,
    limits: GameLimits,
    next: u64,
    /// A request's line, written here before it joins the input.
    request: String,
    opened: Option<SyncSender<ConsoleOpening>>,
    /// At most `limits.pending`.
    pending: BTreeMap<RequestId, SyncSender<Result<Reply, GameFailure>>>,
    events_ring: EventRing,
    stderr_tail: LineTail,
    stop: Option<PendingStop>,
}

/// A stop under way: when the OS ends the game, whether it was asked to, and who waits for the
/// game's end.
#[derive(Debug)]
struct PendingStop {
    kill_at: Instant,
    killed: bool,
    ends: Vec<SyncSender<GameEnd>>,
}

impl GameProcess {
    /// The lines of a game's standard error a failure names when its log sent no error.
    const STDERR_TAIL: usize = 20;

    /// How long a game's exit may go unnoticed: no OS wakes a thread portably at a child's exit
    /// but its own wait, which would leave no thread to end the game, so the thread asks.
    const EXIT_POLL: Duration = Duration::from_millis(20);

    /// The process `child`, of piped standard streams, whose pipes' threads send `sender` what
    /// they read, which takes its callers' commands from `events` and sends its opening line to
    /// `opened`.
    pub(crate) fn new(
        mut child: Child,
        sender: &SyncSender<GameEvent>,
        events: Receiver<GameEvent>,
        opened: SyncSender<ConsoleOpening>,
        limits: GameLimits,
    ) -> Self {
        let input = ChildInput::new(child.stdin.take().expect("a piped input"));
        let output = child.stdout.take().expect("a piped output");
        let errors = child.stderr.take().expect("a piped standard error");
        let output = LineReader::new(output, limits.line_len).read_on_thread({
            let sender = sender.clone();
            move |line| Self::hear_output(&sender, line)
        });
        let errors = LineReader::new(errors, limits.line_len).read_on_thread({
            let sender = sender.clone();
            move |line| Self::hear_errors(&sender, line)
        });
        Self {
            child,
            input,
            _readers: [output, errors],
            events,
            pipes_open: 2,
            limits,
            next: 1,
            request: String::new(),
            opened: Some(opened),
            pending: BTreeMap::new(),
            events_ring: EventRing::default(),
            stderr_tail: LineTail::new(Self::STDERR_TAIL),
            stop: None,
        }
    }

    /// A line of the game's output: a console's line to the game's thread, a stray line, as a
    /// dependency's print, to the log (02-engine-core.md, A line that is no reply is logged);
    /// whether the pipe's thread reads on.
    fn hear_output(sender: &SyncSender<GameEvent>, line: PipeLine<'_>) -> bool {
        let event = match line {
            PipeLine::Line(line) => {
                let line = String::from_utf8_lossy(line);
                let Ok(output) = Json::parse::<Output>(&line) else {
                    info!(%line, "the game wrote a line that is no console's");
                    return true;
                };
                GameEvent::Heard(output)
            }
            PipeLine::Ended => GameEvent::PipeEnded,
            PipeLine::Failed(error) => GameEvent::PipeFailed(error),
        };
        sender.send(event).is_ok()
    }

    /// A line of the game's standard error, copied to this process's and kept for its end.
    fn hear_errors(sender: &SyncSender<GameEvent>, line: PipeLine<'_>) -> bool {
        let event = match line {
            PipeLine::Line(line) => {
                let mut stderr = io::stderr().lock();
                stderr.write_all(line).ok();
                stderr.write_all(b"\n").ok();
                GameEvent::ErrorLine(String::from_utf8_lossy(line).into_owned())
            }
            PipeLine::Ended => GameEvent::PipeEnded,
            PipeLine::Failed(error) => GameEvent::PipeFailed(error),
        };
        sender.send(event).is_ok()
    }

    /// Runs the game to its end, then answers its callers until the last of them is gone. While
    /// it runs: the opening, each reply to its request and each event into the ring. A game with
    /// no caller left is stopped. At its end, its exit fails each request it did not answer
    /// (02-engine-core.md, A game's end answers its calls).
    pub(crate) fn run(mut self) {
        let mut callers = true;
        let mut exited: Option<ProcessExit> = None;
        let mut drained_at = None;
        loop {
            if exited.is_none() {
                exited = self.exit();
                if exited.is_some() {
                    // What the game wrote before it exited is still in its pipes.
                    drained_at = Some(Instant::now() + self.limits.patience);
                }
            }
            if exited.is_some() && self.pipes_open == 0 {
                break;
            }
            let now = Instant::now();
            let wake = if let Some(drained_at) = drained_at {
                // A process the game started holds its pipes open: what it writes is not the
                // game's.
                if now >= drained_at {
                    break;
                }
                drained_at
            } else {
                let poll = now + Self::EXIT_POLL;
                match &mut self.stop {
                    Some(stop) if !stop.killed && now >= stop.kill_at => {
                        stop.killed = true;
                        self.child.kill().ok();
                        poll
                    }
                    Some(stop) if !stop.killed => stop.kill_at.min(poll),
                    _ => poll,
                }
            };
            match self.events.recv_timeout(wake - now) {
                Ok(GameEvent::Released) => {
                    callers = false;
                    self.stop(None);
                }
                Ok(event) => self.take(event),
                Err(RecvTimeoutError::Timeout) => {}
                // Every sender is gone, its clients' and its pipes': only its exit is left.
                Err(RecvTimeoutError::Disconnected) => thread::sleep(wake - now),
            }
        }
        let end = GameEnd {
            status: exited.expect("the loop ends after the exit"),
            errors: self.last_errors(),
        };
        self.opened = None;
        for answered in mem::take(&mut self.pending).into_values() {
            answered.send(Err(end.clone().into())).ok();
        }
        for waiting in self.stop.take().into_iter().flat_map(|stop| stop.ends) {
            waiting.send(end.clone()).ok();
        }
        if !callers {
            return;
        }
        while let Ok(event) = self.events.recv() {
            match event {
                GameEvent::Command(GameCommand::Ask { asked, .. }) => {
                    asked.send(Err(end.clone().into())).ok();
                }
                GameEvent::Command(GameCommand::Cancel(_)) => {}
                GameEvent::Command(GameCommand::Events { filter, events }) => {
                    events.send(self.events_ring.latest(&filter)).ok();
                }
                GameEvent::Command(GameCommand::Stop { end: waiting }) => {
                    if let Some(waiting) = waiting {
                        waiting.send(end.clone()).ok();
                    }
                }
                GameEvent::Released => return,
                GameEvent::Heard(_)
                | GameEvent::ErrorLine(_)
                | GameEvent::PipeEnded
                | GameEvent::PipeFailed(_) => {}
            }
        }
    }

    /// The game's exit status once it exited.
    fn exit(&mut self) -> Option<ProcessExit> {
        match self.child.try_wait() {
            Ok(status) => status.map(ProcessExit::from),
            Err(error) => {
                warn!(
                    error = %ErrorReport::of(&error),
                    "the game's exit status does not read"
                );
                Some(ProcessExit::Unread)
            }
        }
    }

    fn take(&mut self, event: GameEvent) {
        match event {
            GameEvent::Command(command) => self.command(command),
            GameEvent::Heard(output) => self.hear(output),
            GameEvent::ErrorLine(line) => self.stderr_tail.push(&line),
            GameEvent::PipeEnded => self.pipes_open -= 1,
            GameEvent::PipeFailed(error) => {
                self.pipes_open -= 1;
                self.pipe_failed(&error);
            }
            GameEvent::Released => unreachable!("the loop takes its release"),
        }
    }

    /// Takes a line of the game's console.
    fn hear(&mut self, output: Output) {
        match output {
            Output::Opening(opening) => {
                if let Some(opened) = self.opened.take() {
                    opened.send(opening).ok();
                }
            }
            Output::Reply(reply) => {
                if let Some(answered) = self.pending.remove(&reply.id) {
                    answered.send(Ok(reply)).ok();
                }
            }
            Output::Event(event) => self.events_ring.push(event),
        }
    }

    /// Ends a game one of whose pipes gives no more lines, as it would block on the pipe once it
    /// filled; the failure joins its log's errors, which its end names.
    fn pipe_failed(&mut self, error: &LineError) {
        self.events_ring.push(ConsoleEvent {
            level: EventLevel::Error,
            target: env!("CARGO_CRATE_NAME").to_owned(),
            tick: None,
            message: Some(ErrorReport::of(error).to_string()),
            fields: BTreeMap::new(),
        });
        self.child.kill().ok();
    }

    fn command(&mut self, command: GameCommand) {
        match command {
            GameCommand::Ask { ask, asked } => {
                asked.send(self.ask(ask)).ok();
            }
            GameCommand::Cancel(id) => {
                let Some(answered) = self.pending.remove(&id) else {
                    return;
                };
                answered.send(Err(GameFailure::Cancelled)).ok();
                if let Err(failure) = self.send(ConsoleAsk::Cancel(id)) {
                    warn!(
                        error = %ErrorReport::of(&failure),
                        "a cancel does not reach the game, whose run plays on"
                    );
                }
            }
            GameCommand::Events { filter, events } => {
                events.send(self.events_ring.latest(&filter)).ok();
            }
            GameCommand::Stop { end } => self.stop(end),
        }
    }

    /// Sends the game a request of `ask` whose reply a caller waits for.
    fn ask(&mut self, ask: ConsoleAsk) -> Result<Asked, GameFailure> {
        if self.pending.len() >= self.limits.pending {
            return Err(self.busy());
        }
        let id = self.send(ask)?;
        let (answered, reply) = mpsc::sync_channel(1);
        self.pending.insert(id, answered);
        Ok(Asked { id, reply })
    }

    /// Queues a request of `ask` for the game's input, and gives its id.
    fn send(&mut self, ask: ConsoleAsk) -> Result<RequestId, GameFailure> {
        let id = RequestId(self.next);
        self.request.clear();
        Json::write_into(&Request { id, ask }, &mut self.request).expect("a string takes text");
        self.request.push('\n');
        match self
            .input
            .push(self.request.as_bytes(), self.limits.input_len)
        {
            Ok(()) => {
                self.next += 1;
                Ok(id)
            }
            Err(InputRefusal::Closed) => Err(GameFailure::NoInput),
            Err(InputRefusal::Full) => Err(self.busy()),
        }
    }

    fn busy(&self) -> GameFailure {
        GameFailure::Busy {
            waiting: self.pending.len(),
        }
    }

    /// Starts the game's stop, as MCP's stdio stops a server: its input closed, then, after
    /// `limits.patience`, the OS's end (02-engine-core.md, A game stops as its console's input
    /// ends); `end` hears how it ended.
    fn stop(&mut self, end: Option<SyncSender<GameEnd>>) {
        let kill_at = Instant::now() + self.limits.patience;
        let stop = self.stop.get_or_insert_with(|| PendingStop {
            kill_at,
            killed: false,
            ends: Vec::new(),
        });
        stop.ends.extend(end);
        self.input.close();
    }

    /// The last errors of the game's log, or with none the last lines of its standard error.
    fn last_errors(&self) -> String {
        let errors = self.events_ring.last_errors();
        if errors.is_empty() {
            self.stderr_tail.text()
        } else {
            errors
        }
    }
}
