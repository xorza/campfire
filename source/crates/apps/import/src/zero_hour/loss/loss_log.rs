use std::collections::BTreeSet;

use crate::zero_hour::loss::import_loss::ImportLoss;

/// What the import does not hold of the install: each loss written down by the stage that meets
/// it, where it meets it, once however often it is dropped, in the order of the work
/// (09-zero-hour.md, The stages give a type's sections to one store).
#[derive(Debug, Default)]
pub(crate) struct LossLog {
    losses: Vec<ImportLoss>,
    seen: BTreeSet<ImportLoss>,
}

impl LossLog {
    /// Writes `loss` down, unless it holds it.
    pub(crate) fn drop(&mut self, loss: impl Into<ImportLoss>) {
        let loss = loss.into();
        if self.seen.insert(loss.clone()) {
            self.losses.push(loss);
        }
    }

    /// Its losses, in the order they were first written.
    pub(crate) fn finish(self) -> Vec<ImportLoss> {
        self.losses
    }
}

#[cfg(test)]
pub(crate) mod reach_in {
    use super::*;
    use crate::zero_hour::loss::dropped::Dropped;

    impl LossLog {
        /// Its losses so far, in the order they were first written.
        pub(crate) fn losses(&self) -> &[ImportLoss] {
            &self.losses
        }

        /// The part and the cause of each loss so far that `kind` picks, in that order.
        pub(crate) fn dropped<C: Copy + 'static>(
            &self,
            kind: fn(&ImportLoss) -> Option<&Dropped<C>>,
        ) -> Vec<(&str, C)> {
            let picked = self.losses.iter().filter_map(kind);
            picked
                .map(|dropped| (&*dropped.name, dropped.cause))
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zero_hour::loss::button_drop_cause::ButtonDropCause;
    use crate::zero_hour::loss::dropped::Dropped;
    use crate::zero_hour::loss::weapon_drop_cause::WeaponDropCause;

    #[test]
    fn a_loss_is_written_once_in_the_order_first_dropped() {
        // One part of two causes, and one name of two kinds, are losses of their own.
        let buttons = [ButtonDropCause::NoObject, ButtonDropCause::NoWalker];
        let [a, c] = buttons.map(|cause| ImportLoss::from(Dropped::of("b", cause)));
        let [b, d] = ["a", "b"].map(|name| Dropped::of(name, WeaponDropCause::NoWeapon).into());
        let mut log = LossLog::default();
        assert_eq!(log.losses(), []);
        for loss in [&a, &b, &a, &c, &d, &b] {
            log.drop(loss.clone());
        }
        let picked = log.dropped(|loss| match loss {
            ImportLoss::Button(dropped) => Some(dropped),
            _ => None,
        });
        assert_eq!(picked, [("b", buttons[0]), ("b", buttons[1])]);
        assert_eq!(log.finish(), [a, b, c, d]);
    }
}
