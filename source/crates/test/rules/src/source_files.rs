use std::collections::BTreeMap;
use std::path::Path;

use campfire_store::internals::TestDir;
use campfire_store::{DirEntries, EntryKind, InputFile};
use campfire_threads::Parallel;
use proc_macro2::{TokenStream, TokenTree};
use syn::parse::discouraged::Speculative;
use syn::parse::{ParseStream, Parser};
use syn::{Attribute, Item, Meta};

use crate::examined::Examined;
use crate::parsed_code::ParsedCode;
use crate::source_file::{Gate, SourceFile, quote_text};
use crate::workspace::{FILE_LEN, Workspace};

/// The workspace's Rust sources, as a test of the code's own rules reads them.
#[derive(Debug)]
pub(crate) struct SourceFiles;

impl SourceFiles {
    /// Each `.rs` file under `dir`, a `target` directory left out, in the order of its path, each
    /// with the gate that holds its module: `#[cfg(test)]` where any module on its way has it,
    /// else `internals` where one has that.
    pub(crate) fn under(dir: &Path) -> Vec<SourceFile> {
        let mut found = Vec::new();
        Self::walk(dir, "", &mut found);
        let mut gated: BTreeMap<String, Gate> = BTreeMap::new();
        let modules = Parallel::map(found.len(), |at| found[at].gated_modules());
        for (module, gate) in modules.into_iter().flatten() {
            let held = gated.entry(module).or_insert(gate);
            if gate == Gate::Test {
                *held = gate;
            }
        }
        for file in &mut found {
            // The modules that hold it: its own file's, and each of its directories'.
            let own = file
                .path
                .strip_suffix(".rs")
                .expect("a source is a `.rs` file");
            let dirs = file.path.match_indices('/').map(|(at, _)| &file.path[..at]);
            let gates = dirs
                .chain([own])
                .filter_map(|module| gated.get(module).copied());
            file.gate = gates.min_by_key(|&gate| gate != Gate::Test);
        }
        found
    }

    fn walk(dir: &Path, at: &str, found: &mut Vec<SourceFile>) {
        let entries = DirEntries::read(dir).unwrap_or_else(|error| panic!("{error:?}"));
        for entry in entries {
            let name = entry.name.to_str().expect("a source name is UTF-8");
            let path = if at.is_empty() {
                name.to_owned()
            } else {
                format!("{at}/{name}")
            };
            match entry.kind {
                EntryKind::Dir if name != "target" => {
                    Self::walk(&dir.join(name), &path, found);
                }
                EntryKind::File if Path::new(name).extension().is_some_and(|ext| ext == "rs") => {
                    let text = InputFile::read_text(&dir.join(name), FILE_LEN)
                        .unwrap_or_else(|error| panic!("{error:?}"));
                    found.push(SourceFile::new(path, text));
                }
                _ => {}
            }
        }
    }
}

/// Each gate at the top of `text`, a file's, the rules cannot read, by its line: a `cfg` of `all` that
/// names `test` or `internals` on a module's declaration, an inner `#![cfg]` of either, or a
/// `#[path]` on a module, each of which would leave gated code read as production code
/// (02-engine-core.md, Structural rules).
pub(crate) fn gate_breaches(text: &ParsedCode<'_>) -> Vec<usize> {
    if !text.code.contains('#') {
        return Vec::new();
    }
    let tokens: Vec<TokenTree> = text.tokens().clone().into_iter().collect();
    let names_gate = |meta: &Meta| {
        let text = quote_text(meta);
        meta.path().is_ident("cfg") && (text.contains("test") || text.contains("internals"))
    };
    // A gate of `all` holds its module from production code as a bare gate does, but the
    // rules do not read it; one of `any` or `not` keeps it in some production build, as the
    // rules read it.
    let narrows = |meta: &Meta| {
        names_gate(meta) && Gate::of_meta(meta).is_none() && quote_text(meta).starts_with("all")
    };
    let mut breaches = Vec::new();
    let mut at = 0;
    while at < tokens.len() {
        let mut odd = Vec::new();
        while let [TokenTree::Punct(pound), rest @ ..] = &tokens[at..]
            && pound.as_char() == '#'
        {
            let inner = matches!(rest, [TokenTree::Punct(bang), ..] if bang.as_char() == '!');
            let skip = usize::from(inner);
            let Some(TokenTree::Group(group)) = rest.get(skip) else {
                break;
            };
            let line = pound.span().start().line;
            if let Ok(meta) = syn::parse2::<Meta>(group.stream()) {
                if inner && names_gate(&meta) {
                    breaches.push(line);
                } else if !inner && (narrows(&meta) || meta.path().is_ident("path")) {
                    odd.push(line);
                }
            }
            at += 2 + skip;
        }
        if SourceFile::declared_module(&tokens[at..]).is_some() {
            breaches.extend(odd);
        }
        at += 1;
    }
    breaches
}

