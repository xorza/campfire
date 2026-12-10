use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use httparse::{EMPTY_HEADER, Response, Status};

use crate::error::HttpError;
use crate::router_url::RouterUrl;

/// One HTTP/1.1 request to a UPnP router and its reply, as `igd-next`'s client made it: on a
/// connection of its own, which it closes, as a router may close one between two requests and a
/// SOAP action is not sent again; to the router's own address, through no proxy, as a router is on
/// the host's network, which a proxy outside it does not reach; and following no redirect, so each
/// URL is at the address the router was found at (11-net-stack/port-map.md, UPnP-IGD is the map's
/// own SOAP over plain HTTP). The router's reply is untrusted: it reads within `deadline` and
/// `MAX_HEAD` and `MAX_BODY` bytes, of a length, of chunks, or to the connection's end.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RouterHttp<'a> {
    pub(crate) url: &'a RouterUrl,
    /// A SOAP action's envelope and its `SOAPAction` header, which make it a `POST`; none for a
    /// `GET`.
    pub(crate) post: Option<SoapPost<'a>>,
    pub(crate) timeout: Duration,
}

/// The body and the `SOAPAction` of a `POST`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SoapPost<'a> {
    pub(crate) action: &'a str,
    pub(crate) envelope: &'a [u8],
}

/// A router's reply: its status and its body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HttpReply {
    pub(crate) status: u16,
    pub(crate) body: Vec<u8>,
}

/// The most bytes of a reply's status line and headers.
const MAX_HEAD: usize = 16 << 10;

/// The most bytes of a reply's body, as `igd-next` bounded a router's document.
pub(crate) const MAX_BODY: usize = 1 << 20;

/// The most headers of a reply.
const MAX_HEADERS: usize = 64;

/// A reply's head, read whole: its length, its status, and how its body ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Head {
    len: usize,
    status: u16,
    framing: Framing,
}

/// How a reply's body ends: after a length, at its last chunk, or at the connection's end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Framing {
    Length(usize),
    Chunked,
    Close,
}

/// How much of a body a reply holds so far.
#[derive(Debug, PartialEq, Eq)]
enum Body {
    Whole(Vec<u8>),
    Partial,
}

