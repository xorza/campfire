use std::net::Ipv6Addr;
use std::num::NonZeroU32;
use std::time::Duration;

use super::*;

/// The `nth` connection ID of a test.
fn id(nth: u64) -> ConnectionId {
    ConnectionId::from_random(nth.to_be_bytes())
}

/// The connections a test holds of each address, which it sets before an admit.
#[derive(Debug, Default)]
struct Live {
    held: BTreeMap<IpAddr, Vec<ConnectionId>>,
    next: u64,
}

impl Live {
    /// Holds or releases connections of `ip` in `admission` until it holds `count`.
    fn set(&mut self, admission: &mut Admission, ip: IpAddr, count: usize) {
        let held = self.held.entry(ip).or_default();
        while held.len() > count {
            admission.release(held.pop().unwrap());
        }
        while held.len() < count {
            self.next += 1;
            held.push(id(self.next));
            admission.hold(id(self.next), ip);
        }
    }
}

#[test]
fn an_address_takes_its_handshakes_each_back_after_its_share_of_the_refill() {
    // Two for each address over 60 s: each handshake comes back 30 s after the bucket was full
    // again.
    let setup = AdmissionSetup::new(
        NonZeroU32::new(2).unwrap(),
        NonZeroU32::MAX,
        Duration::from_secs(60),
    );
    let start = Instant::ZERO;
    let mut admission = Admission::new(setup);
    let ip = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7));
    let at = |seconds: u64, nanos: u32| start + Duration::new(seconds, nanos);
    let mut admit = |now: Instant| admission.admit(ip, now);
    // Two at once, the bucket full; a third is refused.
    assert!(admit(start) && admit(start));
    assert!(!admit(start));
    // Full again at 60 s, one back at 30 s, and not a nanosecond before.
    assert!(!admit(at(29, 999_999_999)));
    assert!(admit(at(30, 0)));
    assert!(!admit(at(30, 0)));
    // At 60 s the bucket holds the one of 30 s's back, then another at 90 s.
    assert!(admit(at(60, 0)));
    assert!(!admit(at(60, 0)));
    assert!(admit(at(150, 0)) && admit(at(150, 0)) && !admit(at(150, 0)));
}

#[test]
fn the_live_connections_of_an_address_refuse_a_handshake_and_each_address_counts_alone() {
    let setup = AdmissionSetup::new(
        NonZeroU32::new(3).unwrap(),
        NonZeroU32::MAX,
        Duration::from_secs(60),
    );
    let now = Instant::ZERO;
    let mut admission = Admission::new(setup);
    let mut live = Live::default();
    let ip = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7));
    // Three live connections of three allowed refuse a fourth, with handshakes in the bucket;
    // two let it in.
    live.set(&mut admission, ip, 3);
    assert!(!admission.admit(ip, now));
    live.set(&mut admission, ip, 2);
    assert!(admission.admit(ip, now));
    // Its bucket spent, another address takes its own three.
    live.set(&mut admission, ip, 0);
    for _ in 0..2 {
        assert!(admission.admit(ip, now));
    }
    assert!(!admission.admit(ip, now));
    let other = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 8));
    for _ in 0..3 {
        assert!(admission.admit(other, now));
    }
    assert!(!admission.admit(other, now));
    // A loopback address is never limited, by its live connections or its handshakes.
    for loopback in [
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(Ipv6Addr::LOCALHOST),
    ] {
        live.set(&mut admission, loopback, 100);
        assert!(admission.admit(loopback, now));
    }
}

/// A server that holds as many connections as it lets in all admits none, a loopback address's
/// among them, with every bucket full; a release lets one in again, and a release of an ID no
/// holder has changes nothing.
#[test]
fn a_server_that_holds_its_most_admits_none_until_one_goes() {
    let setup = AdmissionSetup::new(
        NonZeroU32::new(8).unwrap(),
        NonZeroU32::new(2).unwrap(),
        Duration::from_secs(60),
    );
    let now = Instant::ZERO;
    let mut admission = Admission::new(setup);
    let ip = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7));
    let loopback = IpAddr::V4(Ipv4Addr::LOCALHOST);
    admission.hold(id(1), ip);
    assert!(admission.admit(ip, now) && admission.admit(loopback, now));
    admission.hold(id(2), loopback);
    assert!(admission.holds(id(1)) && admission.holds(id(2)) && !admission.holds(id(3)));
    assert!(!admission.admit(ip, now) && !admission.admit(loopback, now));
    admission.release(id(3));
    assert!(!admission.admit(ip, now));
    admission.release(id(2));
    assert!(!admission.holds(id(2)));
    assert!(admission.admit(ip, now) && admission.admit(loopback, now));
}

