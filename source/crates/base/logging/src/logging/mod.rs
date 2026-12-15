use std::env;
use std::ffi::OsString;
use std::io::{self, IsTerminal};
use std::path::Path;
use std::sync::Arc;

use campfire_common::ErrorReport;
use campfire_common::ExitStatus;
use campfire_log::{LogEvent, check_layer, json_lines};
use campfire_store::StreamWriter;
use campfire_threads::Job;
use campfire_vitals::LogCounts;
use clap::Parser;
use tracing::{Subscriber, error, warn};
use tracing_subscriber::filter::{self, Directive, FilterExt, LevelFilter};
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer, Registry, fmt};

use crate::error::FilterRefused;
use crate::log_count_layer::LogCountLayer;
use crate::log_tap::LogTap;
use crate::log_writer::{LinesLost, LogLines, LogStream, LogWriter};
use crate::panic_log::PanicLog;

/// Where a binary logs: to standard error, as text colored only on a terminal, by `RUST_LOG`;
/// and, when `CAMPFIRE_LOG` names a file, also there as JSON lines with their spans, by
/// `CAMPFIRE_LOG_FILTER`, with the directives of `CAMPFIRE_LOG_FILTER_EXTRA` added. Each filter
/// falls back to the binary's default when its variable is not set, and when it holds no filter,
/// which the binary then logs; extra directives that do not read add none, and are logged too.
#[derive(Debug, Clone, Copy)]
pub struct Logging {
    /// The terminal's filter when `RUST_LOG` does not say.
    pub terminal: &'static str,
    /// The file's filter when `CAMPFIRE_LOG_FILTER` does not say.
    pub file: &'static str,
}

/// The bytes of lines each stream's worker holds before a line that comes is dropped: a
/// megabyte, many frames of a busy server's events, so a line is lost only when the disk or the
/// terminal falls far behind.
const LOG_BUFFER: usize = 1 << 20;

/// What a binary holds of its log to the end of `main`: the log file, the terminal, the tap a
/// console starts, and the counts of its events at Warn and Error, which the process's vitals
/// read. The file closes first, so a failure of its last write reaches the terminal.
#[derive(Debug)]
pub struct LogOutputs {
    pub file: LogWriter,
    pub terminal: LogWriter,
    pub tap: LogTap,
    pub counts: Arc<LogCounts>,
}

/// The directives of the terminal's filter and of the file's, each variable read and parsed
/// once: each layer that filters by them makes a filter of its own of them, the file's and the
/// tap's of the same ones, as a filter is no `Clone`.
#[derive(Debug)]
struct LogFilters {
    terminal: Vec<Directive>,
    file: Vec<Directive>,
}

/// The directives of a filter from an environment variable: its own, or the binary's default's
/// when it is not set or holds none, with why it holds none.
#[derive(Debug)]
struct ChosenFilter {
    directives: Vec<Directive>,
    refused: Option<FilterRefused>,
}

impl Logging {
    /// Installs the process's subscriber, and gives the log file and the tap, which the binary
    /// holds to the end of `main`. A log file that cannot be created is logged, and the binary
    /// runs on without it. The tap takes the events the file's filter passes, whether a file is
    /// written or not, and a panic from here on is an event of the log (`PanicLog`).
    pub fn start(self) -> LogOutputs {
        let terminal = ChosenFilter::of(env::var(EnvFilter::DEFAULT_ENV), self.terminal);
        let mut file = ChosenFilter::of(env::var("CAMPFIRE_LOG_FILTER"), self.file);
        let extra_refused = file.add(env::var("CAMPFIRE_LOG_FILTER_EXTRA"));
        let refusals = [
            (EnvFilter::DEFAULT_ENV, terminal.refused),
            ("CAMPFIRE_LOG_FILTER", file.refused),
        ];
        let filters = LogFilters {
            terminal: terminal.directives,
            file: file.directives,
        };
        let counts = Arc::new(LogCounts::default());
        let lost = |stream| {
            let counts = Arc::clone(&counts);
            move |lines| {
                counts.lines_lost.add(lines);
                LinesLost { stream, lines }.log();
            }
        };
        let path = env::var_os("CAMPFIRE_LOG");
        let opened = path
            .as_ref()
            .map(|path| {
                let lost = lost(LogStream::File);
                StreamWriter::create(Job::Log, Path::new(path), LOG_BUFFER, lost)
            })
            .transpose();
        let (writer, failed) = match opened {
            Ok(writer) => (writer, None),
            Err(error) => (None, Some(error)),
        };
        let file = LogWriter::of(LogStream::File, writer);
        let stderr =
            StreamWriter::standard_error(Job::Terminal, LOG_BUFFER, lost(LogStream::Terminal));
        let terminal_lines = LogLines(stderr.sender());
        let terminal = LogWriter::of(LogStream::Terminal, Some(stderr));
        let tap = LogTap::default();
        Self::subscriber(
            &filters,
            terminal_lines.clone(),
            file.lines(),
            &tap,
            &counts,
        )
        .init();
        PanicLog::install([Some(terminal_lines), file.lines()].into_iter().flatten());
        if let Some(error) = failed {
            error!(error = %ErrorReport::of(&error), "CAMPFIRE_LOG names a file that cannot be created");
        }
        for (variable, refused) in refusals {
            if let Some(refused) = refused {
                warn!(variable, error = %ErrorReport::of(&refused), "the variable holds no filter, so the default filters");
            }
        }
        if let Some(refused) = extra_refused {
            warn!(variable = "CAMPFIRE_LOG_FILTER_EXTRA", error = %ErrorReport::of(&refused), "the variable holds no directives, so it adds none");
        }
        LogOutputs {
            file,
            terminal,
            tap,
            counts,
        }
    }