impl RouterHttp<'_> {
    /// The reply of any status, read whole.
    pub(crate) fn send(self) -> Result<HttpReply, HttpError> {
        let deadline = Instant::now() + self.timeout;
        let remaining = || {
            deadline
                .checked_duration_since(Instant::now())
                .filter(|left| !left.is_zero())
                .ok_or(HttpError::Timeout)
        };
        let address = SocketAddr::V4(self.url.address());
        let mut stream = TcpStream::connect_timeout(&address, remaining()?).map_err(Self::io)?;
        stream
            .set_write_timeout(Some(remaining()?))
            .map_err(Self::io)?;
        stream.write_all(&self.request()).map_err(Self::io)?;
        let mut raw = Vec::new();
        let mut buffer = [0; 8 << 10];
        let mut head: Option<Head> = None;
        loop {
            if let Some(Head {
                len,
                status,
                framing,
            }) = head
            {
                if let Body::Whole(body) = Self::body(&raw[len..], framing, false)? {
                    return Ok(HttpReply { status, body });
                }
            } else {
                match Self::head(&raw)? {
                    // An interim reply, as a `100 Continue`, comes before the reply, which follows
                    // it on the connection (RFC 9110 §15.2).
                    Some(interim) if (100..200).contains(&interim.status) => {
                        raw.drain(..interim.len);
                        continue;
                    }
                    Some(whole) => {
                        head = Some(whole);
                        continue;
                    }
                    None => {}
                }
            }
            stream
                .set_read_timeout(Some(remaining()?))
                .map_err(Self::io)?;
            let read = stream.read(&mut buffer).map_err(Self::io)?;
            if read == 0 {
                let head = head.ok_or(HttpError::Malformed)?;
                return match Self::body(&raw[head.len..], head.framing, true)? {
                    Body::Whole(body) => Ok(HttpReply {
                        status: head.status,
                        body,
                    }),
                    Body::Partial => Err(HttpError::Malformed),
                };
            }
            raw.extend_from_slice(&buffer[..read]);
            if raw.len() > MAX_HEAD + MAX_BODY * 2 {
                return Err(HttpError::TooLarge);
            }
        }
    }

    /// The reply of a status of success, read whole.
    pub(crate) fn fetch(self) -> Result<Vec<u8>, HttpError> {
        let reply = self.send()?;
        if !(200..300).contains(&reply.status) {
            return Err(HttpError::Status(reply.status));
        }
        Ok(reply.body)
    }

    /// The request's bytes: its line, the router's address as its host, the port left out at
    /// 80, and its close of the connection; for a `POST`, its envelope.
    fn request(&self) -> Vec<u8> {
        let address = self.url.address();
        let host = if address.port() == 80 {
            address.ip().to_string()
        } else {
            address.to_string()
        };
        let path = self.url.path();
        let mut request = match self.post {
            None => format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n"),
            Some(SoapPost { action, envelope }) => format!(
                "POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: text/xml; \
                 charset=\"utf-8\"\r\nSOAPAction: {action}\r\nContent-Length: {}\r\n",
                envelope.len()
            ),
        };
        request.push_str("Connection: close\r\n\r\n");
        let mut bytes = request.into_bytes();
        if let Some(post) = self.post {
            bytes.extend_from_slice(post.envelope);
        }
        bytes
    }

    /// The reply's head in `raw`, its length, its status and how its body ends, once it is
    /// whole; none before.
    fn head(raw: &[u8]) -> Result<Option<Head>, HttpError> {
        let mut headers = [EMPTY_HEADER; MAX_HEADERS];
        let mut response = Response::new(&mut headers);
        let len = match response.parse(raw) {
            Ok(Status::Complete(len)) => len,
            Ok(Status::Partial) if raw.len() > MAX_HEAD => return Err(HttpError::TooLarge),
            Ok(Status::Partial) => return Ok(None),
            Err(_) => return Err(HttpError::Malformed),
        };
        let status = response.code.ok_or(HttpError::Malformed)?;
        let header = |name: &str| {
            (response.headers.iter())
                .filter(|header| header.name.eq_ignore_ascii_case(name))
                .map(|header| str::from_utf8(header.value).map(str::trim))
                .collect::<Result<Vec<&str>, _>>()
                .map_err(|_| HttpError::Malformed)
        };
        let encoding = header("Transfer-Encoding")?;
        let length = header("Content-Length")?;
        let framing = match (encoding.as_slice(), length.as_slice()) {
            ([], []) => Framing::Close,
            ([], [length]) => Framing::Length(length.parse().map_err(|_| HttpError::Malformed)?),
            ([encoding], _) if encoding.eq_ignore_ascii_case("chunked") => Framing::Chunked,
            _ => return Err(HttpError::Malformed),
        };
        if let Framing::Length(length) = framing
            && length > MAX_BODY
        {
            return Err(HttpError::TooLarge);
        }
        Ok(Some(Head {
            len,
            status,
            framing,
        }))
    }

    /// The body of `raw`, all of the reply after its head, as `framing` ends it; `ended` once
    /// the router closed the connection.
    fn body(raw: &[u8], framing: Framing, ended: bool) -> Result<Body, HttpError> {
        match framing {
            Framing::Length(length) if raw.len() >= length => {
                Ok(Body::Whole(raw[..length].to_vec()))
            }
            Framing::Length(_) => Ok(Body::Partial),
            Framing::Close if raw.len() > MAX_BODY => Err(HttpError::TooLarge),
            Framing::Close if ended => Ok(Body::Whole(raw.to_vec())),
            Framing::Close => Ok(Body::Partial),
            Framing::Chunked => Self::chunks(raw),
        }
    }

    /// The body of the chunks `raw` holds, once its last chunk and its trailers came.
    fn chunks(raw: &[u8]) -> Result<Body, HttpError> {
        let mut body = Vec::new();
        let mut rest = raw;
        loop {
            let Some(line_end) = rest.windows(2).position(|pair| pair == b"\r\n") else {
                return Ok(Body::Partial);
            };
            let line = str::from_utf8(&rest[..line_end]).map_err(|_| HttpError::Malformed)?;
            // A chunk's extensions follow its size, after a `;`.
            let size = line.split(';').next().unwrap_or_default().trim();
            let size = usize::from_str_radix(size, 16).map_err(|_| HttpError::Malformed)?;
            rest = &rest[line_end + 2..];
            if size == 0 {
                // The trailers, each a line, end at an empty one.
                loop {
                    let Some(end) = rest.windows(2).position(|pair| pair == b"\r\n") else {
                        return Ok(Body::Partial);
                    };
                    if end == 0 {
                        return Ok(Body::Whole(body));
                    }
                    rest = &rest[end + 2..];
                }
            }
            if size > MAX_BODY - body.len() {
                return Err(HttpError::TooLarge);
            }
            let Some(chunk) = rest.get(..size + 2) else {
                return Ok(Body::Partial);
            };
            if &chunk[size..] != b"\r\n" {
                return Err(HttpError::Malformed);
            }
            body.extend_from_slice(&chunk[..size]);
            rest = &rest[size + 2..];
        }
    }

    /// The error of the connection's `error`: its deadline's when the read or the write timed
    /// out.
    fn io(error: io::Error) -> HttpError {
        match error.kind() {
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => HttpError::Timeout,
            _ => HttpError::Io(error),
        }
    }
}

#[cfg(test)]
mod tests;
