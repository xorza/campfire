//! Each filter of the nextest configuration selects tests the workspace holds, each side of a
//! union and each alternative of its path at least one, so a rename or a move that leaves an
//! override matching nothing fails here, not as a test that loses its bound.

use std::collections::BTreeMap;

use serde::Deserialize;
use syn::ext::IdentExt;
use syn::punctuated::Punctuated;
use syn::{Attribute, Expr, Item, Lit, Meta, Token};

use campfire_codec::Toml;
use campfire_store::InputFile;

use crate::examined::Examined;
use crate::manifest::CargoManifest;
use crate::parsed_code::ParsedCode;
use crate::source_file::SourceFile;
use crate::workspace::{FILE_LEN, Workspace, source};

/// The nextest configuration, its profiles' default filters and its overrides' filters alone.
#[derive(Debug, Deserialize)]
struct NextestConfig {
    profile: BTreeMap<String, NextestProfile>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct NextestProfile {
    default_filter: Option<String>,
    #[serde(default)]
    overrides: Vec<NextestOverride>,
}

#[derive(Debug, Deserialize)]
struct NextestOverride {
    filter: String,
}

/// The tests and the modules of their own files one source declares, each by its path inside
/// the file: a test is a function `#[test]` marks, and a module's file one that `mod name;`
/// declares.
#[derive(Debug, Default)]
pub(crate) struct TestItems {
    tests: Vec<String>,
    modules: Vec<FileModule>,
}

/// A module of a file of its own: its path inside the file that declares it, and the files its
/// `path` attributes name, beside that file, each a platform's under its `cfg_attr`; none for
/// a module at its name's file.
#[derive(Debug)]
struct FileModule {
    path: String,
    files: Vec<String>,
}

impl TestItems {
    /// What the items of `text` declare, inline modules' items under their paths.
    pub(crate) fn of(text: &ParsedCode<'_>) -> Self {
        let mut found = Self::default();
        found.walk(&text.file().items, "");
        found
    }

    fn walk(&mut self, items: &[Item], prefix: &str) {
        let path = |name: String| {
            if prefix.is_empty() {
                name
            } else {
                format!("{prefix}::{name}")
            }
        };
        for item in items {
            match item {
                Item::Fn(function)
                    if function
                        .attrs
                        .iter()
                        .any(|attribute| attribute.path().is_ident("test")) =>
                {
                    self.tests
                        .push(path(function.sig.ident.unraw().to_string()));
                }
                Item::Mod(module) => {
                    let name = path(module.ident.unraw().to_string());
                    if let Some((_, items)) = &module.content {
                        self.walk(items, &name);
                    } else {
                        let files = Self::path_files(&module.attrs);
                        assert!(
                            files.is_empty() || prefix.is_empty(),
                            "a `path` the rule reads: {name}"
                        );
                        self.modules.push(FileModule { path: name, files });
                    }
                }
                _ => {}
            }
        }
    }

    /// The files `attributes` name a module's by `path`, bare or under a `cfg_attr`.
    fn path_files(attributes: &[Attribute]) -> Vec<String> {
        let file = |meta: &Meta| match meta {
            Meta::NameValue(pair) if pair.path.is_ident("path") => match &pair.value {
                Expr::Lit(literal) => match &literal.lit {
                    Lit::Str(text) => Some(text.value()),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        };
        let mut files = Vec::new();
        for attribute in attributes {
            if let Some(found) = file(&attribute.meta) {
                files.push(found);
            } else if attribute.path().is_ident("cfg_attr")
                && let Ok(metas) =
                    attribute.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
            {
                files.extend(metas.iter().skip(1).filter_map(file));
            }
        }
        files
    }
}

/// A test as nextest names it: its package, its binary, by the name of the cargo target that
/// builds it, and its path inside the binary.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct TestId {
    package: String,
    binary: String,
    path: String,
}

impl TestId {
    /// Every test of the workspace's crates.
    fn of_workspace(workspace: &Workspace) -> Vec<Self> {
        let mut tests = Vec::new();
        for krate in workspace.crates() {
            let dir = format!("{}/", krate.path);
            let files: BTreeMap<&str, &SourceFile> = (workspace.sources_of(krate))
                .filter(|file| {
                    workspace
                        .holder(&file.path)
                        .is_some_and(|c| c.path == krate.path)
                })
                .map(|file| (&file.path[dir.len()..], file))
                .collect();
            Self::of_crate(&krate.manifest, &files, &mut tests);
        }
        tests
    }

