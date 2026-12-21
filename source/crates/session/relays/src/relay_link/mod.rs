use std::io::{self, ErrorKind};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use campfire_codec::Json;
use campfire_common::ErrorReport;
use campfire_protocol::{Entropy, RelayUrl};
use rustls::crypto::aws_lc_rs;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use tracing::debug;

use crate::error::{LinkError, SocketError};
use crate::relay_command::RelayCommand;
use crate::relay_link::relay_stream::RelayStream;
use crate::relay_message::{MaybeRelayMessage, RelayMessage};
use crate::web_socket::WebSocket;

pub(crate) mod relay_stream;

/// A WebSocket to one relay, which sends NIP-01's messages and reads the relay's, each read
/// waiting at most as long as its caller asks (02-engine-core.md, The relays' link is our WebSocket
/// over rustls).
#[derive(Debug)]
pub(crate) struct RelayLink {
    socket: WebSocket<RelayStream>,
}

impl RelayLink {
    /// The most bytes of a message either end takes: many times a listing's, far below what a
    /// relay's bound on an event is.
    pub(crate) const MAX_MESSAGE: usize = 256 << 10;

    /// Opens a link to `url`'s relay, each step waiting at most `wait`: its host's addresses in
    /// turn, TLS for `wss`, checked against the roots of `webpki-roots`, then the WebSocket, whose
    /// key and masks it draws from `entropy`.
    pub(crate) fn open(
        url: &RelayUrl,
        wait: Duration,
        entropy: Entropy,
    ) -> Result<Self, LinkError> {
        let addresses = (url.host(), url.port())
            .to_socket_addrs()
            .map_err(LinkError::Resolve)?;
        let mut last = io::Error::new(ErrorKind::NotFound, "the host names no address");
        let mut connected = None;
        for address in addresses {
            match TcpStream::connect_timeout(&address, wait) {
                Ok(tcp) => {
                    connected = Some(tcp);
                    break;
                }
                Err(error) => last = error,
            }
        }
        let tcp = connected.ok_or(LinkError::Connect(last))?;
        let timeouts = [
            tcp.set_read_timeout(Some(wait)),
            tcp.set_write_timeout(Some(wait)),
        ];
        for timeout in timeouts {
            timeout.map_err(LinkError::Connect)?;
        }
        tcp.set_nodelay(true).map_err(LinkError::Connect)?;
        let stream = if url.secure() {
            let name =
                ServerName::try_from(url.host().to_owned()).map_err(|_| LinkError::TlsName)?;
            let tls = ClientConnection::new(Self::tls_config(), name)
                .expect("a client's TLS starts with the roots and a name");
            RelayStream::Tls(Box::new(StreamOwned::new(tls, tcp)))
        } else {
            RelayStream::Plain(tcp)
        };
        let socket = WebSocket::open(stream, url, Self::MAX_MESSAGE, entropy)
            .map_err(LinkError::Handshake)?;
        Ok(Self { socket })
    }

    /// Sends `message`.
    pub(crate) fn send(&mut self, message: RelayCommand<'_>) -> Result<(), LinkError> {
        let text = Json::write(&message);
        self.socket.send_text(&text).map_err(LinkError::Socket)
    }

    /// The relay's next message, waiting at most `wait`: none when none came, or when one came of
    /// a type the link does not read or that does not read as its type says, which it skips.
    pub(crate) fn receive(&mut self, wait: Duration) -> Result<Option<RelayMessage>, LinkError> {
        assert!(
            !wait.is_zero(),
            "a read waits some time, as a socket's timeout is never 0"
        );
        (self.socket.stream().wait_reads(wait))
            .map_err(|error| LinkError::Socket(SocketError::Io(error)))?;
        let Some(text) = self.socket.next_text().map_err(LinkError::Socket)? else {
            return Ok(None);
        };
        match Json::parse::<MaybeRelayMessage>(text) {
            Ok(MaybeRelayMessage(message)) => Ok(message),
            Err(failure) => {
                let report = ErrorReport::of(&failure);
                debug!(error = %report, "a relay's message does not read; skipped");
                Ok(None)
            }
        }
    }

    /// TLS for a relay: the provider's safe versions and suites, the roots of `webpki-roots`, and
    /// HTTP/1.1, the WebSocket's protocol.
    fn tls_config() -> Arc<ClientConfig> {
        let mut config =
            ClientConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
                .with_safe_default_protocol_versions()
                .expect("the provider holds the safe versions")
                .with_root_certificates(RootCertStore::from_iter(
                    webpki_roots::TLS_SERVER_ROOTS.iter().cloned(),
                ))
                .with_no_client_auth();
        config.alpn_protocols = vec![b"http/1.1".to_vec()];
        Arc::new(config)
    }
}
