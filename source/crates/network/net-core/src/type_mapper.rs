use core::any::TypeId;
use core::hash::Hash;

use bevy_platform::collections::HashMap;

use crate::net_id::NetId;

pub trait RegisteredType: From<TypeId> + Copy + PartialEq + Eq + Hash {}

/// A type of a registry: its key, its name, and what the registry holds of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registered<K, V> {
    pub type_id: K,
    pub name: &'static str,
    pub value: V,
}

/// The types of a registry, each with the id it travels as and what the registry holds of it:
/// the ids are dense, `0..len` in registration order, so an id indexes its type, and a type's
/// key, name and value are one entry, which no second list keeps in step.
#[derive(Clone, Debug, PartialEq)]
pub struct TypeMapper<K: RegisteredType, V> {
    /// Each type, at the index of its id.
    entries: Vec<Registered<K, V>>,
    ids: HashMap<K, NetId>,
}

impl<K: RegisteredType, V> Default for TypeMapper<K, V> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            ids: HashMap::default(),
        }
    }
}

impl<K: RegisteredType, V> TypeMapper<K, V> {
    /// Registers the type `T` with `value`, at the next id in registration order.
    ///
    /// # Panics
    ///
    /// When `T` is registered, as a registry asks `id` first; and past 65,536 types: a
    /// registry's ids are `u16`.
    pub fn add<T: 'static>(&mut self, value: V) -> NetId {
        let type_id = K::from(TypeId::of::<T>());
        let name = core::any::type_name::<T>();
        let count = u16::try_from(self.entries.len());
        let net_id = NetId::new(count.expect("a registry holds at most 65,536 types"));
        let before = self.ids.insert(type_id, net_id);
        assert!(before.is_none(), "{name} is registered once");
        self.entries.push(Registered {
            type_id,
            name,
            value,
        });
        net_id
    }

    /// The id of the type `T`, if it is registered.
    pub fn id<T: 'static>(&self) -> Option<NetId> {
        self.id_of(&K::from(TypeId::of::<T>()))
    }

    /// The id of the type of key `type_id`, if it is registered.
    pub fn id_of(&self, type_id: &K) -> Option<NetId> {
        self.ids.get(type_id).copied()
    }

    /// The type `net_id` names.
    ///
    /// # Panics
    ///
    /// When `net_id` is none of the registry's, which gave out each id a caller holds.
    pub fn get(&self, net_id: NetId) -> &Registered<K, V> {
        &self.entries[usize::from(net_id.get())]
    }

    /// The type `net_id` names, as `get` gives it, to change what the registry holds of it.
    pub fn get_mut(&mut self, net_id: NetId) -> &mut Registered<K, V> {
        &mut self.entries[usize::from(net_id.get())]
    }

    /// The type `net_id` names, if it names one: an id a peer sent is the peer's to choose.
    pub fn find(&self, net_id: NetId) -> Option<&Registered<K, V>> {
        self.entries.get(usize::from(net_id.get()))
    }

    pub const fn len(&self) -> usize {
        self.entries.len()
    }

    pub const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Each type with its id, in the order of the ids.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (NetId, &Registered<K, V>)> {
        let ids = (0..=u16::MAX).map(NetId::new);
        ids.zip(&self.entries)
    }
}

#[cfg(test)]
mod tests {
    use core::any::TypeId;

    use crate::net_id::NetId;
    use crate::type_mapper::{Registered, RegisteredType, TypeMapper};

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    struct TestTypeId(TypeId);

    impl From<TypeId> for TestTypeId {
        fn from(type_id: TypeId) -> Self {
            Self(type_id)
        }
    }

    impl RegisteredType for TestTypeId {}

    /// Types get the ids 0 and 1 in registration order, each with its name and its value; an id
    /// beyond them names no type.
    #[test]
    fn the_ids_are_dense_in_the_order_of_registration() {
        let mut mapper = TypeMapper::<TestTypeId, char>::default();
        assert!(mapper.is_empty());
        let [first, second] = [mapper.add::<u8>('a'), mapper.add::<u16>('b')];
        assert_eq!([first, second], [NetId::new(0), NetId::new(1)]);
        assert_eq!(mapper.id::<u8>(), Some(first));
        assert_eq!(mapper.id::<u32>(), None);
        let key = TestTypeId(TypeId::of::<u16>());
        assert_eq!(mapper.id_of(&key), Some(second));
        let registered = Registered {
            type_id: key,
            name: "u16",
            value: 'b',
        };
        assert_eq!(mapper.get(second), &registered);
        assert_eq!(mapper.find(second), Some(&registered));
        assert_eq!(mapper.find(NetId::new(2)), None);
        mapper.get_mut(first).value = 'c';
        let listed: Vec<_> = mapper
            .iter()
            .map(|(id, entry)| (id, entry.name, entry.value))
            .collect();
        assert_eq!(listed, [(first, "u8", 'c'), (second, "u16", 'b')]);
        assert_eq!((mapper.len(), mapper.iter().len()), (2, 2));
    }

    #[test]
    #[should_panic(expected = "u8 is registered once")]
    fn a_type_registers_once() {
        let mut mapper = TypeMapper::<TestTypeId, ()>::default();
        mapper.add::<u8>(());
        mapper.add::<u8>(());
    }
}
