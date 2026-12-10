use std::net::SocketAddrV4;
use std::sync::Arc;

use crate::driven_net::DrivenNet;

/// The gateway of a driven net: it answers each request with the datagrams its `answer` gives,
/// none for silence, within the send that asks it, and the net keeps each request.
#[derive(Debug)]
pub(crate) struct FakeGateway {
    net: Arc<DrivenNet>,
}

impl FakeGateway {
    pub(crate) fn start(
        net: &Arc<DrivenNet>,
        answer: impl FnMut(&[u8]) -> Vec<Vec<u8>> + Send + 'static,
    ) -> Self {
        net.serve_datagrams(DrivenNet::GATEWAY.into(), answer);
        Self {
            net: Arc::clone(net),
        }
    }

    /// PCP's announcement that the gateway started `epoch` seconds ago (RFC 6887 §14.1.1): the
    /// header alone, version 2, the reply bit and opcode 0.
    pub(crate) fn pcp_announcement(epoch: u32) -> Vec<u8> {
        let mut announcement = vec![2, 0x80, 0, 0, 0, 0, 0, 0];
        announcement.extend(epoch.to_be_bytes());
        announcement.extend([0; 12]);
        announcement
    }

    /// A PCP reply to `request`: its nonce, protocol and internal port, with `result`, a lifetime
    /// of the request's, and `external` as granted.
    pub(crate) fn pcp_reply(request: &[u8], result: u8, external: SocketAddrV4) -> Vec<u8> {
        let mut reply = request.to_vec();
        reply[1] = 0x81;
        reply[2] = 0;
        reply[3] = result;
        reply[8..24].fill(0);
        reply[8..12].copy_from_slice(&1000_u32.to_be_bytes());
        reply[42..44].copy_from_slice(&external.port().to_be_bytes());
        reply[44..60].copy_from_slice(&external.ip().to_ipv6_mapped().octets());
        reply
    }

    /// The requests it was sent, in order.
    pub(crate) fn requests(&self) -> Vec<Vec<u8>> {
        self.net.datagrams_to(DrivenNet::GATEWAY.into())
    }
}
