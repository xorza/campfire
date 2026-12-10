use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::sync::mpsc::{self, Receiver};

use campfire_threads::{ThreadName, Worker};

use super::*;

/// A router on loopback that answers one request: it writes its reply in parts, then closes the
/// connection or holds it until the client closes it, and gives the request it read.
struct OneReply {
    url: RouterUrl,
    request: Receiver<Vec<u8>>,
    _worker: Worker,
}

impl OneReply {
    fn serve(parts: Vec<Vec<u8>>, close: bool) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let (sent, request) = mpsc::channel();
        let worker = Worker::start(ThreadName::fixture("one-reply"), move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut read = Vec::new();
            let mut buffer = [0; 4096];
            loop {
                let text = String::from_utf8_lossy(&read);
                if let Some((head, body)) = text.split_once("\r\n\r\n") {
                    let length = head
                        .lines()
                        .find_map(|line| line.strip_prefix("Content-Length: "))
                        .map_or(0, |length| length.parse::<usize>().unwrap());
                    if body.len() >= length {
                        break;
                    }
                }
                let got = stream.read(&mut buffer).unwrap();
                read.extend_from_slice(&buffer[..got]);
            }
            sent.send(read).unwrap();
            for part in parts {
                if stream.write_all(&part).is_err() {
                    return;
                }
            }
            if !close {
                // Held until the client closes it, as a router that keeps a connection open.
                while stream.read(&mut buffer).is_ok_and(|got| got > 0) {}
            }
        });
        Self {
            url: RouterUrl::parse(&format!("http://127.0.0.1:{port}/igd/desc.xml?v=1")).unwrap(),
            request,
            _worker: worker,
        }
    }

    fn get(&self, timeout: Duration) -> Result<HttpReply, HttpError> {
        RouterHttp {
            io: &MapIo::Os,
            url: &self.url,
            post: None,
            timeout,
        }
        .send()
    }
}

const TIMEOUT: Duration = Duration::from_secs(5);

/// Whether an error is the one a case expects.
type IsError = fn(&HttpError) -> bool;

