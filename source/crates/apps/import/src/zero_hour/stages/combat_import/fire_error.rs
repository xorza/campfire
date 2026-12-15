/// Why an object's `FlammableUpdate` does not convert: a limit, a time or a range of no number the
/// engine holds, or a burning of a name past a declared name's length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FireError;
