use std::ffi::OsString;
use std::path::PathBuf;

/// One step of a command, by the name its line in the run's output gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BuildStep {
    pub(crate) name: String,
    pub(crate) work: StepWork,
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
            }),
        }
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
