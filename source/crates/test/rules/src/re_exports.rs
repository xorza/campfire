use std::collections::BTreeSet;

use proc_macro2::Ident;
use syn::visit::Visit;
use syn::{ItemExternCrate, ItemMacro, ItemUse, UseTree, Visibility};

use crate::examined::Examined;
use crate::manifests::COMMON_DERIVE;
use crate::parsed_code::ParsedCode;
use crate::source_file::SourceFile;
use crate::workspace::Workspace;

/// A `pub use` of any visibility, or a `pub extern crate`, of a file: its line, and each path it
/// names.
#[derive(Debug)]
struct PubUse {
    line: usize,
    paths: Vec<UsedPath>,
}

/// A path a `pub use` names: its first segment, whether it is that one name alone, and the name
/// it gives its item where it stands, none for a glob's and a `self`'s.
#[derive(Debug)]
struct UsedPath {
    root: String,
    alone: bool,
    leaf: Option<String>,
}

/// The `pub use`s and `pub extern crate`s of `text`, at any depth of its modules, and the names
/// of the `macro_rules!` it defines.
fn pub_uses(text: &ParsedCode<'_>) -> (Vec<PubUse>, Vec<String>) {
    #[derive(Default)]
    struct Uses {
        uses: Vec<PubUse>,
        macros: Vec<String>,
    }
    /// Takes each path of `tree`, which stands under `root`, the first segment of its path, or
    /// starts one.
    fn paths(tree: &UseTree, root: Option<&Ident>, found: &mut Vec<UsedPath>) {
        let mut take = |name: &Ident, given: Option<&Ident>| {
            found.push(UsedPath {
                root: root.unwrap_or(name).to_string(),
                alone: root.is_none(),
                leaf: given
                    .filter(|given| *given != "self")
                    .map(ToString::to_string),
            });
        };
        match tree {
            UseTree::Path(path) => paths(&path.tree, Some(root.unwrap_or(&path.ident)), found),
            UseTree::Name(name) => take(&name.ident, Some(&name.ident)),
            UseTree::Rename(rename) => take(&rename.ident, Some(&rename.rename)),
            UseTree::Group(group) => (group.items.iter()).for_each(|tree| paths(tree, root, found)),
            UseTree::Glob(_) => {
                if let Some(root) = root {
                    take(root, None);
                }
            }
        }
    }
    impl<'ast> Visit<'ast> for Uses {
        fn visit_item_use(&mut self, item: &'ast ItemUse) {
            if !matches!(item.vis, Visibility::Inherited) {
                let mut found = Vec::new();
                paths(&item.tree, None, &mut found);
                self.uses.push(PubUse {
                    line: item.use_token.span.start().line,
                    paths: found,
                });
            }
        }

        fn visit_item_extern_crate(&mut self, item: &'ast ItemExternCrate) {
            if !matches!(item.vis, Visibility::Inherited) {
                self.uses.push(PubUse {
                    line: item.extern_token.span.start().line,
                    paths: vec![UsedPath {
                        root: item.ident.to_string(),
                        alone: false,
                        leaf: None,
                    }],
                });
            }
        }

        fn visit_item_macro(&mut self, item: &'ast ItemMacro) {
            if item.mac.path.is_ident("macro_rules")
                && let Some(name) = &item.ident
            {
                self.macros.push(name.to_string());
            }
        }
    }
    // A file of no `pub use`, of any reach, holds none, and its parse is skipped.
    if !text.code.contains("pub use") && !text.code.contains(") use ") {
        return (Vec::new(), Vec::new());
    }
    let mut uses = Uses::default();
    uses.visit_file(text.file());
    (uses.uses, uses.macros)
}

/// The names that start a path of the crate's own.
const OWN_ROOTS: [&str; 3] = ["crate", "self", "super"];

/// The lines of `text` that re-export another crate, whole or in part: a `pub use`, of any
/// visibility, of a path that starts with a name other than `crate`, `self` or `super`, and a
/// `pub extern crate`. A `use` of one name that a `macro_rules!` of `text` defines gives the macro
/// a path, as a macro defined in a module takes one, and names no crate.
pub(crate) fn foreign_re_exports(text: &ParsedCode<'_>) -> Vec<usize> {
    let (uses, macros) = pub_uses(text);
    let mut lines: Vec<usize> = uses
        .iter()
        .filter(|used| {
            used.paths.iter().any(|path| {
                !OWN_ROOTS.contains(&path.root.as_str())
                    && (!path.alone || !macros.contains(&path.root))
            })
        })
        .map(|used| used.line)
        .collect();
    lines.dedup();
    lines
}

