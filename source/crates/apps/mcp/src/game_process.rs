use std::collections::{BTreeMap, VecDeque};
use std::future;
use std::io::{self, Write as _};
use std::mem;

use campfire_codec::Json;
use campfire_common::ErrorReport;
use campfire_console::{
    ConsoleAsk, ConsoleEvent, ConsoleOpening, EventLevel, Output, Reply, Request, RequestId,
};
use tokio::io::AsyncWriteExt;
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout};
use tokio::sync::{mpsc, oneshot};
use tokio::time::{self, Instant};
use tracing::{info, warn};

use crate::error::GameFailure;
use crate::event_ring::EventRing;
use crate::game_command::{Asked, GameCommand};
use crate::game_end::GameEnd;
use crate::game_limits::GameLimits;
use crate::line_reader::{LineError, LineReader};
use crate::line_tail::LineTail;
use crate::process_exit::ProcessExit;

/// A game's process and all of its state, owned by the one task that runs it: its pipes, the
/// calls it has not answered, the latest events of its log, and its stop (02-engine-core.md, A
/// game is one task). `run` alone touches the process, and waits on no pipe alone, so a game
/// that reads or writes nothing delays neither its stop nor its other pipes.
#[derive(Debug)]
pub(crate) struct GameProcess {
    child: Child,
    /// None once a stop closed it, or the game did.
    input: Option<ChildStdin>,
    /// The requests the game has not read, of `limits.input_len` bytes at most.
    outbox: VecDeque<u8>,
    output: LineReader<ChildStdout>,
    errors: LineReader<ChildStderr>,
    commands: mpsc::Receiver<GameCommand>,
    limits: GameLimits,
    next: u64,
    /// A request's line, written here before it joins the outbox.
    request: String,
    opened: Option<oneshot::Sender<ConsoleOpening>>,
    /// At most `limits.pending`.
    pending: BTreeMap<RequestId, oneshot::Sender<Result<Reply, GameFailure>>>,
    events: EventRing,
    stderr_tail: LineTail,
    stop: Option<PendingStop>,
}

/// A stop under way: when the OS ends the game, whether it was asked to, and who waits for the
/// game's end.
#[derive(Debug)]
struct PendingStop {
    kill_at: Instant,
    killed: bool,
    ends: Vec<oneshot::Sender<GameEnd>>,
}

impl GameProcess {
    /// The lines of a game's standard error a failure names when its log sent no error.
    const STDERR_TAIL: usize = 20;

    /// The process `child`, of piped standard streams, which takes `commands` and sends its
    /// opening line to `opened`.
    pub(crate) fn new(
        mut child: Child,
        commands: mpsc::Receiver<GameCommand>,
        opened: oneshot::Sender<ConsoleOpening>,
        limits: GameLimits,
    ) -> Self {
        let input = child.stdin.take().expect("a piped input");
        let output = child.stdout.take().expect("a piped output");
        let errors = child.stderr.take().expect("a piped standard error");
        Self {
            child,
            input: Some(input),
            outbox: VecDeque::new(),
            output: LineReader::new(output, limits.line_len),
            errors: LineReader::new(errors, limits.line_len),
            commands,
            limits,
            next: 1,
            request: String::new(),
            opened: Some(opened),
            pending: BTreeMap::new(),
            events: EventRing::default(),
            stderr_tail: LineTail::new(Self::STDERR_TAIL),
            stop: None,
        }
    }

