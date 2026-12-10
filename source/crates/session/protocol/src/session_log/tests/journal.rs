use super::*;

/// The records of the journal `file` holds.
fn records(file: &[u8]) -> Vec<&[u8]> {
    JournalRecords::read(file).unwrap().records().collect()
}

/// How many entries `log` holds: those since its base's boundary, once it forgot those before.
fn held_entries(log: &SessionLog) -> u32 {
    let base = log.base().and_then(|base| log.segments.get(base));
    let from = base.and_then(|start| start.boundary.as_ref());
    log.entries.len() - from.map_or(0, |boundary| boundary.entries.entries)
}

#[test]
fn a_journal_rebuilds_the_log_it_followed() {
    // Kept from the start: each record goes to the journal as the log takes it, and the log
    // forgets what its checkpoint's record leaves before its boundary.
    let mut log = new_log();
    let file = MemorySink::new();
    let mut journal = Journal::start(&log, file.boxed());
    play_minimal(&mut log, Some(&mut journal));
    // The sink takes the frames once they are flushed, all of them in one append.
    assert_eq!(file.appends(), 0);
    journal.flush();
    assert_eq!(file.appends(), 1);
    assert_eq!(journal.file_len(), len(file.bytes().len()));
    drop(journal);
    // The log holds the packet after its checkpoint alone, of the three entries it took, as
    // does the log its journal rebuilds; their state is the one a log with no journal holds.
    let mut whole = new_log();
    play_minimal(&mut whole, None);
    let journal = file.bytes();
    let rebuilt = SessionLog::from_journal(records(&journal), RELEASE).unwrap();
    for log in [&log, &rebuilt] {
        assert_eq!((log.base(), held_entries(log)), (Some(1), 1));
        assert_eq!(log.next_tick(), whole.next_tick());
        assert_eq!(log.result(), whole.result());
        assert!(log.checkpoints().eq(whole.checkpoints()));
        assert_eq!(log.carry(), whole.carry());
    }
    assert_eq!((whole.base(), held_entries(&whole)), (None, 3));
    // The header, a packet and a server input, the seal, the checkpoint's begin and its record,
    // a packet, the result.
    let kinds: Vec<u8> = records(&journal).iter().map(|record| record[0]).collect();
    assert_eq!(kinds, [0, 1, 2, 3, 6, 4, 1, 5]);

    // A rebuild trusts the signatures before its base, the checkpoint recorded at 5, as the
    // server's own, and checks those after it: a packet's signature, its last byte flipped,
    // passes at 1 and fails at 6, as the result's does at 7.
    let flipped = |at: usize| {
        let mut held: Vec<Vec<u8>> = records(&journal)
            .iter()
            .map(|record| record.to_vec())
            .collect();
        *held[at].last_mut().unwrap() ^= 1;
        SessionLog::from_journal(held.iter().map(Vec::as_slice), RELEASE).err()
    };
    assert_eq!(flipped(1), None);
    assert_eq!(flipped(2), None);
    assert_eq!(
        flipped(6),
        Some(JournalReplayError::BadSignature { record: 6 })
    );
    assert_eq!(
        flipped(7),
        Some(JournalReplayError::BadSignature { record: 7 })
    );

    // Kept at the end: the log writes what it holds, the same records.
    let mut log = new_log();
    play_minimal(&mut log, None);
    let late = MemorySink::new();
    drop(Journal::start(&log, late.boxed()));
    assert_eq!(late.bytes(), journal);

    // Every prefix of the records rebuilds a log, as a crash leaves one: what the server held
    // when it wrote the last of them.
    let all = records(&journal);
    for len in 1..all.len() {
        assert!(
            SessionLog::from_journal(all[..len].iter().copied(), RELEASE).is_ok(),
            "{len}"
        );
    }
    // Cut after the checkpoint's begin: its segment starts, its record still to come.
    let begun = SessionLog::from_journal(all[..5].iter().copied(), RELEASE).unwrap();
    let pending = begun.begun_checkpoint().unwrap();
    assert_eq!((pending.segment, pending.tick), (1, Tick::new(1)));
    assert_eq!(begun.segment_starting(Tick::new(1)), Some(1));
    assert_eq!(begun.checkpoint_at(Tick::new(1)), None);

    // Read by another release than its own, a journal is refused at its header, naming its
    // release.
    assert_eq!(
        SessionLog::from_journal(all.iter().copied(), Version::new(0, 0, 9)).err(),
        Some(JournalReplayError::OtherRelease(RELEASE))
    );
    // A journal with no header; a seal after the result; a checkpoint's begin after the first
    // packet, before its tick is sealed; or a record past the header that the log refuses: the
    // packet again, whose first stamp, 0, goes back from its last, 1.
    assert_eq!(
        SessionLog::from_journal(all[1..].iter().copied(), RELEASE).err(),
        Some(JournalReplayError::NoHeader)
    );
    let ended = all.iter().copied().chain([all[3]]);
    assert_eq!(
        SessionLog::from_journal(ended, RELEASE).err(),
        Some(JournalReplayError::AfterResult { record: 8 })
    );
    assert_eq!(
        SessionLog::from_journal([all[0], all[1], all[4]], RELEASE).err(),
        Some(JournalReplayError::CheckpointMidTick { record: 2 })
    );
    let again = [all[0], all[1], all[1]];
    assert_eq!(
        SessionLog::from_journal(again, RELEASE).err(),
        Some(JournalReplayError::Record {
            record: 2,
            error: LogError::Input {
                tick: Tick::new(0),
                error: InputError::StampBack,
            },
        })
    );
}