    /// The tests of the crate of `manifest` whose sources, by their paths in the crate, are
    /// `files`: those of each target's module tree, from its root by each `mod name;`.
    fn of_crate(
        manifest: &CargoManifest,
        files: &BTreeMap<&str, &SourceFile>,
        out: &mut Vec<Self>,
    ) {
        let package = manifest.name();
        let mut roots: Vec<(String, String)> = Vec::new();
        if files.contains_key("src/lib.rs") {
            roots.push((package.replace('-', "_"), "src/lib.rs".to_owned()));
        }
        if files.contains_key("src/main.rs") {
            roots.push((package.to_owned(), "src/main.rs".to_owned()));
        }
        let named = manifest.test_targets();
        let mut found = Vec::new();
        for &path in files.keys() {
            let target = |prefix: &str| {
                let rest = path.strip_prefix(prefix)?;
                let name = rest
                    .strip_suffix("/main.rs")
                    .or_else(|| rest.strip_suffix(".rs"))?;
                (!name.contains('/')).then(|| (name.to_owned(), path.to_owned()))
            };
            found.extend(target("src/bin/"));
            if manifest.autotests() && !named.iter().any(|(_, named)| named == path) {
                found.extend(target("tests/"));
            }
        }
        roots.extend(found);
        roots.extend(named);
        for (binary, root) in roots {
            let child_dir = root.rsplit_once('/').map_or("", |(dir, _)| dir).to_owned();
            let mut walk = vec![(root, String::new(), child_dir)];
            while let Some((file, module, child_dir)) = walk.pop() {
                let items = &files
                    .get(file.as_str())
                    .unwrap_or_else(|| panic!("{package}'s {file} is a module's file"))
                    .findings()
                    .test_items;
                let path = |inner: &str| {
                    if module.is_empty() {
                        inner.to_owned()
                    } else {
                        format!("{module}::{inner}")
                    }
                };
                out.extend(items.tests.iter().map(|test| Self {
                    package: package.to_owned(),
                    binary: binary.clone(),
                    path: path(test),
                }));
                for declared in &items.modules {
                    if declared.files.is_empty() {
                        let stem = format!("{child_dir}/{}", declared.path.replace("::", "/"));
                        let named = format!("{stem}.rs");
                        let file = if files.contains_key(named.as_str()) {
                            named
                        } else {
                            format!("{stem}/mod.rs")
                        };
                        walk.push((file, path(&declared.path), stem));
                    }
                    let beside = file.rsplit_once('/').map_or("", |(dir, _)| dir);
                    for named in &declared.files {
                        let named = format!("{beside}/{named}");
                        let dir = named.rsplit_once('/').map_or("", |(dir, _)| dir).to_owned();
                        walk.push((named, path(&declared.path), dir));
                    }
                }
            }
        }
    }
}

/// A `test(...)` term in the forms the configuration writes, each matched against a test's path:
/// one alternative of its pattern, owned as an alternative joins the text around its group.
#[derive(Debug, Clone, PartialEq, Eq)]
enum PathMatch {
    /// `=path`, or `/^path$/`.
    Exact(String),
    /// `/^path/`.
    Prefix(String),
    /// `/(^|::)path/`: the path from its start or from a `::`.
    Segment(String),
    /// A bare text, `~text` or `/text/`.
    Contains(String),
}

impl PathMatch {
    /// The matches of `pattern`, a `test(...)`'s: one, or one for each alternative of a
    /// regular expression's one group. A panic on a form the rule does not read, so a new one
    /// is read before it passes.
    fn of(pattern: &str) -> Vec<Self> {
        if let Some(path) = pattern.strip_prefix('=') {
            return vec![Self::Exact(Self::literal(path, pattern))];
        }
        if let Some(text) = pattern.strip_prefix('~') {
            return vec![Self::Contains(Self::literal(text, pattern))];
        }
        let Some(regex) = pattern.strip_prefix('/').and_then(|p| p.strip_suffix('/')) else {
            return vec![Self::Contains(Self::literal(pattern, pattern))];
        };
        let (start, rest) = if let Some(rest) = regex.strip_prefix("(^|::)") {
            ("segment", rest)
        } else if let Some(rest) = regex.strip_prefix('^') {
            ("start", rest)
        } else {
            ("anywhere", regex)
        };
        let (rest, ends) = rest
            .strip_suffix('$')
            .map_or((rest, false), |rest| (rest, true));
        let alternatives: Vec<String> = match rest.split_once('(') {
            Some((before, group)) => {
                let (inside, after) = group
                    .split_once(')')
                    .unwrap_or_else(|| panic!("a group the rule reads: {pattern}"));
                (inside.split('|'))
                    .map(|alternative| format!("{before}{alternative}{after}"))
                    .collect()
            }
            None => vec![rest.to_owned()],
        };
        (alternatives.into_iter())
            .map(|text| {
                let text = Self::literal(&text, pattern);
                match (start, ends) {
                    ("start", true) => Self::Exact(text),
                    ("start", false) => Self::Prefix(text),
                    ("segment", false) => Self::Segment(text),
                    ("anywhere", false) => Self::Contains(text),
                    _ => panic!("a pattern the rule reads: {pattern}"),
                }
            })
            .collect()
    }

    /// `text`, a part of `pattern` that holds no regular expression's operator.
    fn literal(text: &str, pattern: &str) -> String {
        assert!(
            !text.contains(|c: char| "()|^$.*+?[]{}\\#/~=".contains(c)),
            "a pattern the rule reads: {pattern}"
        );
        text.to_owned()
    }

