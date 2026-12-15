use std::sync::Arc;

use campfire_vitals::SampleWindow;

use crate::carrier::Carrier;
use crate::endpoint_core::CarriedSession;
use crate::endpoint_vitals::EndpointSection;
use crate::shared_core::SharedCore;

/// A reader of an endpoint's vitals, which its host keeps apart from the endpoint, whose type
/// names its IO, so a sample reads every endpoint alike.
#[derive(Debug)]
pub struct EndpointVitalsReader<C> {
    core: Arc<SharedCore<C>>,
}

impl<C: Carrier> EndpointVitalsReader<C> {
    pub(crate) const fn new(core: Arc<SharedCore<C>>) -> Self {
        Self { core }
    }

    /// The endpoint's vitals in `window`, under one hold of its lock, and those of each packet
    /// session its host carries into `carried`, which it empties first.
    pub fn take(
        &self,
        window: SampleWindow,
        carried: &mut Vec<CarriedSession<C>>,
    ) -> EndpointSection {
        self.core.lock().take_vitals(window, carried)
    }
}