pub(crate) fn a_module_is_gated_by_a_bare_cfg_of_test_or_internals(
    workspace: &Workspace,
) -> Examined {
    let found: Vec<String> = workspace
        .sources()
        .iter()
        .flat_map(|file| {
            (file.findings().gate_breaches.iter()).map(move |line| format!("{}:{line}", file.path))
        })
        .collect();
    assert_eq!(found, Vec::<String>::new());
    Examined(workspace.sources().len())
}

/// The group of an import by the crate it names first: the standard library's, another crate's,
/// or this crate's own.
fn import_group(item: &syn::ItemUse) -> u8 {
    let first = match &item.tree {
        syn::UseTree::Path(path) => path.ident.to_string(),
        syn::UseTree::Name(name) => name.ident.to_string(),
        syn::UseTree::Rename(rename) => rename.ident.to_string(),
        syn::UseTree::Glob(_) | syn::UseTree::Group(_) => String::new(),
    };
    match first.as_str() {
        "std" | "core" | "alloc" => 0,
        "crate" | "super" | "self" => 2,
        _ => 1,
    }
}

/// Whether the imports at the top of `text`, those no attribute gates, go the standard
/// library's first, then other crates', then this crate's own.
pub(crate) fn imports_in_order(text: &ParsedCode<'_>) -> bool {
    // Only the items up to the first that is no import are parsed, as the rest of the file is
    // none of the rule's.
    let head = |input: ParseStream<'_>| {
        input.call(Attribute::parse_inner)?;
        let mut groups = Vec::new();
        // Each item is parsed on a fork, so the first item that is no import, or does not parse,
        // ends the head with the imports read before it.
        loop {
            let fork = input.fork();
            let Ok(Item::Use(item)) = fork.parse::<Item>() else {
                break;
            };
            input.advance_to(&fork);
            if item.attrs.is_empty() {
                groups.push(import_group(&item));
            }
        }
        input.parse::<TokenStream>()?;
        Ok(groups)
    };
    head.parse2(text.tokens().clone())
        .map_or(true, |groups: Vec<u8>| groups.is_sorted())
}

pub(crate) fn a_files_imports_go_std_then_other_crates_then_its_own(
    workspace: &Workspace,
) -> Examined {
    let unordered: Vec<&str> = workspace
        .sources()
        .iter()
        .filter(|file| !file.findings().imports_in_order)
        .map(|file| file.path.as_str())
        .collect();
    assert_eq!(unordered, Vec::<&str>::new());
    Examined(workspace.sources().len())
}

#[test]
fn a_files_imports_are_read_in_their_three_groups() {
    let imports_in_order = |code: &str| imports_in_order(&ParsedCode::new("sample.rs", code));
    assert!(imports_in_order(
        "use std::fs;\n\nuse bevy::App;\n\nuse crate::a;\nfn f() {}\n"
    ));
    assert!(imports_in_order("use bevy::App;\nuse super::*;\n"));
    assert!(!imports_in_order("use crate::a;\nuse std::fs;\n"));
    assert!(!imports_in_order("use bevy::App;\nuse core::mem;\n"));
    // A gated import, and one past the first item, are none of the rule's.
    assert!(imports_in_order(
        "use crate::a;\n#[cfg(test)]\nuse std::fs;\nfn f() {}\nuse std::mem;\n"
    ));
    // An item past the imports that does not parse leaves the imports before it read.
    assert!(!imports_in_order(
        "use crate::a;\nuse std::fs;\nfn f() -> {}\n"
    ));
}

