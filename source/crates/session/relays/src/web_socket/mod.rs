use std::io::{ErrorKind, Read, Write};
use std::mem;

use aws_lc_rs::digest::{self, SHA1_FOR_LEGACY_USE_ONLY};
use campfire_codec::Base64;
use campfire_protocol::{Entropy, RelayUrl};
use httparse::{EMPTY_HEADER, Header, Response, Status};

use crate::error::SocketError;

/// A WebSocket of RFC 6455 over a blocking stream, either end of it, of no extension and no
/// subprotocol: a client masks each frame it sends and takes no masked one, a server the other
/// way. A read keeps the part of a frame a timeout cut, so the next read resumes it
/// (02-engine-core.md, The relays' link is our WebSocket over rustls).
#[derive(Debug)]
pub(crate) struct WebSocket<S> {
    stream: S,
    end: SocketEnd,
    /// The most bytes of a message it takes, and so of a frame.
    max_message: usize,
    /// Bytes read, its first `filled`: those past `taken` are not yet taken as frames, and those
    /// past `filled` room a read fills, zeroed once as the buffer grew, not at each read.
    input: Vec<u8>,
    filled: usize,
    /// The bytes of `input` its frames took, dropped at the next read of the stream, so taking a
    /// frame moves none of the bytes after it.
    taken: usize,
    /// The data message whose frames came so far.
    message: Vec<u8>,
    /// The kind of the message whose first frame came; none between messages.
    kind: Option<DataKind>,
    /// `message` holds the text the last read gave, which the next read clears.
    given: bool,
    /// A frame, built here before it goes out.
    output: Vec<u8>,
    /// A ping's payload, which its pong sends back.
    control: Vec<u8>,
    /// The peer closed the WebSocket.
    closed: Option<PeerClose>,
}

/// A close the peer sent, of the code it named, if it named one.
#[derive(Debug, Clone, Copy)]
struct PeerClose {
    code: Option<u16>,
}

/// The most headers of a handshake's request or answer.
const HEADERS: usize = 32;

/// Which end of the WebSocket it is: a client, which masks each frame it sends by a key it draws
/// from its entropy (RFC 6455, 5.3), or a server, which masks none and which only the tests' relay
/// is.
#[derive(Debug, Clone, Copy)]
enum SocketEnd {
    Client(Entropy),
    #[cfg(feature = "internals")]
    Server,
}

/// The kind of a data message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DataKind {
    Text,
    Binary,
}

/// A frame's opcode (RFC 6455, 5.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opcode {
    Continuation,
    Text,
    Binary,
    Close,
    Ping,
    Pong,
}

/// A frame's header as the input past its taken bytes holds it: where its payload lies, and its
/// mask.
#[derive(Debug, Clone, Copy)]
struct FrameHead {
    fin: bool,
    opcode: Opcode,
    mask: Option<[u8; 4]>,
    start: usize,
    len: usize,
}

impl Opcode {
    const fn of(bits: u8) -> Result<Self, SocketError> {
        Ok(match bits {
            0 => Self::Continuation,
            1 => Self::Text,
            2 => Self::Binary,
            8 => Self::Close,
            9 => Self::Ping,
            10 => Self::Pong,
            other => return Err(SocketError::Opcode(other)),
        })
    }

    const fn bits(self) -> u8 {
        match self {
            Self::Continuation => 0,
            Self::Text => 1,
            Self::Binary => 2,
            Self::Close => 8,
            Self::Ping => 9,
            Self::Pong => 10,
        }
    }

    const fn control(self) -> bool {
        matches!(self, Self::Close | Self::Ping | Self::Pong)
    }
}

impl<S: Read + Write> WebSocket<S> {
    /// The key a server's answer derives from the client's (RFC 6455, 1.3).
    const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

    /// The most bytes of a handshake's request or answer, far past any a relay sends.
    const HANDSHAKE_LEN: usize = 16 << 10;

    /// The most bytes one read of the stream takes.
    const READ: usize = 16 << 10;

    /// The longest payload of a control frame (RFC 6455, 5.5), and of a frame whose length its
    /// second byte holds.
    const CONTROL_LEN: u8 = 125;

