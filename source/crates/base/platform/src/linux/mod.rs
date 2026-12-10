use std::ffi::OsString;
use std::path::Path;

use crate::debug_split::{BuildVar, MoveBy, SplitMove};
use crate::os::Native;

impl Native {
    /// Linux and the other Unix systems keep the debug info in the binary, which `objcopy` then
    /// moves out: Cargo's packed split keeps skeleton DWARF in the binary, so a strip of it
    /// orphans the `.dwp`.
    pub(crate) const DEBUG_BUILD_VARS: &[BuildVar] = &[];

    /// `objcopy --only-keep-debug` into `<name>.debug`, then `--strip-debug` with a GNU debug
    /// link to that file, as GDB and the distributions' debuginfo packages read it.
    pub(crate) fn debug_moves(name: &str, built: &Path, out: &Path) -> Vec<SplitMove> {
        let debug = out.join(format!("{name}.debug"));
        let mut link = OsString::from("--add-gnu-debuglink=");
        link.push(&debug);
        vec![
            SplitMove {
                makes: "debug",
                by: MoveBy::Tool {
                    program: "objcopy",
                    args: vec!["--only-keep-debug".into(), built.into(), debug.into()],
                },
            },
            SplitMove {
                makes: "strip",
                by: MoveBy::Tool {
                    program: "objcopy",
                    args: vec![
                        "--strip-debug".into(),
                        link,
                        built.into(),
                        out.join(name).into(),
                    ],
                },
            },
        ]
    }
}

#[cfg(test)]
mod tests;
