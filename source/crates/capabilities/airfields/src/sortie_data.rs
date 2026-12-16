use std::num::NonZeroI64;

use campfire_common::{DeclaredName, Ticks};
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId, Section, SectionTable};
use campfire_math::{Num, Rounding};
use campfire_navigation::FlightData;
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use campfire_sim::MatchRate;
use campfire_units::{AimOffset, ForcedStep};
use campfire_values::{DamageKind, Named, UnitType, UnknownName};
use serde::{Deserialize, Serialize};

use crate::error::AirfieldDataError;

/// A unit type's `sortie` section, a unit an airfield parks: the milliseconds it waits at its
/// runway's start before it rolls, the meters a second its roll gains a second
/// (04-capabilities/airfields.md, A jet takes off as a jet), its speed in meters a second on the
/// ground as it taxis, the milliseconds it stands idle in the air before it goes home, none for
/// never, what it loses stranded, none for nothing (04-capabilities/airfields.md, A jet takes off
/// and lands on its runway; 04-capabilities/airfields.md, A jet goes home), the milliseconds its
/// unit drives by its attack's locomotor after it last aimed an attack, none for a unit that has
/// none, whether it drives by its way home's as it flies home empty (04-capabilities/navigation.md,
/// A mover may drive by its sortie's locomotor), and where shots at it aim as it attacks, none for
/// at it (04-capabilities/combat.md, A shot at an attacking jet aims behind it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SortieData {
    pub pause_ms: u32,
    pub acceleration: Num,
    pub taxi_speed: Num,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stranded: Option<StrandedData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_drive_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub home_drive: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aim_offset: Option<AimOffsetData>,
}

/// A sortie's `aim_offset`: the meters along its unit's facing, behind it below 0, that a shot at
/// it aims while it aims an attack in the air, and for `persist_ms` after.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AimOffsetData {
    pub along: Num,
    pub persist_ms: u32,
}

/// A sortie's `stranded`: the share of its unit's whole life it loses each second it circles with
/// no airfield to go to, as damage of the mode's damage kind `kind`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StrandedData {
    pub share: Num,
    pub kind: DeclaredName,
}

/// A sortie at the match's rate: its pause and its idle time in ticks, rounded up, the step its
/// roll gains a tick, its taxi's step a tick, its stranded loss, the ticks its attack's drive
/// outlasts its aim, rounded up, whether it drives home by its way home's locomotor, and its aim
/// offset, its persist in ticks, rounded up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortieSpec {
    pub pause: Ticks,
    pub acceleration: ForcedStep,
    pub taxi_step: ForcedStep,
    pub idle: Option<Ticks>,
    pub stranded: Option<StrandedLoss>,
    pub attack_drive: Option<Ticks>,
    pub home_drive: bool,
    pub aim_offset: Option<AimAlong>,
}

/// A sortie's aim offset at the match's rate: the meters along its unit's facing a shot at it
/// aims, and the ticks it lasts past its unit's last aim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AimAlong {
    pub along: Num,
    pub persist: Ticks,
}

/// A sortie's stranded loss with its kind resolved: the share of a whole life a second, and the
/// damage kind it is dealt as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrandedLoss {
    pub share: Num,
    pub kind: DamageKind,
}

impl SortieSpec {
    /// The sortie of each unit type that stands with a `sortie` section, at the match's rate; an
    /// error for a type of no `flight`, which nothing flies, for an acceleration or a taxi speed
    /// that is no step a tick, for a stranded loss of no share of a life above 0 to 1, and for one
    /// of a damage kind the match does not have.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let rate = cx.rate();
        let kinds = cx.names_if::<DamageKind>()?;
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<SortieData>() else {
                continue;
            };
            let broken = |problem| unit.at().rule(problem);
            if unit.data.section::<FlightData>().is_none() {
                return Err(broken(AirfieldDataError::SortieFlight));
            }
            let stranded = data
                .stranded
                .as_ref()
                .map(|stranded| {
                    if stranded.share <= Num::ZERO || stranded.share > Num::ONE {
                        return Err(broken(AirfieldDataError::StrandedShare));
                    }
                    let kind = kinds.and_then(|kinds| kinds.named(stranded.kind.as_str()));
                    let kind = kind.ok_or_else(|| {
                        let name = UnknownName::new(DamageKind::NAMES, &stranded.kind);
                        unit.at().unknown(name)
                    })?;
                    Ok(StrandedLoss {
                        share: stranded.share,
                        kind,
                    })
                })
                .transpose()?;
            book.set(
                unit.unit_type,
                Self::of(data, stranded, rate).map_err(broken)?,
            );
        }
        Ok(book.build())
    }

    /// `data` at `rate`, of its loss `stranded`; an error for an acceleration or a taxi speed that
    /// is no step a tick, as one of 0, which would never end its taxi or leave its runway, and for
    /// an aim offset past the world's bound.
    fn of(
        data: &SortieData,
        stranded: Option<StrandedLoss>,
        rate: MatchRate,
    ) -> Result<Self, AirfieldDataError> {
        let hz = NonZeroI64::from(rate.hz()).get();
        let acceleration = data
            .acceleration
            .checked_div_int(hz * hz, Rounding::NearestEven)
            .and_then(ForcedStep::new)
            .ok_or(AirfieldDataError::Acceleration)?;
        let taxi_step =
            ForcedStep::of_speed(data.taxi_speed, rate).ok_or(AirfieldDataError::TaxiSpeed)?;
        let ticks = |ms: u32| {
            rate.ticks(u64::from(ms))
                .expect("a time of a u32 of milliseconds fits the ticks")
        };
        let aim_offset = data
            .aim_offset
            .map(|aim| {
                AimOffset::holds(aim.along)
                    .then(|| AimAlong {
                        along: aim.along,
                        persist: ticks(aim.persist_ms),
                    })
                    .ok_or(AirfieldDataError::AimOffset)
            })
            .transpose()?;
        Ok(Self {
            pause: ticks(data.pause_ms),
            idle: data.idle_ms.map(ticks),
            acceleration,
            taxi_step,
            stranded,
            attack_drive: data.attack_drive_ms.map(ticks),
            home_drive: data.home_drive,
            aim_offset,
        })
    }
}

