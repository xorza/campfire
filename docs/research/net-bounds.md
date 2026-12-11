# Net bounds

What the stack's own code and its sources say about three limits of the network stack: the lists a burst grows, a client that runs past its rollback window, and a replication message Replicon refuses. Read 2026-12-11, on `bevy_replicon` 0.45.11, the version the workspace pins, and its `master` of that day.

## The lists a burst grows

- **A reliable channel's window.** `net-channels`' `ReliableSendState` keeps its window (`pending`), the ids of the messages due to be sent (`due`, a subset of the window) and the messages that wait for room (`waiting`), each a `VecDeque` or a `Vec` that starts empty. The window holds at most `SEND_WINDOW`, 16,384 messages.
- **A link's send budget.** The link refuses a message that would take its queue past `SEND_BUDGET`, twice the cost of a message of the default `max_message_len` of 512 KiB, each message costing its bytes and `QueuedMessage::ENTRY`. A reliable channel's refusal ends the link. So the budget bounds the count of messages a link queues only through the entry's cost: about 13,000 messages of no bytes.
- **An ordered receiver.** `ChannelReceiver`'s ordered state keeps the messages ready to be read in a `VecDeque` that starts empty, bounded only by the receive budget, 1 MiB.
- **Replicon's lists.** The server bridge puts each received packet into Replicon's `ServerMessages` (`insert_received`), a list of Replicon's own. Replicon's `ClientTicks` keeps the mutation messages not yet acknowledged in a `HashMap`, emptied of the acknowledged ones and, every `mutations_timeout` (10 s by default), of those older than it (`cleanup_older_mutations`, `src/shared/replication/client_ticks.rs`, `src/server.rs`).
- **yojimbo.** Each channel's configuration holds `messageSendQueueSize` and `messageReceiveQueueSize`, both 1024 by default (`include/yojimbo_config.h`), the count of messages its queues hold. A reliable ordered channel whose send queue is full sets `CHANNEL_ERROR_SEND_QUEUE_FULL` (`source/yojimbo_reliable_ordered_channel.cpp`), which disconnects.

## A client past its rollback window

- **The window.** A rollback restores a tick from at most `max_rollback_ticks` before the local tick, 20 by default, fewer when the prediction budget holds fewer (`PredictionSetup::effective_max_rollback_ticks`); one outside it is refused with `RollbackRefused`.
- **The timeline.** A client behind steps its input timeline, and a client ahead slews it (`11-net-stack/time.md`, A client behind steps, a client ahead slews). Its lead objective grows with the round trip, and nothing caps it at the window.
- **Netcode for Entities.** `ClientTickRate.MaxPredictAheadTimeMS` is "the maximum accepted ping": the round trip is clamped to it when the client computes the server's tick, so a higher ping leads to old commands on the server; the field takes 0 to 500 ([`ClientTickRate`](https://docs.unity3d.com/Packages/com.unity.netcode@1.4/api/Unity.NetCode.ClientTickRate.html)).
- **GGPO.** `Sync::AddLocalInput` rejects the local input once the frame count reaches `max_prediction_frames` past the last confirmed frame, "reached prediction barrier", so the session returns `GGPO_ERRORCODE_PREDICTION_THRESHOLD` and the game does not advance its frame; `MAX_PREDICTION_FRAMES` is 8 (`src/lib/ggpo/sync.cpp`, `sync.h`, `src/include/ggponet.h`). GGRS, its Rust port, keeps the limit and returns `PredictionThreshold` ([gschup/ggrs#77](https://github.com/gschup/ggrs/pull/77)).

## A replication message Replicon refuses

- **Where.** Replicon's client logs an `error!` and drops the message at four places of `src/client.rs`: `apply_replication`'s "unable to receive update message" and "unable to buffer mutate message", `apply_buffered_mutations`' "unable to apply mutate message for tick", and `try_apply_update`'s "unable to apply update message for tick". Its `master` of 2026-12-11 is the same.
- **What it counts.** `ClientReplicationStats` counts each message and its bytes before the message applies, so a refused message counts as one received. Nothing else of its public API changes on a refusal.
- **What the engine counts.** A write function of the engine counts a value or a diff that does not decode in `ReceiveFaults`, through `WriteCtx::storage`; a refusal of Replicon's own decoding, as an entity mapping, an array's length or a rule's id cut short, runs no write function of the engine.
- **Its pace.** Replicon released 0.45.8 to 0.45.11 from 2026-11-24 to 2026-12-06, and its issue of an unchecked `advance()` that panicked the client on a truncated message is closed (simgine/bevy_replicon#763).
