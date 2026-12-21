use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::mpsc;

use bevy::ecs::message::Messages;
use campfire_test_packages::TestMode;
use campfire_threads::internals::Spin;
use campfire_threads::{ThreadName, Worker};

use super::*;

/// The exits the app wrote in its frame.
fn exits(app: &mut App) -> Vec<AppExit> {
    app.update();
    let mut exits = app.world_mut().resource_mut::<Messages<AppExit>>();
    exits.drain().collect()
}

#[test]
fn a_client_ends_with_failure_in_the_frame_after_its_server_s_thread_ended_unless_it_left() {
    for left in [false, true] {
        let (word, wait) = mpsc::channel::<()>();
        let server = Worker::start(ThreadName::fixture("server"), move || {
            wait.recv().ok();
        });
        let watch = server.watch();
        let mut app = App::new();
        let hz = NonZeroU32::new(30).unwrap();
        let mut state = JoinState::waiting(Arc::new(TestMode::Lane.packages()), hz);
        if left {
            state.leave();
        }
        app.insert_resource(state);
        ServerWatch::install(&mut app, server.watch());
        // The server runs: no frame ends the client.
        assert_eq!(exits(&mut app), []);
        drop(word);
        Spin::until("the server's thread ends at the word", || watch.ended());
        let ended = if left {
            Vec::new()
        } else {
            vec![AppExit::error()]
        };
        assert_eq!(exits(&mut app), ended, "{left}");
    }
}
