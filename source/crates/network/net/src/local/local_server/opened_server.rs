use std::path::Path;
use std::sync::Arc;

use campfire_host::{KeyFile, Os, Publisher, ServerDir, ServerSetup, SessionDir, SessionTimes};
use campfire_net_core::TlsKey;
use campfire_package::ModePackages;

use crate::local::local_server::error::LocalServerError;
use crate::udp_links::UdpLinks;

/// What a server on a thread of a client starts from: its data directory, open and held locked,
/// its server with the directory's key, read or made, and a session an earlier start left ended
/// aborted, its log published, so each start opens a new one.
#[derive(Debug)]
pub(crate) struct OpenedServer {
    pub(crate) dir: ServerDir,
    pub(crate) server: ServerSetup,
}

impl OpenedServer {
    /// The server of the data directory `data`, of the mode `packages` holds, on `os`; an error
    /// when the directory does not open, its key does not read or write, or a session an earlier
    /// start left does not end.
    pub(crate) fn open(
        data: &Path,
        packages: &ModePackages,
        os: Os,
    ) -> Result<Self, LocalServerError> {
        let dir = ServerDir::open(data).map_err(LocalServerError::Data)?;
        let signer = KeyFile::read_or_create(&dir.layout().key_file(), os.entropy)
            .map_err(LocalServerError::Key)?;
        let signer = Arc::new(signer);
        let publisher = Publisher {
            data: &dir,
            packages,
            signer: &signer,
        };
        if let Some(session) = SessionDir::waiting(&dir).map_err(LocalServerError::Waiting)? {
            session.abort(publisher).map_err(LocalServerError::Abort)?;
        }
        let server = ServerSetup {
            signer,
            times: SessionTimes::DEFAULT,
            os,
        };
        Ok(Self { dir, server })
    }

    /// The TLS key of the server's links, which its clients pin.
    pub(crate) fn tls_key(&self) -> TlsKey {
        UdpLinks::server(&self.server.signer)
            .tls_key()
            .expect("a raw key's identity")
    }
}
