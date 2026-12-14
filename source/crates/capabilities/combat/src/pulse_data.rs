use std::num::NonZeroU16;

use campfire_common::DeclaredName;
use serde::{Deserialize, Serialize};

/// A pulse of a unit type's `combat.pulses`: the attack its unit fires at its own place whenever
/// the weapon is ready, from `delay_ms` after its spawn on (04-capabilities/combat.md, A type may
/// fire at its place), or its `spread`'s shots alone (04-capabilities/combat.md, A pulse may spread
/// its shots), its splash swelling by `swell` (04-capabilities/combat.md, A pulse may swell).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PulseData {
    pub weapon: DeclaredName,
    #[serde(default, skip_serializing_if = "PulseData::is_zero")]
    pub delay_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swell: Option<SwellData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spread: Option<SpreadData>,
}

/// A pulse's `swell = { grow_ms, shrink_ms }`: its splash's rings grow from none to whole over
/// `grow_ms` from its first shot, and shrink to none over the last `shrink_ms` of its unit's timed
/// life, as Zero Hour's `LaserRadiusUpdate` widens and narrows the Particle Cannon's beam; a time
/// of 0 grows or shrinks nothing (04-capabilities/combat.md, A pulse may swell).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwellData {
    pub grow_ms: u64,
    pub shrink_ms: u64,
}

/// A pulse's `spread = { count, over_ms }`: it fires `count` shots, the shot `k` from 0 at
/// `⌊k × over_ms / count⌋` after its first, in ticks, whatever its weapon's period, and none after
/// them, as Zero Hour's `ParticleUplinkCannonUpdate` parts its beam's life among its damage pulses
/// (04-capabilities/combat.md, A pulse may spread its shots).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpreadData {
    pub count: NonZeroU16,
    pub over_ms: u64,
}

impl PulseData {
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's skip_serializing_if passes the field by reference"
    )]
    const fn is_zero(ms: &u64) -> bool {
        *ms == 0
    }
}
