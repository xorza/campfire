use std::ffi::OsString;
use std::path::PathBuf;

/// One step of a command, by the name its line in the run's output gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BuildStep {
    pub(crate) name: String,
    pub(crate) work: StepWork,
}

/// How a process runs against the steps after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StepPace {
    /// It ends before the next step starts.
    InTurn,
    /// Its process runs as the steps after it do, its output beside theirs, and its line comes
    /// once they have ended: a step that mostly waits, as the LAN match on its clock.
    Beside,
}

/// Which processor time a process takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StepPriority {
    /// Only what no other process wants, so a build or a test run leaves a game its frames
    /// (02-engine-core.md, A step runs in the background).
    Background,
    /// The user's, beside the user's own programs: a bench's run, which the background would
    /// leave to every other process's interruptions.
    Normal,
}

/// What a step does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StepWork {
    /// A process: cargo, a program the workspace built, or a tool of the OS.
    Process(StepProcess),
    /// A file copied whole, over the one `to` names.
    Copy { from: PathBuf, to: PathBuf },
    /// A directory made, with each directory above it that is missing.
    MakeDir(PathBuf),
    /// Nothing, for the reason its line gives.
    Skipped { reason: String },
}

/// A process a step starts in the workspace's root, with variables of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StepProcess {
    pub(crate) program: OsString,
    pub(crate) args: Vec<OsString>,
    pub(crate) vars: Vec<StepVar>,
    pub(crate) pace: StepPace,
    pub(crate) priority: StepPriority,
}

/// A variable a step's process takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StepVar {
    pub(crate) name: &'static str,
    pub(crate) value: &'static str,
}

impl BuildStep {
    /// The step `name` that runs `program` with `args`.
    pub(crate) fn process(
        name: impl Into<String>,
        program: impl Into<OsString>,
        args: impl IntoIterator<Item = OsString>,
    ) -> Self {
        Self {
            name: name.into(),
            work: StepWork::Process(StepProcess {
                program: program.into(),
                args: args.into_iter().collect(),
                vars: Vec::new(),
                pace: StepPace::InTurn,
                priority: StepPriority::Background,
            }),
        }
    }

    /// This step run beside the steps after it; a step of no process runs in turn.
    pub(crate) fn beside(mut self) -> Self {
        let StepWork::Process(process) = &mut self.work else {
            panic!("only a process runs beside others");
        };
        process.pace = StepPace::Beside;
        self
    }

    /// This step at the user's priority; a step of no process takes none.
    pub(crate) fn at_normal_priority(mut self) -> Self {
        let StepWork::Process(process) = &mut self.work else {
            panic!("only a process takes a priority");
        };
        process.priority = StepPriority::Normal;
        self
    }

    /// This step with `vars` set for its process; a step of no process takes none.
    pub(crate) fn with_vars(mut self, vars: impl IntoIterator<Item = StepVar>) -> Self {
        let StepWork::Process(process) = &mut self.work else {
            panic!("only a process takes variables");
        };
        process.vars.extend(vars);
        self
    }
}
