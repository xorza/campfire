use bytes::BytesMut;

/// Memory that views are split off: a chunk filled from the front, each view sharing its
/// allocation, so many small buffers cost one allocation and a view never copies
/// (11-net-stack/packet-session.md, One `ByteArena` type, in `net-bytes`, holds every buffer that
/// views split off).
///
/// A chunk that lacks room gives way to the first spare whose views all dropped, or to a new
/// chunk; the chunk it leaves waits among the spares for its views, at most `max_spares` of them,
/// past which it goes. A chunk whose own views all dropped is reused in place first.
///
/// The bytes of the view being written stay at the chunk's front, after its earlier views, and
/// move whole to the next chunk when they outgrow this one; a view larger than a chunk gets an
/// allocation of its own.
#[derive(Debug)]
pub struct ByteArena {
    chunk: usize,
    max_spares: usize,
    /// The view being written, then the room left of what it lies in.
    view: BytesMut,
    /// What `view` lies in.
    current: Current,
    /// The ends of earlier chunks, until the views split from them are dropped.
    spares: Vec<BytesMut>,
    /// The chunks and the larger views' own buffers the arena allocated.
    #[cfg(feature = "internals")]
    allocations: usize,
}

/// What the view being written lies in.
#[derive(Debug)]
enum Current {
    /// No chunk: the arena made none yet, or none of its chunk's bytes.
    NoChunk,
    /// The end of a chunk, which is reused once its views drop.
    Chunk,
    /// An allocation of its own, for a view larger than a chunk, beside the end of the chunk the
    /// view outgrew, if it left one, where the arena goes on once the view is split off.
    Own { left: Option<BytesMut> },
}

impl ByteArena {
    /// An arena of chunks of `chunk` bytes, which keeps at most `max_spares` of them for reuse
    /// besides the current one. It allocates nothing before its first view.
    pub fn new(chunk: usize, max_spares: usize) -> Self {
        Self {
            chunk,
            max_spares,
            view: BytesMut::new(),
            current: Current::NoChunk,
            spares: Vec::new(),
            #[cfg(feature = "internals")]
            allocations: 0,
        }
    }

    /// An arena whose current chunk and `max_spares` spares are allocated now, so no later view
    /// pays for them.
    pub fn preallocated(chunk: usize, max_spares: usize) -> Self {
        let mut arena = Self::new(chunk, max_spares);
        arena.view = arena.new_chunk();
        arena.current = Current::Chunk;
        while arena.spares.len() < max_spares {
            let spare = arena.new_chunk();
            arena.spares.push(spare);
        }
        arena
    }

    /// The bytes of a chunk.
    pub const fn chunk(&self) -> usize {
        self.chunk
    }

    /// Sets the bytes of a chunk, dropping the kept chunks when it changes: each later view comes
    /// from a chunk of the new size.
    pub fn set_chunk(&mut self, chunk: usize) {
        if self.chunk == chunk {
            return;
        }
        self.chunk = chunk;
        self.spares.clear();
        match &mut self.current {
            Current::NoChunk => {}
            // The view being written leaves its chunk with what it holds.
            Current::Chunk => {
                self.view = self.view.split();
                self.current = Current::NoChunk;
            }
            Current::Own { left } => *left = None,
        }
    }

    /// The bytes of the view being written.
    pub fn len(&self) -> usize {
        self.view.len()
    }

    pub fn is_empty(&self) -> bool {
        self.view.is_empty()
    }

    /// The view being written, with room for `additional` more bytes in its chunk: a write
    /// within that room neither allocates nor copies.
    pub fn reserve(&mut self, additional: usize) -> &mut BytesMut {
        if self.view.capacity() - self.view.len() < additional {
            self.make_room(additional);
        }
        &mut self.view
    }

    /// Appends `bytes` to the view being written.
    pub fn extend_from_slice(&mut self, bytes: &[u8]) {
        self.reserve(bytes.len()).extend_from_slice(bytes);
    }

    /// Splits the view written so far off the arena. O(1): it shares the chunk.
    pub fn split(&mut self) -> BytesMut {
        let view = self.view.split();
        self.leave_own();
        view
    }

    /// A view holding a copy of `bytes`.
    pub fn copy(&mut self, bytes: &[u8]) -> BytesMut {
        self.extend_from_slice(bytes);
        self.split()
    }

