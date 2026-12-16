use campfire_declarations::{Section, SectionTable};
use campfire_geometry::MAX_BOUND;
use campfire_math::Num;
use campfire_script::{ApiVersion, Status};
use campfire_script::{DataSection, DataTable};
use campfire_values::{AnyOf, FilterData, RelationSet};
use serde::de::Error;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::ProjectileDataError;
use crate::free_fall_data::FreeFallData;
use crate::projectile_flight::ProjectileFlight;

/// A unit type's `projectile` section, which makes its units projectiles: they fly `speed`
/// meters a second, `width` meters wide, as `flight` says, at most `speed`, and hit what `hits`
/// says, the units of `enemies` by default. `new` is the one way in, which the read goes through.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectileData {
    speed: Num,
    width: Num,
    hits: ProjectileHits,
    flight: ProjectileFlightData,
}

/// How a projectile flies, each way with what only it takes: along a line or homing on a unit,
/// each straight, on a curve, steered, or falling (04-capabilities/actions.md, A steer is a section
/// like the curve). In data, the section's `homing`, `curve`, `steer` and `fall` say which.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectileFlightData {
    Line(StraightData),
    Homing(StraightData),
    Curve(CurveData),
    Steered(SteerData),
    Fall(FreeFallData),
}

/// What a straight flight takes, along a line or homing: `range` meters, its action's range with
/// none; whether it ends at its first hit; whether a unit one projectile of a cast hit is no hit
/// for another of the same cast; and its gravity, which the release does not read yet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StraightData {
    pub range: Option<Num>,
    pub stop_on_hit: bool,
    pub once_per_cast: bool,
    pub gravity: Option<Num>,
}

/// A projectile's `steer` (04-capabilities/actions.md, A projectile may be steered): it leaves at
/// `launch_speed` m/s and coasts at it for `ignition_ms`, then gains `acceleration` m/s each
/// second up to its projectile's speed, flies straight for `straight` meters, then turns toward
/// its target as its `turn` says; it flies straight at its target within
/// `lock` meters on the ground, or at its point within `point_lock`, `lock` when it has none; it
/// holds `cruise`'s height over its target until within its dive; as `fuel_ms` from its ignition
/// runs out, if it has a fuel, it ends, or falls by `fall_gravity` m/s² when it has one, and one of
/// no fuel flies until it ends otherwise, as Zero Hour's `MissileAIUpdate` takes a `FuelLifetime`
/// of 0 as none (04-capabilities/actions.md, A missile of no fuel flies on); and, unless it
/// `tracks` its target, it flies to the point where its target stood as it launched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SteerData {
    pub(crate) launch_speed: Option<Num>,
    pub(crate) ignition_ms: u32,
    pub(crate) acceleration: Num,
    pub(crate) turn: SteerTurn,
    pub(crate) straight: Num,
    pub(crate) lock: Num,
    pub(crate) point_lock: Option<Num>,
    pub(crate) fuel_ms: Option<u32>,
    pub(crate) fall_gravity: Option<Num>,
    pub(crate) cruise: Option<CruiseData>,
    pub(crate) tracks: bool,
}

/// How a steer turns toward its target. In data, `turn_rate` or `thrust`, one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SteerTurn {
    /// Its heading, along which it steps at its speed, turns by at most these degrees a second.
    Rate(Num),
    /// It flies by the forces of its thrust, its heading along its velocity.
    Thrust(ThrustData),
}

/// A steered projectile's `thrust` (04-capabilities/actions.md, A missile thrusts): the most
/// degrees from its heading it thrusts at, 180 or more for every way, the gravity in m/s² that
/// pulls it down, and the least speed in m/s it closes on its goal at within its lock, each 0 when
/// absent but its angle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThrustData {
    pub(crate) angle_deg: Num,
    #[serde(default)]
    pub(crate) gravity: Num,
    #[serde(default)]
    pub(crate) lock_speed: Num,
}