impl PerId<UnitType> for SortieSpec {
    const SCRIPTS_ONLY: bool = false;
}

impl DataSection for SortieData {
    const TABLE: DataTable = DataTable::new("A unit type's `sortie`");
}

impl Section for SortieData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "sortie";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}

#[cfg(test)]
mod tests {
    use campfire_math::Vec3;
    use std::num::NonZeroU32;

    use super::*;

    #[test]
    fn a_sorties_acceleration_and_taxi_speed_are_steps_at_the_rate() {
        let rate = MatchRate::new(NonZeroU32::new(30).unwrap());
        let of = |acceleration: Num, taxi_speed: Num| {
            let data = SortieData {
                pause_ms: 100,
                acceleration,
                taxi_speed,
                idle_ms: Some(1000),
                stranded: None,
                attack_drive_ms: Some(100),
                home_drive: true,
                aim_offset: Some(AimOffsetData {
                    along: Num::int(-20),
                    persist_ms: 2000,
                }),
            };
            SortieSpec::of(&data, None, rate)
        };
        // 900 m a second a second is a meter a tick a tick at 30 ticks a second, 15 m a second
        // half a meter a tick; 100 ms are 3 ticks and a second 30, for the pause and the attack's
        // drive alike.
        let step = |meters| ForcedStep::new(meters).unwrap();
        assert_eq!(
            of(Num::int(900), Num::int(15)),
            Ok(SortieSpec {
                pause: Ticks::new(3),
                acceleration: step(Num::ONE),
                taxi_step: step(Num::HALF),
                idle: Some(Ticks::new(30)),
                stranded: None,
                attack_drive: Some(Ticks::new(3)),
                home_drive: true,
                aim_offset: Some(AimAlong {
                    along: Num::int(-20),
                    persist: Ticks::new(60),
                }),
            })
        );
        // A taxi of no speed never reaches its prep point, and a roll that gains none never
        // leaves its runway: neither is a sortie, and neither is one backwards, nor one past
        // 2²¹ m a tick, 2²¹ × 30 m a second or 2²¹ × 900 m a second a second.
        let most = Num::int(1 << 21);
        for refused in [Num::ZERO, Num::int(-3), most * Num::int(30) + Num::int(30)] {
            assert_eq!(
                of(Num::int(900), refused),
                Err(AirfieldDataError::TaxiSpeed)
            );
        }
        for refused in [
            Num::ZERO,
            Num::int(-3),
            most * Num::int(900) + Num::int(900),
        ] {
            assert_eq!(
                of(refused, Num::int(15)),
                Err(AirfieldDataError::Acceleration)
            );
        }
        assert_eq!(
            of(most * Num::int(900), most * Num::int(30)).map(|spec| spec.taxi_step),
            Ok(step(most))
        );
        // An aim offset lies within the world, either way along its unit's facing.
        for along in [Vec3::BOUND + Num::ONE, -Vec3::BOUND - Num::ONE] {
            let data = SortieData {
                pause_ms: 100,
                acceleration: Num::int(900),
                taxi_speed: Num::int(15),
                idle_ms: None,
                stranded: None,
                attack_drive_ms: None,
                home_drive: false,
                aim_offset: Some(AimOffsetData {
                    along,
                    persist_ms: 0,
                }),
            };
            assert_eq!(
                SortieSpec::of(&data, None, rate),
                Err(AirfieldDataError::AimOffset)
            );
        }
    }
}
