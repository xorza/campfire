use super::*;

#[test]
fn an_announcement_reads_by_its_protocol_and_no_other_datagram_is_one() {
    // PCP: version 2, the reply bit and opcode 0, result 0, a lifetime of 0, an epoch of
    // 1,000 s (0x03e8), 12 reserved bytes.
    let mut pcp = vec![2, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0x03, 0xe8];
    pcp.extend([0; 12]);
    // NAT-PMP: version 0, opcode 128, result 0, an epoch of 5 s, 203.0.113.7.
    let nat_pmp = [0, 128, 0, 0, 0, 0, 0, 5, 203, 0, 113, 7];
    assert_eq!(
        GatewayAnnouncement::parse(&pcp),
        Some(GatewayAnnouncement::Pcp { epoch: 1000 })
    );
    assert_eq!(
        GatewayAnnouncement::parse(&nat_pmp),
        Some(GatewayAnnouncement::NatPmp {
            epoch: 5,
            address: Ipv4Addr::new(203, 0, 113, 7),
        })
    );
    let edit = |bytes: &[u8], at: usize, value: u8| {
        let mut bytes = bytes.to_vec();
        bytes[at] = value;
        bytes
    };
    for datagram in [
        vec![],
        pcp[..23].to_vec(),
        // A request, the reply bit clear; a MAP reply; a result that is no success.
        edit(&pcp, 1, 0),
        edit(&pcp, 1, 0x81),
        edit(&pcp, 3, 7),
        edit(&pcp, 0, 1),
        nat_pmp[..11].to_vec(),
        // A mapping's reply; a gateway with no address outside, NAT-PMP's Network Failure.
        edit(&nat_pmp, 1, 129),
        edit(&nat_pmp, 3, 3),
    ] {
        assert_eq!(GatewayAnnouncement::parse(&datagram), None, "{datagram:?}");
    }
}
