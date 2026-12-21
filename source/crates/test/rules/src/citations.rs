use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

use campfire_store::{DirEntries, PathError, ReadError};

use crate::examined::Examined;
use crate::source_file::SourceFile;
use crate::workspace::{Workspace, source};

/// Whether `file` is a Markdown document.
fn is_markdown(file: &SourceFile) -> bool {
    Path::new(&file.path)
        .extension()
        .is_some_and(|extension| extension == "md")
}

/// The text of `file` as a citation is scanned in it: a Markdown document's wrapped lines
/// joined, so a citation a bullet wraps reads whole, and any other file's comments' lines.
fn scanned(file: &SourceFile) -> String {
    if is_markdown(file) {
        let lines: Vec<&str> = file.text.lines().map(str::trim_start).collect();
        lines.join(" ")
    } else {
        joined(&file.text)
    }
}

/// `text` with each comment's lines joined, so a citation a comment wraps reads whole.
fn joined(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut lines = text.lines();
    if let Some(first) = lines.next() {
        out.push_str(first);
    }
    for line in lines {
        let trimmed = line.trim_start();
        let rest = ["//!", "///", "//", "#"]
            .iter()
            .find_map(|lead| trimmed.strip_prefix(lead));
        if let Some(rest) = rest {
            out.push(' ');
            out.push_str(rest.trim_start());
        } else {
            out.push('\n');
            out.push_str(line);
        }
    }
    out
}

/// A citation of a design's decision, by its document and title; the title empty for a whole
/// document.
#[derive(Debug)]
struct Citation {
    document: String,
    title: String,
}

/// Each citation in `text`, `(<document>.md, <title>)` or `(<document>.md)`, several in one
/// parenthesis apart by `; `.
fn citations(text: &str) -> Vec<Citation> {
    let mut found = Vec::new();
    for (at, _) in text.match_indices('(') {
        // A Markdown link's target is a path, not a citation.
        if text[..at].ends_with(']') {
            continue;
        }
        let rest = &text[at + 1..];
        let Some(end) = rest.find(')') else {
            continue;
        };
        let inner = &rest[..end];
        let names_a_document = |part: &str| {
            let document = part.split(", ").next().unwrap_or_default();
            Path::new(document)
                .extension()
                .is_some_and(|extension| extension == "md")
                && document
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c))
        };
        if !names_a_document(inner) {
            continue;
        }
        for part in inner.split("; ") {
            let (document, title) = part.split_once(", ").unwrap_or((part, ""));
            found.push(Citation {
                document: document.to_owned(),
                title: title.to_owned(),
            });
        }
    }
    found
}

/// The titles a design document holds, the bold leads of its bullets that never close, the
/// titles no citation can name, as a `;` parts two citations and a parenthesis ends one, and
/// the anchor of each of its headings, which a link names: a second heading of one text takes
/// `-1` after it, a third `-2`.
#[derive(Debug)]
struct Titles {
    titles: Vec<String>,
    unclosed: Vec<String>,
    uncitable: Vec<String>,
    anchors: BTreeSet<String>,
}