    /// Runs the game to its end, then answers its callers until the last of them is gone. While
    /// it runs: the opening, each reply to its request and each event into the ring, a stray
    /// line, as a dependency's print, to the log (02-engine-core.md, A line that is no reply is
    /// logged); its standard error copied to this process's. A game with no caller left is
    /// stopped. At its end, its exit fails each request it did not answer (02-engine-core.md, A
    /// game's end answers its calls).
    pub(crate) async fn run(mut self) {
        let mut callers = true;
        let mut exited: Option<ProcessExit> = None;
        let mut drained_at = None;
        loop {
            if exited.is_some() && self.output.ended() && self.errors.ended() {
                break;
            }
            let wake = match &self.stop {
                _ if exited.is_some() => drained_at,
                Some(stop) if !stop.killed => Some(stop.kill_at),
                _ => None,
            };
            tokio::select! {
                status = self.child.wait(), if exited.is_none() => {
                    exited = Some(match status {
                        Ok(status) => status.into(),
                        Err(error) => {
                            warn!(
                                error = %ErrorReport::of(&error),
                                "the game's exit status does not read"
                            );
                            ProcessExit::Unread
                        }
                    });
                    // What the game wrote before it exited is still in its pipes.
                    drained_at = Some(Instant::now() + self.limits.patience);
                }
                line = self.output.next_or_never() => match line {
                    Ok(Some(line)) => {
                        let line = String::from_utf8_lossy(line);
                        if let Ok(output) = Json::parse::<Output>(&line) {
                            self.hear(output);
                        } else {
                            info!(%line, "the game wrote a line that is no console's");
                        }
                    }
                    Ok(None) => {}
                    Err(error) => self.pipe_failed(&error),
                },
                line = self.errors.next_or_never() => match line {
                    Ok(Some(line)) => {
                        let mut stderr = io::stderr().lock();
                        stderr.write_all(line).ok();
                        stderr.write_all(b"\n").ok();
                        self.stderr_tail.push(&String::from_utf8_lossy(line));
                    }
                    Ok(None) => {}
                    Err(error) => self.pipe_failed(&error),
                },
                command = self.commands.recv(), if callers => {
                    if let Some(command) = command {
                        self.take(command);
                    } else {
                        callers = false;
                        self.stop(None);
                    }
                }
                written = write_some(&mut self.input, self.outbox.as_slices().0) => {
                    match written {
                        Ok(count) if count > 0 => {
                            self.outbox.drain(..count);
                        }
                        // The game closed its input: it reads no more requests, and those it
                        // read it may still answer.
                        Ok(_) | Err(_) => self.close_input(),
                    }
                }
                () = sleep_until(wake) => match &mut self.stop {
                    // A process the game started holds its pipes open: what it writes is not
                    // the game's.
                    _ if exited.is_some() => break,
                    Some(stop) => {
                        stop.killed = true;
                        self.child.start_kill().ok();
                    }
                    None => unreachable!("only an exit or a stop sets a time to wake at"),
                },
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
        while let Some(command) = self.commands.recv().await {
            match command {
                GameCommand::Ask { asked, .. } => {
                    asked.send(Err(end.clone().into())).ok();
                }
                GameCommand::Cancel(_) => {}
                GameCommand::Events { filter, events } => {
                    events.send(self.events.latest(&filter)).ok();
                }
                GameCommand::Stop { end: waiting } => {
                    waiting.send(end.clone()).ok();
                }
            }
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
            Output::Event(event) => self.events.push(event),
        }
    }

    /// Ends a game one of whose pipes gives no more lines, as it would block on the pipe once it
    /// filled; the failure joins its log's errors, which its end names.
    fn pipe_failed(&mut self, error: &LineError) {
        self.events.push(ConsoleEvent {
            level: EventLevel::Error,
            target: env!("CARGO_CRATE_NAME").to_owned(),
            tick: None,
            message: Some(ErrorReport::of(error).to_string()),
            fields: BTreeMap::new(),
        });
        self.child.start_kill().ok();
    }

    fn take(&mut self, command: GameCommand) {
        match command {
            GameCommand::Ask { ask, asked } => {
                asked.send(self.ask(ask)).ok();
            }
            GameCommand::Cancel(id) => {
                if self.pending.remove(&id).is_some()
                    && let Err(failure) = self.send(ConsoleAsk::Cancel(id))
                {
                    warn!(
                        error = %ErrorReport::of(&failure),
                        "a cancel does not reach the game, whose run plays on"
                    );
                }
            }
            GameCommand::Events { filter, events } => {
                events.send(self.events.latest(&filter)).ok();
            }
            GameCommand::Stop { end } => self.stop(Some(end)),
        }
    }

    /// Sends the game a request of `ask` whose reply a caller waits for.
    fn ask(&mut self, ask: ConsoleAsk) -> Result<Asked, GameFailure> {
        if self.pending.len() >= self.limits.pending {
            return Err(self.busy());
        }
        let id = self.send(ask)?;
        let (answered, reply) = oneshot::channel();
        self.pending.insert(id, answered);
        Ok(Asked { id, reply })
    }

    /// Queues a request of `ask` for the game's input, and gives its id.
    fn send(&mut self, ask: ConsoleAsk) -> Result<RequestId, GameFailure> {
        if self.input.is_none() {
            return Err(GameFailure::NoInput);
        }
        let id = RequestId(self.next);
        self.request.clear();
        Json::write_into(&Request { id, ask }, &mut self.request).expect("a string takes text");
        self.request.push('\n');
        if self.outbox.len() + self.request.len() > self.limits.input_len {
            return Err(self.busy());
        }
        self.next += 1;
        self.outbox.extend(self.request.bytes());
        Ok(id)
    }

    fn busy(&self) -> GameFailure {
        GameFailure::Busy {
            waiting: self.pending.len(),
        }
    }

    /// Starts the game's stop, as MCP's stdio stops a server: its input closed, then, after
    /// `limits.patience`, the OS's end (02-engine-core.md, A game stops as its console's input
    /// ends); `end` hears how it ended.
    fn stop(&mut self, end: Option<oneshot::Sender<GameEnd>>) {
        let kill_at = Instant::now() + self.limits.patience;
        let stop = self.stop.get_or_insert_with(|| PendingStop {
            kill_at,
            killed: false,
            ends: Vec::new(),
        });
        stop.ends.extend(end);
        self.close_input();
    }

    fn close_input(&mut self) {
        self.input = None;
        self.outbox.clear();
    }

    /// The last errors of the game's log, or with none the last lines of its standard error.
    fn last_errors(&self) -> String {
        let errors = self.events.last_errors();
        if errors.is_empty() {
            self.stderr_tail.text()
        } else {
            errors
        }
    }
}

/// Writes what it can of `bytes` to `input` and gives its count, cancel safe as one write is; no
/// answer with no input or nothing to write.
async fn write_some(input: &mut Option<ChildStdin>, bytes: &[u8]) -> io::Result<usize> {
    match input {
        Some(input) if !bytes.is_empty() => input.write(bytes).await,
        _ => future::pending().await,
    }
}

/// Waits until `wake`, and without end for none.
async fn sleep_until(wake: Option<Instant>) {
    match wake {
        Some(wake) => time::sleep_until(wake).await,
        None => future::pending().await,
    }
}
