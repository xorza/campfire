use campfire_values::Rank;

/// A value for each rank of its action, one at the least, by the rank's place: an own period, an
/// own amount, a clip. `try_new`, the one way to make it, gives each rank its value, so a rank of
/// its action reads one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PerRank<T>(Box<[T]>);

impl<T> PerRank<T> {
    /// What `at` gives at each of `ranks` ranks, from 1 to the last; the first error it gives at
    /// a rank.
    pub(crate) fn try_new<E>(
        ranks: usize,
        mut at: impl FnMut(Rank) -> Result<T, E>,
    ) -> Result<Self, E> {
        assert!(ranks >= 1, "an action has a rank");
        let ranks = (1..=ranks).map(|rank| {
            let rank = u8::try_from(rank).ok().and_then(Rank::new);
            at(rank.expect("an action's ranks are ranks"))
        });
        Ok(Self(ranks.collect::<Result<_, _>>()?))
    }

    /// Its value at `rank`, a rank of its action.
    pub fn at(&self, rank: Rank) -> &T {
        &self.0[rank.index()]
    }

    /// Its values, by the rank's place.
    pub fn as_slice(&self) -> &[T] {
        &self.0
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::per_rank::PerRank;

    impl<T> PerRank<T> {
        /// `values`, one a rank and one at the least, in the ranks' order.
        pub fn of(values: impl IntoIterator<Item = T>) -> Self {
            let values: Box<[T]> = values.into_iter().collect();
            assert!(!values.is_empty(), "an action has a rank");
            Self(values)
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_values::Rank;

    use crate::per_rank::PerRank;

    #[test]
    fn a_value_a_rank_is_what_each_rank_gives_or_its_first_error() {
        // Three ranks give their numbers by their places, and the second's error ends the rest.
        let ranks = PerRank::try_new(3, |rank| Ok::<_, ()>(rank.index() * 10)).unwrap();
        assert_eq!(ranks.as_slice(), [0, 10, 20]);
        let [first, last] = [1, 3].map(|rank| *ranks.at(Rank::new(rank).unwrap()));
        assert_eq!([first, last], [0, 20]);
        let mut asked = Vec::new();
        let refused = PerRank::try_new(3, |rank| {
            asked.push(rank.index());
            if rank.index() == 1 {
                Err(rank.index())
            } else {
                Ok(())
            }
        });
        assert_eq!((refused, asked), (Err(1), vec![0, 1]));
        assert_eq!(PerRank::of([7]).as_slice(), [7]);
    }
}