#[test]
fn the_log_follows_where_each_chain_stands_in_the_synced_records() {
    let mut log = new_log();
    let file = MemorySink::new();
    let mut journal = Journal::start(&log, file.boxed());
    play_minimal(&mut log, Some(&mut journal));
    // The header, a packet and a server input, the seal, the checkpoint's begin and its record,
    // a packet, the result. No chain is durable before the log notes the synced records; once
    // the first two are, player 1's chain stands at their first packet, a and b, seq 1; once
    // all 8 are, at c, seq 2, the last, signed under their delegation.
    let player_slot = PlayerSlot::new(1);
    assert_eq!(journal.durable_head(player_slot), None);
    journal.advance_durable(1);
    assert_eq!(journal.durable_head(player_slot), None);
    journal.advance_durable(2);
    assert_eq!(
        journal.durable_head(player_slot).map(|head| head.seq.get()),
        Some(1)
    );
    journal.advance_durable(6);
    assert_eq!(
        journal.durable_head(player_slot).map(|head| head.seq.get()),
        Some(1)
    );
    journal.advance_durable(8);
    let mut chain = InputChain::new(player_slot, root(1));
    for (stamp, payload) in [(0, b"a"), (1, b"b"), (1, b"c")] {
        chain.extend(Tick::new(stamp), payload);
    }
    let head = DurableHead {
        delegation: *delegation(1).id(),
        seq: InputSeq::new(2),
        head: chain.head(),
    };
    assert_eq!(journal.durable_head(player_slot), Some(head));
    assert_eq!(journal.durable_head(PlayerSlot::new(0)), None);

    // The log the journal rebuilds, once its journal resumes, holds every chain durably.
    drop(journal);
    let journal = file.bytes();
    let rebuilt = ReplayedJournal::of(records(&journal), RELEASE).unwrap();
    let sink = MemorySink::new().boxed();
    let resumed = Journal::resume(&rebuilt.log, sink, len(journal.len()), rebuilt.shape);
    assert_eq!(resumed.durable_head(player_slot), Some(head));
    assert_eq!(resumed.durable_head(PlayerSlot::new(0)), None);
}