/// An IPv6 /48 holds `PER_SITE` times an address's handshakes: with one each, 16 of its /64s take
/// one each and a 17th is refused, while a /64 of another /48 takes its own.
#[test]
fn an_ipv6_site_holds_sixteen_addresses_worth_of_handshakes() {
    let setup = AdmissionSetup::new(NonZeroU32::MIN, NonZeroU32::MAX, Duration::from_secs(60));
    let now = Instant::ZERO;
    let mut admission = Admission::new(setup);
    let host =
        |site: u16, net: u16| IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, site, net, 0, 0, 0, 1));
    for net in 0..u16::try_from(PER_SITE).unwrap() {
        assert!(admission.admit(host(1, net), now), "{net}");
    }
    assert!(!admission.admit(host(1, 99), now));
    assert!(admission.admit(host(2, 0), now));
}

#[test]
fn an_ipv6_address_counts_by_its_64_and_a_mapped_ipv4_one_as_its_ipv4() {
    let v6 = |text: &str| AddressKey::of(text.parse().unwrap());
    assert_eq!(v6("2001:db8:1:2::1"), v6("2001:db8:1:2:ffff::9"));
    assert_ne!(v6("2001:db8:1:2::1"), v6("2001:db8:1:3::1"));
    assert_eq!(
        v6("::ffff:203.0.113.7"),
        Some(AddressKey::V4(Ipv4Addr::new(203, 0, 113, 7)))
    );
    assert_eq!(v6("::ffff:127.0.0.1"), None);
    assert_eq!(v6("::1"), None);
    assert_eq!(v6("127.8.0.1"), None);
}

/// The admission as a walk of every bucket, one each address, finds it: the cross-check of the
/// tree and its queue of times.
#[derive(Debug)]
struct EveryBucket {
    setup: AdmissionSetup,
    start: Instant,
    buckets: Vec<(AddressKey, u128)>,
}

impl EveryBucket {
    fn admit(&mut self, ip: IpAddr, now: Instant, live: usize) -> bool {
        let Some(key) = AddressKey::of(ip) else {
            return true;
        };
        let per_address = self.setup.per_address().get();
        let share = self.setup.refill().as_nanos();
        let now = now.saturating_duration_since(self.start).as_nanos() * u128::from(per_address);
        self.buckets.retain(|&(_, full_at)| full_at > now);
        let at = self.buckets.iter().position(|&(held, _)| held == key);
        let full_at = at.map_or(now, |at| self.buckets[at].1);
        if full_at - now > share * u128::from(per_address - 1)
            || live >= usize::try_from(per_address).unwrap()
        {
            return false;
        }
        match at {
            Some(at) => self.buckets[at].1 = full_at + share,
            None => self.buckets.push((key, full_at + share)),
        }
        true
    }
}

#[test]
fn a_handshake_is_admitted_as_a_walk_of_every_bucket_admits_it() {
    // Three for each address over 3 s, 20,000 handshakes from 40 addresses, a loopback one among
    // them, at steps of 0 to 99 ms, each with 0 to 3 live connections: each answer the walk's.
    let setup = AdmissionSetup::new(
        NonZeroU32::new(3).unwrap(),
        NonZeroU32::MAX,
        Duration::from_secs(3),
    );
    let start = Instant::ZERO;
    let mut admission = Admission::new(setup);
    let mut live = Live::default();
    let mut every = EveryBucket {
        setup,
        start,
        buckets: Vec::new(),
    };
    let mut word: u64 = 0x5EED;
    let mut draw = |below: u64| {
        word = word
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (word >> 33) % below
    };
    let (mut now, mut admitted, mut refused) = (start, 0, 0);
    for _ in 0..20_000 {
        now += Duration::from_millis(draw(100));
        let nth = u8::try_from(draw(40)).unwrap();
        let ip = if nth == 0 {
            IpAddr::V4(Ipv4Addr::LOCALHOST)
        } else {
            IpAddr::V4(Ipv4Addr::new(203, 0, 113, nth))
        };
        let count = usize::try_from(draw(4)).unwrap();
        live.set(&mut admission, ip, count);
        let expected = every.admit(ip, now, count);
        assert_eq!(admission.admit(ip, now), expected);
        if expected {
            admitted += 1;
        } else {
            refused += 1;
        }
    }
    // Both answers came often.
    assert!(admitted > 2_000 && refused > 2_000, "{admitted} {refused}");
}
