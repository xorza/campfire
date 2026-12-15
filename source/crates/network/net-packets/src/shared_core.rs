use std::sync::{Mutex, MutexGuard, TryLockError};

use bevy_platform::time::Instant as OsInstant;

use crate::endpoint_core::EndpointCore;

/// An endpoint's core behind the one lock that its host's frame steps, its pass's holds and its
/// vitals' reader take: a lock whose first try fails times its wait, which the core's vitals record
/// once it holds it, so an uncontended hold costs a try alone (11-net-stack/layering.md, The
/// endpoint's lock times its contended waits).
#[derive(Debug)]
pub(crate) struct SharedCore<C>(Mutex<EndpointCore<C>>);

impl<C> SharedCore<C> {
    pub(crate) const fn new(core: EndpointCore<C>) -> Self {
        Self(Mutex::new(core))
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, EndpointCore<C>> {
        match self.0.try_lock() {
            Ok(core) => core,
            Err(TryLockError::WouldBlock) => {
                let asked = OsInstant::now();
                let mut core = self.0.lock().expect("no thread panics holding an endpoint");
                core.vitals.waited_for_lock(asked.elapsed());
                core
            }
            Err(TryLockError::Poisoned(_)) => panic!("no thread panics holding an endpoint"),
        }
    }
}
