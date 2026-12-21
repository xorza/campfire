use bevy_ecs::entity::Entity;
use campfire_geometry::Bounds;
use campfire_math::{Direction, Distance, Num, Vec3};
use campfire_navigation::{GroupBox, GroupMember, Party, PartyKey};
use campfire_players::DroppedOrders;
use campfire_sim::StableId;
use campfire_units::GroundPoint;

use crate::formation::{FormationKey, FormationPlace};
use crate::order_drop_cause::OrderDropCause;
use crate::unit_order::UnitOrder;
use crate::waypoints::Waypoints;

/// The walking units of one order of a group, each with what its order reads of it, by stable
/// id: a scratch the check keeps, filled for each such order.
#[derive(Debug, Default)]
pub(crate) struct OrderGroup {
    movers: Vec<Mover>,
    /// The points of each mover's path after the orders checked before a waypoint's, by its place
    /// among `movers`, as `paths_after` finds them.
    paths: Vec<Option<usize>>,
    /// Each mover's entity and place among `movers`, by entity.
    places: Vec<(Entity, usize)>,
}

/// A walking unit of a group's order: its entity, where it stands, its step, whether it flies,
/// its body's radius, its place in a formation, and the points of its path, none off a move.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Mover {
    pub(crate) id: StableId,
    pub(crate) entity: Entity,
    pub(crate) position: Vec3,
    pub(crate) step: Num,
    pub(crate) flies: bool,
    pub(crate) radius: Num,
    pub(crate) formation: Option<FormationPlace>,
    pub(crate) path: Option<usize>,
}

/// What a group's order does: walks, appends a waypoint, scatters or makes or breaks a
/// formation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GroupOrder {
    Walk { goal: GroupGoal, walk: GroupWalk },
    Waypoint { goal: GroupGoal },
    Scatter { radii: u8 },
    Formation { key: FormationKey },
}

/// Where a group's walk or waypoint goes: its point, and how many of its body's radii each unit's
/// offset at the point reaches at most, none for its whole offset (04-capabilities/navigation.md,
/// A group's offset reaches a few of its unit's radii).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GroupGoal {
    pub(crate) to: GroundPoint,
    pub(crate) offset_radii: Option<u8>,
}

impl GroupGoal {
    /// `mover` as a member of the group, its offset's reach its radii of its body's radius.
    fn member(self, mover: &Mover) -> GroupMember {
        let reach = self.offset_radii.map(|radii| {
            let reach = mover.radius * Num::int(i64::from(radii));
            Distance::new(reach).expect("a radius is at least 0")
        });
        GroupMember {
            position: mover.position,
            reach,
        }
    }
}

/// How a group's walk walks: as a move, or as an attack-move, whose units' scans look on the way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GroupWalk {
    Move,
    AttackMove,
}

impl GroupWalk {
    /// The order of one unit to walk to `x`, `z` so, as one of `party` when a group walks, at
    /// most at `pace` on a formation's move.
    fn order(self, x: Num, z: Num, party: Option<Party>, pace: Option<Distance>) -> UnitOrder {
        match self {
            Self::Move => UnitOrder::Move { x, z, party, pace },
            Self::AttackMove => {
                debug_assert_eq!(pace, None, "only a move walks at a formation's pace");
                UnitOrder::AttackMove { x, z, party }
            }
        }
    }
}

impl OrderGroup {
    /// Starts the group of the next order.
    pub(crate) fn clear(&mut self) {
        self.movers.clear();
    }

    pub(crate) fn push(&mut self, mover: Mover) {
        self.movers.push(mover);
    }

    pub(crate) const fn is_empty(&self) -> bool {
        self.movers.is_empty()
    }

