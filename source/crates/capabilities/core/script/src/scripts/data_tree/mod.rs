use std::fmt;
use std::sync::Arc;

use campfire_math::Num;
use serde::Deserialize;
use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};

use crate::plain_script_arg;
use crate::scripts::api_holder::ScriptHandle;
use crate::scripts::handle_holds::HandleHolds;
use crate::scripts::script_text::ScriptText;
use crate::scripts::script_value::ScriptValue;
use crate::scripts::script_value::script_list::ScriptList;

/// A data file of a package, as a bot's `ctx.data` and `ctx.map.data` read it: a tree of tables,
/// lists and values, held flat and read in place, so no call copies a node it does not read
/// (03-game-scripting.md, A bot reads a data file of its package). Its first node is the file's
/// table.
#[derive(Debug, PartialEq, Eq)]
pub struct DataTree {
    nodes: Vec<TreeNode>,
    /// The entries of every table, each table's a run sorted by key.
    entries: Vec<TreeEntry>,
    /// The items of every list, each list's a run in order, each a node's place.
    items: Vec<u32>,
}

/// A node of a tree: a table, by its run of entries; a list, by its run of items; or a value.
#[derive(Debug, PartialEq, Eq)]
enum TreeNode {
    Table(TreeRun),
    List(TreeRun),
    Value(TreeValue),
}

/// A run of a table's entries or a list's items: its first place and its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TreeRun {
    start: u32,
    end: u32,
}

/// A value of a tree, as data writes it: a flag, an integer, a decimal string, which is a `Num`,
/// as a mode's param reads one, or a text, kept as Rust's own, as a script's text is of one
/// thread and the mode that reads the tree is shared between threads, so a read copies it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum TreeValue {
    Flag(bool),
    Int(i64),
    Num(Num),
    Text(Box<str>),
}

/// A table's entry: its key and its node's place.
#[derive(Debug, PartialEq, Eq)]
struct TreeEntry {
    key: Box<str>,
    node: u32,
}

/// A table or a list of a data file as a script holds it, `Data` in scripts: its tree, shared,
/// and its node's place.
#[derive(Debug, Clone)]
pub struct DataNode {
    tree: Arc<DataTree>,
    node: u32,
}

/// The builder of a tree from a data file, as serde reads it: each node it reads pushed, with
/// its place returned.
#[derive(Debug)]
struct TreeSeed<'t> {
    tree: &'t mut DataTree,
}

impl DataTree {
    /// The node at `node` as a script reads it: a table or a list as a handle of `tree`, a value
    /// as its own.
    fn read(tree: &Arc<Self>, node: u32) -> ScriptValue {
        match &tree.nodes[node as usize] {
            TreeNode::Table(_) | TreeNode::List(_) => ScriptValue::of(DataNode {
                tree: Arc::clone(tree),
                node,
            }),
            TreeNode::Value(TreeValue::Flag(flag)) => ScriptValue::of(*flag),
            TreeNode::Value(TreeValue::Int(int)) => ScriptValue::of(*int),
            TreeNode::Value(TreeValue::Num(num)) => ScriptValue::of(*num),
            TreeNode::Value(TreeValue::Text(text)) => ScriptValue::of(ScriptText::from(&**text)),
        }
    }

    /// Pushes `node`, returning its place, a `u32`, which bounds a tree's nodes.
    fn push(&mut self, node: TreeNode) -> Result<u32, TreeFull> {
        let at = u32::try_from(self.nodes.len()).map_err(|_| TreeFull)?;
        self.nodes.push(node);
        Ok(at)
    }

    /// The run from `start` to `end`, each a `u32`, which bounds a tree's entries and items.
    fn run(start: usize, end: usize) -> Result<TreeRun, TreeFull> {
        let start = u32::try_from(start).map_err(|_| TreeFull)?;
        let end = u32::try_from(end).map_err(|_| TreeFull)?;
        Ok(TreeRun { start, end })
    }
}

/// A tree past the places a `u32` counts.
#[derive(Debug)]
struct TreeFull;

impl fmt::Display for TreeFull {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a data file of more nodes than a u32 counts")
    }
}

/// The tree of a data file: its table, each table, list and value below it; a float, which no
/// script reads, is refused, as data writes a decimal as a string.
impl<'de> Deserialize<'de> for DataTree {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut tree = Self {
            nodes: Vec::new(),
            entries: Vec::new(),
            items: Vec::new(),
        };
        TreeSeed { tree: &mut tree }.deserialize(deserializer)?;
        Ok(tree)
    }
}

