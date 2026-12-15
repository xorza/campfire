use std::env::VarError;
use std::panic;
use std::sync::Mutex;

use campfire_log::internals::capture;
use campfire_log::{LogLevel, LogLine, LogRecord, LogValue};
use campfire_store::internals::TestDir;
use campfire_threads::ThreadName;
use tracing::{debug, info, subscriber};

use super::*;

const fn case(refused: &FilterRefused) -> &'static str {
    match refused {
        FilterRefused::NotUnicode(_) => "not unicode",
        FilterRefused::NotFilter(_) => "not a filter",
    }
}

#[test]
fn a_variable_that_holds_no_filter_falls_back_and_says_why() {
    let chosen = |value| {
        let chosen = ChosenFilter::of(value, "warn");
        let filter = env_filter(&chosen.directives);
        (filter.to_string(), chosen.refused.as_ref().map(case))
    };
    assert_eq!(chosen(Err(VarError::NotPresent)), ("warn".to_owned(), None));
    assert_eq!(
        chosen(Ok("campfire=debug".to_owned())),
        ("campfire=debug".to_owned(), None)
    );
    assert_eq!(
        chosen(Ok("campfire=loud".to_owned())),
        ("warn".to_owned(), Some("not a filter"))
    );
    let unicode = Err(VarError::NotUnicode(OsString::from("x")));
    assert_eq!(chosen(unicode), ("warn".to_owned(), Some("not unicode")));
    // A default that holds no filter is the code's mistake.
    let broken = panic::catch_unwind(|| ChosenFilter::of(Err(VarError::NotPresent), "x=loud"));
    assert!(broken.is_err());
    // Its report names the case, then the variable's or the filter's own error.
    let refused = ChosenFilter::of(Ok("campfire=loud".to_owned()), "warn").refused;
    let report = ErrorReport::of(&refused.unwrap()).to_string();
    assert!(report.starts_with("the value is no filter: "), "{report}");

    // Extra directives join the filter, an empty one between commas skipped, and one for a
    // target the filter names, the default's here, takes its place; one that does not read
    // adds none of them.
    let added = |value| {
        let mut chosen = ChosenFilter::of(Ok("warn,campfire=debug".to_owned()), "error");
        let refused = chosen.add(value);
        let filter = env_filter(&chosen.directives);
        (filter.to_string(), refused.as_ref().map(case))
    };
    let base = "campfire=debug,warn".to_owned();
    assert_eq!(added(Err(VarError::NotPresent)), (base.clone(), None));
    assert_eq!(
        added(Ok("campfire::frame=trace,,info".to_owned())),
        ("campfire::frame=trace,campfire=debug,info".to_owned(), None)
    );
    assert_eq!(
        added(Ok("campfire::frame=trace,campfire=loud".to_owned())),
        (base.clone(), Some("not a filter"))
    );
    let unicode = Err(VarError::NotUnicode(OsString::from("x")));
    assert_eq!(added(unicode), (base, Some("not unicode")));
}

#[test]
fn a_command_line_reads_or_ends_the_binary_with_its_status() {
    #[derive(Debug, Parser)]
    #[command(name = "tool", version = "1.0")]
    struct Line {
        count: u8,
    }
    let line = |args: &[&str]| ["tool"].iter().chain(args).map(OsString::from).collect();
    let read = |args: &[&str]| {
        let mut read = None;
        let lines = capture(|| read = Some(Logging::command_line::<Line>(line(args))));
        (read.unwrap().map(|line| line.count), lines)
    };
    assert_eq!(read(&["3"]), (Ok(3), vec![]));
    // The version prints `tool 1.0` to standard output, and is no refusal.
    assert_eq!(read(&["--version"]), (Err(ExitStatus::Success), vec![]));

    let (refused, lines) = read(&["300"]);
    assert_eq!(refused, Err(ExitStatus::Usage));
    let [logged] = lines.as_slice() else {
        panic!("{lines:?}");
    };
    let logged = LogLine::parse(logged).unwrap();
    let clap_error = Line::try_parse_from::<Vec<OsString>, _>(line(&["300"])).unwrap_err();
    assert_eq!(logged.level, LogLevel::Error);
    assert_eq!(
        (logged.fields.text("message"), logged.fields.text("error")),
        (
            Some("the command line is refused"),
            Some(clap_error.to_string().as_str())
        )
    );
}

#[test]
fn a_tap_that_starts_sees_a_callsite_every_layer_refused_before() {
    // With no file, a callsite the file's filter passes and the terminal's refuses is no
    // layer's before the tap starts, and the tap's from then on. The terminal's worker, here
    // into a file, writes the one line its filter passes, logged before the tap starts. The
    // counts take each event at Warn and Error, those no layer writes among them.
    let filters = LogFilters {
        terminal: ChosenFilter::parse("warn,elsewhere=off").unwrap(),
        file: ChosenFilter::parse("warn,campfire_logging=debug").unwrap(),
    };
    let tap = LogTap::default();
    let records = Arc::new(Mutex::new(Vec::<LogRecord>::new()));
    let test_dir = TestDir::new();
    let lost = |_: u64| unreachable!("no line is lost");
    let terminal = test_dir.path("terminal");
    let writer =
        StreamWriter::create(ThreadName::fixture("terminal"), &terminal, 1 << 16, lost).unwrap();
    let lines = LogLines(writer.sender());
    let counts = Arc::new(LogCounts::default());
    let logged = Logging::subscriber(&filters, lines, None, &tap, &counts);
    subscriber::with_default(logged, || {
        warn!("shown");
        warn!(target: "elsewhere", "counted, not written");
        error!(target: "elsewhere", "counted, not written");
        let hit = |n: u64| debug!(n, "hit");
        hit(1);
        let taken = Arc::clone(&records);
        tap.start(move |record| taken.lock().unwrap().push(record.clone()));
        hit(2);
        // One the file's filter refuses stays refused.
        info!(target: "elsewhere", "refused");
    });
    assert!(writer.close().is_none());
    assert_eq!(counts.warnings.total(), 2);
    assert_eq!(counts.errors.total(), 1);
    let text = test_dir.read_text(Path::new("terminal"));
    let [line] = text.lines().collect::<Vec<_>>()[..] else {
        panic!("{text}");
    };
    assert!(
        line.ends_with(" WARN campfire_logging::logging::tests: shown"),
        "{line}"
    );
    let records = records.lock().unwrap();
    let [record] = records.as_slice() else {
        panic!("{records:?}");
    };
    assert_eq!(record.text("message"), Some("hit"));
    assert!(record.fields.contains(&("n", LogValue::Unsigned(2))));
}
