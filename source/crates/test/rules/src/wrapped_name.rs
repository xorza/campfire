use proc_macro2::{TokenStream, TokenTree};

use crate::parsed_code::ParsedCode;

/// A type a wrapper names, at its line: the first name past the wrapper's `<` and a lifetime, as
/// `ById` of `Mut<'_, ById<K, T>>` or `Vec` of `Local<Vec<Entity>>`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct WrappedName {
    pub(crate) line: usize,
    pub(crate) name: String,
}

/// Each type `text`'s code wraps in `wrapper`, as `wrapper<T>` or `wrapper<'a, T>`; a comment's
/// and a string's none.
pub(crate) fn wrapped_names(text: &ParsedCode<'_>, wrapper: &str) -> Vec<WrappedName> {
    fn walk(tokens: TokenStream, wrapper: &str, found: &mut Vec<WrappedName>) {
        let tokens: Vec<TokenTree> = tokens.into_iter().collect();
        for (at, token) in tokens.iter().enumerate() {
            match token {
                TokenTree::Ident(ident) if ident == wrapper => {
                    if let Some(name) = named_type(&tokens[at + 1..]) {
                        let line = ident.span().start().line;
                        found.push(WrappedName { line, name });
                    }
                }
                TokenTree::Group(group) => walk(group.stream(), wrapper, found),
                TokenTree::Ident(_) | TokenTree::Punct(_) | TokenTree::Literal(_) => {}
            }
        }
    }
    /// The type's name past `<` and a lifetime and its comma, when `after` starts so.
    fn named_type(after: &[TokenTree]) -> Option<String> {
        let mut rest = match after {
            [TokenTree::Punct(open), rest @ ..] if open.as_char() == '<' => rest,
            _ => return None,
        };
        if let [
            TokenTree::Punct(tick),
            TokenTree::Ident(_),
            TokenTree::Punct(comma),
            tail @ ..,
        ] = rest
            && tick.as_char() == '\''
            && comma.as_char() == ','
        {
            rest = tail;
        }
        match rest {
            [TokenTree::Ident(name), ..] => Some(name.to_string()),
            _ => None,
        }
    }
    let mut found = Vec::new();
    if text.code.contains(wrapper) {
        walk(text.tokens().clone(), wrapper, &mut found);
    }
    found
}

#[test]
fn a_wrapped_name_is_the_first_past_the_wrappers_lifetime() {
    let text = "fn f(a: Mut<'_, ById<K, T>>, b: Local<Vec<Entity>>, c: Mut<Plain>) {\n\
        \x20   // Mut<'_, Commented>\n\
        \x20   let s = \"Mut<Quoted>\";\n\
        \x20   let m: MutRef<Other>;\n\
        }\n";
    let text = ParsedCode::new("a.rs", text);
    let names = |wrapper| {
        wrapped_names(&text, wrapper)
            .into_iter()
            .map(|named| (named.line, named.name))
            .collect::<Vec<_>>()
    };
    assert_eq!(names("Mut"), [(1, "ById".into()), (1, "Plain".into())]);
    assert_eq!(names("Local"), [(1, "Vec".into())]);
}
