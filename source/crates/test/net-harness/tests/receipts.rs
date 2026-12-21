//! Receipts: each player of a match whose server keeps a journal gets a receipt of the inputs the
//! journal synced, keeps it, and writes it to the client's data directory; the journal the server
//! leaves when it stops holds every input a receipt names. A receipt not written is logged, and
//! the client plays on.

use std::time::Duration;

use campfire_host::{
    JoinState, JournalWatch, ReceiptRefused, ReceiptUnsaved, ReceiptWriter, ServerDir, SessionDir,
};
use campfire_math::Num;
use campfire_net_emulator::LinkModel;
use campfire_net_harness::{InProcessMatch, InProcessSetup};
use campfire_orders::OrdersDirective;
use campfire_protocol::internals::TestKey;
use campfire_protocol::{Controller, ServerInput, SignedReceipt, Verifier};
use campfire_runner::Session;
use campfire_session::LeaveRequest;
use campfire_session::internals::SimServerWorldInternals;
use campfire_store::internals::TestDir;
use campfire_store::{EntryKind, InputFile};
use campfire_units::GroundPoint;

/// The most bytes a test reads of a receipt file: one receipt, a few hundred.
const RECEIPT_LEN: usize = 4096;
#[test]
fn each_player_keeps_a_receipt_of_inputs_the_journal_holds() {
    let test_dir = TestDir::new();
    let mut local = InProcessMatch::new(InProcessSetup::duo(
        LinkModel::perfect(),
        InProcessMatch::SEED_CHAIN,
    ));
    local.keep_data(test_dir.path("data"));
    local.start_match();
    local.play_by_team(InProcessMatch::SCENARIO_SCRIPTS);
    // 150 steps of 1/60 s: two and a half seconds of the server's clock, which gives receipts
    // once a second. A receipt names only what the journal's writer synced, by the disk's real
    // time, so the match waits for the sync, then plays one more second.
    for _ in 0..150 {
        local.step();
    }
    let watch = local.server().world().resource::<JournalWatch>().0.clone();
    assert!(
        watch.wait_settled(Duration::from_secs(5)),
        "the journal's writer syncs"
    );
    for _ in 0..60 {
        local.step();
    }
    let world = local.server().world();
    let id = world.resource::<Session>().log().session_id();
    let server = TestKey::server().x_only_public_key().0;
    let mut kept = Vec::new();
    for client in 0..2 {
        let player_slot = world.link_player_slot(local.link(client)).unwrap();
        let state = local.client(client).world().resource::<JoinState>();
        let receipt = *state.receipt().expect("a receipt of the synced inputs");
        assert_eq!(
            (receipt.receipt.session_id, receipt.receipt.player_slot),
            (id, player_slot)
        );
        assert!(Verifier::new().verifies(&receipt.signature, &server, &receipt.receipt));
        let file = test_dir
            .path("data")
            .join(format!("client-{client}"))
            .join("receipts")
            .join(format!("{id}.receipt"));
        // The writer thread writes it in its own time: once it wrote, the file holds it.
        let writer = local.client(client).world().resource::<ReceiptWriter>();
        assert!(
            writer.wait_settled(Duration::from_secs(5)),
            "client {client}'s writer writes its receipt"
        );
        let written = InputFile::read_if_present(&file, RECEIPT_LEN)
            .unwrap()
            .map(|bytes| SignedReceipt::decode(&bytes));
        assert_eq!(written, Some(Ok(receipt)));
        kept.push(receipt.receipt);
    }

    // A crash after the journal's last sync: the log the journal rebuilds holds each slot's
    // chain to the seq its receipt names, its one order's, under the delegation it names.
    local.stop_server();
    let stopped = ServerDir::open(&test_dir.path("data")).unwrap();
    let restored = SessionDir::find(&stopped)
        .unwrap()
        .unwrap()
        .restore()
        .unwrap()
        .unwrap();
    for receipt in kept {
        let Some(Controller::Player { chain, .. }) = restored.log.controller(receipt.player_slot)
        else {
            panic!("player slot {} has no player", receipt.player_slot.get());
        };
        assert_eq!(chain.next_seq(), receipt.seq.next(), "{receipt:?}");
        let (_, delegation) = restored
            .log
            .header()
            .players()
            .find(|&(player_slot, _)| player_slot == receipt.player_slot)
            .unwrap();
        assert_eq!(*delegation.id(), receipt.delegation);
    }
}