/// The anchor of the heading `heading`, as a renderer of Markdown names it: in lowercase, each
/// character that is no letter, digit, space, `-` or `_` removed, and each space a `-`.
fn anchor(heading: &str) -> String {
    let kept = heading
        .chars()
        .filter(|c| c.is_alphanumeric() || [' ', '-', '_'].contains(c));
    kept.flat_map(char::to_lowercase)
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

/// The text of the heading `line` is, of a Markdown document: one to six `#`, then a space; none
/// for any other line, as an attribute of a sample of code.
fn heading(line: &str) -> Option<&str> {
    let text = line.trim_start_matches('#');
    let level = line.len() - text.len();
    let parted = text.is_empty() || text.starts_with(' ');
    ((1..=6).contains(&level) && parted).then(|| text.trim())
}

/// Whether `line` opens or closes a fenced block of a Markdown document, whose lines are no
/// heading and no bullet.
fn is_fence(line: &str) -> bool {
    line.trim_start().starts_with("```")
}

/// The titles of `text`, a design document: each heading, and each bold lead of a bullet, nested
/// or not, with no stop or comma after it, read over the bullet's lines to its first blank line,
/// bullet, heading or fence, so a lead that wraps reads whole; a fenced block holds none.
fn titles(text: &str) -> Titles {
    let mut found = Titles {
        titles: Vec::new(),
        unclosed: Vec::new(),
        uncitable: Vec::new(),
        anchors: BTreeSet::new(),
    };
    let mut lines = text.lines().peekable();
    let mut fenced = false;
    while let Some(line) = lines.next() {
        if is_fence(line) {
            fenced = !fenced;
        }
        if fenced {
            continue;
        }
        if let Some(heading) = heading(line) {
            let named = anchor(heading);
            let mut again = 0_u32;
            let mut taken = named.clone();
            while !found.anchors.insert(taken) {
                again += 1;
                taken = format!("{named}-{again}");
            }
            found.titles.push(heading.to_owned());
            continue;
        }
        let Some(lead) = line.trim_start().strip_prefix("- **") else {
            continue;
        };
        let mut bullet = lead.to_owned();
        while let Some(next) = lines.next_if(|next| {
            let ends = heading(next).is_some() || is_fence(next);
            let next = next.trim_start();
            !next.is_empty() && !next.starts_with("- ") && !ends
        }) {
            bullet.push(' ');
            bullet.push_str(next.trim_start());
        }
        match bullet.split_once("**") {
            Some((title, _)) => {
                let title = title.trim_end_matches(['.', ',', ';']).to_owned();
                if title.contains([';', '(', ')']) {
                    found.uncitable.push(title.clone());
                }
                found.titles.push(title);
            }
            None => found.unclosed.push(bullet),
        }
    }
    found
}

/// Each citation of `files`, by the file that holds it, that names no document `documents` holds,
/// or a title its document lacks; and each mention of a design by its number, the old form.
fn broken(files: &[&SourceFile], documents: &BTreeMap<String, Option<Titles>>) -> Vec<String> {
    let mut found = Vec::new();
    for (document, titles) in documents {
        for lead in titles.iter().flat_map(|titles| &titles.unclosed) {
            found.push(format!(
                "{document}: a bold lead that never closes: {lead:?}"
            ));
        }
        for title in titles.iter().flat_map(|titles| &titles.uncitable) {
            found.push(format!("{document}: a title no citation names: {title:?}"));
        }
    }
    for source in files {
        let file = &source.path;
        let text = scanned(source);
        for Citation { document, title } in citations(&text) {
            match documents.get(&document) {
                Some(Some(titles)) if title.is_empty() || titles.titles.contains(&title) => {}
                Some(Some(_)) => found.push(format!("{file}: {document} holds no {title:?}")),
                _ => found.push(format!("{file}: no {document}")),
            }
        }
        if numbered_decisions(&text) {
            found.push(format!("{file}: a decision cited by its number"));
        }
        let lower = text.to_lowercase();
        for (at, _) in lower.match_indices("design ") {
            let digits = &lower.as_bytes()[at + 7..];
            if digits.len() >= 2 && digits[..2].iter().all(u8::is_ascii_digit) {
                found.push(format!("{file}: a design cited by its number"));
            }
        }
    }
    found
}

/// Whether `text` cites a decision by its number, `(D7)`, as a plan names its decisions, alone
/// or among the parts of a parenthesis.
fn numbered_decisions(text: &str) -> bool {
    text.match_indices('(').any(|(at, _)| {
        let rest = &text[at + 1..];
        let inner = rest.find(')').map_or("", |end| &rest[..end]);
        inner.split("; ").any(|part| {
            part.strip_prefix('D').is_some_and(|number| {
                !number.is_empty() && number.chars().all(|c| c.is_ascii_digit())
            })
        })
    })
}

/// The titles of the document at `document`, a design document's path relative to
/// `docs/design/` or the repository's root, as `AGENTS.md`'s; none for a path that names no
/// document of `workspace`'s texts.
fn document(workspace: &Workspace, document: &str) -> Option<Titles> {
    let path = if document.starts_with("docs/design/") || document == "AGENTS.md" {
        document.to_owned()
    } else {
        format!("docs/design/{document}")
    };
    Some(titles(&workspace.text(&path)?.text))
}

pub(crate) fn a_citation_names_a_decision_its_document_holds(workspace: &Workspace) -> Examined {
    // This file's own samples break the rule on purpose.
    // Every other text file of the repository cites the design too, its documents, its notes and
    // its manifests among them; the walk reads them, so a moved tree fails.
    let texts = workspace.texts();
    let mut files: Vec<&SourceFile> = workspace
        .sources()
        .iter()
        .filter(|file| file.path != "crates/test/rules/src/citations.rs")
        .collect();
    let design = texts
        .iter()
        .filter(|file| file.path.starts_with("docs/design/"))
        .count();
    assert!(design > 20, "{design} documents");
    files.extend(texts);
    let mut documents = BTreeMap::new();
    for file in &files {
        for Citation {
            document: cited, ..
        } in citations(&scanned(file))
        {
            documents
                .entry(cited.clone())
                .or_insert_with(|| document(workspace, &cited));
        }
    }
    assert_eq!(broken(&files, &documents), Vec::<String>::new());
    Examined(files.len())
}

/// A link of a Markdown document to a file of the repository: its path from the document's
/// folder, empty for the document itself, and the anchor it names there, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DocLink<'a> {
    path: &'a str,
    anchor: Option<&'a str>,
}