#[test]
fn a_gate_the_rules_cannot_read_is_a_breach() {
    // Of each module declaration, a bare `test` or `internals` gate reads, and one of `any` or
    // `not` keeps the module in a production build, as the rules read it; one of `all`, or a
    // `#[path]`, is a breach, and an inner `#![cfg(test)]` too; a `cfg` of neither name, and a
    // gate on an item, are none of the rules' concern.
    let breaches = |text: &str| gate_breaches(&ParsedCode::new("src/lib.rs", text));
    assert_eq!(
        breaches("#[cfg(test)]\nmod a;\n#[cfg(feature = \"internals\")]\nmod b;\n"),
        Vec::<usize>::new()
    );
    assert_eq!(breaches("#[cfg(all(test, unix))]\nmod a;\n"), [1]);
    assert_eq!(
        breaches("#[cfg(any(test, unix))]\nmod a;\n#[cfg(not(test))]\nmod b;\n"),
        Vec::<usize>::new()
    );
    assert_eq!(breaches("#[path = \"x.rs\"]\nmod a;\n"), [1]);
    assert_eq!(breaches("//! A crate.\n#![cfg(test)]\nmod a;\n"), [2]);
    assert_eq!(
        breaches("#[cfg(unix)]\nmod a;\n#[cfg(all(test, unix))]\nfn f() {}\n"),
        Vec::<usize>::new()
    );
}

#[test]
fn a_module_a_gate_holds_is_gated_whole_its_children_with_it() {
    // `lib.rs` gates `harness`, a directory whose child it declares ungated, and `test_dir`, a
    // file, by `internals`, and `fake` and `line`, whose gate shares its line, by `test`;
    // `a.rs` gates `b`, its own child, and `harness/mod.rs` its `checks` by `test`, which wins over
    // the outer `internals`; `kept` and `a` stay production code. A gate in a raw string gates
    // nothing, and a file that is no `.rs` or is under `target` is not listed.
    let test_dir = TestDir::new();
    let gate = "#[cfg(feature = \"internals\")]";
    let test = "#[cfg(test)]";
    test_dir.write(
        "src/lib.rs",
        format!(
            "mod a;\n{gate}\nmod harness;\n{gate}\npub(crate) mod test_dir;\nmod kept;\n{test}\nmod fake;\n{test} mod line;\nconst RAW: &str = r\"\n{test}\nmod kept;\n\";\n"
        ),
    );
    test_dir.write(
        "src/harness/mod.rs",
        format!("mod arena;\n{test}\nmod checks;\n"),
    );
    test_dir.write("src/harness/arena.rs", "");
    test_dir.write("src/harness/checks.rs", "");
    test_dir.write("src/test_dir.rs", "");
    test_dir.write("src/kept.rs", "");
    test_dir.write("src/fake.rs", "");
    test_dir.write("src/line.rs", "");
    test_dir.write("src/a.rs", format!("{gate}\nmod b;\n"));
    test_dir.write("src/a/b.rs", "");
    test_dir.write("src/notes.md", "");
    test_dir.write("target/built.rs", "");
    let gates: Vec<(String, Option<Gate>)> = SourceFiles::under(test_dir.root())
        .into_iter()
        .map(|file| (file.path, file.gate))
        .collect();
    let (internals, test) = (Some(Gate::Internals), Some(Gate::Test));
    let expected = [
        ("src/a/b.rs", internals),
        ("src/a.rs", None),
        ("src/fake.rs", test),
        ("src/harness/arena.rs", internals),
        ("src/harness/checks.rs", test),
        ("src/harness/mod.rs", internals),
        ("src/kept.rs", None),
        ("src/lib.rs", None),
        ("src/line.rs", test),
        ("src/test_dir.rs", internals),
    ]
    .map(|(path, gate)| (path.to_owned(), gate));
    assert_eq!(gates, expected);
}
