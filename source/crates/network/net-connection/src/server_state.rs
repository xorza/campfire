use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::prelude::*;
use bevy_ecs::world::DeferredWorld;
use bevy_reflect::Reflect;
use campfire_net_core::PeerId;
use campfire_net_link::exclusive;
use campfire_net_payload::AppCode;
use campfire_net_payload::UnlinkReason;

use crate::networking_state::NetworkingState;

/// A started server, which `peer_map` names as [`PeerId::Server`] while it lasts.
#[derive(Component, Debug, Reflect)]
#[component(
    on_add = Started::on_add,
    on_insert = exclusive::<(Starting, Stopped, Stopping)>,
    on_remove = Started::on_remove
)]
pub struct Started;

impl Started {
    fn on_add(mut world: DeferredWorld<'_>, context: HookContext) {
        world
            .resource_mut::<NetworkingState>()
            .peer_map
            .insert(PeerId::Server, context.entity);
    }

    fn on_remove(mut world: DeferredWorld<'_>, context: HookContext) {
        if let Some(mut networking) = world.get_resource_mut::<NetworkingState>() {
            networking.unmap(PeerId::Server, context.entity);
        }
    }
}

/// A server whose link is being established.
#[derive(Component, Debug, Reflect)]
#[component(on_insert = exclusive::<(Started, Stopped, Stopping)>)]
pub struct Starting;

/// A server that does not run, as its link unlinked or its app stopped it; a peer whose app went
/// away closes with `AppCode::DROPPED` instead (11-net-stack/connection.md, "Stopped" names a
/// server only).
#[derive(Component, Default, Debug, Reflect)]
#[component(on_insert = exclusive::<(Started, Starting, Stopping)>)]
pub struct Stopped {
    /// Structured reason for the stop.
    pub reason: StopReason,
}

/// A server whose stop was asked for and whose link has not unlinked yet.
#[derive(Component, Debug, Reflect)]
#[component(on_insert = exclusive::<(Started, Starting, Stopped)>)]
pub struct Stopping;

/// Why a [`Stopped`] component was inserted on a server entity.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Reflect)]
pub enum StopReason {
    /// The server has not been started yet.
    #[default]
    Initial,
    /// This end requested the stop with its code.
    UserRequested(AppCode),
    /// The server's link failed.
    LinkFailed(UnlinkReason),
}

impl From<UnlinkReason> for StopReason {
    /// A link this end closed is a stop this end requested.
    fn from(reason: UnlinkReason) -> Self {
        match reason {
            UnlinkReason::Closed(code) => Self::UserRequested(code),
            reason => Self::LinkFailed(reason),
        }
    }
}

impl core::fmt::Display for StopReason {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Initial => f.write_str("not started yet"),
            Self::UserRequested(code) => write!(f, "requested with code {}", code.get()),
            Self::LinkFailed(reason) => write!(f, "link failed: {reason}"),
        }
    }
}