#[test]
fn a_get_names_its_path_and_host_and_reads_a_body_of_a_length() {
    let reply = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nServer: x\r\n\r\nhello".to_vec();
    // Written a byte at a time, and the connection held open past the body's length.
    let router = OneReply::serve(reply.iter().map(|&byte| vec![byte]).collect(), false);
    let got = router.get(TIMEOUT).unwrap();
    assert_eq!(
        got,
        HttpReply {
            status: 200,
            body: b"hello".to_vec()
        }
    );
    let request = String::from_utf8(router.request.recv().unwrap()).unwrap();
    let port = router.url.address().port();
    let expected = format!(
        "GET /igd/desc.xml?v=1 HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    );
    assert_eq!(request, expected);
    // Port 80 leaves the host its address alone.
    let url = RouterUrl::parse("http://192.168.0.1/ctl").unwrap();
    let request = RouterHttp {
        io: &MapIo::Os,
        url: &url,
        post: None,
        timeout: TIMEOUT,
    }
    .request();
    let expected = "GET /ctl HTTP/1.1\r\nHost: 192.168.0.1\r\nConnection: close\r\n\r\n";
    assert_eq!(request, expected.as_bytes());
}

#[test]
fn a_post_sends_its_envelope_and_reads_chunks_or_a_body_to_the_end() {
    // A SOAP fault's status, its body in chunks, one of an extension, then a trailer.
    let reply = b"HTTP/1.1 500 Internal Server Error\r\nTransfer-Encoding: chunked\r\n\r\n\
                  5;x=1\r\nfault\r\n3\r\n!!!\r\n0\r\nX-Trailer: 1\r\n\r\n"
        .to_vec();
    let router = OneReply::serve(vec![reply], false);
    let got = RouterHttp {
        io: &MapIo::Os,
        url: &router.url,
        post: Some(SoapPost {
            action: "\"urn:x#Add\"",
            envelope: b"<e/>",
        }),
        timeout: TIMEOUT,
    }
    .send()
    .unwrap();
    assert_eq!(
        got,
        HttpReply {
            status: 500,
            body: b"fault!!!".to_vec()
        }
    );
    let request = String::from_utf8(router.request.recv().unwrap()).unwrap();
    let port = router.url.address().port();
    let expected = format!(
        "POST /igd/desc.xml?v=1 HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: text/xml; \
         charset=\"utf-8\"\r\nSOAPAction: \"urn:x#Add\"\r\nContent-Length: 4\r\nConnection: \
         close\r\n\r\n<e/>"
    );
    assert_eq!(request, expected);
    // An interim reply goes before the reply it precedes.
    let interim = b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok";
    let router = OneReply::serve(vec![interim.to_vec()], false);
    let got = router.get(TIMEOUT).unwrap();
    assert_eq!((got.status, got.body), (200, b"ok".to_vec()));
    // A body of no length nor chunks ends with the connection.
    let router = OneReply::serve(vec![b"HTTP/1.0 200 OK\r\n\r\nto the end".to_vec()], true);
    assert_eq!(router.get(TIMEOUT).unwrap().body, b"to the end");
    // A document of no success is an error, a redirect among them, which it does not follow.
    let moved = b"HTTP/1.1 302 Found\r\nLocation: http://10.0.0.1/\r\nContent-Length: 0\r\n\r\n";
    let router = OneReply::serve(vec![moved.to_vec()], false);
    let fetched = RouterHttp {
        io: &MapIo::Os,
        url: &router.url,
        post: None,
        timeout: TIMEOUT,
    }
    .fetch();
    assert!(
        matches!(fetched, Err(HttpError::Status(302))),
        "{fetched:?}"
    );
}

#[test]
fn a_reply_past_its_bounds_or_out_of_its_format_is_refused() {
    let large = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
        MAX_BODY + 1
    );
    let chunk = format!(
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n",
        MAX_BODY + 1
    );
    let long_head = format!("HTTP/1.1 200 OK\r\nX: {}", "a".repeat(MAX_HEAD));
    let to_end = [
        b"HTTP/1.1 200 OK\r\n\r\n".to_vec(),
        vec![b'a'; MAX_BODY + 1],
    ]
    .concat();
    // A chunk's size past any count of bytes, which a sum with the body would overflow.
    let endless = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nffffffffffffffff\r\n";
    let cases: [(Vec<u8>, bool, IsError); 10] = [
        (endless.to_vec(), false, |error| {
            matches!(error, HttpError::TooLarge)
        }),
        (large.into_bytes(), false, |error| {
            matches!(error, HttpError::TooLarge)
        }),
        (chunk.into_bytes(), false, |error| {
            matches!(error, HttpError::TooLarge)
        }),
        (long_head.into_bytes(), false, |error| {
            matches!(error, HttpError::TooLarge)
        }),
        (to_end, true, |error| matches!(error, HttpError::TooLarge)),
        (b"SSH-2.0\r\n\r\n".to_vec(), true, |error| {
            matches!(error, HttpError::Malformed)
        }),
        (
            b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nshort".to_vec(),
            true,
            |error| matches!(error, HttpError::Malformed),
        ),
        (
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\n".to_vec(),
            false,
            |error| matches!(error, HttpError::Malformed),
        ),
        (
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nabc\r\n".to_vec(),
            false,
            |error| matches!(error, HttpError::Malformed),
        ),
        (
            b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\nab".to_vec(),
            false,
            |error| matches!(error, HttpError::Malformed),
        ),
    ];
    for (reply, close, is) in cases {
        let router = OneReply::serve(vec![reply], close);
        let error = router.get(TIMEOUT).unwrap_err();
        assert!(is(&error), "{error:?}");
    }
    // A router that never replies is a timeout at the deadline.
    let silent = OneReply::serve(Vec::new(), false);
    let error = silent.get(Duration::from_millis(50)).unwrap_err();
    assert!(matches!(error, HttpError::Timeout), "{error:?}");
}
