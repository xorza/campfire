use std::panic::AssertUnwindSafe;
use std::path::Path;
use std::sync::{Arc, Mutex};

use campfire_log::internals::round_trip;
use campfire_log::{LogLevel, LogLine, json_lines};
use campfire_store::StreamWriter;
use campfire_store::internals::TestDir;
use campfire_threads::{ThreadName, Worker};
use tracing::subscriber;
use tracing_subscriber::layer::SubscriberExt;

use super::*;

#[test]
fn the_event_reads_back_what_it_logs() {
    round_trip(&Panicked {
        text: "boom".to_owned(),
        at: "src/lib.rs:3:5".to_owned(),
        thread: "main".to_owned(),
    });
}

#[test]
fn a_panic_is_logged_and_its_line_written_before_the_hook_before_runs() {
    // Two streams, each a file here, as the terminal and the log file are: the hook waits for
    // each worker.
    let test_dir = Arc::new(TestDir::new());
    let names = ["terminal", "log"];
    let writers = names.map(|name| {
        let lost = |_: u64| unreachable!("no line is lost");
        StreamWriter::create(
            ThreadName::fixture(name),
            &test_dir.path(name),
            1 << 16,
            lost,
        )
        .unwrap()
    });
    // The hook before reads the files as they stand when the log's hook calls it, then runs
    // std's, so a failed assert of this test still prints.
    let written = Arc::new(Mutex::new(Vec::<[String; 2]>::new()));
    let std_hook = panic::take_hook();
    panic::set_hook(Box::new({
        let test_dir = Arc::clone(&test_dir);
        let written = Arc::clone(&written);
        move |info| {
            let texts = names.map(|name| test_dir.read_text(Path::new(name)));
            written.lock().unwrap().push(texts);
            std_hook(info);
        }
    }));
    PanicLog::install(writers.iter().map(|writer| LogLines(writer.sender())));

    let [terminal, file] = writers.each_ref().map(|writer| LogLines(writer.sender()));
    let panic_line = line!() + 5;
    let worker = Worker::start(ThreadName::fixture("panics"), move || {
        let subscriber = tracing_subscriber::registry()
            .with(json_lines(terminal))
            .with(json_lines(file));
        subscriber::with_default(subscriber, || panic!("boom"));
    });
    let passed = panic::catch_unwind(AssertUnwindSafe(|| drop(worker))).unwrap_err();
    assert_eq!(passed.downcast_ref::<&str>(), Some(&"boom"));

    // One hook call, at which each file held the panic's line, whole.
    let written = written.lock().unwrap();
    let [texts] = written.as_slice() else {
        panic!("{written:?}");
    };
    for text in texts {
        let [line] = text.lines().collect::<Vec<_>>()[..] else {
            panic!("{text}");
        };
        assert!(text.ends_with('\n'), "{text}");
        let line = LogLine::parse(line).unwrap();
        assert_eq!(line.level, LogLevel::Error);
        let panicked = line.read::<Panicked>().unwrap().unwrap();
        assert_eq!(
            (panicked.text.as_str(), panicked.thread.as_str()),
            ("boom", "panics")
        );
        // The `panic!` stands at column 49 of its line.
        assert_eq!(panicked.at, format!("{}:{panic_line}:49", file!()));
    }
    for writer in writers {
        assert!(writer.close().is_none());
    }
}
