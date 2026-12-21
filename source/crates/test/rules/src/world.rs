use std::collections::BTreeMap;

use proc_macro2::{Ident, TokenStream, TokenTree};
use syn::visit::{self, Visit};
use syn::{
    Attribute, FnArg, ImplItem, ItemFn, ItemImpl, ItemMod, ItemTrait, Signature, Type, Visibility,
};

use crate::examined::Examined;
use crate::parsed_code::ParsedCode;
use crate::source_file::{Gate, SourceFile};
use crate::workspace::{Crate, Workspace};

/// A function whose first parameter is a world: its line, its name with its owner's, as
/// `Owner::name`, or alone for a free function, and whether code past its module may call it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct WorldFirst {
    line: usize,
    name: String,
    visible: bool,
}

/// Each function of `text`, the source `file`'s, whose first parameter is a world, a reference
/// to a `World`: a free function at any depth, or a method of an inherent `impl`, not of a
/// trait's; none of an item that a gate holds, which only tests and their helpers build, nor of a
/// file of no production code.
pub(crate) fn world_first(file: &SourceFile, text: &ParsedCode<'_>) -> Vec<WorldFirst> {
    struct Functions(Vec<WorldFirst>);
    impl Functions {
        fn take(&mut self, owner: Option<&Ident>, visibility: &Visibility, signature: &Signature) {
            let Some(FnArg::Typed(first)) = signature.inputs.first() else {
                return;
            };
            let Type::Reference(reference) = &*first.ty else {
                return;
            };
            if !matches!(&*reference.elem, Type::Path(referent) if referent.path.is_ident("World"))
            {
                return;
            }
            let name = signature.ident.to_string();
            let visible = match visibility {
                Visibility::Public(_) => true,
                Visibility::Restricted(restricted) => !restricted.path.is_ident("super"),
                Visibility::Inherited => false,
            };
            self.0.push(WorldFirst {
                line: signature.fn_token.span.start().line,
                name: owner.map_or_else(|| name.clone(), |owner| format!("{owner}::{name}")),
                visible,
            });
        }
    }
    fn gated(attributes: &[Attribute]) -> bool {
        attributes
            .iter()
            .any(|attribute| Gate::of(attribute).is_some())
    }
    impl<'ast> Visit<'ast> for Functions {
        fn visit_item_fn(&mut self, item: &'ast ItemFn) {
            if gated(&item.attrs) {
                return;
            }
            self.take(None, &item.vis, &item.sig);
            visit::visit_item_fn(self, item);
        }

        fn visit_item_mod(&mut self, item: &'ast ItemMod) {
            if !gated(&item.attrs) {
                visit::visit_item_mod(self, item);
            }
        }

        fn visit_item_impl(&mut self, item: &'ast ItemImpl) {
            if gated(&item.attrs) {
                return;
            }
            let owner = match &*item.self_ty {
                Type::Path(path) if item.trait_.is_none() => path.path.segments.last(),
                _ => None,
            };
            for inner in &item.items {
                if let ImplItem::Fn(function) = inner
                    && !gated(&function.attrs)
                {
                    if let Some(owner) = owner {
                        self.take(Some(&owner.ident), &function.vis, &function.sig);
                    }
                    visit::visit_block(self, &function.block);
                }
            }
        }
    }
    // A file that names no world takes none first, and its parse is skipped.
    if file.production().is_none() || !text.code.contains("World") {
        return Vec::new();
    }
    let mut functions = Functions(Vec::new());
    functions.visit_file(text.file());
    functions.0
}

/// Whether `text` names the function `name`, as `Owner::name` or alone, as a value: Bevy
/// registers a system, an observer, a hook or a run condition by value, and a table holds a
/// function so.
fn named_as_value(text: &str, name: &str) -> bool {
    text.match_indices(name).any(|(at, _)| {
        let before = text[..at].trim_end();
        let after = text[at + name.len()..].trim_start();
        let whole = !text[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == ':')
            && !text[at + name.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_');
        let called = after.starts_with(['(', ':', '<']);
        let listed = before.ends_with(['(', ',', '[']) || name.contains("::");
        let line = &text[text[..at].rfind('\n').map_or(0, |end| end + 1)..at];
        let comment = line.trim_start().starts_with("//");
        whole && !called && listed && !comment
    })
}

/// A production source as the rule of the free functions reads it: its crate, its path, the
/// functions of it that take a world first, and its production code.
#[derive(Debug)]
struct WorldSource<'a> {
    krate: &'a Crate,
    path: &'a str,
    functions: &'a [WorldFirst],
    code: &'a str,
}

