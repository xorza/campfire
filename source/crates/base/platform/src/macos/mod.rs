use std::path::Path;

use crate::debug_split::{BuildVar, MoveBy, SplitMove};
use crate::os::Native;

impl Native {
    /// Cargo packs each binary's debug info into a `.dSYM` beside it.
    pub(crate) const DEBUG_BUILD_VARS: &[BuildVar] = &[BuildVar {
        name: "CARGO_PROFILE_RELEASE_SPLIT_DEBUGINFO",
        value: "packed",
    }];

    /// `strip -S` of the binary into `out`, and its `.dSYM` copied beside it by `ditto`, which
    /// copies a bundle whole.
    pub(crate) fn debug_moves(name: &str, built: &Path, out: &Path) -> Vec<SplitMove> {
        let bundle = format!("{name}.dSYM");
        vec![
            SplitMove {
                makes: "strip",
                by: MoveBy::Tool {
                    program: "strip",
                    args: vec![
                        "-S".into(),
                        "-o".into(),
                        out.join(name).into(),
                        built.into(),
                    ],
                },
            },
            SplitMove {
                makes: "debug",
                by: MoveBy::Tool {
                    program: "ditto",
                    args: vec![
                        built.with_file_name(&bundle).into(),
                        out.join(&bundle).into(),
                    ],
                },
            },
        ]
    }
}

#[cfg(test)]
mod tests;
