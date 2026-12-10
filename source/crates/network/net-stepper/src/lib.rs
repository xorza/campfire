//! The test stepper of the stack's layers: a server app and client apps linked over the emulated
//! network, in plain packet sessions or sealed ones of the UDP protocol, on one virtual time. Each
//! layer's `internals` gives its [`StackLayer`] and its stack, the layers below and it (11-net-stack/testing.md,
//! The stepper lives in `net-stepper`).

mod app_id;
mod app_schedule;
mod client_kind;
mod connection_layer;
mod fixed_run;
mod remote_client;
mod stack_layer;
mod stepper;
mod stepper_setup;

pub use crate::app_id::AppId;
pub use crate::client_kind::ClientKind;
pub use crate::connection_layer::ConnectionLayer;
pub use crate::stack_layer::{ProtocolLayer, StackLayer};
pub use crate::stepper::{StepOrder, Stepper};
pub use crate::stepper_setup::{Init, StepperSetup};
