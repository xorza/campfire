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
- **The player's name.** The name entry starts with the name of the player's LAN preferences, their OS user name by default, truncated to `g_lanPlayerNameLength`, 12 characters; an edit trims leading whitespace and a trailing `,`, `:` or `;`, and an empty entry takes the default name; Clear empties the entry and so takes it (`LanLobbyMenu.cpp`, `GEM_UPDATE_TEXT`, `buttonClearID`; `LANAPI.h`).
- **Who is in the lobby.** Each client announces itself every `s_resendDelta`, 10 s, and drops a player or a game unheard for twice that; `ListboxPlayers` lists each player's name in white, its selection kept across refills (`LANAPI.cpp`, `LANAPI::update`; `LANAPICallbacks.cpp`, `OnPlayerList`).
- **Its chat.** Enter in `TextEntryChat` or its button, `ButtonEmote`, which the code reads as the chat button, sends the entry's text, leading whitespace trimmed and an empty one not sent, at most `g_lanMaxChatLength`, 100 characters, over the protocol, the entry 128 in the layout; `ListboxChatWindowLanLobby` adds `[name] text`, in white in the lobby, or a system line alone (`LANAPICallbacks.cpp`, `OnChat`).
- **The chosen game's information.** `CreateLANGameInfoWindow` creates `GameInfoWindow.wnd` and moves its parent over `StaticTextGameInfo`, its children at their place in it; choosing a game fills its `StaticTextGameName` with its host's name, `StaticTextMapName` with its map's display name, and `ListBoxPlayers` with each occupied slot's name, or `GUI:EasyAI`, `GUI:MediumAI` or `GUI:HardAI`, in its color; with no game chosen, the window hides (`GameInfoWindow.cpp`).
- **Two games' setups.** A skirmish's setup is a `SkirmishGameInfo`, a network game's a `LANGameInfo`, each a `GameInfo` of its own, so hosting does not change the skirmish's (`GameInfo.h`; `LANGameInfo.h`).
- **Direct Connect.** `ButtonDirectConnect` leaves the lobby for `NetworkDirectConnect.wnd`, which joins or hosts by an address typed (`LanLobbyMenu.cpp`).

## Other engines' hosts

- **A host runs the server in its game.** OpenRA's Create Server starts a `Server` in the client's process, which its own client joins over the loopback, and which ends as the host quits; Spring's host runs `CGameServer` in its own process; a Source listen server is the host's game, linked to its own client by a loopback channel.
- **Nostr's chat.** NIP-C7's kind 9 and NIP-28's channel messages, kind 42, are regular events, which a relay stores; a kind from 20000 to 29999 is ephemeral, which a relay passes to its subscribers and does not store (NIP-01); NIP-38's status, kind 30315, is addressable by its type in its `d` tag, holds its text in its content and no name, and expires by NIP-40.
