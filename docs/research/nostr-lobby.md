# A lobby over Nostr

How a game's sessions can be listed on Nostr relays and found by players, read on 17 December 2026 from the [NIPs](https://github.com/nostr-protocol/nips) (NIP-01 and NIP-40), the [registry of kinds](https://github.com/nostr-protocol/registry-of-kinds)'s `schema.yaml`, [tungstenite](https://github.com/snapview/tungstenite-rs) 0.30.0, and Zero Hour's LAN lobby in [GeneralsX](https://github.com/fbraz3/GeneralsX) (`LanLobbyMenu.cpp`, `LANAPICallbacks.cpp`, `LANGameInfo.cpp`, `MainMenu.cpp`).

## Nostr

- **An event's id.** NIP-01's id is the SHA-256 of the JSON array `[0, pubkey, created_at, kind, tags, content]` with no whitespace, its content's line break, double quote, backslash, carriage return, tab, backspace and form feed escaped and every other character verbatim; the signature is BIP-340's over the id.
- **The messages.** A client sends `EVENT`, `REQ` with a subscription id and filters, and `CLOSE`; a relay sends `EVENT` with the subscription id, `OK` with the event's id, whether it took it and a message, `EOSE` once the stored events of a subscription are sent, `CLOSED` and `NOTICE`.
- **Addressable events.** A kind from 30000 to 39999 is addressable: a relay keeps, of each kind, author and value of the `d` tag, only the latest event.
- **What a relay indexes.** By convention a relay indexes the single-letter tags, so a filter `#<letter>` finds an event by one of them; only a tag's first value is indexed.
- **Expiry.** NIP-40's `expiration` tag gives the Unix second after which relays and clients should take the event as expired: a relay should send no expired event and should drop one published already expired, and a client should ignore one; a relay may keep an expired event.
- **No kind lists a game's session.** The registry holds no kind of a game's server or lobby, and none in 32700 to 32719; Campfire's delegation is kind 22710, ephemeral.

## A WebSocket client

- **tungstenite 0.30.0.** A WebSocket over any stream that reads and writes, blocking or not, of no async runtime: `client` takes a request and a stream, `accept` serves one, and a message is read and written whole; its `handshake` feature brings `http`, `httparse`, `sha1` and `data-encoding`, and TLS is the caller's stream when it enables none of its TLS features.

## Zero Hour's LAN lobby

- **Its windows.** `LanLobbyMenu.wnd` holds the list of games, `ListboxGames`, the players in the lobby, its chat and its entry, the player's name, the selected game's information, and the buttons Host, Join, Direct Connect, Emote, Clear and Back; the main menu's Network opens it.
- **A game's row.** A row writes the hosting player's name, in brackets when its game is in progress; white, `(255, 255, 255)`, or grey, `(128, 128, 128)`, for a game in progress (`LANDisplayGameList`).
- **A join.** Join takes the selected row's game, or writes an error to the chat of no row selected; a double click on a row joins its game (`LanLobbyMenu.cpp`, `GLM_DOUBLE_CLICKED`).