/// A steered projectile's `cruise` (04-capabilities/actions.md, A steered projectile may cruise):
/// the height in meters over the ground under its target it holds, until it comes within `dive`
/// meters of its target on the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CruiseData {
    pub(crate) height: Num,
    pub(crate) dive: Num,
}

/// A steer as `SteerData::builder` gathers it, which `build` checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SteerDataBuilder(SteerData);

/// A projectile's `curve`, a cubic Bézier curve from its launch to its target
/// (04-capabilities/actions.md, A projectile may fly a curve): its inner points at `first`'s and
/// `second`'s fractions of the way, `[fraction, height]` each, their heights above the highest
/// of its ends and the ground between them; its end following its target by `follow` meters a
/// second; and its life, `life_ms`, none for a life that lasts its curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurveData {
    pub(crate) first: [Num; 2],
    pub(crate) second: [Num; 2],
    pub(crate) follow: Num,
    pub(crate) life_ms: Option<u32>,
}

/// What a projectile hits. In data: `none`, a filter of the units it hits, or a list of filters,
/// any one of which selects a unit it hits (04-capabilities/actions.md, A projectile hits by any
/// of its filters).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectileHits {
    /// No unit: it flies to its end, as Snow Owl flies to its point.
    Nothing,
    /// The units any of its filters selects.
    Units(AnyOf<FilterData>),
}

impl ProjectileData {
    /// A projectile of `speed` m/s, `width` meters wide, which hits `hits` and flies as `flight`
    /// says; an error for a speed that is not positive, a width that is negative or whose half,
    /// the radius of the circle it flies as, is past `MAX_BOUND`, a straight flight of a negative
    /// range, or a steer that leaves faster than `speed`.
    pub fn new(
        speed: Num,
        width: Num,
        hits: ProjectileHits,
        flight: ProjectileFlightData,
    ) -> Result<Self, ProjectileDataError> {
        if speed <= Num::ZERO {
            return Err(ProjectileDataError::Speed);
        }
        if width < Num::ZERO {
            return Err(ProjectileDataError::NegativeWidth);
        }
        if width.to_bits() > 2 * MAX_BOUND.to_bits() {
            return Err(ProjectileDataError::WideWidth);
        }
        match flight {
            ProjectileFlightData::Line(straight) | ProjectileFlightData::Homing(straight)
                if straight.range.is_some_and(|range| range < Num::ZERO) =>
            {
                return Err(ProjectileDataError::Range);
            }
            ProjectileFlightData::Steered(steer)
                if steer.launch_speed.is_some_and(|launch| launch > speed) =>
            {
                return Err(ProjectileDataError::SteerLaunch);
            }
            _ => {}
        }
        Ok(Self {
            speed,
            width,
            hits,
            flight,
        })
    }

    /// In meters a second, above 0.
    pub const fn speed(&self) -> Num {
        self.speed
    }

    /// In meters, from 0 to twice `MAX_BOUND`.
    pub const fn width(&self) -> Num {
        self.width
    }

    pub const fn hits(&self) -> &ProjectileHits {
        &self.hits
    }

    pub const fn flight(&self) -> &ProjectileFlightData {
        &self.flight
    }

    /// How it flies.
    pub const fn kind(&self) -> ProjectileFlight {
        match self.flight {
            ProjectileFlightData::Line(_) => ProjectileFlight::Line,
            ProjectileFlightData::Homing(_) => ProjectileFlight::Homing,
            ProjectileFlightData::Curve(_) => ProjectileFlight::Curve,
            ProjectileFlightData::Steered(_) => ProjectileFlight::Steered,
            ProjectileFlightData::Fall(_) => ProjectileFlight::Fall,
        }
    }
}

