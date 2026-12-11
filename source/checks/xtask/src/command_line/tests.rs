use clap::Parser;

use crate::command_line::{Args, CommandLine};

fn args(line: &[&str]) -> Args {
    CommandLine::try_parse_from(line).unwrap().args
}

#[test]
fn each_command_reads_and_the_tests_take_nextests_arguments_whole() {
    assert_eq!(args(&["xtask", "check"]), Args::Check);
    assert_eq!(args(&["xtask", "generate"]), Args::Generate);
    assert_eq!(args(&["xtask", "gate"]), Args::Gate);
    assert_eq!(args(&["xtask", "lan"]), Args::Lan);
    assert_eq!(args(&["xtask", "package"]), Args::Package);
    assert_eq!(args(&["xtask", "test"]), Args::Test { nextest: vec![] });
    // A flag of nextest's, past the command, is nextest's, not the xtask's.
    assert_eq!(
        args(&["xtask", "test", "-E", "test(swarm)", "--no-capture"]),
        Args::Test {
            nextest: vec!["-E".into(), "test(swarm)".into(), "--no-capture".into()]
        }
    );
    // criterion's arguments are the benches', whole.
    assert_eq!(
        args(&["xtask", "benches", "--exact", "atomic/root/floor_wide"]),
        Args::Benches {
            criterion: vec!["--exact".into(), "atomic/root/floor_wide".into()]
        }
    );
    assert_eq!(
        args(&["xtask", "benches"]),
        Args::Benches { criterion: vec![] }
    );
    assert!(CommandLine::try_parse_from(["xtask"]).is_err());
    assert!(CommandLine::try_parse_from(["xtask", "check", "extra"]).is_err());
    assert!(CommandLine::try_parse_from(["xtask", "bench"]).is_err());
}