/// Each free function of `sources`, visible past its module, that takes the world first and that
/// no source names as a value, of its own crate or of a crate whose manifest depends on it, the
/// only ones that reach it: by its path, line and name. A local of the same name in a crate that
/// cannot name the function is no use of it.
fn unvalued(sources: &[WorldSource<'_>]) -> Vec<String> {
    let mut found = Vec::new();
    for source in sources {
        let owner = source.krate;
        let reaches = |user: &Crate| {
            user.name == owner.name
                || (user.manifest.dependencies()).any(|(name, _)| name == owner.name)
        };
        let free = (source.functions.iter()).filter(|f| f.visible && !f.name.contains("::"));
        for function in free {
            let valued = sources
                .iter()
                .any(|user| reaches(user.krate) && named_as_value(user.code, &function.name));
            if !valued {
                found.push(format!(
                    "{}:{} {}",
                    source.path, function.line, function.name
                ));
            }
        }
    }
    found
}

pub(crate) fn a_free_function_that_takes_a_world_first_is_a_system(
    workspace: &Workspace,
) -> Examined {
    // The world rule (02-engine-core.md, Structural rules): what acts on the match's content is a
    // function of its module's type, and a value made from the world a constructor of its own. A
    // free function past its module that takes the world first is a system or a function a table
    // holds, named as a value.
    let sources: Vec<WorldSource<'_>> = workspace
        .sources()
        .iter()
        .filter_map(|file| {
            Some(WorldSource {
                krate: workspace.holder(&file.path)?,
                path: &file.path,
                functions: &file.findings().world_first,
                code: file.production()?,
            })
        })
        .collect();
    assert_eq!(unvalued(&sources), Vec::<String>::new());
    Examined(sources.len())
}

/// A trait's name at a line of a source: one it declares, or one it names.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct TraitName {
    line: usize,
    name: String,
}

/// Each trait `text` declares, gated or not, at any depth of its modules, as a test's trait
/// counts.
pub(crate) fn declared_traits(text: &ParsedCode<'_>) -> Vec<TraitName> {
    struct Traits(Vec<TraitName>);
    impl Visit<'_> for Traits {
        fn visit_item_trait(&mut self, item: &ItemTrait) {
            self.0.push(TraitName {
                line: item.ident.span().start().line,
                name: item.ident.to_string(),
            });
            visit::visit_item_trait(self, item);
        }
    }
    // A file that holds no such word declares none, and its parse is skipped.
    if !text.code.contains("trait") {
        return Vec::new();
    }
    let mut traits = Traits(Vec::new());
    traits.visit_file(text.file());
    traits.0
}

/// Whether `name` is a crate's own trait on the world, `<Module>WorldCrate`.
fn is_crate_trait(name: &str) -> bool {
    name.len() > "WorldCrate".len() && name.ends_with("WorldCrate")
}

/// Each `<Module>WorldCrate` the code of `text` names, its declaration's among them, a comment's
/// and a string's none.
pub(crate) fn crate_trait_names(text: &ParsedCode<'_>) -> Vec<TraitName> {
    fn walk(tokens: TokenStream, found: &mut Vec<TraitName>) {
        for token in tokens {
            match token {
                TokenTree::Ident(ident) => {
                    let name = ident.to_string();
                    if is_crate_trait(&name) {
                        let line = ident.span().start().line;
                        found.push(TraitName { line, name });
                    }
                }
                TokenTree::Group(group) => walk(group.stream(), found),
                TokenTree::Punct(_) | TokenTree::Literal(_) => {}
            }
        }
    }
    let mut found = Vec::new();
    if text.code.contains("WorldCrate") {
        walk(text.tokens().clone(), &mut found);
    }
    found
}

/// Each trait of `traits`, a file's, that the world rule refuses: a test trait on the world,
/// `<Module>WorldTest`; a crate's internals trait on it, `<Module>WorldCrateInternals`; and a
/// module's trait on `Match`, `<Module>Match` or `<Module>MatchInternals`, as a match a module
/// builds comes from the module's type.
fn refused_traits(traits: &[TraitName]) -> impl Iterator<Item = &TraitName> {
    const REFUSED: [&str; 4] = [
        "WorldTest",
        "WorldCrateInternals",
        "Match",
        "MatchInternals",
    ];
    traits.iter().filter(|declared| {
        let name = declared.name.as_str();
        REFUSED
            .iter()
            .any(|suffix| name.len() > suffix.len() && name.ends_with(suffix))
    })
}