/// Data is untrusted, so a projectile `ProjectileData::new` refuses fails to read, and so does a
/// curve, a steer or a fall beside what another flight takes.
impl<'de> Deserialize<'de> for ProjectileData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            speed: Num,
            #[serde(default)]
            width: Num,
            range: Option<Num>,
            #[serde(default)]
            homing: bool,
            #[serde(default)]
            stop_on_hit: bool,
            #[serde(default)]
            once_per_cast: bool,
            hits: Option<ProjectileHits>,
            gravity: Option<Num>,
            curve: Option<CurveData>,
            steer: Option<SteerData>,
            fall: Option<FreeFallData>,
        }
        let fields = Fields::deserialize(deserializer)?;
        let straight = StraightData {
            range: fields.range,
            stop_on_hit: fields.stop_on_hit,
            once_per_cast: fields.once_per_cast,
            gravity: fields.gravity,
        };
        let of_a_line = fields.homing || straight != StraightData::default();
        let flight = match (fields.curve, fields.steer, fields.fall) {
            (Some(_), _, Some(_)) | (_, Some(_), Some(_)) => Err(ProjectileDataError::FallOfLine),
            (None, None, Some(_)) if of_a_line => Err(ProjectileDataError::FallOfLine),
            (None, None, Some(fall)) => Ok(ProjectileFlightData::Fall(fall)),
            (Some(_), _, None) if of_a_line => Err(ProjectileDataError::CurveOfLine),
            (Some(_), Some(_), None) => Err(ProjectileDataError::SteerOfLine),
            (None, Some(_), None) if of_a_line => Err(ProjectileDataError::SteerOfLine),
            (Some(curve), None, None) => Ok(ProjectileFlightData::Curve(curve)),
            (None, Some(steer), None) => Ok(ProjectileFlightData::Steered(steer)),
            (None, None, None) if fields.homing => Ok(ProjectileFlightData::Homing(straight)),
            (None, None, None) => Ok(ProjectileFlightData::Line(straight)),
        };
        let hits = fields.hits.unwrap_or_else(ProjectileHits::enemies);
        flight
            .and_then(|flight| Self::new(fields.speed, fields.width, hits, flight))
            .map_err(D::Error::custom)
    }
}

/// As data writes it, what `Deserialize` reads: each key that is not its default.
impl Serialize for ProjectileData {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (straight, homing) = match self.flight {
            ProjectileFlightData::Line(straight) => (straight, false),
            ProjectileFlightData::Homing(straight) => (straight, true),
            ProjectileFlightData::Curve(_)
            | ProjectileFlightData::Steered(_)
            | ProjectileFlightData::Fall(_) => (StraightData::default(), false),
        };
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("speed", &self.speed)?;
        if self.width != Num::ZERO {
            map.serialize_entry("width", &self.width)?;
        }
        if let Some(range) = straight.range {
            map.serialize_entry("range", &range)?;
        }
        if homing {
            map.serialize_entry("homing", &true)?;
        }
        if straight.stop_on_hit {
            map.serialize_entry("stop_on_hit", &true)?;
        }
        if straight.once_per_cast {
            map.serialize_entry("once_per_cast", &true)?;
        }
        if self.hits != ProjectileHits::enemies() {
            map.serialize_entry("hits", &self.hits)?;
        }
        if let Some(gravity) = straight.gravity {
            map.serialize_entry("gravity", &gravity)?;
        }
        match &self.flight {
            ProjectileFlightData::Curve(curve) => map.serialize_entry("curve", curve)?,
            ProjectileFlightData::Steered(steer) => map.serialize_entry("steer", steer)?,
            ProjectileFlightData::Fall(fall) => map.serialize_entry("fall", fall)?,
            ProjectileFlightData::Line(_) | ProjectileFlightData::Homing(_) => {}
        }
        map.end()
    }
}

impl CurveData {
    /// A curve through `first` and `second`, following its target by `follow` meters a second,
    /// for `life_ms`, or its curve's length with none; an error for a fraction outside 0 to 1, a
    /// height past `MAX_BOUND` either way, a negative `follow` or a life of 0.
    pub fn new(
        first: [Num; 2],
        second: [Num; 2],
        follow: Num,
        life_ms: Option<u32>,
    ) -> Result<Self, ProjectileDataError> {
        let holds = |[fraction, height]: [Num; 2]| {
            (Num::ZERO..=Num::ONE).contains(&fraction)
                && height.to_bits().unsigned_abs() <= MAX_BOUND.to_bits().unsigned_abs()
        };
        if !holds(first) || !holds(second) {
            return Err(ProjectileDataError::CurvePoint);
        }
        if follow < Num::ZERO {
            return Err(ProjectileDataError::CurveFollow);
        }
        if life_ms == Some(0) {
            return Err(ProjectileDataError::CurveLife);
        }
        Ok(Self {
            first,
            second,
            follow,
            life_ms,
        })
    }
}

