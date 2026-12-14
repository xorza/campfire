use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::Number;
use serde::Deserialize;

/// A run's `orbit`: each aircraft, once within `radius` meters of its target on the ground plane,
/// circles it for `time_ms`, flying each tick toward the point of the circle led a quarter turn
/// anticlockwise by `1 − lead`, then flies on off the map, firing at its mark as `fire` says, as
/// Zero Hour's `SpectreGunshipUpdate` circles its aim (04-capabilities/airfields.md, A run may
/// orbit; 04-capabilities/airfields.md, An orbit fires at its mark).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrbitData {
    pub radius: Num,
    pub lead: Num,
    pub time_ms: Number,
    pub fire: OrbitFireData,
}

/// An orbit's `fire`: its mark, which its player's aims move within `reach` of its target,
/// and, every `every_ms`, the attack of its aircraft's weapons at the nearest enemy its team sees
/// within `sight` of the mark and past `clear` of the aircraft, else at its shot's point, which
/// walks toward the mark at `speed` meters a second; of a `second`, a cast of its action at the
/// shot's point once the point has stood at the mark past `lag_ms`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrbitFireData {
    pub reach: Num,
    pub sight: Num,
    pub clear: Num,
    pub every_ms: Number,
    pub speed: Num,
    pub lag_ms: Number,
    #[serde(default)]
    pub second: Option<SecondData>,
}

/// An orbit's `second` weapon: `action`, an action of its package of the `drop` kind, cast at
/// the shot's point plus a whole number of meters from `−spread` to `spread` on each axis of the
/// ground, as `SpectreGunshipUpdate` fires its `HowitzerWeaponTemplate` off by
/// `RandomOffsetForHowitzer`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SecondData {
    pub action: DeclaredName,
    pub spread: Num,
}
