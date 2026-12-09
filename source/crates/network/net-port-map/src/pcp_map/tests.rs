use super::*;

const NONCE: MapNonce = MapNonce([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);

/// A granting reply as RFC 6887 §7.2 and §11.1 lay it out, by hand: version 2, the reply bit and
/// opcode 1, result 0, a lifetime of 3,600 s (0x0e10), an epoch of 1,000 s (0x03e8), 12 reserved
/// bytes, the nonce, UDP, 3 reserved bytes, internal port 4,433 (0x1151), external port 50,000
/// (0xc350), and 203.0.113.7 as IPv4-mapped IPv6.
fn granted() -> Vec<u8> {
    let mut bytes = vec![2, 0x81, 0, 0, 0, 0, 0x0e, 0x10, 0, 0, 0x03, 0xe8];
    bytes.extend([0; 12]);
    bytes.extend(NONCE.0);
    bytes.extend([17, 0, 0, 0, 0x11, 0x51, 0xc3, 0x50]);
    bytes.extend([0; 10]);
    bytes.extend([0xff, 0xff, 203, 0, 113, 7]);
    bytes
}

#[test]
fn a_map_request_lays_out_its_fields_as_rfc_6887_does() {
    let request = PcpMap {
        nonce: NONCE,
        client: Ipv4Addr::new(192, 168, 0, 5),
        internal_port: 4433,
        external: SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0),
        lifetime: Duration::from_secs(7200),
    };
    // Version 2, opcode 1 with the reply bit clear, 2 reserved bytes, 7,200 s (0x1c20), the
    // client as ::ffff:192.168.0.5; the nonce, UDP, 3 reserved bytes, 4,433 (0x1151), no
    // suggested port, and the IPv4 all-zeros address ::ffff:0.0.0.0.
    let mut expected = vec![2, 1, 0, 0, 0, 0, 0x1c, 0x20];
    expected.extend([0; 10]);
    expected.extend([0xff, 0xff, 192, 168, 0, 5]);
    expected.extend(NONCE.0);
    expected.extend([17, 0, 0, 0, 0x11, 0x51, 0, 0]);
    expected.extend([0; 10]);
    expected.extend([0xff, 0xff, 0, 0, 0, 0]);
    assert_eq!(request.encode().as_slice(), expected.as_slice());

    // A renewal suggests the assigned address; a deletion asks for a lifetime of 0.
    let renewal = PcpMap {
        external: SocketAddrV4::new(Ipv4Addr::new(203, 0, 113, 7), 50_000),
        lifetime: Duration::ZERO,
        ..request
    };
    let bytes = renewal.encode();
    assert_eq!(bytes[4..8], [0; 4]);
    assert_eq!(bytes[42..44], [0xc3, 0x50]);
    assert_eq!(bytes[54..60], [0xff, 0xff, 203, 0, 113, 7]);
}

#[test]
fn a_reply_grants_refuses_or_names_a_nat_pmp_gateway() {
    let reply = |lifetime, result| PcpMapReply {
        nonce: NONCE,
        internal_port: 4433,
        epoch: 1000,
        lifetime: Duration::from_secs(lifetime),
        result,
    };
    let granted_at = PcpResult::Granted {
        external: SocketAddrV4::new(Ipv4Addr::new(203, 0, 113, 7), 50_000),
    };
    assert_eq!(
        PcpReply::decode(&granted()),
        Ok(PcpReply::Map(reply(3600, granted_at)))
    );
    // A refusal names its request as a grant does: result 8, NO_RESOURCES, holding for 30 s. Its
    // address is the one the request suggested, here an IPv6 one, and is not read.
    let mut refused = granted();
    refused[3] = 8;
    refused[4..8].copy_from_slice(&30_u32.to_be_bytes());
    refused[44..60].copy_from_slice(&Ipv6Addr::LOCALHOST.octets());
    assert_eq!(
        PcpReply::decode(&refused),
        Ok(PcpReply::Map(reply(
            30,
            PcpResult::Refused(PcpRefusal::NoResources)
        )))
    );
    // NAT-PMP's answer to a version it does not speak: version 0, result 1, an epoch of 5 s,
    // under the opcode RFC 6886 §3.5 gives it, 0, or the one a gateway copies from the request.
    for opcode in [0, 128, 129] {
        assert_eq!(
            PcpReply::decode(&[0, opcode, 0, 1, 0, 0, 0, 5]),
            Ok(PcpReply::NatPmpOnly { epoch: 5 })
        );
    }
}

#[test]
fn a_reply_that_does_not_read_is_refused_by_its_flaw() {
    let edit = |at: usize, value: u8| {
        let mut bytes = granted();
        bytes[at] = value;
        bytes
    };
    let mut ipv6 = granted();
    ipv6[44..60].copy_from_slice(&Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1).octets());
    // A refusal of the header alone, which names no request.
    let mut header_alone = edit(3, 8);
    header_alone.truncate(24);
    for (bytes, error) in [
        (vec![], ReplyError::TooShort { len: 0, needed: 24 }),
        (vec![3], ReplyError::Version(3)),
        (
            granted()[..23].to_vec(),
            ReplyError::TooShort {
                len: 23,
                needed: 24,
            },
        ),
        (
            granted()[..59].to_vec(),
            ReplyError::TooShort {
                len: 59,
                needed: 60,
            },
        ),
        (
            header_alone,
            ReplyError::TooShort {
                len: 24,
                needed: 60,
            },
        ),
        // A request's opcode octet, the reply bit clear; an announcement, where a mapping's
        // reply is due.
        (edit(1, 1), ReplyError::Opcode(1)),
        (edit(1, 0x80), ReplyError::Opcode(0x80)),
        (edit(3, 14), ReplyError::Result(14)),
        (edit(36, 6), ReplyError::Protocol(6)),
        (ipv6, ReplyError::NotIpv4),
        // NAT-PMP's version with any other result answers no PCP request, and its header is 8
        // bytes.
        (vec![0, 128, 0, 0, 0, 0, 0, 5], ReplyError::Result(0)),
        (
            vec![0, 128, 0, 1, 0, 0, 0],
            ReplyError::TooShort { len: 7, needed: 8 },
        ),
    ] {
        assert_eq!(PcpReply::decode(&bytes), Err(error), "{bytes:?}");
    }
}