impl<'de> DeserializeSeed<'de> for TreeSeed<'_> {
    type Value = u32;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<u32, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for TreeSeed<'_> {
    type Value = u32;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a table, a list, a flag, an integer or a string")
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<u32, E> {
        self.value(TreeValue::Flag(value))
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<u32, E> {
        self.value(TreeValue::Int(value))
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<u32, E> {
        let value = i64::try_from(value).map_err(|_| E::custom("an integer past i64"))?;
        self.value(TreeValue::Int(value))
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<u32, E> {
        let value = match value.parse::<Num>() {
            Ok(num) => TreeValue::Num(num),
            Err(_) => TreeValue::Text(value.into()),
        };
        self.value(value)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<u32, A::Error> {
        let tree = self.tree;
        let at = tree
            .push(TreeNode::List(TreeRun { start: 0, end: 0 }))
            .map_err(de::Error::custom)?;
        let mut items = Vec::new();
        while let Some(item) = seq.next_element_seed(TreeSeed { tree: &mut *tree })? {
            items.push(item);
        }
        let start = tree.items.len();
        tree.items.extend(items);
        let run = DataTree::run(start, tree.items.len()).map_err(de::Error::custom)?;
        tree.nodes[at as usize] = TreeNode::List(run);
        Ok(at)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<u32, A::Error> {
        let tree = self.tree;
        let at = tree
            .push(TreeNode::Table(TreeRun { start: 0, end: 0 }))
            .map_err(de::Error::custom)?;
        let mut entries = Vec::new();
        while let Some(key) = map.next_key::<String>()? {
            let node = map.next_value_seed(TreeSeed { tree: &mut *tree })?;
            entries.push(TreeEntry {
                key: key.into_boxed_str(),
                node,
            });
        }
        entries.sort_unstable_by(|a, b| a.key.cmp(&b.key));
        if let Some(pair) = entries.windows(2).find(|pair| pair[0].key == pair[1].key) {
            return Err(de::Error::custom(format_args!(
                "the key {} twice",
                pair[0].key
            )));
        }
        let start = tree.entries.len();
        tree.entries.extend(entries);
        let run = DataTree::run(start, tree.entries.len()).map_err(de::Error::custom)?;
        tree.nodes[at as usize] = TreeNode::Table(run);
        Ok(at)
    }
}

impl TreeSeed<'_> {
    /// Pushes the node of `value`, returning its place.
    fn value<E: de::Error>(self, value: TreeValue) -> Result<u32, E> {
        self.tree
            .push(TreeNode::Value(value))
            .map_err(de::Error::custom)
    }
}

impl DataNode {
    /// The handle of the table of `tree`.
    pub fn root(tree: Arc<DataTree>) -> Self {
        debug_assert!(
            matches!(tree.nodes.first(), Some(TreeNode::Table(_))),
            "a data file is a table"
        );
        Self { tree, node: 0 }
    }

    /// The value of its table's entry `key`; `()` for a key it lacks, or for a list, as a script
    /// reads a table's missing key.
    pub(crate) fn get(&self, key: &str) -> ScriptValue {
        let TreeNode::Table(run) = self.tree.nodes[self.node as usize] else {
            return ScriptValue::UNIT;
        };
        let entries = &self.tree.entries[run.start as usize..run.end as usize];
        match entries.binary_search_by(|entry| (*entry.key).cmp(key)) {
            Ok(at) => DataTree::read(&self.tree, entries[at].node),
            Err(_) => ScriptValue::UNIT,
        }
    }

    /// The value of its list's item at `index`; `()` for an index past its items, or for a
    /// table, as `get` reads a missing key.
    pub(crate) fn at(&self, index: i64) -> ScriptValue {
        self.item(index)
            .map_or(ScriptValue::UNIT, |node| DataTree::read(&self.tree, node))
    }

    /// Its list's item at `index` when it is a text; `()` for any other, so a script tells a text
    /// from a table, which no other read of a value tells.
    pub(crate) fn text_at(&self, index: i64) -> ScriptValue {
        match self.item(index).map(|node| &self.tree.nodes[node as usize]) {
            Some(TreeNode::Value(TreeValue::Text(text))) => {
                ScriptValue::of(ScriptText::from(&**text))
            }
            _ => ScriptValue::UNIT,
        }
    }

    /// The node of its list's item at `index`; none past its items, or for a table.
    fn item(&self, index: i64) -> Option<u32> {
        let TreeNode::List(run) = self.tree.nodes[self.node as usize] else {
            return None;
        };
        let items = &self.tree.items[run.start as usize..run.end as usize];
        let index = usize::try_from(index).ok()?;
        items.get(index).copied()
    }

    /// The count of its table's entries or its list's items.
    pub(crate) fn len(&self) -> i64 {
        let run = match self.tree.nodes[self.node as usize] {
            TreeNode::Table(run) | TreeNode::List(run) => run,
            TreeNode::Value(_) => unreachable!("a handle is of a table or a list"),
        };
        i64::from(run.end - run.start)
    }

    /// Its table's keys, in their order; none for a list.
    pub(crate) fn keys(&self) -> ScriptList {
        let TreeNode::Table(run) = self.tree.nodes[self.node as usize] else {
            return ScriptList::default();
        };
        let entries = &self.tree.entries[run.start as usize..run.end as usize];
        entries
            .iter()
            .map(|entry| ScriptValue::of(ScriptText::from(&*entry.key)))
            .collect()
    }
}

plain_script_arg!(DataNode);

impl ScriptHandle for DataNode {
    const NAME: &'static str = "Data";
    const TITLE: &'static str = "Data, `ctx.data` and `ctx.map.data`";
    const HOLDS: HandleHolds = HandleHolds::Data;
}

#[cfg(test)]
mod tests;
