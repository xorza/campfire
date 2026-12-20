use core::num::NonZeroU64;

use campfire_math::Num;
use rhai::Array;

use super::*;

/// A type a script may hold that holds no data of the host's.
#[derive(Debug, Clone)]
struct Opaque;

#[test]
fn a_memory_holds_a_table_of_data_within_its_bounds() {
    let mut host = ScriptHost::new(NonZeroU64::MIN);
    // An empty table is one value.
    assert_eq!(ScriptMemory::new().check(&host), Ok(()));
    assert_eq!(
        ScriptMemory(Dynamic::from(1_i64)).check(&host),
        Err(MemoryRefusal::NoTable)
    );
    // A table of each data type, then one that holds a handle deep in a list.
    let table = |value: Dynamic| {
        let mut map = Map::new();
        map.insert("in".into(), Dynamic::from_array(vec![value]));
        ScriptMemory(Dynamic::from_map(map))
    };
    for value in [
        Dynamic::UNIT,
        Dynamic::TRUE,
        Dynamic::from(1_i64),
        Dynamic::from('a'),
        Dynamic::from("text"),
        Dynamic::from(Num::ONE),
    ] {
        assert_eq!(table(value).check(&host), Ok(()));
    }
    assert_eq!(
        table(Dynamic::from(Opaque)).check(&host),
        Err(MemoryRefusal::Handle)
    );
    // A type the API binds as data alone, as an engine enum or a point, is held.
    host.hold_value::<Opaque>();
    assert_eq!(table(Dynamic::from(Opaque)).check(&host), Ok(()));
    // A table of a list of all but the two values the table and the list take, then one more.
    let of = |items: usize| {
        let list: Array = (0..items).map(|_| Dynamic::from(1_i64)).collect();
        let mut map = Map::new();
        map.insert("list".into(), Dynamic::from_array(list));
        ScriptMemory(Dynamic::from_map(map))
    };
    assert_eq!(of(ScriptMemory::MOST_VALUES - 2).check(&host), Ok(()));
    assert_eq!(
        of(ScriptMemory::MOST_VALUES - 1).check(&host),
        Err(MemoryRefusal::Full)
    );
    // Tables nested to the depth, then one deeper.
    let nested = |depth: usize| {
        let mut value = Dynamic::from_map(Map::new());
        for _ in 1..depth {
            let mut map = Map::new();
            map.insert("in".into(), value);
            value = Dynamic::from_map(map);
        }
        ScriptMemory(value)
    };
    assert_eq!(nested(ScriptMemory::MOST_DEPTH).check(&host), Ok(()));
    assert_eq!(
        nested(ScriptMemory::MOST_DEPTH + 1).check(&host),
        Err(MemoryRefusal::Full)
    );
}
