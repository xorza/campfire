use std::collections::{BTreeMap, BTreeSet};

use proc_macro2::{Delimiter, Spacing, TokenStream, TokenTree};
use syn::{Expr, Lit, Meta};

use crate::examined::Examined;
use crate::parsed_code::ParsedCode;
use crate::source_file::SourceFile;
use crate::workspace::Workspace;

/// The cycles of `imports`, a crate's top modules each with the top modules it imports: each
/// group of two or more modules that reach each other through their imports, sorted.
fn module_cycles(imports: &BTreeMap<String, BTreeSet<String>>) -> Vec<Vec<String>> {
    let reach = |from: &str| {
        let mut seen = BTreeSet::new();
        let mut next = vec![from.to_owned()];
        while let Some(module) = next.pop() {
            for other in imports.get(&module).into_iter().flatten() {
                if seen.insert(other.clone()) {
                    next.push(other.clone());
                }
            }
        }
        seen
    };
    let reached: BTreeMap<&String, BTreeSet<String>> = imports
        .keys()
        .map(|module| (module, reach(module)))
        .collect();
    let mut cycles: Vec<Vec<String>> = Vec::new();
    for (module, from) in &reached {
        let cycle: Vec<String> = from
            .iter()
            .filter(|other| {
                reached
                    .get(other)
                    .is_some_and(|back| back.contains(*module))
            })
            .cloned()
            .collect();
        if cycle.len() > 1 && !cycles.contains(&cycle) {
            cycles.push(cycle);
        }
    }
    cycles
}

/// Each path `production`, a file's production code with its comments, names through `crate::`,
/// by its segments, each path of a group its own: `use crate::a::{b::X, c};` names `a::b::X` and
/// `a::c`, and `crate::d::f()` names `d::f`. A group's `self` names the path before it, and a
/// glob that path. Its code's paths are read from its tokens, so a string or a comment names
/// none, and its doc comments' from their links alone, as rustdoc resolves a link and not prose.
/// A macro's `$crate::` names no module of the crate it is written in.
pub(crate) fn crate_paths(production: &ParsedCode<'_>) -> Vec<Vec<String>> {
    let mut paths = Vec::new();
    token_paths(production.tokens().clone(), &mut paths);
    paths.retain(|path| !path.is_empty());
    paths
}

/// Whether `tokens` hold a `::` at `at`.
fn path_separator(tokens: &[TokenTree], at: usize) -> bool {
    matches!(
        (tokens.get(at), tokens.get(at + 1)),
        (Some(TokenTree::Punct(first)), Some(TokenTree::Punct(second)))
            if first.as_char() == ':' && first.spacing() == Spacing::Joint && second.as_char() == ':'
    )
}

/// Pushes each path `tokens` name through `crate::`, and each that a doc comment among them
/// links to, to `paths`.
fn token_paths(tokens: TokenStream, paths: &mut Vec<Vec<String>>) {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    let mut at = 0;
    while at < tokens.len() {
        match &tokens[at] {
            TokenTree::Ident(ident)
                if ident == "crate"
                    && path_separator(&tokens, at + 1)
                    && !matches!(at.checked_sub(1).map(|before| &tokens[before]), Some(TokenTree::Punct(dollar)) if dollar.as_char() == '$') =>
            {
                at = token_use_tree(&tokens, at + 3, Vec::new(), paths);
                continue;
            }
            TokenTree::Group(group) => {
                let doc = (group.delimiter() == Delimiter::Bracket)
                    .then(|| syn::parse2::<Meta>(group.stream()).ok())
                    .flatten()
                    .and_then(|meta| match meta {
                        Meta::NameValue(pair) if pair.path.is_ident("doc") => match pair.value {
                            Expr::Lit(literal) => match literal.lit {
                                Lit::Str(text) => Some(text.value()),
                                _ => None,
                            },
                            _ => None,
                        },
                        _ => None,
                    });
                match doc {
                    Some(text) => linked_paths(&text, paths),
                    None => token_paths(group.stream(), paths),
                }
            }
            _ => {}
        }
        at += 1;
    }
}

/// Reads the use tree of `tokens` from `at`, under the segments `path`, and pushes each path it
/// names to `paths`; where it stopped.
fn token_use_tree(
    tokens: &[TokenTree],
    mut at: usize,
    mut path: Vec<String>,
    paths: &mut Vec<Vec<String>>,
) -> usize {
    loop {
        match tokens.get(at) {
            Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Brace => {
                let inner: Vec<TokenTree> = group.stream().into_iter().collect();
                let comma = |token: &TokenTree| matches!(token, TokenTree::Punct(punct) if punct.as_char() == ',');
                for tree in inner.split(comma).filter(|tree| !tree.is_empty()) {
                    token_use_tree(tree, 0, path.clone(), paths);
                }
                return at + 1;
            }
            Some(TokenTree::Ident(ident)) => {
                if ident != "self" {
                    path.push(ident.to_string());
                }
                at += 1;
                if path_separator(tokens, at) {
                    at += 2;
                } else {
                    paths.push(path);
                    return at;
                }
            }
            _ => {
                paths.push(path);
                return at;
            }
        }
    }
}

