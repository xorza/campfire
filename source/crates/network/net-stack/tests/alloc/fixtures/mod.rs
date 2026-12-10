//! One workload each, on one remote client or on one part, audited a frame at a time.

mod idle;
mod interpolation;
mod messages;
mod prediction;
mod replication;
mod writer;

use bevy::prelude::Entity;
use campfire_measure::{AllocAudit, Allowed, CallSite};
use campfire_net_replication::internals::ClientCopies;
use campfire_net_stack::internals::FullStack;
use campfire_net_stepper::Stepper;

/// Frames before the measured run. The last buffer to grow is bevy_replicon's mutation message,
/// when its ticks reach 128 and their postcard varints take a second byte; each frame sends one,
/// and the frames before the audit only add to the count. The next growth, at 16384, is far past
/// the measured run.
const WARMUP: usize = 128;

/// Frames measured after the warmup, each held to the budget.
const FRAMES: usize = 256;

/// The audit of the stack: a fixed warmup past its buffers' last growth, then `FRAMES` frames
/// that each allocate nothing unless its fixture's budget allows it.
const AUDIT: AllocAudit = AllocAudit::new(WARMUP).frames(FRAMES);

/// A file of bevy_replicon's, at `path` inside the crate, whatever its version: a stack names a
/// function of a crate built with its line tables by its short name alone.
const fn replicon(path: &'static str) -> CallSite {
    CallSite::CrateFile {
        name: "bevy_replicon",
        path,
    }
}

/// What each frame of a connected link allocates, each by bevy_replicon's file.
const LINK: [Allowed; 3] = [
    Allowed {
        site: replicon("src/server/replication_messages/mutations.rs"),
        why: "bevy_replicon's server mutation message",
    },
    Allowed {
        site: replicon("src/client.rs"),
        why: "the client's acknowledgement as a `Vec`",
    },
    Allowed {
        site: replicon("src/shared/backend/client_messages.rs"),
        why: "the client's acknowledgement as `Bytes`",
    },
];

/// What each frame of a link allocates that changes one replicated component: the link's own,
/// and bevy_replicon's growth of its mutation message for the change.
const CHANGED: [Allowed; 4] = [
    LINK[0],
    LINK[1],
    LINK[2],
    Allowed {
        why: "the mutation message's growth for the change",
        ..LINK[0]
    },
];

/// What each frame of two links allocates that changes one replicated component both take.
const TWO_CHANGED: [Allowed; 8] = [
    CHANGED[0], CHANGED[1], CHANGED[2], CHANGED[3], CHANGED[0], CHANGED[1], CHANGED[2], CHANGED[3],
];

/// Steps until the server's `server_entity` reaches client `client`, and returns the client's
/// entity.
fn replicate_to(stepper: &mut Stepper<FullStack>, client: usize, server_entity: Entity) -> Entity {
    stepper.step_until(8, "the server's entity reaches the client", |stepper| {
        stepper.client_copy(client, server_entity).is_some()
    });
    stepper
        .client_copy(client, server_entity)
        .expect("the copy it waited for")
}
