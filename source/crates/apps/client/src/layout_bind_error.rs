use campfire_common::DeclaredName;
use thiserror::Error;

/// Why a file of the mode's layouts does not bind them, as the end's file or the shell's.
#[derive(Debug, Error, PartialEq, Eq)]
pub(crate) enum LayoutBindError {
    #[error("the layout `{0}` does not read")]
    NoLayout(DeclaredName),
    #[error("the layout `{layout}` has no window `{window}`")]
    NoWindow {
        layout: DeclaredName,
        window: DeclaredName,
    },
    #[error("the window `{window}` of the layout `{layout}` is no {kind}")]
    Kind {
        layout: DeclaredName,
        window: DeclaredName,
        kind: &'static str,
    },
}