    /// Opens a WebSocket to `url` over `stream`, a client's, by the handshake of RFC 6455, 4.1:
    /// fails on an answer of another status, of no upgrade, of an accept that is not its key's,
    /// or that names an extension or a subprotocol it did not ask for. Its key's nonce and each
    /// frame's mask are drawn from `entropy`.
    pub(crate) fn open(
        stream: S,
        url: &RelayUrl,
        max_message: usize,
        entropy: Entropy,
    ) -> Result<Self, SocketError> {
        let draw = entropy.random();
        let key = Base64::encode(&draw[..16]);
        let mut socket = Self::new(stream, SocketEnd::Client(entropy), max_message);
        let request = format!(
            "GET {} HTTP/1.1\r\nHost: {}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n",
            url.path(),
            url.authority()
        );
        socket.stream.write_all(request.as_bytes())?;
        socket.stream.flush()?;
        socket.taken = loop {
            let mut headers = [EMPTY_HEADER; HEADERS];
            let mut answer = Response::new(&mut headers);
            match answer.parse(&socket.input[..socket.filled]) {
                Ok(Status::Complete(len)) => {
                    Self::check_answer(&answer, &key)?;
                    break len;
                }
                Ok(Status::Partial) => socket.read_handshake()?,
                Err(_) => return Err(SocketError::NoHttp),
            }
        };
        Ok(socket)
    }

    const fn new(stream: S, end: SocketEnd, max_message: usize) -> Self {
        Self {
            stream,
            end,
            max_message,
            input: Vec::new(),
            filled: 0,
            taken: 0,
            message: Vec::new(),
            kind: None,
            given: false,
            output: Vec::new(),
            control: Vec::new(),
            closed: None,
        }
    }

    /// The stream it runs over.
    pub(crate) const fn stream(&self) -> &S {
        &self.stream
    }

    /// Sends `text` as one text message.
    pub(crate) fn send_text(&mut self, text: &str) -> Result<(), SocketError> {
        self.write_frame(Opcode::Text, text.as_bytes())
    }

    /// The next text message, reading the stream at most once, so a call waits at most its
    /// stream's read timeout: none when the frames read end with no message whole, when the read
    /// timed out, or when a message of other data came, which it skips. A ping is answered as it
    /// comes, and a close answered and given as the failure of this read and each after it.
    pub(crate) fn next_text(&mut self) -> Result<Option<&str>, SocketError> {
        if let Some(PeerClose { code }) = self.closed {
            return Err(SocketError::Closed { code });
        }
        if self.given {
            self.message.clear();
            self.given = false;
        }
        let mut read = false;
        loop {
            let Some(head) = self.frame_head()? else {
                if read {
                    return Ok(None);
                }
                read = true;
                match self.fill() {
                    Ok(0) => return Err(SocketError::Ended),
                    Ok(_) => continue,
                    Err(SocketError::Io(error))
                        if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                    {
                        return Ok(None);
                    }
                    Err(error) => return Err(error),
                }
            };
            let start = self.taken + head.start;
            let end = start + head.len;
            self.taken = end;
            if let Some(mask) = head.mask {
                Self::unmask(&mut self.input[start..end], mask);
            }
            match head.opcode {
                Opcode::Continuation | Opcode::Text | Opcode::Binary => {
                    let kind = match (head.opcode, self.kind) {
                        (Opcode::Continuation, Some(kind)) => kind,
                        (Opcode::Text, None) => DataKind::Text,
                        (Opcode::Binary, None) => DataKind::Binary,
                        _ => return Err(SocketError::Fragment),
                    };
                    if self.message.len() + head.len > self.max_message {
                        return Err(SocketError::TooLong {
                            limit: self.max_message,
                        });
                    }
                    self.message.extend_from_slice(&self.input[start..end]);
                    if !head.fin {
                        self.kind = Some(kind);
                        continue;
                    }
                    self.kind = None;
                    if kind == DataKind::Binary {
                        self.message.clear();
                        return Ok(None);
                    }
                    self.given = true;
                    return str::from_utf8(&self.message)
                        .map(Some)
                        .map_err(|_| SocketError::NoText);
                }
                Opcode::Ping => {
                    let mut payload = mem::take(&mut self.control);
                    payload.clear();
                    payload.extend_from_slice(&self.input[start..end]);
                    let ponged = self.write_frame(Opcode::Pong, &payload);
                    self.control = payload;
                    ponged?;
                }
                Opcode::Pong => {}
                Opcode::Close => {
                    let code = match &self.input[start..end] {
                        [] => None,
                        [high, low, ..] => Some(u16::from_be_bytes([*high, *low])),
                        [_] => return Err(SocketError::Control),
                    };
                    self.closed = Some(PeerClose { code });
                    // The close is answered with its code, as RFC 6455, 5.5.1 asks; a peer that
                    // left takes no answer.
                    let echo = code.map(u16::to_be_bytes);
                    self.write_frame(Opcode::Close, echo.as_ref().map_or(&[], |echo| echo))
                        .ok();
                    return Err(SocketError::Closed { code });
                }
            }
        }
    }

