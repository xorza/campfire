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
    assert_eq!(Native::DEBUG_BUILD_VARS.len(), 1);
    assert_eq!(
        moves,
        [
            tool("strip", "strip", &["-S", "-o", "p/app", "t/release/app"]),
            tool("debug", "ditto", &["t/release/app.dSYM", "p/app.dSYM"]),
        ]
    );
}
