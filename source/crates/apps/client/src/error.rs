use std::io;

use campfire_bots::BotScriptError;
use campfire_client_files::ClientFileError;
use campfire_common::{DeclaredName, ExitStatus, MapName};
use campfire_host::{KeyFileError, OrderFileError};
use campfire_net_socket::BindError;
use campfire_package::LoadError;
use campfire_package_format::ContentError;
use campfire_runner::TermsError;
use campfire_session::LocalServerError;
use campfire_store::DataDirError;
use campfire_values::{PackagePath, Scalar};
use thiserror::Error;

use crate::hosted_server::error::HostedServerError;

use crate::command_line::error::{ArgsError, UnknownTeam};
use crate::layout_bind_error::LayoutBindError;

/// Why the client's start ends before its window opens: each of its refusals, which the client
/// logs in one place, and its exit code.
#[derive(Debug, Error)]
pub(crate) enum ClientLaunchError {
    /// The command line asked for help, or does not read; its parser printed why.
    #[error("the command line ends the start")]
    CommandLine(ExitStatus),
    #[error("the command line is refused")]
    Args(#[from] ArgsError),
    #[error("the mode does not load")]
    Mode(#[from] LoadError),
    #[error("a bot's orders do not read")]
    BotOrders(#[from] OrderFileError),
    #[error("the orders name what the mode does not have")]
    BotNames(#[from] BotScriptError),
    #[error("the key file does not read")]
    Key(#[from] KeyFileError),
    #[error("the mode has no such team")]
    Team(#[from] UnknownTeam),
    #[error("the data directory does not open")]
    DataDir(#[from] DataDirError),
    #[error("the local server does not start")]
    LocalServer(#[from] LocalServerError),
    #[error("the hosted server does not start")]
    HostedServer(#[from] HostedServerError),
    /// The OS's routes, which give the host's address on its LAN, do not read.
    #[error("the host's address on its LAN does not read")]
    HostAddress(#[source] io::Error),
    /// The OS holds no default route, so the host has no address on a LAN to list.
    #[error("the host has no route out, so no address on a LAN to list")]
    NoHostAddress,
    #[error("the mode does not run at the listing's rate")]
    Rate(#[from] TermsError),
    #[error("the client's socket does not open")]
    Socket(#[from] BindError),
    #[error("the mode's shell does not open")]
    Shell(#[from] ShellLoadError),
}

/// Why the mode's shell does not open: its file or its layout does not read, or does not bind.
#[derive(Debug, Error)]
pub(crate) enum ShellLoadError {
    #[error("the mode's `{path}` does not read")]
    Read {
        path: PackagePath,
        #[source]
        error: Box<ContentError>,
    },
    #[error("the mode's `{path}` is no file the client reads")]
    Decode {
        path: PackagePath,
        #[source]
        error: Box<ClientFileError>,
    },
    #[error("the shell's file does not bind its layout")]
    Bind(#[from] LayoutBindError),
    #[error("the shell's setup picks what the mode does not offer")]
    Setup(#[from] SetupBindError),
    /// The options menu's slider of this window takes values past the shares a setting takes.
    #[error("the options menu's slider `{0}` reaches past the shares a setting takes")]
    Share(DeclaredName),
    #[error("the mode's maps do not list")]
    Maps(#[source] Box<LoadError>),
    /// No map of the mode has a preview, so the setup has none to play on.
    #[error("the mode has no map its setup shows")]
    NoMap,
    #[error("the shell does not find its own program, which plays its matches")]
    Program(#[source] io::Error),
    /// A mission of a campaign of the shell is of this map, which the mode lacks.
    #[error("a campaign's mission is of the map `{0}`, which the mode lacks")]
    CampaignMap(MapName),
    #[error("the shell's campaigns play at what the mode does not offer")]
    Campaign(#[source] SetupBindError),
}

/// What the setup of a match names that its mode does not offer.
#[derive(Debug, Error, PartialEq, Eq)]
pub(crate) enum SetupBindError {
    #[error("the bot `{0}`")]
    Bot(DeclaredName),
    #[error("the choice `{0}`")]
    Choice(DeclaredName),
    #[error("the value `{value}` of the choice `{choice}`")]
    Value {
        choice: DeclaredName,
        value: DeclaredName,
    },
    #[error("the team `{0}`")]
    Team(DeclaredName),
    #[error("the option `{0}`")]
    Option(DeclaredName),
    #[error("the value `{value}` of the option `{option}`")]
    OptionValue { option: DeclaredName, value: Scalar },
    /// The option's rows, of a combo box's values, are none.
    #[error("a row of the option `{0}`")]
    NoRow(DeclaredName),
}

impl ClientLaunchError {
    /// The exit code it ends the start with: a usage error's for what the command line names
    /// wrong, a failure's for what does not read, open or start.
    pub(crate) const fn status(&self) -> ExitStatus {
        match self {
            Self::CommandLine(status) => *status,
            Self::Args(_) | Self::BotNames(_) | Self::Team(_) | Self::Rate(_) => ExitStatus::Usage,
            Self::Mode(_)
            | Self::BotOrders(_)
            | Self::Key(_)
            | Self::DataDir(_)
            | Self::LocalServer(_)
            | Self::HostedServer(_)
            | Self::HostAddress(_)
            | Self::NoHostAddress
            | Self::Socket(_)
            | Self::Shell(_) => ExitStatus::Failure,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn a_launch_error_ends_with_its_status() {
        let team = UnknownTeam(DeclaredName::new("north").unwrap());
        let locked = DataDirError::Locked {
            path: PathBuf::from("data"),
        };
        for (error, status) in [
            (
                ClientLaunchError::CommandLine(ExitStatus::Success),
                ExitStatus::Success,
            ),
            (
                ClientLaunchError::Args(ArgsError::ClientPlayerSlot),
                ExitStatus::Usage,
            ),
            (
                ClientLaunchError::Args(ArgsError::ReportData),
                ExitStatus::Usage,
            ),
            (ClientLaunchError::Team(team), ExitStatus::Usage),
            (ClientLaunchError::DataDir(locked), ExitStatus::Failure),
            (ClientLaunchError::NoHostAddress, ExitStatus::Failure),
        ] {
            assert_eq!(error.status(), status, "{error}");
        }
    }
}
