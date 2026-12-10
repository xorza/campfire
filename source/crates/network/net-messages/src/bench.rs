//! The crate's criterion cases, which `benches/net-messages.rs` runs.
//!
//! `integration/messages/send_receive_…`: frames that carry messages from the server to one
//! client, their throughput the messages.

use bevy_ecs::system::RunSystemOnce;
use campfire_measure::{Kind, Scale};
use campfire_net_stepper::Stepper;
use campfire_net_stepper::StepperSetup;
use campfire_net_transport::internals::Channel1;
use criterion::{BatchSize, Criterion};

use crate::fixtures::messages_layer::MessagesStack;
use crate::fixtures::protocol::StringMessage;
use crate::message_sender::MessageSender;

const MESSAGES: [usize; 5] = [0, 10, 100, 1000, 10000];

/// Runs each case of the crate whose id criterion's filter takes.
pub fn run(criterion: &mut Criterion) {
    campfire_measure::without_logs(criterion, send_receive);
}

fn send_receive(criterion: &mut Criterion) {
    let mut group = Kind::Integration.group(criterion, "messages", Scale::Frame);
    for messages in MESSAGES {
        // The first case, of no message, sets no throughput: the frames' cost alone.
        if messages > 0 {
            group.throughput(campfire_measure::elements(messages));
        }
        group.bench_function(
            campfire_measure::case("send_receive", messages, "message"),
            |bencher| {
                bencher.iter_batched_ref(
                    || {
                        let stepper =
                            Stepper::new(MessagesStack::default(), StepperSetup::single());
                        let batch = vec![StringMessage("a".to_owned()); messages];
                        (stepper, batch)
                    },
                    |(stepper, batch)| {
                        let link = stepper.client_of(0).id();
                        let batch = core::mem::take(batch);
                        let send = move |mut sender: MessageSender<'_, '_>| {
                            for message in &batch {
                                sender.send::<StringMessage, Channel1>(message, [link]);
                            }
                        };
                        stepper.server_world_mut().run_system_once(send).unwrap();
                        stepper.frame_step(1);
                    },
                    BatchSize::LargeInput,
                );
            },
        );
    }
    group.finish();
}