/// The links of `text`, a Markdown document's, to files of the repository: each `](target)`
/// that names no scheme and holds no space, as prose in a parenthesis does.
fn relative_links(text: &str) -> Vec<DocLink<'_>> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("](") {
        rest = &rest[at + 2..];
        let Some(end) = rest.find(')') else {
            break;
        };
        let target = &rest[..end];
        let (path, anchor) = match target.split_once('#') {
            Some((path, anchor)) => (path, Some(anchor)),
            None => (target, None),
        };
        let outside = path.contains("://") || path.starts_with("mailto:");
        let names = !path.is_empty() || anchor.is_some();
        if names && !target.contains(char::is_whitespace) && !outside {
            found.push(DocLink { path, anchor });
        }
    }
    found
}

/// `path` with each `..` taking the component before it away, as a link's path resolves.
fn lexical(path: &Path) -> PathBuf {
    let mut resolved = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                resolved.pop();
            }
            Component::CurDir => {}
            other => resolved.push(other),
        }
    }
    resolved
}

/// Each link of `documents`, Markdown documents by their paths from the repository's root, as
/// `<document>: <target>`, that names a file `exists` holds none of, or an anchor its target
/// does not hold, of a target that is one of `documents`, the document itself for an empty
/// path.
fn broken_links(documents: &[&SourceFile], mut exists: impl FnMut(&Path) -> bool) -> Vec<String> {
    let mut anchors: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    let mut broken = Vec::new();
    for file in documents {
        let folder = Path::new(&file.path)
            .parent()
            .expect("a document stands in a folder");
        for DocLink { path, anchor } in relative_links(&file.text) {
            let target = if path.is_empty() {
                PathBuf::from(&file.path)
            } else {
                lexical(&folder.join(path))
            };
            let named = match anchor {
                Some(anchor) => format!("{path}#{anchor}"),
                None => path.to_owned(),
            };
            if !exists(&target) {
                broken.push(format!("{}: {named}", file.path));
                continue;
            }
            if let Some(anchor) = anchor
                && let Some(linked) =
                    (documents.iter()).find(|document| Path::new(&document.path) == target)
            {
                let held = anchors
                    .entry(&linked.path)
                    .or_insert_with(|| titles(&linked.text).anchors);
                if !held.contains(anchor) {
                    broken.push(format!("{}: {named}", file.path));
                }
            }
        }
    }
    broken
}

pub(crate) fn a_documents_link_names_a_file(workspace: &Workspace) -> Examined {
    // Every Markdown document of the repository, each link resolved from its document's folder,
    // its target looked up in its folder's listing, each folder listed once, and its anchor
    // among its target's headings' (AGENTS.md, Documents).
    let root = source().join("..");
    let documents: Vec<&SourceFile> = workspace
        .texts()
        .iter()
        .filter(|file| is_markdown(file))
        .collect();
    assert!(documents.iter().any(|file| file.path == "AGENTS.md"));
    let mut listed: BTreeMap<PathBuf, BTreeSet<OsString>> = BTreeMap::new();
    let exists = |target: &Path| {
        let (Some(parent), Some(name)) = (target.parent(), target.file_name()) else {
            return false;
        };
        let names = listed.entry(parent.to_owned()).or_insert_with(|| {
            match DirEntries::read(&root.join(parent)) {
                Ok(entries) => entries.into_iter().map(|entry| entry.name).collect(),
                Err(PathError {
                    error: ReadError::Missing,
                    ..
                }) => BTreeSet::new(),
                Err(error) => panic!("{error:?}"),
            }
        });
        names.contains(name)
    };
    assert_eq!(broken_links(&documents, exists), Vec::<String>::new());
    Examined(documents.len())
}

