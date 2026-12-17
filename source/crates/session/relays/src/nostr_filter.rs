use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

/// What a subscription asks a relay for, NIP-01's filter: the events of these kinds, each with a
/// tag of one of these values for each tag filter. A relay may send others: a reader checks what
/// it takes (05-protocol-spec.md, A relay is trusted for nothing).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NostrFilter {
    pub kinds: Vec<u16>,
    pub tags: Vec<TagFilter>,
}

/// The values a tag of one letter, which relays index, must take one of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagFilter {
    letter: char,
    values: Vec<String>,
}

impl TagFilter {
    /// The tag `name`, of one ASCII letter, at one of `values`.
    pub fn new(name: &str, values: Vec<String>) -> Self {
        let mut letters = name.chars();
        let (Some(letter), None) = (letters.next(), letters.next()) else {
            panic!("a relay indexes a tag of one letter, not {name:?}");
        };
        assert!(letter.is_ascii_alphabetic(), "{name:?} is no letter");
        Self { letter, values }
    }
}

/// NIP-01's object: `kinds`, then `#<letter>` for each tag filter.
impl Serialize for NostrFilter {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(1 + self.tags.len()))?;
        map.serialize_entry("kinds", &self.kinds)?;
        for tag in &self.tags {
            map.serialize_entry(&format!("#{}", tag.letter), &tag.values)?;
        }
        map.end()
    }
}

#[cfg(test)]
mod tests {
    use campfire_codec::Json;

    use crate::nostr_filter::{NostrFilter, TagFilter};

    #[test]
    fn a_filter_writes_nip_01_s_object() {
        let filter = NostrFilter {
            kinds: vec![32_710],
            tags: vec![TagFilter::new("f", vec!["ab".to_owned(), "cd".to_owned()])],
        };
        assert_eq!(
            Json::write(&filter),
            r##"{"kinds":[32710],"#f":["ab","cd"]}"##
        );
    }

    #[test]
    #[should_panic(expected = "a relay indexes a tag of one letter")]
    fn a_tag_filter_of_a_longer_name_is_a_logic_error() {
        let _ = TagFilter::new("map", Vec::new());
    }
}
