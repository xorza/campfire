use std::collections::VecDeque;
use std::io;

use super::*;

/// What a handshake's peer answers, given what was written.
type Answer = fn(&[u8]) -> Vec<u8>;

/// A stream of the tests: its reads give each of `chunks` whole or in parts, a read that times
/// out between two, as a socket's timeout does, then its end once `ended`; what is written is
/// kept, and `answer`, given what was written, adds the chunk a handshake's peer would send.
#[derive(Debug, Default)]
struct Script {
    chunks: VecDeque<Vec<u8>>,
    written: Vec<u8>,
    answer: Option<Answer>,
    /// The last read gave a chunk's end, so the next times out.
    paused: bool,
    ended: bool,
}

impl Script {
    fn of(chunks: impl IntoIterator<Item = Vec<u8>>) -> Self {
        Self {
            chunks: chunks.into_iter().collect(),
            ..Self::default()
        }
    }

    /// A stream whose first read gives `answer`'s chunk.
    fn answering(answer: Answer) -> Self {
        Self {
            answer: Some(answer),
            ..Self::default()
        }
    }
}

impl Read for Script {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if let Some(answer) = self.answer.take() {
            self.chunks.push_back(answer(&self.written));
        }
        if self.paused {
            self.paused = false;
            return Err(ErrorKind::WouldBlock.into());
        }
        let Some(chunk) = self.chunks.front_mut() else {
            return if self.ended {
                Ok(0)
            } else {
                Err(ErrorKind::WouldBlock.into())
            };
        };
        let count = chunk.len().min(out.len());
        out[..count].copy_from_slice(&chunk[..count]);
        chunk.drain(..count);
        if chunk.is_empty() {
            self.chunks.pop_front();
            self.paused = true;
        }
        Ok(count)
    }
}

