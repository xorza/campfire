use std::collections::BTreeMap;

use serde::Serialize;

use super::*;

/// The leaves of `value` as `path=text`, `-` for none.
fn leaves<T: Serialize>(value: &T) -> Vec<String> {
    let fields = FlatFields::of(value).unwrap();
    fields
        .iter()
        .map(|leaf| format!("{}={}", leaf.path, leaf.text.as_deref().unwrap_or("-")))
        .collect()
}

#[derive(Serialize)]
struct Summary {
    count: u64,
    max: u64,
}

#[derive(Serialize)]
enum Kind {
    Unit,
    Newtype(i8),
    Tuple(u8, bool),
    Struct { at: f32 },
}

#[derive(Serialize)]
struct Sample {
    frame: Option<Summary>,
    process: Option<Summary>,
    kinds: Vec<Kind>,
    unit: (),
    bytes: serde_bytes_like::Bytes,
    by_name: BTreeMap<&'static str, (u16, char)>,
}

/// A byte string, as `serde_bytes` writes one, by `serialize_bytes`.
mod serde_bytes_like {
    use serde::{Serialize, Serializer};

    pub(super) struct Bytes(pub(super) &'static [u8]);

    impl Serialize for Bytes {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            serializer.serialize_bytes(self.0)
        }
    }
}

#[test]
fn a_value_flattens_to_its_leaves_in_its_order_by_their_paths() {
    let sample = Sample {
        frame: None,
        process: Some(Summary { count: 3, max: 70 }),
        kinds: vec![
            Kind::Unit,
            Kind::Newtype(-2),
            Kind::Tuple(5, true),
            Kind::Struct { at: 0.5 },
        ],
        unit: (),
        bytes: serde_bytes_like::Bytes(&[0, 0xab]),
        by_name: BTreeMap::from([("b", (2, 'y')), ("a", (1, 'x'))]),
    };
    // Declared order, not the alphabet's: `process` after `frame`, `count` before `max`; a map's
    // keys in the map's own order.
    assert_eq!(
        leaves(&sample),
        [
            "frame=-",
            "process.count=3",
            "process.max=70",
            "kinds.0=Unit",
            "kinds.1.Newtype=-2",
            "kinds.2.Tuple.0=5",
            "kinds.2.Tuple.1=true",
            "kinds.3.Struct.at=0.5",
            "unit=-",
            "bytes=00ab",
            "by_name.a.0=1",
            "by_name.a.1=x",
            "by_name.b.0=2",
            "by_name.b.1=y",
        ]
    );
    // A scalar is one leaf of an empty path, and an empty struct or sequence none.
    assert_eq!(leaves(&7_u8), ["=7"]);
    assert_eq!(leaves(&Vec::<u8>::new()), Vec::<String>::new());
}

#[test]
fn a_map_whose_key_is_no_scalar_refuses() {
    let by_pair = BTreeMap::from([((1, 2), 3)]);
    assert_eq!(FlatFields::of(&by_pair), Err(FlattenError::KeyNotScalar));
    let by_none = BTreeMap::from([(None::<u8>, 3)]);
    assert_eq!(FlatFields::of(&by_none), Err(FlattenError::KeyNotScalar));
    let by_some = BTreeMap::from([(Some(4_u8), 3)]);
    assert_eq!(leaves(&by_some), ["4=3"]);
}
