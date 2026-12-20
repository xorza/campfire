use rhai::{Dynamic, Map};

use crate::script_host::ScriptHost;

/// A table a script keeps from one call to the next, which the call reads and writes as `this`, as
/// a bot keeps its memory between thinks: of at most `MOST_VALUES` values, its own and those of its
/// lists and tables below it, at most `MOST_DEPTH` deep (03-game-scripting.md, A bot keeps a memory
/// between thinks).
#[derive(Debug, Clone)]
pub struct ScriptMemory(Dynamic);

/// Why a call's memory is refused: it bound `this` to no table, it holds a handle, which reads
/// only within its call, or it is past a bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryRefusal {
    NoTable,
    Handle,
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

    /// Checks what a call of `host` left: a table of data within the bounds, else why not.
    pub(crate) fn check(&self, host: &ScriptHost) -> Result<(), MemoryRefusal> {
        if !self.0.is_map() {
            return Err(MemoryRefusal::NoTable);
        }
        let mut left = Self::MOST_VALUES;
        Self::count(host, &self.0, Self::MOST_DEPTH, &mut left)
    }

    /// Takes `value` and each value below it from `left`, `depth` levels of lists and tables
    /// left; a refusal once either runs out, or at a value of no data of `host`'s.
    fn count(
        host: &ScriptHost,
        value: &Dynamic,
        depth: usize,
        left: &mut usize,
    ) -> Result<(), MemoryRefusal> {
        *left = left.checked_sub(1).ok_or(MemoryRefusal::Full)?;
        if !host.is_data(value) {
            return Err(MemoryRefusal::Handle);
        }
        if let Ok(map) = value.as_map_ref() {
            let depth = depth.checked_sub(1).ok_or(MemoryRefusal::Full)?;
            for item in map.values() {
                Self::count(host, item, depth, left)?;
            }
        } else if let Ok(list) = value.as_array_ref() {
            let depth = depth.checked_sub(1).ok_or(MemoryRefusal::Full)?;
            for item in list.iter() {
                Self::count(host, item, depth, left)?;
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
mod tests;