pub(crate) fn no_trait_is_a_test_trait_on_the_world_or_a_modules_trait_on_a_match(
    workspace: &Workspace,
) -> Examined {
    // The world rule (02-engine-core.md, Structural rules): a world trait holds the whole match and
    // the fast access to a module's systems, for other crates, its own crate, or the tests and
    // benches of any crate; a test's verbs belong to its fixture or its capability's type, and a
    // match a module builds to the module's type. Test code counts, as these traits lived in it.
    let mut found = Vec::new();
    for file in workspace.sources() {
        for refused in refused_traits(&file.findings().traits) {
            found.push(format!("{}:{} {}", file.path, refused.line, refused.name));
        }
    }
    assert_eq!(found, Vec::<String>::new());
    Examined(workspace.sources().len())
}

#[test]
fn the_world_rule_finds_each_trait_it_refuses() {
    // Each refused form, at any visibility, an `unsafe` one and one in a module too; the world
    // traits it keeps, a trait named `Match` alone, a type of such a name, and a trait a comment
    // or a string names are none.
    let text = "pub unsafe trait UnitsWorldTest {}
pub(crate) trait ActionsWorldCrateInternals {}
mod inner {
    trait SessionMatch: Sized {}
}
pub(super) trait HarnessMatchInternals {}
pub trait SimWorld {}
pub(crate) trait PlayersWorldCrate {}
pub trait SimWorldInternals {}
trait Match {}
pub struct ScriptedMatch;
// trait CommentWorldTest {}
const S: &str = \"trait TextWorldTest {}\";
";
    let traits = declared_traits(&ParsedCode::new("a.rs", text));
    let refused: Vec<(usize, &str)> = refused_traits(&traits)
        .map(|refused| (refused.line, refused.name.as_str()))
        .collect();
    assert_eq!(
        refused,
        [
            (1, "UnitsWorldTest"),
            (2, "ActionsWorldCrateInternals"),
            (4, "SessionMatch"),
            (6, "HarnessMatchInternals"),
        ]
    );
}

/// A source as the rule of a crate's own world trait reads it: its crate's name, its path, the
/// traits it declares and each `<Module>WorldCrate` it names.
#[derive(Debug)]
struct CrateTraitSource<'a> {
    krate: &'a str,
    path: &'a str,
    declared: &'a [TraitName],
    named: &'a [TraitName],
}