    /// The orders of `order` to the group, which holds a unit, into `checked`, after the tick's
    /// orders checked before it, within `bounds`, a group's walk as one party of `key`; each unit
    /// it refuses goes in `dropped`, and each it orders takes the order.
    pub(crate) fn order(
        &mut self,
        order: GroupOrder,
        key: PartyKey,
        bounds: Bounds,
        checked: &mut Vec<(Entity, UnitOrder)>,
        dropped: &mut DroppedOrders<OrderDropCause>,
    ) {
        debug_assert!(!self.is_empty(), "a group's order has a unit");
        match order {
            GroupOrder::Walk { goal, walk } => {
                dropped.take();
                self.walk(goal, walk, key, bounds, checked);
            }
            GroupOrder::Waypoint { goal } => self.waypoint(goal, bounds, checked, dropped),
            GroupOrder::Scatter { radii } => {
                dropped.take();
                self.scatter(radii, checked);
            }
            GroupOrder::Formation { key } => {
                dropped.take();
                self.formation(key, checked);
            }
        }
    }

    /// A move or an attack-move to `goal`: a lone unit walks to it; a group walks as one party, each
    /// unit to its goal by the group's box; a move of units that all hold one formation, each that
    /// does not fly, two or more, sends each of those to the goal by its offset at the least of
    /// their steps (04-capabilities/control.md, A formation keeps its offsets at its slowest pace).
    fn walk(
        &self,
        goal: GroupGoal,
        walk: GroupWalk,
        key: PartyKey,
        bounds: Bounds,
        checked: &mut Vec<(Entity, UnitOrder)>,
    ) {
        let GroundPoint { x, z } = goal.to;
        if let &[Mover { entity, .. }] = self.movers.as_slice() {
            checked.push((entity, walk.order(x, z, None, None)));
            return;
        }
        let point = bounds.clamp_ground([x, z]);
        let group = GroupBox::of(self.movers.iter().map(|mover| mover.position)).expect("a group");
        let pace = match walk {
            GroupWalk::Move => self.formation_pace(),
            GroupWalk::AttackMove => None,
        };
        for mover in &self.movers {
            let place = mover.formation.filter(|_| pace.is_some() && !mover.flies);
            let [x, z] = match place {
                Some(place) => {
                    bounds.clamp_ground([point[0] + place.offset[0], point[1] + place.offset[1]])
                }
                None => group.goal_of(goal.member(mover), point, bounds),
            };
            let party = Party {
                key,
                goal: bounds.ground_point(point, mover.position),
            };
            checked.push((mover.entity, walk.order(x, z, Some(party), place.and(pace))));
        }
    }

    /// The least step of the units that do not fly, when they are two or more and all hold one
    /// formation, as `AIGroup::recompute` takes its slowest member's speed; else none.
    fn formation_pace(&self) -> Option<Distance> {
        let mut walkers = self.movers.iter().filter(|mover| !mover.flies);
        let first = walkers.next()?;
        let key = first.formation?.key;
        let mut least = first.step;
        let mut count = 1_usize;
        for mover in walkers {
            if mover.formation.map(|place| place.key) != Some(key) {
                return None;
            }
            least = least.min(mover.step);
            count += 1;
        }
        (count >= 2).then(|| Distance::new(least).expect("a step is at least 0"))
    }

    /// A waypoint to `goal`: each unit's point keeps its offset from the group's box's center, a
    /// lone unit's is the goal's (04-capabilities/control.md, A group's waypoint keeps each unit's
    /// offset); a unit whose path, after the tick's orders before it, holds the most points drops
    /// it.
    fn waypoint(
        &mut self,
        goal: GroupGoal,
        bounds: Bounds,
        checked: &mut Vec<(Entity, UnitOrder)>,
        dropped: &mut DroppedOrders<OrderDropCause>,
    ) {
        let GroundPoint { x, z } = goal.to;
        let group = GroupBox::of(self.movers.iter().map(|mover| mover.position)).expect("a group");
        let point = bounds.clamp_ground([x, z]);
        let lone = self.movers.len() == 1;
        self.paths_after(checked);
        for (mover, &path) in self.movers.iter().zip(&self.paths) {
            if path == Some(Waypoints::MAX) {
                dropped.refuse(Some(mover.id), OrderDropCause::PathFull);
                continue;
            }
            let [x, z] = if lone {
                [x, z]
            } else {
                group.kept_goal(goal.member(mover), point, bounds)
            };
            checked.push((mover.entity, UnitOrder::Waypoint { x, z }));
            dropped.take();
        }
    }