impl Write for Script {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.written.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The entropy of the tests' clients: every byte it draws 7.
const DRAWS: Entropy = Entropy::Fixed(7);

/// A client's socket over `chunks`, past its handshake, of messages of at most `max` bytes.
fn client(chunks: impl IntoIterator<Item = Vec<u8>>, max: usize) -> WebSocket<Script> {
    WebSocket::new(Script::of(chunks), SocketEnd::Client(DRAWS), max)
}

/// The next read's text, owned.
fn next(socket: &mut WebSocket<Script>) -> Result<Option<String>, SocketError> {
    socket.next_text().map(|text| text.map(ToOwned::to_owned))
}

/// The reads that give no message before the one that gives `text`, at most 100.
fn reads_before(socket: &mut WebSocket<Script>, text: &str) -> usize {
    for reads in 0..100 {
        if let Some(read) = next(socket).unwrap() {
            assert_eq!(read, text);
            return reads;
        }
    }
    panic!("no {text:?} in 100 reads");
}

/// The frames a client wrote, unmasked: each its first byte and its payload.
fn unmasked(mut written: &[u8]) -> Vec<(u8, Vec<u8>)> {
    let mut frames = Vec::new();
    while let [first, second, rest @ ..] = written {
        assert_eq!(second & 0x80, 0x80, "a client masks its frames");
        let (len, rest) = match second & 0x7f {
            126 => (
                usize::from(u16::from_be_bytes([rest[0], rest[1]])),
                &rest[2..],
            ),
            127 => (
                usize::try_from(u64::from_be_bytes(rest[..8].try_into().unwrap())).unwrap(),
                &rest[8..],
            ),
            short => (usize::from(short), rest),
        };
        let mask = [rest[0], rest[1], rest[2], rest[3]];
        let mut payload = rest[4..4 + len].to_vec();
        WebSocket::<Script>::unmask(&mut payload, mask);
        frames.push((*first, payload));
        written = &rest[4 + len..];
    }
    frames
}

#[test]
fn an_accept_is_the_key_s_as_rfc_6455_derives_it() {
    // RFC 6455, 1.3's own example.
    assert_eq!(
        WebSocket::<Script>::accept_key("dGhlIHNhbXBsZSBub25jZQ=="),
        "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
    );
}

#[test]
fn a_client_reads_rfc_6455_s_frames_whole_or_in_parts_and_answers_a_ping() {
    // RFC 6455, 5.7: an unmasked "Hello", then the same in two fragments with a ping between.
    let hello = vec![0x81, 0x05, b'H', b'e', b'l', b'l', b'o'];
    let mut socket = client(
        [
            hello.clone(),
            vec![0x01, 0x03, b'H', b'e', b'l'],
            vec![0x89, 0x05, b'H', b'e', b'l', b'l', b'o'],
            vec![0x80, 0x02, b'l', b'o'],
        ],
        1 << 10,
    );
    assert_eq!(reads_before(&mut socket, "Hello"), 0);
    // A call reads the stream once: the first fragment, the ping, which is answered on the way,
    // then the last fragment, each read followed by one that times out.
    assert_eq!(reads_before(&mut socket, "Hello"), 5);
    assert_eq!(
        unmasked(&socket.stream.written),
        [(0x8a, b"Hello".to_vec())]
    );
    assert_eq!(next(&mut socket).unwrap(), None);

    // A frame a byte at a time, each byte a read that times out after it, is whole at its last:
    // six bytes and six timeouts before it.
    let mut socket = client(hello.iter().map(|&byte| vec![byte]), 1 << 10);
    assert_eq!(reads_before(&mut socket, "Hello"), 12);

    // RFC 6455, 5.7's lengths of 16 and 64 bits; a binary message is skipped, and the text after
    // it read.
    let mut long = vec![0x82, 0x7e, 0x01, 0x00];
    long.extend([7; 256]);
    long.extend([0x82, 0x7f, 0, 0, 0, 0, 0, 1, 0, 0]);
    long.resize(long.len() + (1 << 16), 7);
    long.extend(&hello);
    let mut socket = client([long], 1 << 17);
    // 65,813 bytes, read 16 KiB at a time: the first read ends the first binary message, the
    // fifth the second, and the text comes of no read.
    assert_eq!(reads_before(&mut socket, "Hello"), 5);
}

#[test]
fn a_frame_rfc_6455_refuses_fails_the_read() {
    let read =
        |frame: Vec<u8>, max: usize| next(&mut client([frame], max)).unwrap_err().to_string();
    // A server's frame masked; a reserved bit; an opcode of none of RFC 6455's.
    assert_eq!(
        read(vec![0x81, 0x85, 1, 2, 3, 4, 0, 0, 0, 0, 0], 9),
        "a frame's mask is not its sender's"
    );
    assert_eq!(read(vec![0xc1, 0x00], 9), "a frame sets a reserved bit");
    assert_eq!(
        read(vec![0x83, 0x00], 9),
        "a frame's opcode 3 is none of RFC 6455's"
    );
    // A control frame fragmented or past 125 bytes.
    let control = "a control frame is fragmented, or longer than 125 bytes";
    assert_eq!(read(vec![0x09, 0x00], 9), control);
    assert_eq!(read(vec![0x89, 0x7e, 0x00, 0x7e], 999), control);
    // A continuation of no message, a message inside another.
    let fragment = "a frame breaks the order of a fragmented message";
    assert_eq!(read(vec![0x80, 0x01, b'a'], 9), fragment);
    let mut socket = client([vec![0x01, 0x01, b'a', 0x81, 0x01, b'b']], 9);
    assert_eq!(next(&mut socket).unwrap_err().to_string(), fragment);
    // A message past the bound, in one frame or across several; a text of no UTF-8.
    assert_eq!(
        read(vec![0x81, 0x05, b'H', b'e', b'l', b'l', b'o'], 4),
        "a message passes 4 bytes"
    );
    let mut socket = client(
        [vec![0x01, 0x03, b'a', b'b', b'c', 0x80, 0x02, b'd', b'e']],
        4,
    );
    assert_eq!(
        next(&mut socket).unwrap_err().to_string(),
        "a message passes 4 bytes"
    );
    assert_eq!(
        read(vec![0x81, 0x01, 0xff], 9),
        "a text message is no UTF-8"
    );
    // The stream's end, past the read of a frame's first byte and the timeout after it.
    let mut ended = Script::of([vec![0x81]]);
    ended.ended = true;
    let mut socket = WebSocket::new(ended, SocketEnd::Client(DRAWS), 9);
    for _ in 0..2 {
        assert_eq!(next(&mut socket).unwrap(), None);
    }
    assert_eq!(
        next(&mut socket).unwrap_err().to_string(),
        "the stream ends"
    );
}

#[test]
fn a_close_is_answered_with_its_code_and_fails_each_read_after() {
    // A close of 1000, normal, as RFC 6455, 7.4.1 numbers it.
    let mut socket = client([vec![0x88, 0x02, 0x03, 0xe8]], 9);
    for _ in 0..2 {
        assert!(matches!(
            next(&mut socket),
            Err(SocketError::Closed { code: Some(1000) })
        ));
    }
    assert_eq!(unmasked(&socket.stream.written), [(0x88, vec![0x03, 0xe8])]);
    // A close of no code is answered with none.
    let mut socket = client([vec![0x88, 0x00]], 9);
    assert!(matches!(
        next(&mut socket),
        Err(SocketError::Closed { code: None })
    ));
    assert_eq!(unmasked(&socket.stream.written), [(0x88, vec![])]);
}

#[test]
fn a_frame_s_length_takes_the_fewest_bytes_and_only_a_client_masks() {
    let mut server = WebSocket::new(Script::default(), SocketEnd::Server, 9);
    // RFC 6455, 5.7's unmasked "Hello".
    server.send_text("Hello").unwrap();
    assert_eq!(
        server.stream.written,
        [0x81, 0x05, b'H', b'e', b'l', b'l', b'o']
    );
    // 125 bytes in the second byte, 126 in 16 bits, 65,536 in 64.
    for (len, head) in [
        (125, vec![0x81, 0x7d]),
        (126, vec![0x81, 0x7e, 0x00, 0x7e]),
        (65_535, vec![0x81, 0x7e, 0xff, 0xff]),
        (65_536, vec![0x81, 0x7f, 0, 0, 0, 0, 0, 1, 0, 0]),
    ] {
        server.stream.written.clear();
        server.send_text(&"a".repeat(len)).unwrap();
        assert_eq!(server.stream.written[..head.len()], head, "{len}");
        assert_eq!(server.stream.written.len(), head.len() + len, "{len}");
    }
    let mut client = client([], 9);
    client.send_text("Hello").unwrap();
    // The mask is the first 4 bytes its entropy draws, 7 each, and each byte of the payload is
    // XORed with it: 'H' 0x48 ^ 7 = 0x4f, 'e' 0x65 ^ 7 = 0x62, 'l' 0x6c ^ 7 = 0x6b, 'o' 0x6f ^ 7 =
    // 0x68.
    assert_eq!(
        client.stream.written,
        [0x81, 0x85, 7, 7, 7, 7, 0x4f, 0x62, 0x6b, 0x6b, 0x68]
    );
    client.send_text(&"a".repeat(126)).unwrap();
    assert_eq!(
        unmasked(&client.stream.written),
        [(0x81, b"Hello".to_vec()), (0x81, vec![b'a'; 126])]
    );
}

/// A server's answer to the request `written`, of the accept of its key, with the header lines
/// `extra`, then a text frame of "hi" in the same read.
fn answer(written: &[u8], extra: &str, accept: Option<&str>) -> Vec<u8> {
    let request = str::from_utf8(written).unwrap();
    let key = (request.lines())
        .find_map(|line| line.strip_prefix("Sec-WebSocket-Key: "))
        .unwrap();
    let accept = accept.map_or_else(|| WebSocket::<Script>::accept_key(key), ToOwned::to_owned);
    let mut answer = format!(
        "HTTP/1.1 101 Switching Protocols\r\nupgrade: WebSocket\r\nConnection: keep-alive, \
         Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n{extra}\r\n"
    )
    .into_bytes();
    answer.extend([0x81, 0x02, b'h', b'i']);
    answer
}

#[test]
fn a_client_opens_on_an_answer_of_its_key_and_reads_on_past_its_head() {
    let url: RelayUrl = "ws://relay.example.com:7777/nostr".parse().unwrap();
    let script = Script::answering(|written| answer(written, "", None));
    let mut socket = WebSocket::open(script, &url, 9, DRAWS).unwrap();
    let request = String::from_utf8(socket.stream.written.clone()).unwrap();
    let key = (request.lines())
        .find_map(|line| line.strip_prefix("Sec-WebSocket-Key: "))
        .unwrap();
    // A key of the first 16 bytes its entropy draws, in base64.
    assert_eq!(key, Base64::encode(&[7; 16]));
    assert_eq!(
        request,
        format!(
            "GET /nostr HTTP/1.1\r\nHost: relay.example.com:7777\r\nUpgrade: websocket\r\n\
             Connection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
        )
    );
    assert_eq!(next(&mut socket).unwrap().as_deref(), Some("hi"));
}

#[test]
fn an_answer_that_opens_no_web_socket_fails_the_open() {
    let url: RelayUrl = "wss://relay.example.com".parse().unwrap();
    let open = |answer: Answer| {
        WebSocket::open(Script::answering(answer), &url, 9, DRAWS)
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        open(|_| b"HTTP/1.1 200 OK\r\n\r\n".to_vec()),
        "the server answers 200, not 101"
    );
    assert_eq!(
        open(|_| b"SSH-2.0\r\n\r\n".to_vec()),
        "the handshake is no HTTP/1.1 upgrade"
    );
    assert_eq!(
        open(|_| b"HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\n\r\n".to_vec()),
        "the answer upgrades to no WebSocket"
    );
    assert_eq!(
        open(|written| answer(written, "", Some("s3pPLMBiTxaQ9kYGzzhZRbK+xOo="))),
        "the answer's Sec-WebSocket-Accept is not the key's"
    );
    assert_eq!(
        open(|written| answer(
            written,
            "Sec-WebSocket-Extensions: permessage-deflate\r\n",
            None
        )),
        "the answer names an extension or a subprotocol the request did not ask for"
    );
    assert_eq!(
        open(|_| {
            let mut long = b"HTTP/1.1 101 Switching Protocols\r\nX-Long: ".to_vec();
            long.resize(20 << 10, b'a');
            long
        }),
        "the handshake passes 16384 bytes"
    );
    // A second accept, even the key's, is no answer of one.
    assert_eq!(
        open(|written| answer(written, "Sec-WebSocket-Accept: x\r\n", None)),
        "the answer's Sec-WebSocket-Accept is not the key's"
    );
}

#[test]
fn a_server_accepts_a_client_s_handshake_and_reads_its_masked_frames() {
    let mut script = Script::of([b"GET / HTTP/1.1\r\nHost: h\r\nsec-websocket-key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n\x81\x85\x37\xfa\x21\x3d\x7f\x9f\x4d\x51\x58".to_vec()]);
    script.ended = true;
    let mut socket = WebSocket::accept(script, 9).unwrap();
    assert_eq!(
        str::from_utf8(&socket.stream.written).unwrap(),
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\r\n"
    );
    // RFC 6455, 5.7's masked "Hello".
    assert_eq!(next(&mut socket).unwrap().as_deref(), Some("Hello"));
    let no_key = Script::of([b"GET / HTTP/1.1\r\nHost: h\r\n\r\n".to_vec()]);
    assert_eq!(
        WebSocket::accept(no_key, 9).unwrap_err().to_string(),
        "the request names no Sec-WebSocket-Key"
    );
}
