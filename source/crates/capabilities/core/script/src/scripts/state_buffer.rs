use crate::scripts::state_value::StateValue;

/// The state values a read gathers, which the next read gathers again: a cleared buffer keeps the
/// values it held, and each value added takes the place of the one a read before left there by
/// `StateValue::clone_from`, so a text or a list a read copies allocates only as it outgrows the
/// buffer at its place (02-engine-core.md, A state value copies into the buffer it replaces). It
/// keeps as many values as its longest read held.
#[derive(Debug, Default)]
pub struct StateBuffer {
    /// The values it holds, then those of a read before past them, kept for their buffers.
    values: Vec<StateValue>,
    len: usize,
}

impl StateBuffer {
    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Holds no value from here on, and keeps each for the value added at its place.
    pub const fn clear(&mut self) {
        self.len = 0;
    }

    pub fn push(&mut self, value: &StateValue) {
        match self.values.get_mut(self.len) {
            Some(kept) => kept.clone_from(value),
            None => self.values.push(value.clone()),
        }
        self.len += 1;
    }

    pub fn as_slice(&self) -> &[StateValue] {
        &self.values[..self.len]
    }

    pub fn as_mut_slice(&mut self) -> &mut [StateValue] {
        &mut self.values[..self.len]
    }
}

impl<'a> Extend<&'a StateValue> for StateBuffer {
    fn extend<I: IntoIterator<Item = &'a StateValue>>(&mut self, values: I) {
        for value in values {
            self.push(value);
        }
    }
}

/// By the values it holds, whatever a read before left past them.
impl PartialEq for StateBuffer {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cleared_buffer_copies_each_value_into_the_buffer_at_its_place() {
        let text = |text: &str| StateValue::Text(text.to_owned());
        let mut buffer = StateBuffer::default();
        assert!(buffer.is_empty());
        buffer.extend(&[text("a long first text"), StateValue::Int(1), text("b")]);
        assert_eq!(buffer.len(), 3);
        let place = |buffer: &StateBuffer, at: usize| match &buffer.as_slice()[at] {
            StateValue::Text(text) => text.as_ptr(),
            value => panic!("{value:?} is no text"),
        };
        let first = place(&buffer, 0);
        // A read of fewer values holds them alone, and equals a buffer of them that held no
        // other; its text, no longer than the one before it, lies in that one's buffer.
        buffer.clear();
        assert!(buffer.is_empty());
        buffer.push(&text("wave"));
        assert_eq!(buffer.as_slice(), [text("wave")]);
        assert_eq!(place(&buffer, 0), first);
        let mut fresh = StateBuffer::default();
        fresh.push(&text("wave"));
        assert_eq!(buffer, fresh);
        // A value of another type takes its place too, and a read past the longest grows it.
        buffer.extend(&[text("x"), StateValue::Bool(true), StateValue::Int(7)]);
        let held = [
            text("wave"),
            text("x"),
            StateValue::Bool(true),
            StateValue::Int(7),
        ];
        assert_eq!(buffer.as_slice(), held);
        buffer.as_mut_slice()[3] = StateValue::Int(8);
        assert_eq!(buffer.as_slice()[3], StateValue::Int(8));
        assert_ne!(buffer, fresh);
    }
}