/// Whether `line` of the file at `path` is the one re-export of another crate the rule allows:
/// `common`'s of the derives of its own traits, from the proc-macro crate that alone may hold
/// them, which no other crate names (02-engine-core.md, Structural rules).
fn derives_of_common(path: &str, line: &str) -> bool {
    let from = format!("pub use {}::", COMMON_DERIVE.replace('-', "_"));
    path == "crates/base/common/src/lib.rs" && line.trim_start().starts_with(&from)
}

pub(crate) fn no_crate_re_exports_another_crate(workspace: &Workspace) -> Examined {
    let found: Vec<String> = workspace
        .sources()
        .iter()
        .flat_map(|file| {
            let lines: Vec<&str> = file.text.lines().collect();
            (file.findings().foreign_re_exports.iter())
                .filter(move |&&line| !derives_of_common(&file.path, lines[line - 1]))
                .map(move |line| format!("{}:{line}", file.path))
        })
        .collect();
    assert_eq!(found, Vec::<String>::new());
    Examined(workspace.sources().len())
}

/// The lines of `text`, the source at `path`, that re-export an item of their own crate outside
/// its root: a `pub use` of any visibility of a path from `crate`, `self` or `super` in a file
/// other than a `lib.rs` or `main.rs`, as one canonical path holds each item and only the root's
/// `pub use`s publish it (02-engine-core.md, Structural rules).
pub(crate) fn inner_re_exports(path: &str, text: &ParsedCode<'_>) -> Vec<usize> {
    if path.ends_with("/lib.rs") || path.ends_with("/main.rs") {
        return Vec::new();
    }
    let (uses, _) = pub_uses(text);
    uses.iter()
        .filter(|used| (used.paths.iter()).any(|path| OWN_ROOTS.contains(&path.root.as_str())))
        .map(|used| used.line)
        .collect()
}

pub(crate) fn no_module_re_exports_its_own_crates_item(workspace: &Workspace) -> Examined {
    let found: Vec<String> = workspace
        .sources()
        .iter()
        .flat_map(|file| {
            (file.findings().inner_re_exports.iter())
                .map(move |line| format!("{}:{line}", file.path))
        })
        .collect();
    assert_eq!(found, Vec::<String>::new());
    Examined(workspace.sources().len())
}

/// The names `text`, a crate's root, re-exports from the modules of its crate: what each
/// `pub use crate::…` of any visibility gives its item at the root; none of another file.
pub(crate) fn root_re_exports(path: &str, text: &ParsedCode<'_>) -> BTreeSet<String> {
    if !(path.ends_with("/lib.rs") || path.ends_with("/main.rs")) {
        return BTreeSet::new();
    }
    let (uses, _) = pub_uses(text);
    (uses.into_iter())
        .flat_map(|used| used.paths)
        .filter(|path| path.root == "crate" && !path.alone)
        .filter_map(|path| path.leaf)
        .collect()
}

/// What starts each path of `production`, a file's production code, at its crate's root: the
/// segment after `crate::`. A macro's `$crate::` is none, as the crate that calls the macro reads
/// it, which sees the root's names alone.
pub(crate) fn crate_firsts(production: &ParsedCode<'_>) -> BTreeSet<String> {
    (production.paths().iter())
        .filter_map(|path| path.text.strip_prefix("crate::"))
        .map(|rest| rest.split("::").next().unwrap_or(rest).to_owned())
        .collect()
}

/// Each file of `sources` under `src`, a crate's sources, whose production code names an item by
/// the re-export of the root, `src/lib.rs` or else `src/main.rs`, and not by its module, with the
/// names: `crate::Item`
/// for the `crate::module::Item` the root publishes. One canonical path holds each item, and the
/// cycle rule reads a module's edges from the modules its paths name (02-engine-core.md,
/// Structural rules), so a path through the root hides an edge. A root, the library's or a
/// binary's, names its own, and a name that is a module of the root's too is read as the module.
fn named_by_re_export(src: &str, sources: &[SourceFile]) -> Vec<String> {
    let root = |name: &str| {
        let path = format!("{src}/{name}");
        sources.iter().find(|file| file.path == path)
    };
    let Some(root) = root("lib.rs").or_else(|| root("main.rs")) else {
        return Vec::new();
    };
    let re_exports = &root.findings().root_re_exports;
    let prefix = format!("{src}/");
    let inner: Vec<(&SourceFile, &str)> = sources
        .iter()
        .filter_map(|file| Some((file, file.path.strip_prefix(&prefix)?)))
        .filter(|(_, rest)| !["lib.rs", "main.rs"].contains(rest) && !rest.starts_with("bin/"))
        .collect();
    let modules: BTreeSet<&str> = (inner.iter())
        .map(|(_, rest)| {
            rest.split('/')
                .next()
                .unwrap_or(rest)
                .trim_end_matches(".rs")
        })
        .collect();
    let mut found = Vec::new();
    for (file, _) in &inner {
        let named: Vec<&str> = (file.findings().crate_firsts.iter())
            .map(String::as_str)
            .filter(|first| re_exports.contains(*first) && !modules.contains(first))
            .collect();
        if !named.is_empty() {
            found.push(format!("{}: {}", file.path, named.join(", ")));
        }
    }
    found
}

