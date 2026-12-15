use std::borrow::Cow;

use bevy_ecs::component::ComponentId;
use bevy_replicon::shared::replication::storage::ReplicationStorage;
use campfire_vitals::{Counter, SampleWindow};
use serde::{Deserialize, Serialize};

/// The bytes each replicated component's values take as the replication encodes and decodes them,
/// by component, in Replicon's storage, which both its contexts carry (11-net-stack/replication.md,
/// Replication counts by component). Replicon encodes a changed value once for every client it goes
/// to.
#[derive(Debug, Default)]
pub struct ReplicationVitals {
    /// Each component's place in `flows`, by its id's index, from its first value.
    places: Vec<Option<usize>>,
    /// Each component's bytes, in the order of their first values.
    flows: Vec<ComponentFlow>,
}

#[derive(Debug)]
struct ComponentFlow {
    name: &'static str,
    written_bytes: Counter,
    read_bytes: Counter,
}

/// One replicated component's bytes in a window.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComponentSection {
    /// The component's type name.
    pub name: Cow<'static, str>,
    pub written_bytes: u64,
    pub read_bytes: u64,
}

impl ReplicationVitals {
    /// The vitals `storage` holds.
    pub fn of(storage: &mut ReplicationStorage) -> &mut Self {
        storage.global.get_or_default::<Self>()
    }

    /// Counts the `bytes` a value of the component `C`, of the id `id`, was encoded in.
    pub(crate) fn wrote<C>(&mut self, id: ComponentId, bytes: usize) {
        Self::wide(bytes, &mut self.flow::<C>(id).written_bytes);
    }

    /// Counts the `bytes` a value of the component `C`, of the id `id`, was decoded from.
    pub(crate) fn read<C>(&mut self, id: ComponentId, bytes: usize) {
        Self::wide(bytes, &mut self.flow::<C>(id).read_bytes);
    }

    fn wide(bytes: usize, counter: &mut Counter) {
        counter.add(u64::try_from(bytes).expect("a value's bytes fit 64 bits"));
    }

    /// The flow of the component `C` of the id `id`, which its first value places.
    fn flow<C>(&mut self, id: ComponentId) -> &mut ComponentFlow {
        let index = id.index();
        if self.places.len() <= index {
            self.places.resize(index + 1, None);
        }
        let place = *self.places[index].get_or_insert_with(|| {
            self.flows.push(ComponentFlow {
                name: core::any::type_name::<C>(),
                written_bytes: Counter::default(),
                read_bytes: Counter::default(),
            });
            self.flows.len() - 1
        });
        &mut self.flows[place]
    }

    /// Fills `sections` with each component's bytes in `window`, in the order of their first
    /// values, keeping its buffer.
    pub fn take(&mut self, window: SampleWindow, sections: &mut Vec<ComponentSection>) {
        sections.clear();
        sections.extend(self.flows.iter_mut().map(|flow| ComponentSection {
            name: flow.name.into(),
            written_bytes: flow.written_bytes.take(window),
            read_bytes: flow.read_bytes.take(window),
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two components counted in the order of their first values, whatever their ids: `u8`'s
    /// writes of 3 and 4 bytes and read of 2, then `u16`'s read of 5; the next window counts
    /// none and keeps their rows.
    #[test]
    fn each_component_counts_its_bytes_in_the_order_it_came() {
        let [first, second] = [0, 1].map(ComponentId::new);
        let mut vitals = ReplicationVitals::default();
        vitals.wrote::<u8>(second, 3);
        vitals.read::<u16>(first, 5);
        vitals.wrote::<u8>(second, 4);
        vitals.read::<u8>(second, 2);
        let section = |name: &'static str, written_bytes, read_bytes| ComponentSection {
            name: name.into(),
            written_bytes,
            read_bytes,
        };
        let mut sections = Vec::new();
        vitals.take(SampleWindow::Second, &mut sections);
        assert_eq!(sections, [section("u8", 7, 2), section("u16", 0, 5)]);
        vitals.take(SampleWindow::Second, &mut sections);
        assert_eq!(sections, [section("u8", 0, 0), section("u16", 0, 0)]);
    }
}