    /// The header of the frame the input starts with, once the whole frame came.
    fn frame_head(&self) -> Result<Option<FrameHead>, SocketError> {
        let input = &self.input[self.taken..self.filled];
        let [first, second, ..] = *input else {
            return Ok(None);
        };
        if first & 0x70 != 0 {
            return Err(SocketError::Reserved);
        }
        let fin = first & 0x80 != 0;
        let opcode = Opcode::of(first & 0x0f)?;
        let masked = second & 0x80 != 0;
        // A client reads unmasked frames, a server masked ones (RFC 6455, 5.1).
        if masked == matches!(self.end, SocketEnd::Client(_)) {
            return Err(SocketError::Mask);
        }
        let (len, mut start) = match second & 0x7f {
            0x7e => {
                let Some(&[high, low]) = input.get(2..4).and_then(|len| len.as_array()) else {
                    return Ok(None);
                };
                (u64::from(u16::from_be_bytes([high, low])), 4)
            }
            0x7f => {
                let Some(len) = input.get(2..10).and_then(|len| len.as_array()) else {
                    return Ok(None);
                };
                (u64::from_be_bytes(*len), 10)
            }
            short => (u64::from(short), 2),
        };
        if opcode.control() && (!fin || len > u64::from(Self::CONTROL_LEN)) {
            return Err(SocketError::Control);
        }
        let len = (usize::try_from(len).ok())
            .filter(|&len| len <= self.max_message)
            .ok_or(SocketError::TooLong {
                limit: self.max_message,
            })?;
        let mask = if masked {
            let Some(mask) = input.get(start..start + 4).and_then(|mask| mask.as_array()) else {
                return Ok(None);
            };
            start += 4;
            Some(*mask)
        } else {
            None
        };
        if input.len() < start + len {
            return Ok(None);
        }
        Ok(Some(FrameHead {
            fin,
            opcode,
            mask,
            start,
            len,
        }))
    }

    /// Reads what the stream gives into the input, at most `READ` bytes; its count, 0 at the
    /// stream's end.
    fn fill(&mut self) -> Result<usize, SocketError> {
        self.input.copy_within(self.taken..self.filled, 0);
        let start = self.filled - self.taken;
        self.taken = 0;
        self.filled = start;
        let end = start + Self::READ;
        if self.input.len() < end {
            self.input.resize(end, 0);
        }
        let read = loop {
            match self.stream.read(&mut self.input[start..end]) {
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                read => break read?,
            }
        };
        self.filled = start + read;
        Ok(read)
    }

    /// Reads more of a handshake's head, which `httparse` found partial, within its bound.
    fn read_handshake(&mut self) -> Result<(), SocketError> {
        if self.filled >= Self::HANDSHAKE_LEN {
            return Err(SocketError::HandshakeTooLong {
                limit: Self::HANDSHAKE_LEN,
            });
        }
        if self.fill()? == 0 {
            return Err(SocketError::Ended);
        }
        Ok(())
    }

    /// Checks a server's `answer` to the client's `key`.
    fn check_answer(answer: &Response<'_, '_>, key: &str) -> Result<(), SocketError> {
        if answer.version != Some(1) {
            return Err(SocketError::NoHttp);
        }
        let code = answer.code.ok_or(SocketError::NoHttp)?;
        if code != 101 {
            return Err(SocketError::Status(code));
        }
        let headers = &*answer.headers;
        let unasked = ["sec-websocket-extensions", "sec-websocket-protocol"];
        if unasked
            .iter()
            .any(|name| Self::values(headers, name).next().is_some())
        {
            return Err(SocketError::Unasked);
        }
        let upgrade =
            Self::values(headers, "upgrade").any(|value| value.eq_ignore_ascii_case(b"websocket"));
        let connection = Self::values(headers, "connection").any(|value| {
            (value.split(|&byte| byte == b','))
                .any(|token| token.trim_ascii().eq_ignore_ascii_case(b"upgrade"))
        });
        if !(upgrade && connection) {
            return Err(SocketError::NoUpgrade);
        }
        let mut accepts = Self::values(headers, "sec-websocket-accept");
        let accepted =
            accepts.next() == Some(Self::accept_key(key).as_bytes()) && accepts.next().is_none();
        if !accepted {
            return Err(SocketError::Accept);
        }
        Ok(())
    }

