use campfire_math::Num;

/// The values a call gives the params a modifier takes from its call, each at its place among
/// them by name (04-capabilities/stats.md, A call may give a modifier's params).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GivenParams([Option<Num>; Self::MAX]);

impl GivenParams {
    /// The most params a modifier takes from its call: a modifier's numbers are few, and four
    /// keep an add as small as its other parts.
    pub(crate) const MAX: usize = 4;
    /// A call's that gives none.
    pub(crate) const NONE: Self = Self([None; Self::MAX]);

    /// The value of the param at `at`, which its call gave.
    pub(crate) fn get(self, at: u8) -> Num {
        self.0[usize::from(at)].expect("its call gave the param")
    }

    /// Gives the param at `at` the value `value`.
    pub(crate) const fn set(&mut self, at: usize, value: Num) {
        self.0[at] = Some(value);
    }

    /// Whether it gives each of the first `count` params.
    pub(crate) fn gives(self, count: usize) -> bool {
        self.0[..count].iter().all(Option::is_some)
    }
}
