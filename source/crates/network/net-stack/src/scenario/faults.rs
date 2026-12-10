use core::num::NonZeroU64;
use core::time::Duration;

use campfire_math::{Num, Rounding, SplitMix64};
use campfire_net_core::{Instant, LinkDirection};
use campfire_net_emulator::Probability;
use campfire_net_emulator::{LinkModel, Phase, RateLimit, StreamSeed};
use campfire_net_payload::DEFAULT_MTU;
use campfire_net_stepper::{AppId, ClientKind};

/// The faults of one scenario, of its links and of its apps' frames and clocks, each one on or
/// off, as a swarm seed picks them.
#[derive(Debug, Clone, Default)]
pub(crate) struct Faults {
    pub(crate) latency: Option<Latency>,
    pub(crate) loss: Option<GilbertLoss>,
    pub(crate) duplicate: Option<Probability>,
    pub(crate) reorder: Option<Probability>,
    pub(crate) rate: Option<RateLimit>,
    pub(crate) outage: Option<Outage>,
    /// The largest datagram each link carries, in bytes, from the run's start: a link's own,
    /// which no heal lifts.
    pub(crate) mtu: Option<usize>,
    /// How much faster than the stepper's the first client's clock runs while the faults hold,
    /// in parts per million, slower when negative.
    pub(crate) drift_ppm: Option<i32>,
    pub(crate) stall: Option<Stall>,
}

/// The Simple Gilbert model's mean loss and mean burst length.
#[derive(Debug, Clone, Copy)]
pub(crate) struct GilbertLoss {
    pub(crate) mean: Probability,
    pub(crate) burst: Num,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Latency {
    pub(crate) latency: Duration,
    pub(crate) jitter: Duration,
}

/// No packet passes `direction` (both when `None`) for `length` from `start` after the faults
/// begin.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Outage {
    pub(crate) start: Duration,
    pub(crate) length: Duration,
    pub(crate) direction: Option<LinkDirection>,
}

/// `app` runs no frame for `length` from `start` after the faults begin, while its clock and the
/// other apps go on.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stall {
    pub(crate) start: Duration,
    pub(crate) length: Duration,
    pub(crate) app: AppId,
}

/// The smallest MTU a plain link is given, IPv4's smallest reassembly size (RFC 791), and the
/// largest any link is, Ethernet's.
const MIN_MTU: u64 = 576;
const MAX_MTU: u64 = 1500;

impl Faults {
    /// Swarm testing (Groce et al., ISSTA 2012): each fault is on with probability one half, and
    /// its values are drawn too, so seeds explore runs with few faults as well as with many. The
    /// links are of `kind`: a sealed link's MTU is never under the 1,200 bytes its handshake's
    /// first packets are padded to.
    pub(crate) fn from_seed(seed: StreamSeed, kind: ClientKind) -> Self {
        let mut rng = seed.into_rng();
        let flags = [(); 9].map(|()| below(&mut rng, 2) == 0);
        let latency = flags[0].then(|| Latency {
            latency: millis(&mut rng, 10, 150),
            jitter: millis(&mut rng, 0, 30),
        });
        let loss = flags[1].then(|| GilbertLoss {
            mean: chance_upto(&mut rng, 100),
            burst: Num::ONE + upto(&mut rng, Num::int(7)),
        });
        let duplicate = flags[2].then(|| chance_upto(&mut rng, 50));
        let reorder = flags[3].then(|| chance_upto(&mut rng, 100));
        let rate = flags[4].then(|| {
            let bytes_per_second = 30_000 + u32::try_from(below(&mut rng, 170_000)).unwrap();
            RateLimit::new(bytes_per_second, bytes_per_second)
        });
        let outage = flags[5].then(|| Outage {
            start: millis(&mut rng, 200, 1200),
            length: millis(&mut rng, 100, 800),
            direction: match below(&mut rng, 3) {
                0 => Some(LinkDirection::ClientToServer),
                1 => Some(LinkDirection::ServerToClient),
                _ => None,
            },
        });
        let mtu = flags[6].then(|| {
            let least = match kind {
                ClientKind::Plain => MIN_MTU,
                ClientKind::Udp => u64::try_from(DEFAULT_MTU).unwrap(),
            };
            usize::try_from(least + below(&mut rng, MAX_MTU + 1 - least)).unwrap()
        });
        let drift_ppm = flags[7].then(|| i32::try_from(below(&mut rng, 2001)).unwrap() - 1000);
        let stall = flags[8].then(|| Stall {
            start: millis(&mut rng, 200, 1200),
            length: millis(&mut rng, 100, 800),
            app: match below(&mut rng, 2) {
                0 => AppId::Server,
                _ => AppId::Client(0),
            },
        });
        Self {
            latency,
            loss,
            duplicate,
            reorder,
            rate,
            outage,
            mtu,
            drift_ppm,
            stall,
        }
    }

    /// The model both directions follow while the faults hold.
    pub(crate) fn model(&self) -> LinkModel {
        let mut model = LinkModel::perfect();
        if let Some(latency) = self.latency {
            model = model
                .with_latency(latency.latency)
                .with_jitter(latency.jitter);
        }
        if let Some(loss) = self.loss {
            model = model.with_simple_gilbert_loss(loss.mean, loss.burst);
        }
        if let Some(duplicate) = self.duplicate {
            model = model.with_duplicate(duplicate);
        }
        if let Some(reorder) = self.reorder {
            model = model.with_reorder(reorder);
        }
        if let Some(rate) = self.rate {
            model = model.with_rate(rate);
        }
        model
    }

    /// The phases of `direction` from `start`, the moment the faults begin, to `heal`.
    pub(crate) fn phases(
        &self,
        direction: LinkDirection,
        start: Duration,
        heal: Duration,
    ) -> Vec<Phase> {
        let model = self.model();
        let at = Instant::from_elapsed;
        let mut phases = vec![Phase::recovery(at(start), model.clone())];
        if let Some(outage) = self.outage
            && outage.direction.is_none_or(|only| only == direction)
        {
            phases.push(Phase::outage(at(start + outage.start)));
            phases.push(Phase::recovery(
                at(start + outage.start + outage.length),
                model,
            ));
        }
        phases.push(Phase::recovery(at(heal), LinkModel::perfect()));
        phases
    }
}

/// A draw below `bound`, which is above 0.
fn below(rng: &mut SplitMix64, bound: u64) -> u64 {
    rng.below(NonZeroU64::new(bound).expect("a bound above 0"))
}

/// A value in `[0, max]`, in 10,000 even steps, each to the nearest 2^-24.
fn upto(rng: &mut SplitMix64, max: Num) -> Num {
    let step = i64::try_from(below(rng, 10_001)).unwrap();
    max.checked_mul_div_int(step, 10_000, Rounding::NearestEven)
        .expect("a share of a probability fits")
}

/// A probability from 0 to `thousandths` / 1000, as `upto` draws a value.
fn chance_upto(rng: &mut SplitMix64, thousandths: u16) -> Probability {
    let most = Probability::per_mille(thousandths).get();
    Probability::try_from(upto(rng, most)).expect("a share of a probability is one")
}

fn millis(rng: &mut SplitMix64, low: u64, high: u64) -> Duration {
    Duration::from_millis(low + below(rng, high - low))
}