    /// The points each mover's path, of `path` points as the tick began, holds after the tick's
    /// orders in `checked`, none off a move, into `paths`: a move starts a path of none, a
    /// waypoint adds one to a path or starts a move of none, an exit, an evacuation or a formation
    /// keep it, and any other order drops it. One pass over `checked` serves every mover.
    fn paths_after(&mut self, checked: &[(Entity, UnitOrder)]) {
        self.places.clear();
        let places = self.movers.iter().enumerate();
        self.places
            .extend(places.map(|(at, mover)| (mover.entity, at)));
        self.places.sort_unstable();
        self.paths.clear();
        self.paths
            .extend(self.movers.iter().map(|mover| mover.path));
        for (unit, order) in checked {
            let Ok(found) = self
                .places
                .binary_search_by_key(unit, |&(entity, _)| entity)
            else {
                continue;
            };
            let path = &mut self.paths[self.places[found].1];
            *path = match order {
                UnitOrder::Waypoint { .. } => Some(path.map_or(0, |points| points + 1)),
                UnitOrder::Move { .. } => Some(0),
                UnitOrder::Exit { .. } | UnitOrder::Evacuate | UnitOrder::Formation { .. } => *path,
                _ => None,
            };
        }
    }

    /// A scatter: each unit, far ones from the center of their places first, moves `radii` of its
    /// body's radius away from it, a unit at the center along the first axis.
    fn scatter(&mut self, radii: u8, checked: &mut Vec<(Entity, UnitOrder)>) {
        let center = self.center();
        let offset = |at: Vec3| {
            [
                i128::from(at.x.to_bits()) - i128::from(center[0].to_bits()),
                i128::from(at.z.to_bits()) - i128::from(center[1].to_bits()),
            ]
        };
        let square = |[x, z]: [i128; 2]| x * x + z * z;
        self.movers
            .sort_by_key(|mover| std::cmp::Reverse(square(offset(mover.position))));
        // A step past twice the world's bound leaves the bounds wherever it starts, which take it.
        let most = i128::from(Vec3::BOUND.to_bits()) * 2;
        for mover in &self.movers {
            let length = (i128::from(mover.radius.to_bits()) * i128::from(radii)).min(most);
            let step = Direction::<2>::of(offset(mover.position))
                .map_or([length, 0], |away| away.scaled_away(length));
            let moved =
                |from: Num, by: i128| Num::saturating_from_bits(i128::from(from.to_bits()) + by);
            let order = UnitOrder::Move {
                x: moved(mover.position.x, step[0]),
                z: moved(mover.position.z, step[1]),
                party: None,
                pace: None,
            };
            checked.push((mover.entity, order));
        }
    }

    /// A formation: units that all hold one break it; else two or more make one of `key`, each
    /// at its offset from the center of their places, and one alone makes none.
    fn formation(&self, key: FormationKey, checked: &mut Vec<(Entity, UnitOrder)>) {
        let first = self.movers[0].formation.map(|place| place.key);
        let held = first.is_some()
            && self
                .movers
                .iter()
                .all(|mover| mover.formation.map(|place| place.key) == first);
        if held {
            for mover in &self.movers {
                checked.push((mover.entity, UnitOrder::Formation { place: None }));
            }
            return;
        }
        if self.movers.len() < 2 {
            return;
        }
        let [cx, cz] = self.center();
        for mover in &self.movers {
            let place = FormationPlace {
                key,
                offset: [mover.position.x - cx, mover.position.z - cz],
            };
            let order = UnitOrder::Formation { place: Some(place) };
            checked.push((mover.entity, order));
        }
    }

    /// The center of the units' places on the ground plane: each coordinate the mean of theirs,
    /// rounded toward negative infinity, as `getMinMaxAndCenter` takes it.
    fn center(&self) -> [Num; 2] {
        let count = i128::try_from(self.movers.len()).expect("a group's count fits");
        let mean = |axis: fn(&Mover) -> Num| {
            let sum: i128 = self
                .movers
                .iter()
                .map(|mover| i128::from(axis(mover).to_bits()))
                .sum();
            let mean = sum.div_euclid(count);
            Num::from_bits(i64::try_from(mean).expect("a mean of places is a place"))
        };
        [
            mean(|mover| mover.position.x),
            mean(|mover| mover.position.z),
        ]
    }
}