#[test]
fn each_broken_citation_is_found() {
    // A sample: a whole document, a title a wrapped comment holds, two in one parenthesis, a
    // title its bullet wraps, a nested bullet's, a missing title, a missing document, a link that
    // is no citation, and the old form, a title a trailing `;` ends; and a lead that never closes,
    // and two titles no citation can name.
    let sample = "/// As (a.md) says, and (a.md, One title; a.md, Two\n/// title), not (a.md, Three) \
                  nor (b.md, One title); [a link](a.md#one-title); [a path](c.md); design 02, D1. \
                  (a.md, A long wrapped title) (a.md, Nested) (D7) (a.md, Ends)\nfn f() {}\n";
    let documents = BTreeMap::from([
        (
            "a.md".to_owned(),
            Some(titles(
                "# A\n\n- **One title.** Text.\n- **Two title,** text.\n- **A long\n  wrapped \
                 title.** Text.\n  - **Nested.** Text.\n- **Never closed. Text.\n\n- **Four.** x\n\
                 - **Ends;** x\n- **One; two.** x\n- **Wallet (NWC).** x\n",
            )),
        ),
        ("b.md".to_owned(), None),
    ]);
    assert_eq!(
        broken(&[&SourceFile::new("s.rs", sample)], &documents),
        [
            "a.md: a bold lead that never closes: \"Never closed. Text.\"",
            "a.md: a title no citation names: \"One; two\"",
            "a.md: a title no citation names: \"Wallet (NWC)\"",
            "s.rs: a.md holds no \"Three\"",
            "s.rs: no b.md",
            "s.rs: a decision cited by its number",
            "s.rs: a design cited by its number",
        ]
    );
}

#[test]
fn a_link_is_a_path_and_prose_is_none() {
    // A sample: a path, one up with an anchor, an anchor alone, a web link, and a bracket and
    // a parenthesis that hold prose, not a link.
    let sample = "[a](b.md) and [c](../d/e.md#x), [f](#g), [h](https://i.org/j), [k] (l), \
                  a[m](n o), [p]()";
    let link = |path, anchor| DocLink { path, anchor };
    assert_eq!(
        relative_links(sample),
        [
            link("b.md", None),
            link("../d/e.md", Some("x")),
            link("", Some("g"))
        ]
    );
    assert_eq!(
        lexical(Path::new("docs/design/04-capabilities/../../research/x.md")),
        Path::new("docs/research/x.md")
    );
}

#[test]
fn a_heading_is_named_by_its_anchor_and_a_link_to_none_is_found() {
    assert_eq!(anchor("Testing and diagnostics"), "testing-and-diagnostics");
    assert_eq!(
        anchor("A dated beta until stable 1.100, planned"),
        "a-dated-beta-until-stable-1100-planned"
    );
    assert_eq!(anchor("`Share` of a_b — Ünïts"), "share-of-a_b--ünïts");
    // A document of two headings of one text, and one of another: the second takes `-1`. A
    // line of a fenced block is no heading and no bullet, nor is a `#` that no space follows,
    // and a fence ends a bullet's lead.
    let held = titles(
        "# One title\n\ntext\n\n## Two\n\n## Two\n\n- **A lead.** x\n#[derive(Debug)]\n\n\
         ```sh\n# A comment\n- **In a sample.** x\n```\n\n- **Unclosed\n```\n# Fenced\n```\n\
         ####### Seven\n#\n",
    );
    let anchors: Vec<&str> = held.anchors.iter().map(String::as_str).collect();
    assert_eq!(anchors, ["", "one-title", "two", "two-1"]);
    assert_eq!(held.titles, ["One title", "Two", "Two", "A lead", ""]);
    assert_eq!(held.unclosed, ["Unclosed"]);
    // A link names its target's heading, its own document's for an empty path; a link to a
    // file that is no document, or to one no listing holds, is checked for its file alone.
    let a = SourceFile::new("docs/a.md", "# One title\n\n## Two\n");
    let b = SourceFile::new(
        "docs/sub/b.md",
        "# B\n\n[1](../a.md#one-title) [2](../a.md#none) [3](#b) [4](#one-title) \
         [5](../a.md) [6](../c.rs#L4) [7](../gone.md#b) [8](../a.md#two)\n",
    );
    // As paths, so a target joined by `\` on Windows is the file it names.
    let exists = |path: &Path| {
        ["docs/a.md", "docs/sub/b.md", "docs/c.rs"]
            .iter()
            .any(|known| Path::new(known) == path)
    };
    assert_eq!(
        broken_links(&[&a, &b], exists),
        [
            "docs/sub/b.md: ../a.md#none",
            "docs/sub/b.md: #one-title",
            "docs/sub/b.md: ../gone.md#b"
        ]
    );
}
