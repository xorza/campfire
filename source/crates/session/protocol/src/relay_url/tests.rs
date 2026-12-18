use campfire_codec::Json;

use crate::relay_url::RelayUrl;
use crate::relay_url::error::RelayUrlError;

#[test]
fn a_relay_s_address_reads_its_scheme_host_and_port_and_keeps_its_text() {
    // Each: the text, then whether it runs in TLS, its host and its port, its authority as
    // written and its path.
    let read = [
        (
            "wss://relay.example.com",
            true,
            "relay.example.com",
            443,
            "relay.example.com",
            "/",
        ),
        (
            "wss://Relay.Example.com/nostr",
            true,
            "relay.example.com",
            443,
            "Relay.Example.com",
            "/nostr",
        ),
        (
            "ws://127.0.0.1:7777",
            false,
            "127.0.0.1",
            7777,
            "127.0.0.1:7777",
            "/",
        ),
        ("ws://localhost/", false, "localhost", 80, "localhost", "/"),
        (
            "wss://[::1]:8443/a/b",
            true,
            "::1",
            8443,
            "[::1]:8443",
            "/a/b",
        ),
    ];
    for (text, secure, host, port, authority, path) in read {
        let url: RelayUrl = text.parse().unwrap();
        assert_eq!(
            (url.as_str(), url.secure(), url.host(), url.port()),
            (text, secure, host, port)
        );
        assert_eq!((url.authority(), url.path()), (authority, path));
        assert_eq!(url.to_string(), text);
        assert_eq!(Json::write(&url), format!("\"{text}\""));
        assert_eq!(
            Json::parse::<RelayUrl>(&format!("\"{text}\"")).unwrap(),
            url
        );
    }
}

#[test]
fn a_text_of_no_relay_s_address_is_refused() {
    let refused = [
        "",
        "https://relay.example.com",
        "WSS://relay.example.com",
        "wss://",
        "wss://:443",
        "wss://relay.example.com:",
        "wss://relay.example.com:0",
        "wss://relay.example.com:08",
        "wss://relay.example.com:65536",
        "wss://user@relay.example.com",
        "wss://relay.example.com/?a=1",
        "wss://relay.example.com/#a",
        "wss://relay example.com",
        "wss://relay_example.com",
        "wss://[::1",
        "wss://[nothing]",
        "wss://::1",
    ];
    for text in refused {
        assert_eq!(
            text.parse::<RelayUrl>(),
            Err(RelayUrlError {
                text: text.to_owned()
            }),
            "{text}"
        );
    }
    assert!(Json::parse::<RelayUrl>("\"https://a\"").is_err());
}