/// Data is untrusted, so a curve `CurveData::new` refuses fails to read.
impl<'de> Deserialize<'de> for CurveData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            first: [Num; 2],
            second: [Num; 2],
            #[serde(default)]
            follow: Num,
            life_ms: Option<u32>,
        }
        let fields = Fields::deserialize(deserializer)?;
        Self::new(fields.first, fields.second, fields.follow, fields.life_ms)
            .map_err(D::Error::custom)
    }
}

/// As data writes it, what `Deserialize` reads.
impl Serialize for CurveData {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("first", &self.first)?;
        map.serialize_entry("second", &self.second)?;
        if self.follow != Num::ZERO {
            map.serialize_entry("follow", &self.follow)?;
        }
        if let Some(life_ms) = self.life_ms {
            map.serialize_entry("life_ms", &life_ms)?;
        }
        map.end()
    }
}

impl SteerData {
    /// A steer that turns as `turn` says, leaving at its projectile's speed, ignited and straight
    /// at once, with no lock, no cruise, no fuel and no fall, and tracking its target, until a
    /// setter gives it more.
    pub const fn builder(turn: SteerTurn) -> SteerDataBuilder {
        SteerDataBuilder(Self {
            launch_speed: None,
            ignition_ms: 0,
            acceleration: Num::ZERO,
            turn,
            straight: Num::ZERO,
            lock: Num::ZERO,
            point_lock: None,
            fuel_ms: None,
            fall_gravity: None,
            cruise: None,
            tracks: true,
        })
    }
}

impl SteerDataBuilder {
    #[must_use]
    pub const fn launch_speed(mut self, launch_speed: Num) -> Self {
        self.0.launch_speed = Some(launch_speed);
        self
    }

    #[must_use]
    pub const fn ignition_ms(mut self, ignition_ms: u32) -> Self {
        self.0.ignition_ms = ignition_ms;
        self
    }

    #[must_use]
    pub const fn fuel_ms(mut self, fuel_ms: u32) -> Self {
        self.0.fuel_ms = Some(fuel_ms);
        self
    }

    #[must_use]
    pub const fn fall_gravity(mut self, fall_gravity: Num) -> Self {
        self.0.fall_gravity = Some(fall_gravity);
        self
    }

    #[must_use]
    pub const fn acceleration(mut self, acceleration: Num) -> Self {
        self.0.acceleration = acceleration;
        self
    }

    #[must_use]
    pub const fn straight(mut self, straight: Num) -> Self {
        self.0.straight = straight;
        self
    }

    #[must_use]
    pub const fn lock(mut self, lock: Num) -> Self {
        self.0.lock = lock;
        self
    }

    #[must_use]
    pub const fn point_lock(mut self, point_lock: Num) -> Self {
        self.0.point_lock = Some(point_lock);
        self
    }

    #[must_use]
    pub const fn cruise(mut self, cruise: CruiseData) -> Self {
        self.0.cruise = Some(cruise);
        self
    }

    #[must_use]
    pub const fn tracks(mut self, tracks: bool) -> Self {
        self.0.tracks = tracks;
        self
    }