/// Each use of a `<Module>WorldCrate` trait outside the crate that declares it, among `sources`:
/// by the path, the line and the trait. Such a trait is its own crate's alone (02-engine-core.md,
/// Structural rules): another crate takes the module's `<Module>World`, and a test or a bench its
/// `<Module>WorldInternals`.
fn foreign_crate_traits(sources: &[CrateTraitSource<'_>]) -> Vec<String> {
    let mut owners = BTreeMap::new();
    for source in sources {
        for declared in (source.declared.iter()).filter(|declared| is_crate_trait(&declared.name)) {
            owners.insert(declared.name.as_str(), source.krate);
        }
    }
    let mut found = Vec::new();
    for source in sources {
        for named in source.named {
            let owner = owners.get(named.name.as_str());
            if owner.is_some_and(|&owner| owner != source.krate) {
                found.push(format!("{}:{} {}", source.path, named.line, named.name));
            }
        }
    }
    found
}

pub(crate) fn no_crate_names_another_crates_own_world_trait(workspace: &Workspace) -> Examined {
    let sources: Vec<CrateTraitSource<'_>> = workspace
        .sources()
        .iter()
        .filter_map(|file| {
            let findings = file.findings();
            Some(CrateTraitSource {
                krate: &workspace.holder(&file.path)?.name,
                path: &file.path,
                declared: &findings.traits,
                named: &findings.crate_trait_names,
            })
        })
        .collect();
    assert_eq!(foreign_crate_traits(&sources), Vec::<String>::new());
    Examined(sources.len())
}

#[test]
fn the_crate_trait_rule_finds_each_use_outside_its_crate() {
    // `a` declares `AWorldCrate` and uses it; `b` imports it and names it in a bound; `c` names
    // `AWorldCrateInternals` and `AWorld`, other traits, `XWorldCrate`, which no crate declares,
    // and `AWorldCrate` in a comment and a string alone.
    let files = [
        (
            "a",
            "a.rs",
            "pub(crate) trait AWorldCrate {}\nimpl AWorldCrate for World {}\n",
        ),
        (
            "b",
            "b.rs",
            "use a::{AWorld, AWorldCrate};\nfn f<W: AWorldCrate>() {}\n",
        ),
        (
            "c",
            "c.rs",
            "use a::AWorldCrateInternals;\nuse a::AWorld;\nuse x::XWorldCrate;\n// AWorldCrate\nconst S: &str = \"AWorldCrate\";\n",
        ),
    ];
    let read: Vec<(Vec<TraitName>, Vec<TraitName>)> = files
        .iter()
        .map(|(_, path, text)| {
            let text = ParsedCode::new(path, text);
            (declared_traits(&text), crate_trait_names(&text))
        })
        .collect();
    let sources: Vec<CrateTraitSource<'_>> = files
        .iter()
        .zip(&read)
        .map(|(&(krate, path, _), (declared, named))| CrateTraitSource {
            krate,
            path,
            declared,
            named,
        })
        .collect();
    assert_eq!(
        foreign_crate_traits(&sources),
        ["b.rs:1 AWorldCrate", "b.rs:2 AWorldCrate"]
    );
}

#[test]
fn the_world_rule_finds_each_function_that_takes_a_world_first() {
    // A free function and methods, of each form of a reference to a world, their visibility
    // read from their modifiers; a method of a trait's impl, one that takes the world later,
    // one that takes a world by value and one a gate holds are none.
    let text = "pub fn a(world: &World) {}\n\
        impl<'w> Owner<'w> {\n    pub(crate) const fn b<T>(\n        w: &'w mut World,\n    ) {}\n\
        \x20   pub(super) fn c(world: &mut World, x: u8) {}\n    fn d(x: u8, world: &World) {}\n}\n\
        impl Trait for Owner {\n    fn e(world: &World) {}\n}\n\
        fn f(world: World) {}\nfn g(world: &'a World) {}\n#[cfg(test)]\nfn h(world: &World) {}\n";
    let found = world_first(
        &SourceFile::new("crates/x/src/a.rs", text),
        &ParsedCode::new("a.rs", text),
    );
    let expected = [
        (1, "a", true),
        (3, "Owner::b", true),
        (6, "Owner::c", false),
        (13, "g", false),
    ];
    let expected: Vec<WorldFirst> = expected
        .into_iter()
        .map(|(line, name, visible)| WorldFirst {
            line,
            name: name.to_owned(),
            visible,
        })
        .collect();
    assert_eq!(found, expected);
    // A name passed or listed as a value counts; a call, a path through it, a longer name and a
    // comment's mention do not.
    assert!(named_as_value(".add_systems(Owner::run)", "Owner::run"));
    assert!(named_as_value("[a, run, b]", "run"));
    assert!(!named_as_value("Owner::run(world)", "Owner::run"));
    assert!(!named_as_value("Owner::run::<T>(world)", "Owner::run"));
    assert!(!named_as_value(
        ".add_systems(Owner::running)",
        "Owner::run"
    ));
    assert!(!named_as_value("let x = run;", "run"));
    assert!(!named_as_value("/// As `Owner::run` does.", "Owner::run"));
    // `a` declares `step`, which `b` holds in a list: a use of it only where `b` depends on `a`.
    let declaring = "pub fn step(world: &World) {}\n";
    let functions = world_first(
        &SourceFile::new("crates/a/src/a.rs", declaring),
        &ParsedCode::new("a.rs", declaring),
    );
    let a = Crate::sample("a", "[package]\nname = \"a\"\n");
    for (dependencies, expected) in [("", &["a.rs:1 step"][..]), ("a.workspace = true\n", &[])] {
        let manifest = format!("[package]\nname = \"b\"\n\n[dependencies]\n{dependencies}");
        let b = Crate::sample("b", &manifest);
        let sources = [
            WorldSource {
                krate: &a,
                path: "a.rs",
                functions: &functions,
                code: declaring,
            },
            WorldSource {
                krate: &b,
                path: "b.rs",
                functions: &[],
                code: "const STEPS: [Step; 2] = [x, step];\n",
            },
        ];
        assert_eq!(unvalued(&sources), expected, "{dependencies}");
    }
}
