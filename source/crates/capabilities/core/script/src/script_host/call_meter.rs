use std::cell::Cell;
use std::rc::Rc;

/// The running call's count: what its budget has left, Rhai's operations as the progress callback
/// last saw them, and the steps its native work adds, as the view's list methods add one for each
/// row they visit (02-engine-core.md, A list costs a step a row). The host, the engine's progress
/// callback and the view hold the one count (02-engine-core.md, A match's host is made by its
/// ctx).
#[derive(Debug, Clone, Default)]
pub(crate) struct CallMeter(Rc<MeterCells>);

#[derive(Debug, Default)]
struct MeterCells {
    allowed: Cell<u64>,
    counted: Cell<u64>,
    charged: Cell<u64>,
}

impl CallMeter {
    /// Starts a call's count at none, of a budget with `allowed` operations left.
    pub(crate) fn start(&self, allowed: u64) {
        self.0.allowed.set(allowed);
        self.0.counted.set(0);
        self.0.charged.set(0);
    }

    /// Takes `operations`, Rhai's count of the call so far.
    pub(crate) fn count(&self, operations: u64) {
        self.0.counted.set(operations);
    }

    /// Adds `steps` of native work.
    pub(crate) fn charge(&self, steps: u64) {
        self.0
            .charged
            .set(self.0.charged.get().saturating_add(steps));
    }

    /// The call's operations: Rhai's and its native work's.
    pub(crate) fn spent(&self) -> u64 {
        self.0.counted.get().saturating_add(self.0.charged.get())
    }

    /// What the call's budget had left as it started.
    pub(crate) fn allowed(&self) -> u64 {
        self.0.allowed.get()
    }
}
