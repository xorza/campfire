use campfire_common::{PlayerSlot, Tick};
use campfire_host::MatchStarted;
use campfire_protocol::InputSeq;

use super::*;

#[test]
fn a_log_drops_its_unfinished_last_line_and_names_a_line_it_cannot_read() {
    let started = r#"{"level":"INFO","target":"t","fields":{"message":"the match started","player_slot":1,"start_tick":5}}"#;
    let text = format!("{started}\n{}", &started[..20]);
    let log = ProcessLog::parse(Process::Bot(0), text.as_bytes()).unwrap();
    assert_eq!(log.lines().len(), 1);
    // A last line cut inside a character, the first two of the three bytes of `€`, goes too,
    // before the text is read.
    let cut = [format!("{started}\n").as_bytes(), &[0xe2, 0x82]].concat();
    assert_eq!(
        ProcessLog::parse(Process::Bot(0), &cut)
            .unwrap()
            .lines()
            .len(),
        1
    );
    assert_eq!(
        log.read_all::<MatchStarted>().unwrap(),
        [MatchStarted {
            player_slot: PlayerSlot::new(1),
            start_tick: 5
        }]
    );
    // The event of the second line has a field that does not read.
    let flawed = started.replace(r#""player_slot":1"#, r#""player_slot":"one""#);
    let log =
        ProcessLog::parse(Process::Bot(0), format!("{started}\n{flawed}\n").as_bytes()).unwrap();
    // The first event reads, whatever follows it.
    assert_eq!(
        log.first::<MatchStarted>()
            .unwrap()
            .map(|started| started.player_slot),
        Some(PlayerSlot::new(1))
    );
    assert!(
        ProcessLog::empty(Process::Server)
            .first::<MatchStarted>()
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        log.read_all::<MatchStarted>(),
        Err(CheckError::Event {
            process: Process::Bot(0),
            line: 2,
            ..
        })
    ));
    // A line that is not JSON fails the parse, by its number.
    assert!(matches!(
        ProcessLog::parse(Process::Server, format!("{started}\n{{\n").as_bytes()),
        Err(CheckError::Event {
            process: Process::Server,
            line: 2,
            ..
        })
    ));
    assert!(
        ProcessLog::parse(Process::Server, b"")
            .unwrap()
            .lines()
            .is_empty()
    );
}

#[test]
fn a_bot_keeps_the_orders_it_sent_but_the_last_each_resume_discarded() {
    let sent = |seq: u64, stamp: u64, orders: usize| {
        format!(
            r#"{{"level":"DEBUG","target":"t","fields":{{"message":"{}","player_slot":0,"seq":{seq},"stamp":{stamp},"orders":{orders}}}}}"#,
            OrdersSent::MESSAGE
        )
    };
    let discarded = |count: u64| {
        format!(
            r#"{{"level":"WARN","target":"t","fields":{{"message":"{}","player_slot":0,"count":{count}}}}}"#,
            InputsDiscarded::MESSAGE
        )
    };
    // 2 orders at 20, seqs 0 and 1, and 1 at 50, seq 2, then a resume that drops 2 inputs: the
    // order at 50 and the second at 20. Then 1 at 60, seq 1 again, as the chain was cut back, and
    // a resume that drops 5, more than it holds: none stays.
    let lines = [sent(0, 20, 2), sent(2, 50, 1), discarded(2), sent(1, 60, 1)];
    let log = ProcessLog::parse(
        Process::Bot(0),
        format!("{}\n", lines.join("\n")).as_bytes(),
    )
    .unwrap();
    let kept = |seq, stamp, orders| OrdersSent {
        player_slot: PlayerSlot::new(0),
        seq: InputSeq::new(seq),
        stamp: Tick::new(stamp),
        orders,
    };
    assert_eq!(log.kept_orders().unwrap(), [kept(0, 20, 1), kept(1, 60, 1)]);
    let all = [lines.join("\n"), discarded(5)].join("\n");
    let log = ProcessLog::parse(Process::Bot(0), format!("{all}\n").as_bytes()).unwrap();
    assert_eq!(log.kept_orders().unwrap(), []);
}