    /// The values of the headers of `headers` named `name`, trimmed, its case ignored.
    fn values<'h>(headers: &'h [Header<'_>], name: &str) -> impl Iterator<Item = &'h [u8]> {
        (headers.iter())
            .filter(move |header| header.name.eq_ignore_ascii_case(name))
            .map(|header| header.value.trim_ascii())
    }

    /// The accept a server answers `key` with: the base64 of the SHA-1 of the key and RFC 6455's
    /// GUID.
    fn accept_key(key: &str) -> String {
        let mut keyed = String::with_capacity(key.len() + Self::GUID.len());
        keyed.push_str(key);
        keyed.push_str(Self::GUID);
        Base64::encode(digest::digest(&SHA1_FOR_LEGACY_USE_ONLY, keyed.as_bytes()).as_ref())
    }

    /// Writes one frame of `opcode` and `payload`, the whole message, masked by a client.
    fn write_frame(&mut self, opcode: Opcode, payload: &[u8]) -> Result<(), SocketError> {
        let mask = match self.end {
            SocketEnd::Client(entropy) => {
                let draw = entropy.random();
                Some([draw[0], draw[1], draw[2], draw[3]])
            }
            #[cfg(feature = "internals")]
            SocketEnd::Server => None,
        };
        let mask_bit = if mask.is_some() { 0x80 } else { 0 };
        self.output.clear();
        self.output.push(0x80 | opcode.bits());
        if let Ok(short) = u8::try_from(payload.len())
            && short <= Self::CONTROL_LEN
        {
            self.output.push(mask_bit | short);
        } else if let Ok(len) = u16::try_from(payload.len()) {
            self.output.push(mask_bit | 0x7e);
            self.output.extend_from_slice(&len.to_be_bytes());
        } else {
            let len = u64::try_from(payload.len()).expect("a length fits 64 bits");
            self.output.push(mask_bit | 0x7f);
            self.output.extend_from_slice(&len.to_be_bytes());
        }
        if let Some(mask) = mask {
            self.output.extend_from_slice(&mask);
            let start = self.output.len();
            self.output.extend_from_slice(payload);
            Self::unmask(&mut self.output[start..], mask);
        } else {
            self.output.extend_from_slice(payload);
        }
        self.stream.write_all(&self.output)?;
        self.stream.flush()?;
        Ok(())
    }

    /// Masks or unmasks `bytes`, a payload, by `mask`, as RFC 6455, 5.3 does both.
    fn unmask(bytes: &mut [u8], mask: [u8; 4]) {
        for (byte, key) in bytes.iter_mut().zip(mask.iter().cycle()) {
            *byte ^= key;
        }
    }
}

#[cfg(feature = "internals")]
impl<S: Read + Write> WebSocket<S> {
    /// Opens a WebSocket over `stream`, a server's, by the client's handshake it reads, as the
    /// relay of the tests does.
    pub(crate) fn accept(stream: S, max_message: usize) -> Result<Self, SocketError> {
        use httparse::Request;

        let mut socket = Self::new(stream, SocketEnd::Server, max_message);
        let (len, accept) = loop {
            let mut headers = [EMPTY_HEADER; HEADERS];
            let mut request = Request::new(&mut headers);
            match request.parse(&socket.input[..socket.filled]) {
                Ok(Status::Complete(len)) => {
                    if !(request.method == Some("GET") && request.version == Some(1)) {
                        return Err(SocketError::NoHttp);
                    }
                    let key = Self::values(request.headers, "sec-websocket-key")
                        .next()
                        .and_then(|key| str::from_utf8(key).ok())
                        .ok_or(SocketError::NoKey)?;
                    break (len, Self::accept_key(key));
                }
                Ok(Status::Partial) => socket.read_handshake()?,
                Err(_) => return Err(SocketError::NoHttp),
            }
        };
        let answer = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Accept: {accept}\r\n\r\n"
        );
        socket.taken = len;
        socket.stream.write_all(answer.as_bytes())?;
        socket.stream.flush()?;
        Ok(socket)
    }
}

#[cfg(test)]
mod tests;
