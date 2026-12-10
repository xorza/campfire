use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::name_kind::{Article, NameKind, NameScope, Named};
use crate::names::NameId;

/// A track of the mode, by its place among the mode's tracks in name order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct TrackId(u8);

impl TrackId {
    /// Its place in the mode's tracks.
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl NameId for TrackId {
    type Scope = ();
    /// The most tracks a mode declares: every place a `TrackSet` holds.
    const LIMIT: usize = 32;

    fn at(index: usize) -> Self {
        assert!(index < Self::LIMIT, "a track is below the limit");
        Self(u8::try_from(index).expect("tracks fit u8"))
    }

    fn index(self) -> usize {
        usize::from(self.0)
    }
}

impl Named for TrackId {
    const NAMES: NameKind = NameKind::new("track", Article::A, NameScope::Match);
}

/// A snapshot is untrusted, so a track at or past the limit, which a set of tracks shifts a bit
/// by, fails to decode.
impl<'de> Deserialize<'de> for TrackId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let index = u8::deserialize(deserializer)?;
        if usize::from(index) < Self::LIMIT {
            Ok(Self(index))
        } else {
            Err(D::Error::custom("a track is below 32"))
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::names::NameId;
    use crate::track_id::TrackId;

    impl TrackId {
        /// The track at `index`, which is below the limit.
        pub const fn new(index: u8) -> Self {
            assert!(
                (index as usize) < <Self as NameId>::LIMIT,
                "a track is below the limit"
            );
            Self(index)
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_codec::{Binary, BinaryError};

    use super::*;

    #[test]
    fn a_track_at_the_limit_fails_to_decode() {
        let decode = |index: u8| Binary::decode::<TrackId>(&Binary::encode(&index));
        assert_eq!(decode(0), Ok(TrackId::new(0)));
        assert_eq!(decode(31), Ok(TrackId::new(31)));
        assert_eq!(decode(32), Err(BinaryError::REFUSED));
        assert_eq!(decode(u8::MAX), Err(BinaryError::REFUSED));
    }
}
