use std::collections::{BTreeMap, BTreeSet};

use campfire_math::{Num, Vec3};
use campfire_mode::PlacedUnitData;
use campfire_navigation::RailLineData;
use campfire_units::MapPoint;

use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;

/// A waypoint of a map as its trains run on it: its name, its ground point, and the place of the
/// waypoint its first link leads to.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RailWaypoint<'a> {
    pub(crate) name: &'a str,
    pub(crate) at: [Num; 2],
    pub(crate) next: Option<usize>,
}

/// A train's engine or car a map places: its place among the map's units, its object, its ground
/// point, the point twice its half length behind it, where its next car stands, how far from there
/// that one may stand, and the side that owns it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MapRailcar<'a> {
    pub(crate) unit: usize,
    pub(crate) object: &'a IniObject,
    pub(crate) at: [Num; 2],
    pub(crate) behind: [Num; 2],
    pub(crate) reach: Num,
    pub(crate) side: &'a str,
}

/// The trains of a map, each on a rail line of its own (campaign.md, A train runs on its map's
/// waypoints).
#[derive(Debug, Default)]
pub(crate) struct MapTrains<'a> {
    pub(crate) lines: Vec<RailLineData>,
    /// Each train by its engine's place among the map's units.
    trains: BTreeMap<usize, MapTrain<'a>>,
}

/// A train: the place of its line, and its cars.
#[derive(Debug)]
struct MapTrain<'a> {
    rail: u32,
    cars: TrainCars<'a>,
}

/// The cars of a train: those the map places behind its engine, by their places among the map's
/// units, or the ones its engine makes, by their objects.
#[derive(Debug)]
enum TrainCars<'a> {
    Placed(Vec<usize>),
    Made(&'a [String]),
}

/// The units of a map and the team or side each is placed on, in their order.
#[derive(Debug, Default)]
pub(crate) struct SidedUnits<'a> {
    pub(crate) units: Vec<PlacedUnitData>,
    pub(crate) owners: Vec<&'a str>,
}

