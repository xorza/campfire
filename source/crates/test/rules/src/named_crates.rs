use std::collections::BTreeSet;

use crate::parsed_code::ParsedCode;

/// The crates a file's code names, by view: the first segment of each path of two segments or
/// more, so a name in a string or a comment, and one a longer path holds past its start, are
/// none.
#[derive(Debug, Default)]
pub(crate) struct NamedCrates {
    /// Of all its code, gated or not.
    pub(crate) code: BTreeSet<String>,
    pub(crate) production: BTreeSet<String>,
    pub(crate) library: BTreeSet<String>,
}

impl NamedCrates {
    /// Those of a file whose code `text` holds, of its `production` and its `library` views,
    /// each none where the file has no such view.
    pub(crate) fn of(
        text: &ParsedCode<'_>,
        production: Option<&ParsedCode<'_>>,
        library: Option<&ParsedCode<'_>>,
    ) -> Self {
        let firsts = |code: &ParsedCode<'_>| -> BTreeSet<String> {
            (code.paths().iter())
                .filter_map(|path| path.text.split_once("::"))
                .map(|(first, _)| first.to_owned())
                .collect()
        };
        Self {
            code: firsts(text),
            production: production.map_or_else(BTreeSet::new, firsts),
            library: library.map_or_else(BTreeSet::new, firsts),
        }
    }

    /// Whether `view` holds the crate of `package`, its name with each `-` as `_`.
    pub(crate) fn names(view: &BTreeSet<String>, package: &str) -> bool {
        view.contains(&package.replace('-', "_"))
    }
}

impl<'a> Extend<&'a Self> for NamedCrates {
    fn extend<T: IntoIterator<Item = &'a Self>>(&mut self, files: T) {
        for file in files {
            self.code.extend(file.code.iter().cloned());
            self.production.extend(file.production.iter().cloned());
            self.library.extend(file.library.iter().cloned());
        }
    }
}

#[test]
fn a_crate_is_named_by_a_path_it_starts() {
    let named = |code: &str| NamedCrates::of(&ParsedCode::new("a.rs", code), None, None).code;
    // A path's first segment names its crate, in an import, a group, a call, an attribute and
    // after `::`; a string's, a comment's, a later segment's and a name alone do not.
    let code = "use a_b::C;\nlet s = \"c_d::E\"; // g_h::I\ne_f::g();\nother::a_x::C;\nuse j;\n#[k::l]\nfn f() { (::m::n(x)); }\nuse o::{p, q::r};\n";
    let expected = ["a_b", "e_f", "k", "m", "o", "other"].map(str::to_owned);
    assert_eq!(named(code), BTreeSet::from(expected));
    // A package is named by its crate's name, and by no longer or shorter one.
    let view = named("use bytes::Bytes;\nlet b = campfire_net_bytes::Reader::new();");
    assert!(NamedCrates::names(&view, "bytes"));
    assert!(NamedCrates::names(&view, "campfire-net-bytes"));
    assert!(!NamedCrates::names(&view, "campfire-net"));
    assert!(!NamedCrates::names(&view, "net-bytes"));
    // Each view holds what its code names, and a file of no such view none.
    let production = ParsedCode::new("a.rs", "use a::B;");
    let views = NamedCrates::of(
        &ParsedCode::new("a.rs", "use a::B; use c::D;"),
        Some(&production),
        None,
    );
    assert_eq!(views.production, BTreeSet::from(["a".to_owned()]));
    assert_eq!(views.library, BTreeSet::new());
    let mut all = NamedCrates::default();
    all.extend([
        &views,
        &NamedCrates::of(&ParsedCode::new("b.rs", "e::f();"), None, None),
    ]);
    assert_eq!(all.code, BTreeSet::from(["a", "c", "e"].map(str::to_owned)));
    assert_eq!(all.production, views.production);
}