    /// The subscriber of a binary's log: the terminal's text into `terminal` by its filter, the
    /// file's JSON lines by the file's when `file` takes them, the tap by the file's too, once it
    /// started, and the events at Warn and Error into `counts`, whatever the filters pass. It stacks the layers it has and none it lacks, so tracing keeps each
    /// callsite's refusal (02-engine-core.md, The log stacks the layers it has).
    fn subscriber<W: for<'a> MakeWriter<'a> + Send + Sync + 'static>(
        filters: &LogFilters,
        terminal: W,
        file: Option<LogLines>,
        tap: &LogTap,
        counts: &Arc<LogCounts>,
    ) -> impl Subscriber + Send + Sync + use<W> {
        let mut layers: Vec<Box<dyn Layer<Registry> + Send + Sync>> = Vec::with_capacity(5);
        layers.extend(check_layer());
        layers.push(
            LogCountLayer(Arc::clone(counts))
                .with_filter(LevelFilter::WARN)
                .boxed(),
        );
        layers.push(
            fmt::layer()
                .with_writer(terminal)
                .with_ansi(io::stderr().is_terminal())
                .with_filter(filters.terminal())
                .boxed(),
        );
        if let Some(lines) = file {
            layers.push(json_lines(lines).with_filter(filters.file()).boxed());
        }
        // The tap's answer to a callsite changes as it starts, where it has tracing ask each
        // again (`LogTap::start`).
        let started = filter::filter_fn({
            let tap = tap.clone();
            move |_| tap.is_started()
        });
        layers.push(tap.layer().with_filter(started.and(filters.file())).boxed());
        tracing_subscriber::registry().with(layers)
    }

    /// The command line `args`, the program first, as `P` reads it; else the status the binary
    /// exits with: `Success` once clap printed the help or the version asked for to standard
    /// output, `Failure` when it does not print, and `Usage` for a command line clap refuses,
    /// which is logged. A binary reads its command line here once `start` installed the log.
    pub fn command_line<P: Parser>(
        args: impl IntoIterator<Item = OsString>,
    ) -> Result<P, ExitStatus> {
        let output = match P::try_parse_from(args) {
            Ok(line) => return Ok(line),
            Err(error) if error.use_stderr() => {
                error!(error = %error, "the command line is refused");
                return Err(ExitStatus::Usage);
            }
            Err(output) => output,
        };
        match output.print() {
            Ok(()) => Err(ExitStatus::Success),
            Err(error) => {
                error!(error = %ErrorReport::of(&error), "the help or the version does not print");
                Err(ExitStatus::Failure)
            }
        }
    }
}

impl LogFilters {
    fn terminal(&self) -> EnvFilter {
        env_filter(&self.terminal)
    }

    /// A filter of the file's directives: the file's layer and the tap's each take one.
    fn file(&self) -> EnvFilter {
        env_filter(&self.file)
    }
}

/// A filter of `directives`, each in place of an earlier one for the target it names.
fn env_filter(directives: &[Directive]) -> EnvFilter {
    directives
        .iter()
        .cloned()
        .fold(EnvFilter::default(), EnvFilter::add_directive)
}

impl ChosenFilter {
    /// The directives `value`, a variable's, gives: `default`'s when the variable is not set, or
    /// when it holds no filter, with why. A `default` of the code that holds no filter panics,
    /// where `EnvFilter::new` would drop it and filter nothing.
    fn of(value: Result<String, env::VarError>, default: &str) -> Self {
        let refused = match value {
            Err(env::VarError::NotPresent) => None,
            Err(error) => Some(FilterRefused::NotUnicode(error)),
            Ok(text) => match Self::parse(&text) {
                Ok(directives) => {
                    return Self {
                        directives,
                        refused: None,
                    };
                }
                Err(refused) => Some(refused),
            },
        };
        Self {
            directives: Self::parse(default).expect("a default filter of the code is a filter"),
            refused,
        }
    }

    /// Adds the directives `value`, a variable's, holds, each in place of the filter's own for
    /// the target it names: none when the variable is not set, or when one of them does not read,
    /// which it gives.
    fn add(&mut self, value: Result<String, env::VarError>) -> Option<FilterRefused> {
        let text = match value {
            Err(env::VarError::NotPresent) => return None,
            Err(error) => return Some(FilterRefused::NotUnicode(error)),
            Ok(text) => text,
        };
        match Self::parse(&text) {
            Ok(mut directives) => {
                self.directives.append(&mut directives);
                None
            }
            Err(refused) => Some(refused),
        }
    }

    /// The directives of `text`, separated by commas, an empty one between two skipped, as
    /// `EnvFilter` reads a filter.
    fn parse(text: &str) -> Result<Vec<Directive>, FilterRefused> {
        text.split(',')
            .filter(|directive| !directive.is_empty())
            .map(str::parse)
            .collect::<Result<_, _>>()
            .map_err(FilterRefused::NotFilter)
    }
}

#[cfg(test)]
mod tests;
