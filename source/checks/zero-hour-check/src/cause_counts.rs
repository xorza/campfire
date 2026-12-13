use std::fmt::{self, Debug, Formatter};

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// How many losses the import wrote for each cause of a cause's `ALL`, in its order, as the golden
/// file pins them: a list of `N` counts, of any length, where serde's arrays stop at 32.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct CauseCounts<const N: usize>([usize; N]);

impl<const N: usize> From<[usize; N]> for CauseCounts<N> {
    fn from(counts: [usize; N]) -> Self {
        Self(counts)
    }
}

/// As the list of its counts, as a log's line writes it.
impl<const N: usize> Debug for CauseCounts<N> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        Debug::fmt(&self.0, f)
    }
}

impl<const N: usize> Serialize for CauseCounts<N> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.0)
    }
}

/// A list of other than `N` counts is the golden file of another cause's `ALL`, an error.
impl<'de, const N: usize> Deserialize<'de> for CauseCounts<N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let counts = Vec::<usize>::deserialize(deserializer)?;
        let read = counts.len();
        let counts = <[usize; N]>::try_from(counts)
            .map_err(|_| D::Error::invalid_length(read, &format!("{N} counts").as_str()))?;
        Ok(Self(counts))
    }
}

#[cfg(test)]
mod tests {
    use campfire_codec::Json;

    use super::*;

    #[test]
    fn counts_of_any_length_write_a_list_and_read_back_only_at_their_length() {
        // 34 counts, past the 32 serde's arrays hold: 0, 1, …, 33.
        let counts = CauseCounts::from(std::array::from_fn::<usize, 34, _>(|at| at));
        let written = Json::write(&counts);
        assert!(written.starts_with("[0,1,2,"));
        assert!(written.ends_with(",33]"));
        assert_eq!(Json::parse::<CauseCounts<34>>(&written).unwrap(), counts);
        assert_eq!(format!("{counts:?}"), format!("{:?}", counts.0));
        // A list of 34 is no list of 33, nor of 35.
        assert!(Json::parse::<CauseCounts<33>>(&written).is_err());
        assert!(Json::parse::<CauseCounts<35>>(&written).is_err());
    }
}
