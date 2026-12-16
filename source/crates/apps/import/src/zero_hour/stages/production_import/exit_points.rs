use std::num::NonZeroU8;

use campfire_airfields::{AirfieldData, AirfieldPlace, ApproachData, RunwayData};
use campfire_math::Num;
use campfire_production::{DoorsData, FramePoint, PlaceData, ProductionData};

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::ini_build::{IniBuild, IniParking};
use crate::zero_hour::looks::axes;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::types::additions::Additions;
use crate::zero_hour::types::airfield_bones::{AirfieldBones, PlaceBones};

/// Where a producer's units leave it: its helipad, and its airfield's places and runways.
#[derive(Debug, Clone, Default)]
pub(super) struct ExitPoints {
    pub(super) helipad: Option<[f32; 2]>,
    pub(super) airfield: Option<AirfieldBones>,
}

/// How far past a runway's end its approach lies, as a share of the runway's length, as
/// `ParkingPlaceBehavior::calcPPInfo`'s `APPROACH_DIST` places it.
const APPROACH_PAST: Num = Num::from_bits(3 << (Num::FRAC_BITS - 2));

impl ExitPoints {
    /// The helipad and the places of the airfield `name`, of its `additions`, none for another.
    pub(super) fn of(additions: &Additions, name: &TypeName) -> Self {
        let added = additions.get(name);
        Self {
            helipad: added.and_then(|added| added.helipad),
            airfield: added.and_then(|added| added.airfield_bones.clone()),
        }
    }

    /// The `production` section of a producer of `build` whose units leave by them: its queue, its
    /// exit's points in the engine's frame, the game's `y` its `−z`, as a map's places turn, each none for a number the
    /// engine does not hold or a point past its bound, and whether its exit starts its gatherers;
    /// none for no `ProductionUpdate`, or a queue past 1 to 255; an airfield of no exit module
    /// makes its units at its `helipad`, with no rally point of its own (09-zero-hour.md, A helipad
    /// is an exit), and its jets at its places, each facing as its bone does and made in its
    /// hangar, none when one is past what the engine holds (09-zero-hour.md, The import flies a
    /// winged locomotor; 04-capabilities/production.md, A hangar is a jet's start), and its doors,
    /// of a module of door animations (04-capabilities/production.md, A producer's door opens
    /// before its unit leaves). The supply's conversion gives it its free units.
    pub(super) fn section(self, build: &IniBuild) -> Option<ProductionData> {
        let queue = u8::try_from(build.queue?).ok().and_then(NonZeroU8::new)?;
        let exit = build.exit;
        let helipad = self
            .helipad
            .filter(|_| build.parking.is_some() && exit.is_none());
        let place = |place: &PlaceBones| {
            Some(PlaceData {
                at: frame(place.at)?,
                angle: game_float::to_num(place.angle).ok()?,
                exit: match place.hangar {
                    Some(hangar) => Some(frame(hangar)?),
                    None => None,
                },
            })
        };
        let parked = (self.airfield).filter(|bones| {
            build
                .parking
                .is_some_and(|parking| airfield(bones, parking).is_some())
        });
        let places: Option<Vec<PlaceData>> =
            parked.and_then(|bones| bones.places.iter().map(place).collect());
        Some(ProductionData {
            queue,
            exit: match helipad {
                Some(helipad) => frame(helipad),
                None => exit.and_then(|exit| frame(exit.create)),
            },
            rally: exit.and_then(|exit| frame(exit.rally)),
            gathers: exit.is_some_and(|exit| exit.starts_gatherers),
            free: Vec::new(),
            places: places.unwrap_or_default(),
            doors: NonZeroU8::new(build.doors.count).map(|count| DoorsData {
                count,
                opening_ms: build.doors.opening_ms,
                open_ms: build.doors.open_ms,
                closing_ms: build.doors.closing_ms,
            }),
        })
    }
}

/// The point `point` of an object's frame, the game's axes, in the engine's, none past what the
/// engine holds.
pub(crate) fn frame(point: [f32; 2]) -> Option<FramePoint> {
    let [x, y] = point.map(|axis| game_float::to_num(axis).ok());
    FramePoint::new(axes::ground([x?, y?])?)
}

/// The `airfield` of `bones` and of `parking`: each place's prep point and runway, each
/// runway's start and end, in the engine's frame, its approach at its `ApproachHeight`, past
/// each runway's end by `APPROACH_PAST` of its length, and its heal, its `HealAmountPerSecond`,
/// none of 0 or less; none when a point, the height or the heal is past what the engine holds,
/// so its production makes no unit at a place either.
pub(super) fn airfield(bones: &AirfieldBones, parking: IniParking) -> Option<AirfieldData> {
    let places = bones.places.iter().map(|place| {
        Some(AirfieldPlace {
            prep: frame(place.prep)?,
            runway: place.runway,
        })
    });
    let runways = bones.runways.iter().map(|&[start, end]| {
        Some(RunwayData {
            start: frame(start)?,
            end: frame(end)?,
        })
    });
    let heal = match game_float::to_num(parking.heal).ok()? {
        heal if heal > Num::ZERO => Some(heal),
        _ => None,
    };
    Some(AirfieldData {
        places: places.collect::<Option<_>>()?,
        runways: runways.collect::<Option<_>>()?,
        approach: ApproachData {
            height: game_float::to_num(parking.approach_height).ok()?,
            past: APPROACH_PAST,
        },
        heal,
        docks: None,
    })
}
