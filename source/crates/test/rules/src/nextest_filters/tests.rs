use super::*;

/// The crate `p`, of `manifest`, whose sources are `files`, each by its path in the crate and
/// its text: its tests.
fn tests_of(manifest: &str, files: &[(&str, &str)]) -> Vec<TestId> {
    let manifest = CargoManifest::parse(manifest);
    let sources: Vec<SourceFile> = (files.iter())
        .map(|(path, text)| SourceFile::new(format!("crates/p/{path}"), *text))
        .collect();
    let by_path: BTreeMap<&str, &SourceFile> = (files.iter().zip(&sources))
        .map(|((path, _), file)| (*path, file))
        .collect();
    let mut tests = Vec::new();
    TestId::of_crate(&manifest, &by_path, &mut tests);
    tests.sort_unstable();
    tests
}

fn id(binary: &str, path: &str) -> TestId {
    TestId {
        package: "p-q".to_owned(),
        binary: binary.to_owned(),
        path: path.to_owned(),
    }
}

#[test]
fn a_crates_tests_are_named_by_their_targets_module_trees() {
    // The library's tree reaches `a`, its child `a/b.rs` and the inline `tests` there; the
    // binary's own `command_line`; the platform's `os`, at each file its `path`s name; the named
    // test target's `runner/mod.rs` and its child. A file no tree reaches, `src/orphan.rs`, and a
    // test function inside a function hold no test.
    let named = "[package]\nname = \"p-q\"\nautotests = false\n\n[[test]]\nname = \"tests\"\npath = \"tests/mod.rs\"\n";
    let files = [
        (
            "src/lib.rs",
            "mod a;\n#[cfg_attr(unix, path = \"unix.rs\")]\n#[cfg_attr(windows, path = \"windows.rs\")]\nmod r#os;\n#[test]\nfn top() {}\n",
        ),
        ("src/unix.rs", "#[test]\nfn u() {}\n"),
        ("src/windows.rs", "#[test]\nfn r#v() {}\n"),
        (
            "src/a.rs",
            "mod b;\n#[test]\nfn x() { #[test]\nfn inner() {} }\n",
        ),
        (
            "src/a/b.rs",
            "#[cfg(test)]\nmod tests {\n    #[test]\n    fn y() {}\n    fn helper() {}\n}\n",
        ),
        ("src/main.rs", "mod command_line;\n"),
        ("src/command_line.rs", "#[test]\nfn z() {}\n"),
        ("src/orphan.rs", "#[test]\nfn lost() {}\n"),
        ("tests/mod.rs", "mod runner;\n"),
        ("tests/runner/mod.rs", "mod sweep;\n"),
        ("tests/runner/sweep.rs", "#[test]\nfn w() {}\n"),
        ("tests/stray.rs", "#[test]\nfn s() {}\n"),
    ];
    assert_eq!(
        tests_of(named, &files),
        [
            id("p-q", "command_line::z"),
            id("p_q", "a::b::tests::y"),
            id("p_q", "a::x"),
            id("p_q", "os::u"),
            id("p_q", "os::v"),
            id("p_q", "top"),
            id("tests", "runner::sweep::w"),
        ]
    );
    // With cargo's default of autotests, each file at `tests/`'s top and each `tests/<name>/main.rs`
    // is a target of its own, but for a file a `[[test]]` names.
    let auto =
        "[package]\nname = \"p-q\"\n\n[[test]]\nname = \"alloc\"\npath = \"tests/alloc/main.rs\"\n";
    let files = [
        ("tests/console.rs", "#[test]\nfn c() {}\n"),
        ("tests/net/main.rs", "mod fixtures;\n"),
        ("tests/net/fixtures/mod.rs", "#[test]\nfn f() {}\n"),
        ("tests/alloc/main.rs", "#[test]\nfn a() {}\n"),
    ];
    assert_eq!(
        tests_of(auto, &files),
        [
            id("alloc", "a"),
            id("console", "c"),
            id("net", "fixtures::f"),
        ]
    );
}

#[test]
fn a_filter_reads_into_its_sides_and_each_alternative_of_its_path() {
    let segment = |text: &str| PathMatch::Segment(text.to_owned());
    let prefix = |text: &str| PathMatch::Prefix(text.to_owned());
    let exact = |text: &str| PathMatch::Exact(text.to_owned());
    let contains = |text: &str| PathMatch::Contains(text.to_owned());
    assert_eq!(PathMatch::of("=a::b"), [exact("a::b")]);
    assert_eq!(PathMatch::of("every_flaw"), [contains("every_flaw")]);
    assert_eq!(PathMatch::of("/every_flaw/"), [contains("every_flaw")]);
    assert_eq!(PathMatch::of("/(^|::)m::/"), [segment("m::")]);
    assert_eq!(
        PathMatch::of("/^s::t::(one|two)/"),
        [prefix("s::t::one"), prefix("s::t::two")]
    );
    assert_eq!(
        PathMatch::of("/^(a::x|b::y)$/"),
        [exact("a::x"), exact("b::y")]
    );
    // A regular expression's operator outside its one group is a form the rule does not read.
    assert!(std::panic::catch_unwind(|| PathMatch::of("/^a.*b/")).is_err());
    assert!(std::panic::catch_unwind(|| PathMatch::of("/a$/")).is_err());
    // A side's own parentheses come off, and a `|` inside a term's splits nothing.
    let sides = FilterSide::of("(package(=p-q) & binary(=tests) & test(=a)) | test(/^(b|c)$/)");
    assert_eq!(
        sides,
        [
            FilterSide {
                package: Some("p-q".to_owned()),
                binary: Some("tests".to_owned()),
                paths: vec![exact("a")],
            },
            FilterSide {
                package: None,
                binary: None,
                paths: vec![exact("b"), exact("c")],
            },
        ]
    );
    // Each side and each alternative selects a test of its package and binary, or is found: the
    // library's `a::x` is no test of the binary `tests`, and no test is `c`; a side that names no
    // test selects each test of its package.
    let tests = [id("p_q", "a::x"), id("tests", "runner::w"), id("p_q", "b")];
    let unmatched = |filter: &str| -> Vec<Option<PathMatch>> {
        (FilterSide::of(filter).iter())
            .flat_map(|side| {
                side.unmatched(&tests)
                    .into_iter()
                    .map(Option::<&PathMatch>::cloned)
            })
            .collect()
    };
    assert_eq!(
        unmatched("package(=p-q) & binary(=tests) & test(=a::x)"),
        [Some(exact("a::x"))]
    );
    assert_eq!(unmatched("package(=p-q) & binary(=p_q) & test(=a::x)"), []);
    assert_eq!(unmatched("test(/^(b|c)$/)"), [Some(exact("c"))]);
    assert_eq!(unmatched("test(/(^|::)w/) | package(=p-q)"), []);
    assert_eq!(unmatched("package(=gone)"), [None]);
    assert_eq!(unmatched("test(/(^|::)unner/)"), [Some(segment("unner"))]);
}
