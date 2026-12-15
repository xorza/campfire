use core::fmt;

use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::system::{Local, Query, ResMut, SystemParam};
use bevy_replicon::shared::replication::storage::ReplicationStorage;
use campfire_host::{Bound, BoundNear};
use campfire_log::LogEvent;
use campfire_net_endpoint::EndpointVitalsSource;
use campfire_net_packets::{CarriedSession, EndpointSection};
use campfire_net_replication::{ComponentSection, ReplicationVitals};
use campfire_net_transport::Transport;
use campfire_vitals::SampleWindow;
use serde::{Deserialize, Serialize};

use crate::link_section::LinkSection;

/// An app's network in a window: each endpoint's wire, passes and lock, and each link its
/// endpoints carry (02-engine-core.md, A section for each layer, composed by the app).
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetSection {
    pub endpoints: Vec<EndpointSection>,
    pub links: Vec<LinkSection>,
    /// Each replicated component's bytes.
    pub replication: Vec<ComponentSection>,
}

/// Field by field, so the ring's slot a sample is cloned into keeps its buffers.
impl Clone for NetSection {
    fn clone(&self) -> Self {
        Self {
            endpoints: self.endpoints.clone(),
            links: self.links.clone(),
            replication: self.replication.clone(),
        }
    }

    fn clone_from(&mut self, source: &Self) {
        self.endpoints.clone_from(&source.endpoints);
        self.links.clone_from(&source.links);
        self.replication.clone_from(&source.replication);
    }
}

/// What a sample reads of an app's network: each endpoint, whatever its IO, by the reader its
/// entity holds, and the transport of each link it carries.
#[derive(SystemParam)]
pub struct NetVitals<'w, 's> {
    endpoints: Query<'w, 's, &'static EndpointVitalsSource>,
    transports: Query<'w, 's, &'static mut Transport>,
    storage: ResMut<'w, ReplicationStorage>,
    carried: Local<'s, Vec<CarriedSession<Entity>>>,
}

impl fmt::Debug for NetVitals<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NetVitals").finish_non_exhaustive()
    }
}

impl NetVitals<'_, '_> {
    /// Fills `section` with the network's vitals in `window`, keeping its buffers, each link's
    /// channels' among them; the second's logs `BoundNear` for each budget a link's peak neared.
    pub fn take(&mut self, window: SampleWindow, section: &mut NetSection) {
        section.endpoints.clear();
        let mut links = 0;
        for source in &self.endpoints {
            (section.endpoints).push(source.0.take(window, &mut self.carried));
            for carried in &self.carried {
                if section.links.len() == links {
                    section.links.push(LinkSection::default());
                }
                let link = &mut section.links[links];
                links += 1;
                link.session = carried.section;
                match self.transports.get_mut(carried.carrier) {
                    // A sample changes nothing a system watches the transport for.
                    Ok(mut transport) => transport
                        .bypass_change_detection()
                        .take_vitals(window, link.channels.get_or_insert_default()),
                    Err(_) => link.channels = None,
                }
            }
        }
        section.links.truncate(links);
        ReplicationVitals::of(&mut self.storage).take(window, &mut section.replication);
        if window == SampleWindow::Second {
            Self::log_bounds_near(&section.links);
        }
    }

    /// Logs `BoundNear` for each budget of `links` whose peak passed three quarters of it.
    fn log_bounds_near(links: &[LinkSection]) {
        for (link, section) in links.iter().enumerate() {
            let Some(channels) = &section.channels else {
                continue;
            };
            let link = u32::try_from(link).expect("an app's links fit 32 bits");
            for (bound, peak) in [
                (Bound::LinkSend { link }, channels.send_budget),
                (Bound::LinkReceive { link }, channels.receive_budget),
            ] {
                if let Some(near) = BoundNear::of(bound, peak) {
                    near.log();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