/// Pushes each path that a link of `doc`, a doc comment's text, names through `crate::` to
/// `paths`: `[crate::a::B]`, ``[`crate::a::B`]`` or `[text](crate::a::B)`, and no mention in its
/// prose.
fn linked_paths(doc: &str, paths: &mut Vec<Vec<String>>) {
    for (at, _) in doc.match_indices("crate::") {
        let before = &doc[..at];
        if !(before.ends_with('[') || before.ends_with("[`") || before.ends_with("](")) {
            continue;
        }
        let mut found = Vec::new();
        use_tree(&doc[at + "crate::".len()..], Vec::new(), &mut found);
        paths.extend(
            found
                .into_iter()
                .map(|path| path.into_iter().map(str::to_owned).collect()),
        );
    }
}

/// Reads the use tree at the start of `text`, under the segments `path`, and pushes each path
/// it names to `paths`; how much of `text` it read.
fn use_tree<'a>(text: &'a str, mut path: Vec<&'a str>, paths: &mut Vec<Vec<&'a str>>) -> usize {
    let skip = |at: usize| at + (text[at..].len() - text[at..].trim_start().len());
    let mut at = skip(0);
    loop {
        if text[at..].starts_with('{') {
            at = skip(at + 1);
            while !text[at..].starts_with('}') && at < text.len() {
                at = skip(at + use_tree(&text[at..], path.clone(), paths));
                if text[at..].starts_with(',') {
                    at = skip(at + 1);
                } else if !text[at..].starts_with('}') {
                    return at;
                }
            }
            return (at + 1).min(text.len());
        }
        let rest = &text[at..];
        let end = rest
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        match &rest[..end] {
            "" | "self" => {}
            segment => path.push(segment),
        }
        at += end;
        if text[at..].starts_with("::") {
            at += "::".len();
        } else {
            paths.push(path);
            return at;
        }
    }
}

/// Each module of the crate at `src/` that has children, by its path, its children each with
/// the siblings its production code names: a child of `a::b` names its sibling `c` by a path
/// through `crate::a::b::c`. The crate's root is the module of no path.
fn sibling_imports(
    src: &str,
    sources: &[SourceFile],
) -> BTreeMap<Vec<String>, BTreeMap<String, BTreeSet<String>>> {
    let mut files = Vec::new();
    for file in sources {
        let Some(rest) = file.path.strip_prefix(&format!("{src}/")) else {
            continue;
        };
        let mut module: Vec<String> = rest
            .trim_end_matches(".rs")
            .split('/')
            .map(str::to_owned)
            .collect();
        if matches!(
            module.last().map(String::as_str),
            Some("mod" | "lib" | "main")
        ) {
            module.pop();
        }
        files.push((module, file));
    }
    let mut parents: BTreeMap<Vec<String>, BTreeMap<String, BTreeSet<String>>> = BTreeMap::new();
    for (module, _) in &files {
        for depth in 0..module.len() {
            let children = parents.entry(module[..depth].to_vec()).or_default();
            children.entry(module[depth].clone()).or_default();
        }
    }
    for (module, file) in &files {
        let paths = &file.findings().crate_paths;
        for depth in 0..module.len() {
            let (parent, child) = (&module[..depth], &module[depth]);
            let children = parents.get_mut(parent).expect("each parent is listed");
            for path in paths {
                let through = path.len() > depth && path.iter().zip(parent).all(|(a, b)| a == b);
                let Some(sibling) = path.get(depth).filter(|_| through) else {
                    continue;
                };
                if sibling != child && children.contains_key(sibling.as_str()) {
                    let named = children.get_mut(child).expect("each child is listed");
                    named.insert(sibling.to_owned());
                }
            }
        }
    }
    parents
}

/// Whether a path of `production`, a file's production code, starts at `super::`, a
/// `pub(super)` visibility none.
pub(crate) fn starts_at_super(production: &ParsedCode<'_>) -> bool {
    production.code.contains("super") && super_paths(production.tokens().clone()) > 0
}