    /// The steer; an error for a fuel of 0, a fall of no fuel, a turn rate or an acceleration below
    /// 0, a fall's gravity of 0 or below, or a launch speed, a straight run, a lock, a point's
    /// lock, a cruise's height or dive or a thrust's angle, gravity or lock's speed below 0 or
    /// past `MAX_BOUND`.
    pub fn build(self) -> Result<SteerData, ProjectileDataError> {
        let steer = self.0;
        if steer.fuel_ms == Some(0) {
            return Err(ProjectileDataError::SteerFuel);
        }
        if steer.fuel_ms.is_none() && steer.fall_gravity.is_some() {
            return Err(ProjectileDataError::SteerFall);
        }
        let holds = |value: Num| (Num::ZERO..=MAX_BOUND).contains(&value);
        let numbers = [
            steer.launch_speed.unwrap_or(Num::ZERO),
            steer.straight,
            steer.lock,
            steer.point_lock.unwrap_or(Num::ZERO),
        ];
        let cruise = steer
            .cruise
            .map_or([Num::ZERO; 2], |cruise| [cruise.height, cruise.dive]);
        let turns = match steer.turn {
            SteerTurn::Rate(rate) => rate >= Num::ZERO,
            SteerTurn::Thrust(thrust) => [thrust.angle_deg, thrust.gravity, thrust.lock_speed]
                .into_iter()
                .all(holds),
        };
        if !turns
            || steer.acceleration < Num::ZERO
            || steer
                .fall_gravity
                .is_some_and(|gravity| gravity <= Num::ZERO)
            || !numbers.into_iter().chain(cruise).all(holds)
        {
            return Err(ProjectileDataError::SteerNumber);
        }
        Ok(steer)
    }
}

impl ThrustData {
    /// A thrust at most `angle_deg` degrees from its heading, pulled down by `gravity` m/s², that
    /// closes on its goal within its lock at `lock_speed` m/s or more.
    pub const fn new(angle_deg: Num, gravity: Num, lock_speed: Num) -> Self {
        Self {
            angle_deg,
            gravity,
            lock_speed,
        }
    }
}

impl CruiseData {
    /// A cruise `height` meters over its target's ground until within `dive` meters of it.
    pub const fn new(height: Num, dive: Num) -> Self {
        Self { height, dive }
    }
}

/// Data is untrusted, so a steer `SteerData::builder` refuses fails to read.
impl<'de> Deserialize<'de> for SteerData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fields {
            launch_speed: Option<Num>,
            #[serde(default)]
            ignition_ms: u32,
            #[serde(default)]
            acceleration: Num,
            turn_rate: Option<Num>,
            thrust: Option<ThrustData>,
            #[serde(default)]
            straight: Num,
            #[serde(default)]
            lock: Num,
            point_lock: Option<Num>,
            fuel_ms: Option<u32>,
            fall_gravity: Option<Num>,
            cruise: Option<CruiseData>,
            tracks: Option<bool>,
        }
        let fields = Fields::deserialize(deserializer)?;
        let turn = match (fields.turn_rate, fields.thrust) {
            (Some(rate), None) => SteerTurn::Rate(rate),
            (None, Some(thrust)) => SteerTurn::Thrust(thrust),
            (Some(_), Some(_)) | (None, None) => {
                return Err(D::Error::custom(
                    "a steer names one of `turn_rate` and `thrust`",
                ));
            }
        };
        let mut builder = Self::builder(turn)
            .ignition_ms(fields.ignition_ms)
            .acceleration(fields.acceleration)
            .straight(fields.straight)
            .lock(fields.lock)
            .tracks(fields.tracks.unwrap_or(true));
        if let Some(launch) = fields.launch_speed {
            builder = builder.launch_speed(launch);
        }
        if let Some(point_lock) = fields.point_lock {
            builder = builder.point_lock(point_lock);
        }
        if let Some(fuel) = fields.fuel_ms {
            builder = builder.fuel_ms(fuel);
        }
        if let Some(gravity) = fields.fall_gravity {
            builder = builder.fall_gravity(gravity);
        }
        if let Some(cruise) = fields.cruise {
            builder = builder.cruise(cruise);
        }
        builder.build().map_err(D::Error::custom)
    }
}

