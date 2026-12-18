use rhai::{Dynamic, Map};

use crate::script_host::ScriptHost;

/// A table a script keeps from one call to the next, which the call reads and writes as `this`, as
/// a bot keeps its memory between thinks: of at most `MOST_VALUES` values, its own and those of its
/// lists and tables below it, at most `MOST_DEPTH` deep (03-game-scripting.md, A bot keeps a memory
/// between thinks).
#[derive(Debug, Clone)]
pub struct ScriptMemory(Dynamic);

/// Why a call's memory is refused: it bound `this` to no table, or past a bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryRefusal {
    NoTable,
    Full,
}

impl ScriptMemory {
    /// The most values a memory holds, as many as a value of the host holds in its arrays.
    pub const MOST_VALUES: usize = ScriptHost::MOST_VALUES;
    /// The most tables and lists a memory nests, its own table the first, as many as a call's
    /// levels.
    pub const MOST_DEPTH: usize = 32;

    /// An empty table.
    pub fn new() -> Self {
        Self(Dynamic::from_map(Map::new()))
    }

    /// The table as a call binds it.
    pub(crate) const fn as_engine_mut(&mut self) -> &mut Dynamic {
        &mut self.0
    }

    /// Checks what a call left: a table within the bounds, else why not.
    pub(crate) fn check(&self) -> Result<(), MemoryRefusal> {
        if !self.0.is_map() {
            return Err(MemoryRefusal::NoTable);
        }
        let mut left = Self::MOST_VALUES;
        Self::count(&self.0, Self::MOST_DEPTH, &mut left)
    }

    /// Takes `value` and each value below it from `left`, `depth` levels of lists and tables
    /// left; a refusal once either runs out.
    fn count(value: &Dynamic, depth: usize, left: &mut usize) -> Result<(), MemoryRefusal> {
        *left = left.checked_sub(1).ok_or(MemoryRefusal::Full)?;
        if let Ok(map) = value.as_map_ref() {
            let depth = depth.checked_sub(1).ok_or(MemoryRefusal::Full)?;
            for item in map.values() {
                Self::count(item, depth, left)?;
            }
        } else if let Ok(list) = value.as_array_ref() {
            let depth = depth.checked_sub(1).ok_or(MemoryRefusal::Full)?;
            for item in list.iter() {
                Self::count(item, depth, left)?;
            }
        }
        Ok(())
    }
}

impl Default for ScriptMemory {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use rhai::Array;

    use super::*;

    #[test]
    fn a_memory_holds_a_table_within_its_bounds() {
        // An empty table is one value.
        assert_eq!(ScriptMemory::new().check(), Ok(()));
        assert_eq!(
            ScriptMemory(Dynamic::from(1_i64)).check(),
            Err(MemoryRefusal::NoTable)
        );
        // A table of a list of all but the two values the table and the list take, then one more.
        let of = |items: usize| {
            let list: Array = (0..items).map(|_| Dynamic::from(1_i64)).collect();
            let mut map = Map::new();
            map.insert("list".into(), Dynamic::from_array(list));
            ScriptMemory(Dynamic::from_map(map))
        };
        assert_eq!(of(ScriptMemory::MOST_VALUES - 2).check(), Ok(()));
        assert_eq!(
            of(ScriptMemory::MOST_VALUES - 1).check(),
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
        assert_eq!(nested(ScriptMemory::MOST_DEPTH).check(), Ok(()));
        assert_eq!(
            nested(ScriptMemory::MOST_DEPTH + 1).check(),
            Err(MemoryRefusal::Full)
        );
    }
}