impl<'a> MapTrains<'a> {
    /// The trains of the engines among `railcars`, in their order: each on the line from the
    /// waypoint of `waypoints` nearest it on, by each waypoint's first link
    /// (`RailroadBehavior::loadTrackData`); none for an engine whose line has one point. Its cars,
    /// of an engine that names cars, are the placed ones behind it, each the nearest to the place
    /// behind the one before it, within twice that one's half length, of its side and of no train
    /// yet; or, with none there, those it names (`RailroadBehavior::createCarriages`).
    pub(crate) fn of(railcars: &[MapRailcar<'a>], waypoints: &[RailWaypoint<'_>]) -> Self {
        let mut made = Self::default();
        let mut hitched = BTreeSet::new();
        for engine in railcars {
            let railroad = engine.object.railroad().expect("a railcar runs on rails");
            if !railroad.locomotive {
                continue;
            }
            let Some(line) = Self::line(engine.at, waypoints) else {
                continue;
            };
            let mut cars = Vec::new();
            let mut last = *engine;
            while !railroad.cars.is_empty() {
                let hitch = Self::on_ground(last.behind);
                let near = |car: &&MapRailcar<'_>| {
                    let pulled = (car.object.railroad()).is_some_and(|car| !car.locomotive);
                    pulled
                        && !hitched.contains(&car.unit)
                        && car.side == last.side
                        && Self::on_ground(car.at).within_ground(hitch, last.reach)
                };
                let nearest = railcars.iter().filter(near).min_by_key(|car| {
                    let offset = Self::on_ground(car.at).ground_offset(hitch);
                    offset.length_squared_bits()
                });
                let Some(&car) = nearest else {
                    break;
                };
                hitched.insert(car.unit);
                cars.push(car.unit);
                last = car;
            }
            let cars = if cars.is_empty() {
                TrainCars::Made(&railroad.cars)
            } else {
                TrainCars::Placed(cars)
            };
            let rail = u32::try_from(made.lines.len()).expect("a map's trains fit u32");
            made.lines.push(line);
            made.trains.insert(engine.unit, MapTrain { rail, cars });
        }
        made
    }

    /// The map's `placed` units with each train's on its line, its cars in their order right after
    /// its engine, as the mode couples them (04-capabilities/navigation.md, A map's railcars couple
    /// by their order), those it makes by `make`, the unit of an object's name, at its engine's
    /// place and of its owner; those after one `make` knows none of are not made.
    pub(crate) fn line_up<E>(
        &self,
        placed: SidedUnits<'a>,
        mut make: impl FnMut(&str) -> Result<Option<PlacedUnitData>, E>,
    ) -> Result<SidedUnits<'a>, E> {
        let mut units: Vec<Option<PlacedUnitData>> = placed.units.into_iter().map(Some).collect();
        let mut lined = SidedUnits::default();
        let pulled = self.trains.values().flat_map(|train| match &train.cars {
            TrainCars::Placed(cars) => cars.as_slice(),
            TrainCars::Made(_) => &[],
        });
        let pulled: BTreeSet<usize> = pulled.copied().collect();
        for at in 0..units.len() {
            if pulled.contains(&at) {
                continue;
            }
            let mut take = |at: usize, rail: Option<u32>| {
                let unit = units[at].take().expect("a unit is of one train");
                lined.units.push(PlacedUnitData { rail, ..unit });
                lined.owners.push(placed.owners[at]);
            };
            let Some(train) = self.trains.get(&at) else {
                take(at, None);
                continue;
            };
            let rail = Some(train.rail);
            take(at, rail);
            match &train.cars {
                TrainCars::Placed(cars) => {
                    for &car in cars {
                        take(car, rail);
                    }
                }
                TrainCars::Made(objects) => {
                    let engine = lined.units.last().expect("an engine stands");
                    let (position, angle) = (engine.position, engine.angle);
                    for object in *objects {
                        let Some(car) = make(object)? else {
                            break;
                        };
                        lined.units.push(PlacedUnitData {
                            position,
                            angle,
                            rail,
                            ..car
                        });
                        lined.owners.push(placed.owners[at]);
                    }
                }
            }
        }
        Ok(lined)
    }

    /// The line of an engine at `at`, none of one point: from the waypoint nearest it, the first of
    /// two as near, to one of no link, or back to the first, which closes it, or to another it
    /// holds, where it ends. A waypoint whose name ends in `Station` is a stop, and one whose ends
    /// in `Tunnel` starts a covered stretch; one where the last stands is that one.
    fn line(at: [Num; 2], waypoints: &[RailWaypoint<'_>]) -> Option<RailLineData> {
        let at = Self::on_ground(at);
        let first = (0..waypoints.len()).min_by_key(|&place| {
            let offset = at.ground_offset(Self::on_ground(waypoints[place].at));
            (offset.length_squared_bits(), place)
        })?;
        let mut points: Vec<[Num; 2]> = Vec::new();
        let mut line = RailLineData {
            points: Vec::new(),
            closed: false,
            stops: Vec::new(),
            covered: Vec::new(),
        };
        let mut seen = BTreeSet::new();
        let mut next = Some(first);
        while let Some(at) = next {
            if !seen.insert(at) {
                line.closed = at == first;
                break;
            }
            let waypoint = waypoints[at];
            if points.last() != Some(&waypoint.at) {
                points.push(waypoint.at);
            }
            let place = u32::try_from(points.len() - 1).expect("a map's waypoints fit u32");
            let marks = [("Station", &mut line.stops), ("Tunnel", &mut line.covered)];
            for (ends, places) in marks {
                if waypoint.name.ends_with(ends) && places.last() != Some(&place) {
                    places.push(place);
                }
            }
            next = waypoint.next;
        }
        line.points = points.into_iter().map(MapPoint::Ground).collect();
        (line.points.len() > 1).then_some(line)
    }

    /// The point of the ground plane at `[x, z]`.
    const fn on_ground([x, z]: [Num; 2]) -> Vec3 {
        Vec3::new(x, Num::ZERO, z)
    }
}

#[cfg(test)]
mod tests;
