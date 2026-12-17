use campfire_codec::Toml;
use serde::de::value::{Error as ValueError, MapDeserializer};

use super::*;

/// The tree of `text`, refused as the read refuses it.
fn tree(text: &str) -> Arc<DataTree> {
    Arc::new(Toml::parse::<DataTree>(text).unwrap())
}

/// `value` as a node of a tree.
fn node(value: ScriptValue) -> DataNode {
    value.try_cast::<DataNode>().unwrap()
}

/// `value` as a text.
fn text(value: ScriptValue) -> String {
    value.into_text().unwrap().as_str().to_owned()
}

#[test]
fn a_tree_reads_its_tables_lists_and_values_in_place() {
    // Five keys, sorted as written out of order; a list of two tables, the first with a list of
    // two integers; a decimal string a `Num`, other strings a text.
    let root = DataNode::root(tree(
        "name = \"west\"\nflag = true\narmy = -3\nrate = \"0.5\"\n\
         build = [{ kind = \"barracks\", at = [1, 2] }, { kind = \"guard\" }]\n",
    ));
    assert_eq!(root.len(), 5);
    let keys: Vec<String> = root.keys().into_iter().map(text).collect();
    assert_eq!(keys, ["army", "build", "flag", "name", "rate"]);
    assert_eq!(root.get("army").as_int(), Some(-3));
    assert_eq!(root.get("flag").as_bool(), Some(true));
    assert_eq!(text(root.get("name")), "west");
    // 0.5 is 2²³ in a `Num` of 24 fractional bits.
    let rate = root.get("rate").try_cast::<Num>().unwrap();
    assert_eq!(rate, Num::from_bits(1 << 23));
    assert!(root.get("missing").is_unit());
    assert!(root.at(0).is_unit());
    let build = node(root.get("build"));
    assert_eq!(build.len(), 2);
    assert!(build.get("kind").is_unit());
    assert!(build.at(-1).is_unit());
    assert!(build.at(2).is_unit());
    assert_eq!(build.keys().into_iter().count(), 0);
    let barracks = node(build.at(0));
    assert_eq!(text(barracks.get("kind")), "barracks");
    let at = node(barracks.get("at"));
    assert_eq!(at.len(), 2);
    assert_eq!(at.at(0).as_int(), Some(1));
    assert_eq!(at.at(1).as_int(), Some(2));
    assert_eq!(text(node(build.at(1)).get("kind")), "guard");
    // A text read as one; an integer, a table and an item past the list's none.
    let names =
        node(DataNode::root(tree("names = [\"guard\", 4, { lost = \"Gone\" }]")).get("names"));
    assert_eq!(text(names.text_at(0)), "guard");
    assert!(names.text_at(1).is_unit());
    assert!(names.text_at(2).is_unit());
    assert!(names.text_at(3).is_unit());
    assert_eq!(text(node(names.at(2)).get("lost")), "Gone");
    // An empty file is an empty table.
    let empty = DataNode::root(tree(""));
    assert_eq!(empty.len(), 0);
    assert!(empty.get("army").is_unit());
}

#[test]
fn a_tree_refuses_a_float_and_a_key_twice() {
    // A float, which no script reads, and an integer past i64; TOML refuses a key twice itself,
    // so a map of another reader shows the tree's own refusal.
    assert!(Toml::parse::<DataTree>("rate = 0.5\n").is_err());
    let twice = MapDeserializer::<_, ValueError>::new([("a", 1_i64), ("a", 2)].into_iter());
    let refused = DataTree::deserialize(twice).unwrap_err();
    assert_eq!(refused.to_string(), "the key a twice");
    let past = MapDeserializer::<_, ValueError>::new([("a", u64::MAX)].into_iter());
    let refused = DataTree::deserialize(past).unwrap_err();
    assert_eq!(refused.to_string(), "an integer past i64");
}
