use std::num::NonZeroUsize;
use std::sync::Arc;

use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Res, ResMut};
use bevy_ecs::world::World;
use campfire_protocol::SignedReceipt;
use campfire_store::{DurableDir, DurableFile, EXIT_WAIT};
use campfire_threads::{CloseWait, Job, LatestWriter, WriterKeeps};
use campfire_vitals::{Counter, SampleWindow};

use crate::client::client_dir::ClientDir;
use crate::faults::WorkerFaults;
use crate::faults::error::ReceiptWriteError;
use crate::faults::fault::Fault;

/// Writes the newest receipt a client keeps to its data directory, on a worker of its own, so no
/// frame waits for a sync: the main thread hands over each receipt it keeps, which replaces one
/// not yet written, and takes back the newest failure to log. The app closes it as it exits,
/// which writes the receipt it holds, then ends the worker, waiting `EXIT_WAIT` at most.
#[derive(Resource, Debug)]
pub struct ReceiptWriter {
    writer: LatestWriter<SignedReceipt, ReceiptWriteError>,
    /// The writer's skipped receipts, as the samples took them.
    skipped: Counter,
}

impl ReceiptWriter {
    /// The receipts a newer one replaced before the worker wrote them, since the last take of
    /// `window` (02-engine-core.md, A worker counts what it skipped and what it held back).
    pub fn take_skipped(&mut self, window: SampleWindow) -> u64 {
        self.skipped.advance_to(self.writer.skipped());
        self.skipped.take(window)
    }

    /// A writer into the data directory `data`, which it holds locked while it runs.
    pub fn start(data: Arc<ClientDir>) -> Self {
        let mut bytes = Vec::new();
        let mut made = false;
        let writer = LatestWriter::start(
            Job::Receipts,
            move |receipt: &SignedReceipt| {
                // The directory is made once, with the first receipt.
                if !made {
                    DurableDir::create(&data.layout().receipts_dir())?;
                    made = true;
                }
                let file = data.layout().receipt_file(receipt.receipt.session_id);
                receipt.encode(&mut bytes);
                DurableFile::write(&file, &bytes)?;
                Ok(())
            },
            WriterKeeps {
                most: NonZeroUsize::MIN,
                close: CloseWait {
                    wait: EXIT_WAIT,
                    unwritten: |waited| ReceiptWriteError::Unwritten { waited },
                },
            },
        );
        Self {
            writer,
            skipped: Counter::default(),
        }
    }

    /// Hands `receipt` to the writer, in place of one it has not taken yet.
    pub fn give(&self, receipt: SignedReceipt) {
        self.writer.give(receipt);
    }

    /// Reports to `WorkerFaults` the newest write that failed since the last frame.
    pub fn report_failure(writer: Option<Res<'_, Self>>, mut faults: ResMut<'_, WorkerFaults>) {
        if let Some(failure) = writer.and_then(|writer| writer.writer.take_failure()) {
            faults.report(Fault::Receipt(failure));
        }
    }

    /// Closes the writer as the app exits, once it wrote the receipt it held, and applies its
    /// failure, if one, as each frame's are.
    pub fn close_at_exit(world: &mut World) {
        let Some(writer) = world.remove_resource::<Self>() else {
            return;
        };
        if let Some(failure) = writer.writer.close() {
            world
                .resource_mut::<WorkerFaults>()
                .report(Fault::Receipt(failure));
            WorkerFaults::watch(world);
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use core::time::Duration;

    use crate::client::receipt_writer::ReceiptWriter;

    impl ReceiptWriter {
        /// Waits until the writer wrote each receipt it was given, or `timeout` passes; whether
        /// it did. A test that reads a receipt's file waits here.
        pub fn wait_settled(&self, timeout: Duration) -> bool {
            self.writer.wait_settled(timeout)
        }
    }
}