/// How many paths of `tokens` start at `super::`, a `pub(super)` visibility none.
fn super_paths(tokens: TokenStream) -> usize {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    let mut found = 0;
    for (at, token) in tokens.iter().enumerate() {
        match token {
            TokenTree::Ident(ident) if ident == "super" => {
                let colon = |at: usize| matches!(tokens.get(at), Some(TokenTree::Punct(punct)) if punct.as_char() == ':');
                found += usize::from(colon(at + 1) && colon(at + 2));
            }
            TokenTree::Group(group) => found += super_paths(group.stream()),
            _ => {}
        }
    }
    found
}

pub(crate) fn no_production_path_starts_at_super(workspace: &Workspace) -> Examined {
    // Production code names its crate's modules through `crate::`, which the cycle rule reads; a
    // gated module's `use super::*;` reaches the module it tests.
    let mut found = Vec::new();
    for file in workspace.sources() {
        if file.findings().starts_at_super {
            found.push(file.path.clone());
        }
    }
    assert_eq!(found, Vec::<String>::new());
    Examined(workspace.sources().len())
}

pub(crate) fn no_crates_modules_import_each_other_in_a_cycle(workspace: &Workspace) -> Examined {
    let sources = workspace.sources();
    let mut found = Vec::new();
    let mut parents = 0;
    for krate in workspace.crates() {
        let src = format!("{}/src", krate.path);
        for (parent, imports) in sibling_imports(&src, sources) {
            parents += 1;
            let at: String = parent
                .iter()
                .flat_map(|module| ["::", module.as_str()])
                .collect();
            found.extend(
                module_cycles(&imports)
                    .into_iter()
                    .map(|cycle| format!("{}{at}: {}", krate.name, cycle.join(", "))),
            );
        }
    }
    assert_eq!(found, Vec::<String>::new());
    Examined(parents)
}

#[test]
fn a_ring_of_imports_is_a_cycle_and_a_chain_is_none() {
    // Three modules that import in a ring make one cycle; a module that only imports into it stays
    // out, as does a chain.
    let imports: BTreeMap<String, BTreeSet<String>> = [
        ("a", &["b"][..]),
        ("b", &["c"]),
        ("c", &["a"]),
        ("d", &["a"]),
        ("e", &["f"]),
        ("f", &[]),
    ]
    .into_iter()
    .map(|(module, named)| {
        (
            module.to_owned(),
            named.iter().map(|&name| name.to_owned()).collect(),
        )
    })
    .collect();
    assert_eq!(module_cycles(&imports), [["a", "b", "c"]]);
    // A path, a module, a group with a nested group, `self` and a trailing comma, a glob, a call
    // with its generics, a renamed import, a macro's own crate, and a doc comment's links; a
    // string's, a comment's and a doc's prose name none.
    let code = concat!(
        "use crate::a::X;\nuse crate::b;\nuse crate::{c::{self, Y, z::Z}, d,\n};\n",
        "use crate::e::*;\nfn f() { crate::f::g::<u8>(); }\nmacro_rules! m { () => { $crate::h::H } }\n",
        "use crate::i::I as J;\n",
        "/// See [`crate::j::J`], [crate::k] and [the l](crate::l::L), not `crate::m::M`.\n",
        "/// crate::n::N\nfn g() { let _ = \"crate::o::O\"; } // crate::p::P\n",
    );
    let paths: Vec<String> = crate_paths(&ParsedCode::new("a.rs", code))
        .iter()
        .map(|path| path.join("::"))
        .collect();
    assert_eq!(
        paths,
        [
            "a::X", "b", "c", "c::Y", "c::z::Z", "d", "e", "f::g", "i::I", "j::J", "k", "l::L"
        ]
    );
    // Under the crate's `p`, its child `q` names `r` through a group, and `r` names `q` through a
    // path: a cycle of `p`'s children. The root's `p` naming itself is none.
    let file = |path: &str, text: &str| SourceFile::new(format!("src/{path}"), text);
    let files = [
        file("lib.rs", "mod p;"),
        file("p/mod.rs", "use crate::p::q::Q;"),
        file("p/q.rs", "use crate::p::{r::R, s};"),
        file("p/r.rs", "use crate::p::q::Q;"),
        file("p/s/mod.rs", ""),
    ];
    let imports = sibling_imports("src", &files);
    let under_p = &imports[&vec!["p".to_owned()]];
    assert_eq!(module_cycles(under_p), [["q", "r"]]);
    assert!(module_cycles(&imports[&Vec::new()]).is_empty());
}

#[test]
fn a_path_through_super_is_found_and_a_visibility_is_not() {
    let count = |code: &str| super_paths(ParsedCode::new("a.rs", code).tokens().clone());
    assert_eq!(count("use super::a::B;\nfn f() { super::g(); }"), 2);
    assert_eq!(count("pub(super) fn f() {}\nuse crate::super_a::B;"), 0);
}
