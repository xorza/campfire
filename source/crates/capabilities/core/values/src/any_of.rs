use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Data's filter, or list of filters, any one of which selects a unit, as 0 A.D.'s class lists
/// and OpenRA's `ValidTargets` select by any one term; one at least.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnyOf<T>(Box<[T]>);

impl<T> AnyOf<T> {
    /// `items`; none when it holds none.
    pub fn new(items: Vec<T>) -> Option<Self> {
        (!items.is_empty()).then(|| Self(items.into_boxed_slice()))
    }

    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.0.iter()
    }

    pub const fn as_slice(&self) -> &[T] {
        &self.0
    }
}

/// The one default item, as a stealth that names no `requires` requires every unit's tags.
impl<T: Default> Default for AnyOf<T> {
    fn default() -> Self {
        Self::from(T::default())
    }
}

impl<T> From<T> for AnyOf<T> {
    fn from(item: T) -> Self {
        Self(Box::new([item]))
    }
}

impl<'a, T> IntoIterator for &'a AnyOf<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Data is untrusted, so a list of none fails to read.
impl<'de, T: Deserialize<'de>> Deserialize<'de> for AnyOf<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(untagged)]
        enum Fields<T> {
            One(T),
            Any(Vec<T>),
        }
        match Fields::deserialize(deserializer)? {
            Fields::One(item) => Ok(Self::from(item)),
            Fields::Any(items) => {
                Self::new(items).ok_or_else(|| D::Error::custom("a list of filters holds one"))
            }
        }
    }
}

/// As data writes it, what `Deserialize` reads: one alone, else the list.
impl<T: Serialize> Serialize for AnyOf<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match &*self.0 {
            [one] => one.serialize(serializer),
            many => many.serialize(serializer),
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_codec::Toml;

    use super::*;
    use crate::filter_data::FilterData;

    #[derive(Debug, Deserialize, Serialize)]
    struct Holder {
        affects: AnyOf<FilterData>,
    }

    #[test]
    fn any_of_reads_one_or_a_list_of_one_at_least_and_writes_as_it_reads() {
        let read = |text: &str| Toml::parse::<Holder>(&format!("affects = {text}"));
        let filter = |text| FilterData::parse(text).unwrap();
        let one = read(r#""allies:vehicle""#).unwrap().affects;
        assert_eq!(one.as_slice(), [filter("allies:vehicle")]);
        let two = read(r#"["allies:vehicle", "allies:infantry"]"#)
            .unwrap()
            .affects;
        assert_eq!(
            two.as_slice(),
            [filter("allies:vehicle"), filter("allies:infantry")]
        );
        assert_eq!(
            read(r#"["allies"]"#).unwrap().affects,
            AnyOf::from(filter("allies"))
        );
        assert!(read("[]").is_err());
        assert_eq!(AnyOf::<FilterData>::new(Vec::new()), None);
        // Each writes as it reads: one alone as its text, two as a list.
        let write = |affects| Toml::write(&Holder { affects });
        assert_eq!(write(one), "affects = \"allies:vehicle\"\n");
        assert_eq!(
            write(two),
            "affects = [\"allies:vehicle\", \"allies:infantry\"]\n"
        );
    }
}
