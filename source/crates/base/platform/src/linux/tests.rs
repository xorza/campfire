use super::*;

#[test]
fn a_release_binary_gives_its_debug_info_to_the_file_its_os_reads() {
    let moves = Native::debug_moves("app", Path::new("t/release/app"), Path::new("p"));
    let tool = |makes, program, args: &[&str]| SplitMove {
        makes,
        by: MoveBy::Tool {
            program,
            args: args.iter().map(Into::into).collect(),
        },
    };
    assert!(Native::DEBUG_BUILD_VARS.is_empty());
    assert_eq!(
        moves,
        [
            tool(
                "debug",
                "objcopy",
                &["--only-keep-debug", "t/release/app", "p/app.debug"]
            ),
            tool(
                "strip",
                "objcopy",
                &[
                    "--strip-debug",
                    "--add-gnu-debuglink=p/app.debug",
                    "t/release/app",
                    "p/app"
                ]
            ),
        ]
    );
}