#[test]
fn a_renewal_forgets_where_the_chain_stands_durably() {
    // Player 1 sends a and b, which the journal syncs.
    let mut log = new_log();
    let file = MemorySink::new();
    let mut journal = Journal::start(&log, file.boxed());
    let mut applied = Vec::new();
    resent(1, &[&[(0, b"a"), (1, b"b")]], 1)[0]
        .submit_to(&mut log, &mut applied, Some(&mut journal))
        .unwrap();
    journal.advance_durable(2);
    let player_slot = PlayerSlot::new(1);
    assert_eq!(
        journal.durable_head(player_slot).map(|head| head.seq.get()),
        Some(1)
    );

    // Their renewal to session key 5: the head stays the old key's, which a receipt would name,
    // so none is durable; and none once the journal rebuilds the log either.
    let renewed = delegation_with(1, |terms| {
        terms.session_key = session_key(5).x_only_public_key().0;
    });
    let renew = ServerInput::Renew {
        player_slot,
        delegation: renewed,
    };
    serve_to(&mut log, renew, Some(&mut journal)).unwrap();
    assert_eq!(journal.durable_head(player_slot), None);
    journal.advance_durable(3);
    assert_eq!(journal.durable_head(player_slot), None);
    drop(journal);
    let journal = file.bytes();
    let rebuilt = ReplayedJournal::of(records(&journal), RELEASE).unwrap();
    let sink = MemorySink::new().boxed();
    let resumed = Journal::resume(&rebuilt.log, sink, len(journal.len()), rebuilt.shape);
    assert_eq!(resumed.durable_head(player_slot), None);
}

#[test]
fn a_journal_publishes_the_file_its_log_writes() {
    // Two segments, the second of a packet after its checkpoint, and the result: the file a
    // log of no journal, which forgets nothing, writes.
    let mut log = new_log();
    let file = MemorySink::new();
    let mut journal = Journal::start(&log, file.boxed());
    play_minimal(&mut log, Some(&mut journal));
    let kept = journal.close();
    assert_eq!(published_from(&file.bytes()), Ok(encoded(&minimal())));
    // The shape the journal kept as it appended is the one a read of its file finds, and the one
    // a restore rebuilds.
    let bytes = file.bytes();
    let mut walk = |visit: &mut dyn FnMut(&[u8])| {
        let journal = JournalRecords::read(&bytes).unwrap();
        journal.records().for_each(visit);
        Ok(())
    };
    assert_eq!(JournalShape::read(&mut walk).unwrap(), kept);
    let journal = JournalRecords::read(&bytes).unwrap();
    let replayed = ReplayedJournal::of(journal.records(), RELEASE).unwrap();
    assert_eq!(replayed.shape, kept);

    // A walk that stops short of the journal's end, as a read of its file fails, publishes
    // nothing, though the shape holds the log whole.
    let bytes = file.bytes();
    let mut walks = 0;
    let mut walk = |visit: &mut dyn FnMut(&[u8])| {
        walks += 1;
        let journal = JournalRecords::read(&bytes).unwrap();
        for record in journal
            .records()
            .take(if walks == 1 { usize::MAX } else { 2 })
        {
            visit(record);
        }
        if walks == 1 { Ok(()) } else { Err(WalkStopped) }
    };
    let shape = JournalShape::read(&mut walk).unwrap();
    let published = SessionLog::publish(&shape, &mut walk, &SEED_CHAIN.seed(1), &mut Vec::new());
    assert!(matches!(
        published,
        Err(PublishWriteError::Walk(WalkStopped))
    ));

    // A journal of no record, and one whose last checkpoint has no record yet, publish nothing.
    let empty = MemorySink::new().bytes();
    assert_eq!(published_from(&empty), Err(PublishError::NoHeader));
    let mut log = new_log();
    let file = MemorySink::new();
    let mut journal = Journal::start(&log, file.boxed());
    drop(log.seal_tick(Some(&mut journal)));
    log.begin_checkpoint(Some(&mut journal)).unwrap();
    drop(journal);
    assert_eq!(published_from(&file.bytes()), Err(PublishError::Begun));
}
