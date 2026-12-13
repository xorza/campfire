use std::ffi::OsString;

use clap::{Parser, Subcommand};

/// Runs a command of the workspace's that takes several steps, from the workspace's root.
#[derive(Debug, Parser)]
#[command(disable_help_subcommand = true)]
pub(crate) struct CommandLine {
    #[command(subcommand)]
    pub(crate) args: Args,
}

/// What the command line asks for: one command of the xtask.
#[derive(Debug, PartialEq, Eq, Subcommand)]
pub(crate) enum Args {
    /// Formats the code, then lints every target with every feature: after each change
    Check,
    /// Writes the generated files, then runs the tests, those nextest's arguments select
    Test {
        /// A package whose tests alone build and run, beside the two that write the generated
        /// files, before nextest's arguments; with none, the workspace's
        #[arg(long = "in", value_name = "PACKAGE")]
        packages: Vec<String>,
        /// nextest's arguments, as a filter or `--no-capture`
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        nextest: Vec<OsString>,
    },
    /// Writes each package's index and the script API's reference
    Generate,
    /// Runs every check CI runs, to the first failure, or every step where `CI` is set
    Gate,
    /// Builds the LAN check and the processes it starts, then runs it
    Lan,
    /// Builds the shipped binaries in the release profile, each stripped in `target/package`
    /// with its debug info beside it
    Package,
    /// Builds and runs the benches of the crates with one, in as many jobs as the memory holds,
    /// with criterion's arguments
    Benches {
        /// criterion's arguments, as a filter, `--list` or `--exact <id>`
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        criterion: Vec<OsString>,
    },
}

#[cfg(test)]
mod tests;
