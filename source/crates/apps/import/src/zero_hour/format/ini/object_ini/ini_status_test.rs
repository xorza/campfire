use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object status a module names, of `ObjectStatusMaskType`'s names: `UNDER_CONSTRUCTION`,
/// `AFLAME`, which `FlammableUpdate` sets as its object burns, a rider's `STATUS_RIDER1` to
/// `STATUS_RIDER8`, which `RiderChangeContain` sets on its container as its rider rides, or
/// another the import does not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ObjectStatus {
    UnderConstruction,
    Aflame,
    Rider(u8),
    Unread,
}

/// A die module's `RequiredStatus` and `ExemptStatus`, as `DieMuxData` reads them: the statuses
/// its object must hold every one of, and those it must hold none of, for its module to apply
/// (`DieMuxData::isDieApplicable`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct IniStatusTest {
    pub(crate) required: Vec<ObjectStatus>,
    pub(crate) exempt: Vec<ObjectStatus>,
}

impl ObjectStatus {
    /// The status `name` names; none for `NONE`, which names no status.
    pub(crate) fn named(name: &str) -> Option<Self> {
        let upper = name.to_ascii_uppercase();
        if upper == "NONE" {
            return None;
        }
        if upper == "UNDER_CONSTRUCTION" {
            return Some(Self::UnderConstruction);
        }
        if upper == "AFLAME" {
            return Some(Self::Aflame);
        }
        let rider = upper.strip_prefix("STATUS_RIDER");
        let rider = rider.and_then(|index| index.parse::<u8>().ok());
        Some(match rider {
            Some(index @ 1..=8) => Self::Rider(index),
            _ => Self::Unread,
        })
    }
}

impl IniStatusTest {
    /// Takes the line of `word`: whether it is `RequiredStatus` or `ExemptStatus`, each line in
    /// place of the one before.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> bool {
        let statuses = || {
            (at.tokens[1..].iter())
                .filter_map(|name| ObjectStatus::named(name))
                .collect()
        };
        match word {
            "requiredstatus" => self.required = statuses(),
            "exemptstatus" => self.exempt = statuses(),
            _ => return false,
        }
        true
    }

    /// Whether it tests no status.
    pub(crate) const fn is_empty(&self) -> bool {
        self.required.is_empty() && self.exempt.is_empty()
    }

    /// Whether no object holds what both it and `other` ask at once: one requires a status the
    /// other exempts, or each requires another rider's, as a container holds one rider at most.
    pub(crate) fn excludes(&self, other: &Self) -> bool {
        let opposed = |test: &Self, by: &Self| {
            (test.required.iter()).any(|status| by.exempt.contains(status))
        };
        let rider = |test: &Self| {
            (test.required.iter()).find_map(|&status| match status {
                ObjectStatus::Rider(index) => Some(index),
                ObjectStatus::UnderConstruction | ObjectStatus::Aflame | ObjectStatus::Unread => {
                    None
                }
            })
        };
        let riders = rider(self).zip(rider(other));
        opposed(self, other)
            || opposed(other, self)
            || riders.is_some_and(|(own, others)| own != others)
    }
}

#[cfg(test)]
mod tests {
    use crate::zero_hour::format::ini::object_ini::ini_status_test::{IniStatusTest, ObjectStatus};

    #[test]
    fn two_tests_exclude_each_other_when_no_object_holds_both() {
        assert_eq!(
            ObjectStatus::named("status_rider8"),
            Some(ObjectStatus::Rider(8))
        );
        assert_eq!(
            ObjectStatus::named("STATUS_RIDER9"),
            Some(ObjectStatus::Unread)
        );
        assert_eq!(ObjectStatus::named("None"), None);
        let test = |required: &[ObjectStatus], exempt: &[ObjectStatus]| IniStatusTest {
            required: required.to_vec(),
            exempt: exempt.to_vec(),
        };
        let (one, two) = (ObjectStatus::Rider(1), ObjectStatus::Rider(2));
        let site = ObjectStatus::UnderConstruction;
        let none = test(&[], &[]);
        // Each pair: whether it excludes, either way round.
        let pairs = [
            (test(&[one], &[]), test(&[], &[one]), true),
            (test(&[one], &[]), test(&[two], &[]), true),
            (test(&[one], &[]), test(&[one], &[]), false),
            (test(&[one], &[]), test(&[], &[two]), false),
            (test(&[one], &[]), test(&[site], &[]), false),
            (test(&[], &[one]), test(&[], &[two]), false),
            (test(&[site], &[]), none.clone(), false),
        ];
        for (first, second, excludes) in pairs {
            assert_eq!(first.excludes(&second), excludes, "{first:?} {second:?}");
            assert_eq!(second.excludes(&first), excludes, "{second:?} {first:?}");
        }
        assert!(none.is_empty());
        assert!(!test(&[], &[site]).is_empty());
    }
}
