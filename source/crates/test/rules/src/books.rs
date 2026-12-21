use std::collections::BTreeSet;

use syn::visit::{self, Visit};
use syn::{ItemImpl, Type};

use crate::examined::Examined;
use crate::parsed_code::ParsedCode;
use crate::workspace::Workspace;
use crate::wrapped_name::{WrappedName, wrapped_names};

/// The crate of `Book` and `BookWorld`, whose `with_book` alone takes a book out of its world.
const BOOK_CRATE: &str = "campfire-declarations";

/// The name of each type `text` implements `Book` for, gated or not, at any depth: its last
/// segment's, as `ById` of `ById<K, T>`.
pub(crate) fn declared_books(text: &ParsedCode<'_>) -> BTreeSet<String> {
    struct Books(BTreeSet<String>);
    impl Visit<'_> for Books {
        fn visit_item_impl(&mut self, item: &ItemImpl) {
            let book = (item.trait_.as_ref())
                .and_then(|(path, _)| path.segments.last())
                .is_some_and(|segment| segment.ident == "Book");
            if book && let Type::Path(path) = &*item.self_ty {
                let name = path.path.segments.last().map(|segment| &segment.ident);
                self.0.extend(name.map(ToString::to_string));
            }
            visit::visit_item_impl(self, item);
        }
    }
    // A file that holds no such word implements none, and its parse is skipped.
    if !text.code.contains("Book for") {
        return BTreeSet::new();
    }
    let mut books = Books(BTreeSet::new());
    books.visit_file(text.file());
    books.0
}

/// Each `Mut` of a book of `books` that `named`, a file's names at `path`, holds: by its path,
/// its line and the book.
fn book_muts(path: &str, named: &[WrappedName], books: &BTreeSet<String>) -> Vec<String> {
    (named.iter())
        .filter(|named| books.contains(&named.name))
        .map(|named| format!("{path}:{} {}", named.line, named.name))
        .collect()
}

pub(crate) fn a_book_is_read_beside_its_world_by_reference(workspace: &Workspace) -> Examined {
    // A book is an immutable resource (02-engine-core.md, A book is an immutable resource), and
    // Bevy's `resource_scope` hands a `Mut` of one: outside `declarations`, whose `with_book`
    // hands it on by `&`, no code names a `Mut` of a book, tests' among them.
    let books: BTreeSet<String> = (workspace.sources().iter())
        .flat_map(|file| file.findings().books.iter().cloned())
        .collect();
    assert!(
        books.contains("ActionBook"),
        "the scan finds the workspace's books"
    );
    let mut found = Vec::new();
    let mut examined = 0;
    for file in workspace.sources() {
        if workspace
            .holder(&file.path)
            .is_some_and(|holder| holder.name == BOOK_CRATE)
        {
            continue;
        }
        examined += 1;
        found.extend(book_muts(&file.path, &file.findings().mut_names, &books));
    }
    assert_eq!(found, Vec::<String>::new());
    Examined(examined)
}

#[test]
fn the_book_rule_finds_each_mut_of_a_book() {
    // `a.rs` declares two books, one generic, beside a plain resource and a trait's other impl;
    // `b.rs` names a `Mut` of each, of the resource, and of a book in a comment and a string.
    let declaring = "impl Book for ActionBook {}\n\
        impl<K, T: PerId<K>> declarations::Book for ById<K, T> {}\n\
        impl Resource for Plain {}\nimpl Other for OtherBook {}\n";
    let books = declared_books(&ParsedCode::new("a.rs", declaring));
    assert_eq!(books, BTreeSet::from(["ActionBook".into(), "ById".into()]));
    let naming = "fn f(world: &mut World) {\n\
        \x20   world.resource_scope(|world, book: Mut<'_, ActionBook>| {});\n\
        \x20   world.resource_scope(|world, book: Mut<ById<UnitType, Responses>>| {});\n\
        \x20   world.resource_scope(|world, plain: Mut<'_, Plain>| {});\n\
        \x20   // Mut<'_, ActionBook>\n\
        \x20   let s = \"Mut<'_, ActionBook>\";\n\
        }\n";
    let named = wrapped_names(&ParsedCode::new("b.rs", naming), "Mut");
    assert_eq!(
        book_muts("b.rs", &named, &books),
        ["b.rs:2 ActionBook", "b.rs:3 ById"]
    );
}
