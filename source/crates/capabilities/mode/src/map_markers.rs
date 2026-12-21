use std::slice;

use crate::marker_spec::MarkerSpec;

/// The markers of a match's map, in the map's order, each name once, and their places sorted by
/// name, so a marker is found by its name in a binary search.
#[derive(Debug)]
pub struct MapMarkers {
    specs: Vec<MarkerSpec>,
    by_name: Vec<u32>,
}

impl MapMarkers {
    /// The markers `specs`, in the map's order, which names each once.
    pub(crate) fn new(specs: Vec<MarkerSpec>) -> Self {
        let mut by_name: Vec<u32> = (0..specs.len())
            .map(|at| u32::try_from(at).expect("a map's markers count in u32"))
            .collect();
        by_name.sort_unstable_by(|&a, &b| specs[place(a)].name.cmp(&specs[place(b)].name));
        debug_assert!(
            by_name
                .windows(2)
                .all(|pair| specs[place(pair[0])].name != specs[place(pair[1])].name),
            "a map names each marker once"
        );
        Self { specs, by_name }
    }

    /// The marker named `name`, when the map has one.
    pub fn named(&self, name: &str) -> Option<&MarkerSpec> {
        let found =
            (self.by_name).binary_search_by(|&at| self.specs[place(at)].name.as_str().cmp(name));
        found.ok().map(|at| &self.specs[place(self.by_name[at])])
    }

    /// Each marker, in the map's order.
    pub fn iter(&self) -> slice::Iter<'_, MarkerSpec> {
        self.specs.iter()
    }

    /// The markers, in the map's order.
    pub fn as_slice(&self) -> &[MarkerSpec] {
        &self.specs
    }
}

impl<'a> IntoIterator for &'a MapMarkers {
    type Item = &'a MarkerSpec;
    type IntoIter = slice::Iter<'a, MarkerSpec>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// The place in `specs` of `at`, a place `by_name` holds.
fn place(at: u32) -> usize {
    usize::try_from(at).expect("a u32 fits usize")
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use campfire_common::DeclaredName;

    use super::*;

    fn spec(name: &str) -> MarkerSpec {
        MarkerSpec {
            name: DeclaredName::new(name).unwrap(),
            tags: Box::new([]),
            position: None,
            region: None,
            team: None,
            params: BTreeMap::new(),
        }
    }

    #[test]
    fn a_marker_is_found_by_its_name_and_listed_in_the_maps_order() {
        let order = ["west", "camp", "east", "base"];
        let markers = MapMarkers::new(order.map(spec).into());
        let listed: Vec<&str> = markers.iter().map(|marker| marker.name.as_str()).collect();
        assert_eq!(listed, order);
        for name in order {
            assert_eq!(
                markers.named(name).map(|marker| marker.name.as_str()),
                Some(name)
            );
        }
        // A name before the first, between two and past the last finds none, nor does a map of no
        // marker.
        for name in ["a", "cave", "zone"] {
            assert!(markers.named(name).is_none(), "{name}");
        }
        assert!(MapMarkers::new(Vec::new()).named("west").is_none());
    }
}