pub(crate) fn no_module_names_a_sibling_by_the_roots_re_export(workspace: &Workspace) -> Examined {
    let sources = workspace.sources();
    let found: Vec<String> = (workspace.crates().iter())
        .flat_map(|krate| named_by_re_export(&format!("{}/src", krate.path), sources))
        .collect();
    assert_eq!(found, Vec::<String>::new());
    Examined(workspace.crates().len())
}

#[test]
fn a_path_through_the_roots_re_export_is_found() {
    // The root re-exports `A`, `B` as `C`, all of `d`, and `d`'s `d`; `b.rs` names `A` and `C` by
    // the root, `c.rs` each by its module, `B` and `E`, which the root gives no name, `d`, a
    // module's name, and `A` in a test alone; the roots name their own, and `y`'s file another
    // crate's root's.
    let sources = [
        (
            "crates/x/src/lib.rs",
            "mod a;\nmod b;\nmod c;\nmod d;\npub use crate::a::{A, B as C};\npub use crate::d::*;\npub(crate) use crate::d::d;\nfn f() -> crate::A {}\n",
        ),
        ("crates/x/src/main.rs", "fn main() { crate::A; }\n"),
        ("crates/x/src/bin/t.rs", "fn main() { crate::C; }\n"),
        (
            "crates/x/src/b.rs",
            "use crate::{A, C};\nfn f(a: crate::A) {}\n",
        ),
        (
            "crates/x/src/c.rs",
            "use crate::a::{A, B};\nuse crate::d::E;\nfn f() { crate::B; crate::E; }\n#[cfg(test)]\nfn t() { crate::A; }\n",
        ),
        ("crates/x/src/d/mod.rs", "pub fn d() {}\n"),
        ("crates/y/src/lib.rs", "mod a;\n"),
        ("crates/y/src/a.rs", "use crate::A;\n"),
        ("crates/z/src/main.rs", "mod a;\nmod b;\npub(crate) use crate::a::A;\n"),
        ("crates/z/src/b.rs", "use crate::A;\n"),
    ]
    .map(|(path, text)| SourceFile::new(path, text));
    assert_eq!(
        named_by_re_export("crates/x/src", &sources),
        ["crates/x/src/b.rs: A, C"]
    );
    assert_eq!(
        named_by_re_export("crates/y/src", &sources),
        Vec::<String>::new()
    );
    // A binary's root is its `main.rs`.
    assert_eq!(
        named_by_re_export("crates/z/src", &sources),
        ["crates/z/src/b.rs: A"]
    );
}

#[test]
fn each_foreign_re_export_is_found() {
    // A whole crate, an item, a scoped one, an indented group and an extern crate are found; the
    // crate's own, a macro's own, a plain import and the path of a macro the file defines are not.
    let sample = "pub use rhai;\npub use crate::a::B;\npub(crate) use ::toml::de::Error as E;\nmod m {\n    pub use other::{A, B};\n}\npub use self::x;\nuse other::C;\npub use super::y;\npub extern crate rhai;\nmacro_rules! local {\n    () => { pub use $crate::Item; };\n}\npub(crate) use local;\npub(crate) use toml;";
    assert_eq!(
        foreign_re_exports(&ParsedCode::new("a.rs", sample)),
        [1, 3, 5, 10, 15]
    );
}

#[test]
fn each_inner_re_export_is_found() {
    // Each visibility of a re-export in a module is found, and a root's, a plain `use` and
    // another crate's path are not.
    let sample = "pub(crate) use crate::a::B;\npub use self::c::D;\n    pub(super) use super::E;\nuse crate::f::G;\npub use other::H;\n";
    let sample = ParsedCode::new("m.rs", sample);
    assert_eq!(inner_re_exports("crates/x/src/m.rs", &sample), [1, 2, 3]);
    assert!(inner_re_exports("crates/x/src/lib.rs", &sample).is_empty());
}