#[test]
fn a_receipt_not_written_is_logged_and_the_client_plays_on() {
    // A file holds the place of client 0's receipts' directory, so its receipts are not written,
    // on every OS; client 1's are.
    let test_dir = TestDir::new();
    let mut local = InProcessMatch::new(InProcessSetup::duo(
        LinkModel::perfect(),
        InProcessMatch::SEED_CHAIN,
    ));
    local.keep_data(test_dir.path("data"));
    let place = test_dir.path("data").join("client-0").join("receipts");
    test_dir.write(&place, b"");
    local.start_match();
    local.play_by_team(InProcessMatch::SCENARIO_SCRIPTS);
    // As a match that keeps its receipts does: the journal syncs the orders by the disk's real
    // time, the server gives their receipts within the next second, and each client's writer
    // takes its own, in its own time. Client 0's write fails, and its next frame logs it.
    for _ in 0..150 {
        local.step();
    }
    let watch = local.server().world().resource::<JournalWatch>().0.clone();
    assert!(
        watch.wait_settled(Duration::from_secs(5)),
        "the journal's writer syncs"
    );
    for _ in 0..60 {
        local.step();
    }
    let writer = local.client(0).world().resource::<ReceiptWriter>();
    assert!(
        writer.wait_settled(Duration::from_secs(5)),
        "the writer tries the receipt"
    );
    local.step();
    let unsaved = local.log_check().take::<ReceiptUnsaved>();
    assert_eq!(unsaved.len(), 1, "{unsaved:?}");
    // The client keeps its receipt and plays on.
    let state = local.client(0).world().resource::<JoinState>();
    assert!(state.receipt().is_some());
    assert!(state.playing_clock().is_some());
    assert_eq!(test_dir.kind(&place), Some(EntryKind::File));
}

#[test]
fn a_client_that_left_keeps_a_receipt_that_crosses_its_leave() {
    // Through links of 3 steps each way and up to 2 more, player 0 orders a move, which the
    // journal syncs; then, in one step, it leaves and the server gives receipts. The receipt of
    // the move crosses the leave on the way: the client keeps it, as the newest, and refuses
    // none, until the server ends the link, after which it takes no receipt.
    let test_dir = TestDir::new();
    let mut local = InProcessMatch::new(InProcessSetup::duo(
        InProcessSetup::DELAYED_LINK,
        InProcessMatch::SEED_CHAIN,
    ));
    local.keep_data(test_dir.path("data"));
    local.start_match();
    local.hold_receipts();
    let watch = local.server().world().resource::<JournalWatch>().0.clone();
    let settle = |local: &mut InProcessMatch| {
        for _ in 0..30 {
            local.step();
        }
        assert!(
            watch.wait_settled(Duration::from_secs(5)),
            "the journal's writer syncs"
        );
    };
    local.order(
        0,
        OrdersDirective::Move {
            to: GroundPoint {
                x: Num::int(3),
                z: Num::int(-2),
            },
        },
    );
    settle(&mut local);
    let player_slot = local
        .server()
        .world()
        .link_player_slot(local.link(0))
        .unwrap();
    let session = local.server().world().resource::<Session>();
    let Some(Controller::Player { chain, .. }) = session.log().controller(player_slot) else {
        panic!("player slot {} has no player", player_slot.get());
    };
    let last = chain.next_seq().back(1).unwrap();
    let receipt = |local: &InProcessMatch| {
        let state = local.client(0).world().resource::<JoinState>();
        state.receipt().map(|kept| kept.receipt.seq)
    };
    assert_eq!(receipt(&local), None);
    let left = |local: &InProcessMatch| local.client(0).world().resource::<JoinState>().is_left();
    local
        .client_mut(0)
        .world_mut()
        .insert_resource(LeaveRequest);
    local.give_receipts();
    local.step();
    assert!(left(&local));
    assert_eq!(receipt(&local), None);
    let took_leave = |local: &InProcessMatch| {
        local
            .server_inputs()
            .iter()
            .any(|input| matches!(input, ServerInput::Leave { player_slot: gone, .. } if *gone == player_slot))
    };
    let mut steps = 0;
    while receipt(&local) != Some(last) || !took_leave(&local) {
        assert!(steps < 30, "the receipt and the leave cross");
        local.step();
        steps += 1;
    }
    // The server ended its end of the link as it took the leave; the network ends the client's.
    local.cut_link(0);
    local.step();
    assert!(left(&local));
    assert_eq!(receipt(&local), None);
    assert_eq!(local.log_check().take::<ReceiptRefused>(), []);
}