/// As data writes it, what `Deserialize` reads: each field that is not its default.
impl Serialize for SteerData {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        if let Some(launch) = self.launch_speed {
            map.serialize_entry("launch_speed", &launch)?;
        }
        if self.ignition_ms != 0 {
            map.serialize_entry("ignition_ms", &self.ignition_ms)?;
        }
        if self.acceleration != Num::ZERO {
            map.serialize_entry("acceleration", &self.acceleration)?;
        }
        match &self.turn {
            SteerTurn::Rate(rate) => map.serialize_entry("turn_rate", rate)?,
            SteerTurn::Thrust(thrust) => map.serialize_entry("thrust", thrust)?,
        }
        if self.straight != Num::ZERO {
            map.serialize_entry("straight", &self.straight)?;
        }
        if self.lock != Num::ZERO {
            map.serialize_entry("lock", &self.lock)?;
        }
        if let Some(point_lock) = self.point_lock {
            map.serialize_entry("point_lock", &point_lock)?;
        }
        if let Some(fuel) = self.fuel_ms {
            map.serialize_entry("fuel_ms", &fuel)?;
        }
        if let Some(gravity) = self.fall_gravity {
            map.serialize_entry("fall_gravity", &gravity)?;
        }
        if let Some(cruise) = &self.cruise {
            map.serialize_entry("cruise", cruise)?;
        }
        if !self.tracks {
            map.serialize_entry("tracks", &false)?;
        }
        map.end()
    }
}

impl ProjectileHits {
    /// The units of `enemies`, which a projectile hits when its data names none.
    pub fn enemies() -> Self {
        Self::Units(AnyOf::from(FilterData {
            relations: RelationSet::Enemies,
            tags: Vec::new(),
        }))
    }
}

/// As data writes it: `none`, or the list of its filters.
impl Serialize for ProjectileHits {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Nothing => serializer.serialize_str("none"),
            Self::Units(filters) => filters.serialize(serializer),
        }
    }
}

/// Data is untrusted, so a list of no filter, which `none` says, fails to read.
impl<'de> Deserialize<'de> for ProjectileHits {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Debug, Deserialize)]
        #[serde(untagged)]
        enum Fields {
            One(String),
            Any(Vec<String>),
        }
        let filter = |text: &str| {
            FilterData::parse(text).ok_or_else(|| D::Error::custom(format!("filter {text:?}")))
        };
        match Fields::deserialize(deserializer)? {
            Fields::One(text) if text == "none" => Ok(Self::Nothing),
            Fields::One(text) => Ok(Self::Units(AnyOf::from(filter(&text)?))),
            Fields::Any(texts) => {
                let filters = texts.iter().map(|text| filter(text));
                let filters = filters.collect::<Result<Vec<_>, _>>()?;
                AnyOf::new(filters).map(Self::Units).ok_or_else(|| {
                    D::Error::custom("a list of hits holds a filter at least; `none` hits no unit")
                })
            }
        }
    }
}

impl DataSection for ProjectileData {
    const TABLE: DataTable = DataTable::new("A unit type's `projectile`");
}

impl Section for ProjectileData {
    const TABLE: SectionTable = SectionTable::DeliveryType;
    const KEY: &'static str = "projectile";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use campfire_math::Num;

    use crate::projectile_data::{
        ProjectileData, ProjectileFlightData, ProjectileHits, StraightData,
    };

    impl ProjectileData {
        /// A projectile of `speed` m/s and nothing more, as a section that names its speed alone
        /// reads: no width, its action's range, along a line, through the units of `enemies`.
        pub fn flying(speed: Num) -> Self {
            Self::flying_as(speed, ProjectileFlightData::Line(StraightData::default()))
        }

        /// A projectile of `speed` m/s that flies as `flight` says, with no width, through the
        /// units of `enemies`.
        pub fn flying_as(speed: Num, flight: ProjectileFlightData) -> Self {
            Self::new(speed, Num::ZERO, ProjectileHits::enemies(), flight).unwrap()
        }

        /// It, `width` meters wide.
        #[must_use]
        pub fn wide(self, width: Num) -> Self {
            Self::new(self.speed, width, self.hits, self.flight).unwrap()
        }

        /// It, hitting `hits`.
        #[must_use]
        pub fn hitting(self, hits: ProjectileHits) -> Self {
            Self::new(self.speed, self.width, hits, self.flight).unwrap()
        }
    }
}

#[cfg(test)]
mod tests;
