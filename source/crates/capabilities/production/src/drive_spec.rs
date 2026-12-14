use std::num::NonZeroI64;

use campfire_common::Ticks;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_math::{Distance, Num, Rounding};
use campfire_values::{TimeTooLarge, UnitType};

use crate::drive_data::{DriveData, DriveFastData};

/// A unit type's `drive` as a match reads it, package data and not state
/// (04-capabilities/production.md, A tied unit may be driven): the meters a unit tied to its unit
/// goes a tick, those it goes a tick when its maker's last two moves came within `fast.within`
/// ticks of each other, and those within which its life ends once its maker's tags block casting,
/// if it ends so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DriveSpec {
    pub step: Num,
    pub fast: Option<FastDrive>,
    pub cut: Option<Ticks>,
}

/// A drive's fast step, and the ticks within which two moves of its maker take it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FastDrive {
    pub step: Num,
    pub within: Ticks,
}

impl PerId<UnitType> for DriveSpec {
    const SCRIPTS_ONLY: bool = false;
}

impl DriveSpec {
    /// The `drive` of each unit type that stands, each speed a tick's step rounded once to the
    /// nearest, as Zero Hour divides its speed by its frame rate; an error for a time too long to
    /// count in ticks.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let rate = cx.rate();
        let hz = NonZeroI64::from(rate.hz()).get();
        let step = |speed: Distance| {
            speed
                .get()
                .checked_div_int(hz, Rounding::NearestEven)
                .expect("a speed over a rate above 0 fits")
        };
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(&data) = unit.data.section::<DriveData>() else {
                continue;
            };
            let DriveData {
                speed,
                fast,
                cut_ms,
            } = data;
            let ticks = |ms| rate.ticks(ms).ok_or_else(|| unit.at().rule(TimeTooLarge));
            let fast = fast.map(|DriveFastData { speed, within_ms }| {
                Ok::<_, BookError>(FastDrive {
                    step: step(speed),
                    within: ticks(within_ms)?,
                })
            });
            let spec = Self {
                step: step(speed),
                fast: fast.transpose()?,
                cut: cut_ms.map(ticks).transpose()?,
            };
            book.set(unit.unit_type, spec);
        }
        Ok(book.build())
    }
}
