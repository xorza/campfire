use std::collections::BTreeMap;
use std::collections::btree_map;

use campfire_values::TextId;

use crate::zero_hour::types::text_pattern::TextPattern;

/// The mode's texts by their ids, each id one text (09-zero-hour.md, Texts merge by one checked
/// insert).
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ModeTexts(BTreeMap<TextId, TextPattern>);

impl ModeTexts {
    /// Takes `pattern` under `id`, which it holds no other text under.
    pub(crate) fn insert(&mut self, id: TextId, pattern: TextPattern) {
        match self.0.entry(id) {
            btree_map::Entry::Vacant(vacant) => {
                vacant.insert(pattern);
            }
            btree_map::Entry::Occupied(held) => assert_eq!(
                held.get(),
                &pattern,
                "a text id is one text: {}",
                held.key()
            ),
        }
    }

    /// Whether it holds a text under `id`: a stage that meets one text again, as an action of
    /// many buttons, keeps the first it met.
    pub(crate) fn holds(&self, id: &TextId) -> bool {
        self.0.contains_key(id)
    }

    /// Its texts, by their ids in order.
    pub(crate) fn iter(&self) -> btree_map::Iter<'_, TextId, TextPattern> {
        self.0.iter()
    }
}

/// Merges by `insert`, so a stage's texts join by `extend`.
impl Extend<(TextId, TextPattern)> for ModeTexts {
    fn extend<I: IntoIterator<Item = (TextId, TextPattern)>>(&mut self, texts: I) {
        for (id, pattern) in texts {
            self.insert(id, pattern);
        }
    }
}

impl FromIterator<(TextId, TextPattern)> for ModeTexts {
    fn from_iter<I: IntoIterator<Item = (TextId, TextPattern)>>(texts: I) -> Self {
        let mut held = Self::default();
        held.extend(texts);
        held
    }
}

impl<const N: usize> From<[(TextId, TextPattern); N]> for ModeTexts {
    fn from(texts: [(TextId, TextPattern); N]) -> Self {
        texts.into_iter().collect()
    }
}

impl IntoIterator for ModeTexts {
    type Item = (TextId, TextPattern);
    type IntoIter = btree_map::IntoIter<TextId, TextPattern>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a> IntoIterator for &'a ModeTexts {
    type Item = (&'a TextId, &'a TextPattern);
    type IntoIter = btree_map::Iter<'a, TextId, TextPattern>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(text: &str) -> TextId {
        TextId::new(text).unwrap()
    }

    #[test]
    fn texts_merge_by_id_and_hold_a_text_again_only_as_itself() {
        let mut texts = ModeTexts::from([(id("b-two"), TextPattern::from("Two"))]);
        assert!(texts.holds(&id("b-two")));
        assert!(!texts.holds(&id("a-one")));
        texts.extend([
            (id("a-one"), TextPattern::from("One")),
            (id("b-two"), TextPattern::from("Two")),
        ]);
        let held: Vec<(&str, &TextPattern)> =
            texts.iter().map(|(id, text)| (id.as_str(), text)).collect();
        assert_eq!(
            held,
            [
                ("a-one", &TextPattern::from("One")),
                ("b-two", &TextPattern::from("Two"))
            ]
        );
    }

    #[test]
    #[should_panic(expected = "a text id is one text: a-one")]
    fn two_texts_of_one_id_are_a_logic_error() {
        let mut texts = ModeTexts::default();
        texts.insert(id("a-one"), TextPattern::from("One"));
        texts.insert(id("a-one"), TextPattern::from("Another"));
    }
}