    /// An empty view with room for `capacity` bytes, which a write within it fills in place.
    pub fn take(&mut self, capacity: usize) -> BytesMut {
        debug_assert!(self.is_empty(), "a view is taken between writes");
        self.reserve(capacity);
        let rest = self.view.split_off(capacity);
        let view = core::mem::replace(&mut self.view, rest);
        self.leave_own();
        view
    }

    /// Drops the view being written and keeps its room.
    pub fn reset(&mut self) {
        self.view.clear();
    }

    /// Goes back to the end of the chunk a larger view left, now that the view is split off its
    /// own allocation, whose rest goes with it.
    fn leave_own(&mut self) {
        let Current::Own { left } = &mut self.current else {
            return;
        };
        (self.view, self.current) = match left.take() {
            Some(chunk) => (chunk, Current::Chunk),
            None => (BytesMut::new(), Current::NoChunk),
        };
    }

    /// Makes room for `additional` more bytes of the view being written: in its chunk once the
    /// chunk's earlier views are dropped, else in a spare or a new chunk; or, for a view larger
    /// than a chunk, in an allocation of its own.
    fn make_room(&mut self, additional: usize) {
        let needed = self.view.len() + additional;
        if needed > self.chunk {
            self.make_own(needed);
            return;
        }
        let first = match self.current {
            Current::Chunk if self.view.try_reclaim(additional) => return,
            Current::Chunk => false,
            Current::NoChunk => true,
            Current::Own { .. } => {
                unreachable!("a larger view's buffer has room for one that fits a chunk")
            }
        };
        let mut chunk = if first && self.spares.len() < self.max_spares {
            // A writer whose views live past the next chunk switch needs a second chunk: made
            // with the first, so no later view pays for it.
            let spare = self.new_chunk();
            self.spares.push(spare);
            self.new_chunk()
        } else {
            self.reclaimed_chunk().unwrap_or_else(|| self.new_chunk())
        };
        chunk.extend_from_slice(&self.view);
        let mut retired = core::mem::replace(&mut self.view, chunk);
        self.current = Current::Chunk;
        if !first && self.spares.len() < self.max_spares {
            retired.clear();
            self.spares.push(retired);
        }
    }

    /// Moves the view being written into an allocation of its own with room for `needed` bytes,
    /// at least twice the one it outgrows, and keeps the end of the chunk it leaves.
    fn make_own(&mut self, needed: usize) {
        #[cfg(feature = "internals")]
        {
            self.allocations += 1;
        }
        let mut own = BytesMut::with_capacity(needed.max(2 * self.view.capacity()));
        own.extend_from_slice(&self.view);
        let mut outgrown = core::mem::replace(&mut self.view, own);
        self.current = match core::mem::replace(&mut self.current, Current::NoChunk) {
            Current::NoChunk => Current::Own { left: None },
            Current::Chunk => {
                outgrown.clear();
                Current::Own {
                    left: Some(outgrown),
                }
            }
            own @ Current::Own { .. } => own,
        };
    }

    /// A spare chunk whose views are all dropped, made whole again.
    fn reclaimed_chunk(&mut self) -> Option<BytesMut> {
        let chunk = self.chunk;
        let index = self
            .spares
            .iter_mut()
            .position(|spare| spare.try_reclaim(chunk))?;
        Some(self.spares.swap_remove(index))
    }

    /// An empty chunk that already shares its allocation, so splitting views off it allocates
    /// nothing more.
    #[cfg_attr(
        not(feature = "internals"),
        expect(
            clippy::needless_pass_by_ref_mut,
            reason = "the allocation count of `internals` takes it"
        )
    )]
    fn new_chunk(&mut self) -> BytesMut {
        #[cfg(feature = "internals")]
        {
            self.allocations += 1;
        }
        let mut chunk = BytesMut::with_capacity(self.chunk);
        drop(chunk.split());
        chunk
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::byte_arena::ByteArena;

    impl ByteArena {
        /// The chunks and the larger views' own buffers the arena allocated.
        pub const fn allocations(&self) -> usize {
            self.allocations
        }

        /// The chunks the arena keeps for reuse besides the current one.
        pub const fn spares(&self) -> usize {
            self.spares.len()
        }
    }
}

#[cfg(test)]
mod tests;