    /// Whether it selects the test of `path`.
    fn selects(&self, path: &str) -> bool {
        match self {
            Self::Exact(text) => path == text,
            Self::Prefix(text) => path.starts_with(text.as_str()),
            Self::Segment(text) => {
                path.starts_with(text.as_str())
                    || (path.match_indices("::"))
                        .any(|(at, _)| path[at + 2..].starts_with(text.as_str()))
            }
            Self::Contains(text) => path.contains(text.as_str()),
        }
    }
}

/// One side of a filter's union: the terms it joins by `&`, a package and a binary each by its
/// exact name, and its test's alternatives, none for a side that names no test.
#[derive(Debug, PartialEq, Eq)]
struct FilterSide {
    package: Option<String>,
    binary: Option<String>,
    paths: Vec<PathMatch>,
}

impl FilterSide {
    /// The sides of `filter`, each of its `|` outside every parenthesis, its own parentheses
    /// taken off. A panic on a term the rule does not read.
    fn of(filter: &str) -> Vec<Self> {
        (Self::split(filter, '|').into_iter())
            .map(|side| {
                let side = side.trim();
                let side =
                    (side.strip_prefix('(').and_then(|s| s.strip_suffix(')'))).unwrap_or(side);
                let mut found = Self {
                    package: None,
                    binary: None,
                    paths: Vec::new(),
                };
                for term in Self::split(side, '&') {
                    let term = term.trim();
                    let argument = |name: &str| {
                        term.strip_prefix(name)?
                            .strip_prefix('(')?
                            .strip_suffix(')')
                    };
                    let exact = |name: &str| {
                        let name = name.strip_prefix('=').unwrap_or(name);
                        PathMatch::literal(name, term)
                    };
                    if let Some(name) = argument("package") {
                        assert!(found.package.replace(exact(name)).is_none(), "{filter}");
                    } else if let Some(name) = argument("binary") {
                        assert!(found.binary.replace(exact(name)).is_none(), "{filter}");
                    } else if let Some(pattern) = argument("test") {
                        assert!(found.paths.is_empty(), "{filter}");
                        found.paths = PathMatch::of(pattern);
                    } else {
                        panic!("a filter's term the rule reads: {term:?}");
                    }
                }
                found
            })
            .collect()
    }

    /// The parts of `text` between each `separator` outside every parenthesis.
    fn split(text: &str, separator: char) -> Vec<&str> {
        let mut parts = Vec::new();
        let (mut depth, mut start) = (0_usize, 0);
        for (at, c) in text.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                c if c == separator && depth == 0 => {
                    parts.push(&text[start..at]);
                    start = at + c.len_utf8();
                }
                _ => {}
            }
        }
        parts.push(&text[start..]);
        parts
    }

    /// Each alternative of it that selects none of `tests`: the side whole, as `None`, for one
    /// that names no test.
    fn unmatched<'a>(&'a self, tests: &[TestId]) -> Vec<Option<&'a PathMatch>> {
        let selects = |test: &TestId, path: Option<&PathMatch>| {
            self.package
                .as_ref()
                .is_none_or(|package| *package == test.package)
                && self
                    .binary
                    .as_ref()
                    .is_none_or(|binary| *binary == test.binary)
                && path.is_none_or(|path| path.selects(&test.path))
        };
        let alternatives: Vec<Option<&PathMatch>> = if self.paths.is_empty() {
            vec![None]
        } else {
            self.paths.iter().map(Some).collect()
        };
        (alternatives.into_iter())
            .filter(|&path| !tests.iter().any(|test| selects(test, path)))
            .collect()
    }
}

pub(crate) fn each_nextest_filter_names_a_test(workspace: &Workspace) -> Examined {
    let text = InputFile::read_text(&source().join(".config/nextest.toml"), FILE_LEN).unwrap();
    let config: NextestConfig = Toml::parse(&text).expect("the nextest configuration reads");
    let filters: Vec<&str> = (config.profile.values())
        .flat_map(|profile| {
            let overrides = profile.overrides.iter().map(|over| over.filter.as_str());
            profile
                .default_filter
                .as_deref()
                .into_iter()
                .chain(overrides)
        })
        .collect();
    assert!(filters.len() > 5, "{filters:?}");
    let tests = TestId::of_workspace(workspace);
    // The walk proves it reached the tests, as this rule's own does.
    assert!(
        tests.iter().any(|test| test.package == "campfire-rules"
            && test.binary == "campfire_rules"
            && test.path == "every_rule::the_workspace_keeps_every_rule"),
        "the rules' own test is among the {} found",
        tests.len()
    );
    let found: Vec<String> = (filters.iter())
        .flat_map(|filter| {
            let sides = FilterSide::of(filter);
            sides
                .iter()
                .flat_map(|side| side.unmatched(&tests))
                .map(|path| format!("{filter}: {path:?}"))
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(found, Vec::<String>::new());
    Examined(filters.len())
}

#[cfg(test)]
mod tests;
