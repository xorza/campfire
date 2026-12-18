/// How many slots may hold one value of a pick: any, or one alone, of a unique choice, whose rows
/// list no value another slot holds, as Zero Hour's setup lists no color another slot took.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PickHolders {
    Many,
    One,
}
