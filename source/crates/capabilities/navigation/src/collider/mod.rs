use bevy_ecs::entity::Entity;
use campfire_geometry::{Placed, Shape};
use campfire_math::{Direction, Distance, Num, Vec3};
use campfire_sim::StableId;
use campfire_units::{Layer, Surfaces};
use campfire_values::Team;

use crate::blocking::Bearing;
use crate::body_index::{BodyIndex, IndexedBody};
use crate::body_layers::BodyLayers;
use crate::collider::contact::{Contact, ContactBodies};
use crate::gait::Stepping;
use crate::walker::Walker;

pub(crate) mod contact;

/// A living walker's body as collision sees it, a circle: where it stands, its radius, and its
/// room's reach, which a body that stands keeps from it (04-capabilities/navigation.md, A walker's
/// body and its room are apart), its layers and the group the broadphase sorts it in, one for every
/// two layers on which bodies may meet, whether it tramples, as a trampler passes through each
/// trampled static body (04-capabilities/navigation.md, A type's static body may be trampled), the
/// surfaces it moves on, which make its kind of walker, whether it walks now, to a destination,
/// and whether it passes through another that passes, as a worker in its gather loop or a body of a
/// passing layer does; its weight against another walker it parts from, and, for a unit that
/// drives, the way it faces, the one way it may be pushed; its team; whether it leaves its
/// producer, passing through its team's units (04-capabilities/navigation.md, A new unit leaves its
/// exit); the unit it passes through, either way, if any: the one its walk goes into
/// (04-capabilities/navigation.md, A walker passes through the unit it walks into), else the
/// container that let it out while their bodies overlap (04-capabilities/navigation.md, A container
/// stands still for the riders it lets out); the way it faces as it walks this tick, none for one
/// that stands; its facing where it steps, as two walkers that step another way pass through each
/// other; and whether a static body parted it this tick, which pins it against the other walkers. A
/// unit that cannot walk, such as a tower or a building, is no collider: it is never pushed, and a
/// walker meets it as `Other::Fixed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Collider {
    pub id: StableId,
    pub(crate) entity: Entity,
    pub(crate) point: Vec3,
    pub radius: Num,
    pub(crate) room: Num,
    pub(crate) layers: BodyLayers,
    pub(crate) group: Layer,
    pub(crate) tramples: bool,
    pub(crate) surfaces: Surfaces,
    pub(crate) walking: bool,
    pub(crate) passing: bool,
    pub(crate) weight: Num,
    pub(crate) way: Option<Direction<2>>,
    pub(crate) team: Option<Team>,
    pub(crate) leaving: bool,
    pub(crate) ignores: Option<StableId>,
    pub(crate) going: Option<Direction<2>>,
    pub(crate) stepping: Stepping,
    pub(crate) pinned: bool,
}

/// What a walker parts from: another walker, which may move too, or a body that stands, as the
/// static index holds it, which never moves.
#[derive(Debug)]
enum Other<'a> {
    Walker(&'a mut Collider),
    Fixed(&'a IndexedBody),
}

/// A pass of collision over a tick's contacts: one of the early ones, in which a unit that drives
/// moves only along its facing, or the last, in which it may be pushed off it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pass {
    Early,
    Last,
}

/// How one body lies from another that it overlaps: the offset to it along x and z, and the two
/// radii together, in bits of a `Num`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Overlap {
    dx: i128,
    dz: i128,
    reach: i128,
}

impl Overlap {
    /// How the body at `to` lies from the one at `from`, of `reach` together, when they overlap.
    fn of(from: Vec3, to: Vec3, reach: Num) -> Option<Self> {
        let [dx, dz] = from.ground_offset_bits(to);
        let reach = i128::from(reach.to_bits());
        (dx * dx + dz * dz < reach * reach).then_some(Self { dx, dz, reach })
    }

    /// The offset that parts the two along the line between them, until their centers lie the
    /// reach apart, each coordinate rounded away from zero; along x for two on one spot.
    fn change(self) -> [i128; 2] {
        let Self { dx, dz, reach } = self;
        match Direction::of([dx, dz]) {
            None => [reach, 0],
            Some(direction) => {
                let parted = direction.scaled_away(reach);
                [0, 1].map(|axis| parted[axis] - [dx, dz][axis])
            }
        }
    }
}

impl Collider {
    /// The passes collision makes over a tick's contacts at most, each parting the pairs the
    /// passes before it left overlapping, as a crowd chains its contacts: 8, as two walkers
    /// wedged between two static bodies part across the wedge by a little each pass, and the
    /// proving match's trained units at its barracks need more than 4. The last lets a unit that
    /// drives be pushed off its facing, as two side by side part no other way
    /// (04-capabilities/navigation.md, Collision leaves no overlap).
    pub(crate) const PASSES: usize = 8;

    /// The share of a pair's reach, the two radii, it may still overlap by past the passes and
    /// count as parted: a 64th, as a chain of contacts shrinks its overlaps with each pass and
    /// never reaches none.
    const SLACK: i128 = 64;

    /// The reach within which collision looks for a body's contacts, as a share of its radius:
    /// 5/4, so a pass that moves a body into one it did not touch as the stage began parts the two
    /// in the passes after it.
    const SPACE: [i64; 2] = [5, 4];

    /// Whether it and `other` pass through each other: one leaves its producer, and the two are of
    /// its team.
    pub(crate) fn passes(&self, other: &Self) -> bool {
        (self.leaving || other.leaving) && self.team.is_some() && self.team == other.team
    }

    /// Its kind of walker, of its body's radius.
    pub(crate) const fn walker(&self) -> Walker {
        Walker {
            layer: self.layers.own(),
            radius: Distance::new(self.radius).expect("a collider's radius is a body's"),
            tramples: self.tramples,
            surfaces: self.surfaces,
        }
    }

    /// Whether it overlaps a body of `statics` it meets, by its room's reach.
    pub(crate) fn in_static(&self, statics: &BodyIndex) -> bool {
        statics.any_near(self.walker(), self.point, self.room, |body| {
            self.overlaps_fixed(body)
        })
    }

    /// The reach within which collision looks for its contacts with other walkers.
    pub(crate) const fn space(&self) -> Num {
        Self::spaced(self.radius)
    }

    /// The reach within which collision looks for its contacts with the bodies that stand.
    pub(crate) const fn fixed_space(&self) -> Num {
        Self::spaced(self.room)
    }

    /// The reach of contacts of a body of `reach`.
    const fn spaced(reach: Num) -> Num {
        let [times, per] = Self::SPACE;
        Num::from_bits(reach.to_bits() * times / per)
    }

    /// Whether `other`, a body whose own reach of contacts is `space`, lies within `own`, its
    /// reach of contacts: for a box, its reach overlaps the box; for a circle, the two reaches
    /// meet. A walker's reach is its `space`, and a body that stands has its bound for one, so a
    /// walker comes near it only where the walker's own reach meets it.
    fn near(&self, own: Num, other: Placed, space: Num) -> bool {
        match other.shape {
            Shape::Box(body) => body.push_out(other.position, self.point, own).is_some(),
            Shape::Circle(_) => {
                let [dx, dz] = self.point.ground_offset_bits(other.position);
                let space = i128::from(own.to_bits() + space.to_bits());
                dx * dx + dz * dz < space * space
            }
        }
    }

    /// Whether it and the walker `other` may part and lie within each other's reach of contacts.
    pub(crate) fn near_walker(&self, other: &Self) -> bool {
        self.may_separate(other)
            && self.near(self.space(), Placed::point(other.point), other.space())
    }

    /// Whether it and `body`, which stands, may part and lie within each other's reach of
    /// contacts.
    pub(crate) fn near_fixed(&self, body: &IndexedBody) -> bool {
        self.may_part_from(body) && self.near(self.fixed_space(), body.placed(), body.shape.bound())
    }

    /// Pushes the two colliders of each of `contacts` apart along the line between them, on the
    /// ground plane, until their centers lie the sum of their radii apart, each coordinate of that
    /// offset rounded away from zero past the direction's own rounding, so they end touching or
    /// apart, less than a bit past it on each axis: in order, each contact seeing the pushes of
    /// those before it, in passes until one parts no pair or `PASSES` are made, then those of a
    /// walker and a static body once more, so a static body, which never moves, has the last word
    /// and no later push leaves a walker in it; a walker a static body parted holds against a
    /// walker that would share the overlap for the rest of the tick, so a pair beside a wall parts
    /// at once, not by halves; the count of contacts that still overlap deeper than `SLACK` of
    /// their reach, as a chain of walkers shrinks its overlaps with each pass and never ends them.
    /// A walker that went into the other this tick, within 45° of the way it faces, and not the
    /// other into it, takes the whole overlap, so no walker slides another across its way
    /// (04-capabilities/navigation.md, A unit outside the cone neither blocks nor pushes); else a
    /// unit that walks into one that stands takes it, so no unit shoves another aside; two that
    /// both walk, or both stand, share it, each by the other's weight over the two's, the higher id
    /// taking the odd bits; one that may not be pushed leaves the whole overlap to the other; a
    /// unit that drives moves only along its facing, and the other takes the rest. Two on one spot
    /// part along x, the higher id towards +x. A contact `crushing` marks, by its place, is one of
    /// a crusher and a unit it drives through, which no pass parts (04-capabilities/navigation.md,
    /// A type may crush).
    pub(crate) fn resolve(
        colliders: &mut [Self],
        contacts: &[Contact],
        crushing: &[bool],
    ) -> usize {
        debug_assert!(colliders.is_sorted_by_key(|collider| collider.id));
        debug_assert_eq!(contacts.len(), crushing.len(), "a mark for each contact");
        let parted = || {
            contacts
                .iter()
                .zip(crushing)
                .filter(|&(_, &crushing)| !crushing)
                .map(|(contact, _)| contact)
        };
        for pass in 0..Self::PASSES {
            let pass = if pass + 1 == Self::PASSES {
                Pass::Last
            } else {
                Pass::Early
            };
            let mut moved = false;
            for contact in parted() {
                moved |= Self::part_contact(colliders, contact, pass);
            }
            if !moved {
                break;
            }
        }
        let statics = |contact: &&Contact| matches!(contact.bodies, ContactBodies::Static { .. });
        for contact in parted().filter(statics) {
            let _ = Self::part_contact(colliders, contact, Pass::Last);
        }
        parted()
            .filter(|contact| Self::deep(colliders, contact))
            .count()
    }

    /// Whether the bodies of `contact` overlap by more than `SLACK` of their reach, and do not
    /// pass through each other.
    fn deep(colliders: &[Self], contact: &Contact) -> bool {
        match contact.bodies {
            ContactBodies::Walkers { first, second } => {
                let (one, two) = (&colliders[first], &colliders[second]);
                !one.passes(two)
                    && one.overlap(two).is_some_and(|Overlap { dx, dz, reach }| {
                        let close = reach - reach / Self::SLACK;
                        dx * dx + dz * dz < close * close
                    })
            }
            ContactBodies::Static { walker, body } => {
                let walker = &colliders[walker];
                if !walker.may_part_from(&body) {
                    return false;
                }
                match body.shape {
                    Shape::Box(boxed) => {
                        let moved = boxed.push_out(body.position, walker.point, walker.room);
                        moved.is_some_and(|moved| {
                            let slack = i128::from(walker.room.to_bits()) / Self::SLACK;
                            let [dx, dz] = [moved.x - walker.point.x, moved.z - walker.point.z]
                                .map(|along| i128::from(along.to_bits()));
                            dx * dx + dz * dz > slack * slack
                        })
                    }
                    Shape::Circle(_) => {
                        walker
                            .overlap_fixed(&body)
                            .is_some_and(|Overlap { dx, dz, reach }| {
                                let close = reach - reach / Self::SLACK;
                                dx * dx + dz * dz < close * close
                            })
                    }
                }
            }
        }
    }

    /// Parts the bodies of `contact`, unless they overlap no more or pass through each other;
    /// whether they did. A unit that drives may be pushed off its facing only on the last pass.
    fn part_contact(colliders: &mut [Self], contact: &Contact, pass: Pass) -> bool {
        match contact.bodies {
            ContactBodies::Walkers { first, second } => {
                debug_assert!(first < second);
                let (head, tail) = colliders.split_at_mut(second);
                head[first].part(Other::Walker(&mut tail[0]), pass)
            }
            ContactBodies::Static { walker, body } => {
                colliders[walker].part(Other::Fixed(&body), pass)
            }
        }
    }

    /// Parts it from `other`, unless they overlap no more or pass through each other; whether
    /// they did. It is the lower by stable id of two walkers. A body that stands never moves, so
    /// the walker takes the whole overlap, and holds against the other walkers for the rest of
    /// the tick. A unit that drives may be pushed off its facing only on the last pass.
    fn part(&mut self, other: Other<'_>, pass: Pass) -> bool {
        match other {
            Other::Walker(other) => {
                if !self.overlaps(other) || self.passes(other) {
                    return false;
                }
                self.separate(other, pass);
            }
            Other::Fixed(body) => {
                if !self.overlaps_fixed(body) {
                    return false;
                }
                self.separate_fixed(body, pass);
                self.pinned = true;
            }
        }
        true
    }

    /// Marks in `among`, by place, each of `colliders` that passes through a unit of its team it
    /// overlaps among `contacts`: one that leaves its producer and is not marked has cleared
    /// them.
    pub(crate) fn passing_through(colliders: &[Self], contacts: &[Contact], among: &mut Vec<bool>) {
        among.clear();
        among.resize(colliders.len(), false);
        for contact in contacts {
            if let ContactBodies::Walkers { first, second } = contact.bodies
                && colliders[first].passes(&colliders[second])
                && colliders[first].overlaps(&colliders[second])
            {
                among[first] = true;
                among[second] = true;
            }
        }
    }

    /// Marks in `beside`, by place, each of `colliders`, sorted by stable id, whose body overlaps
    /// that of the unit it passes through, on one layer: a walker, or a body of `statics`, as a
    /// worker stands inside its dock.
    pub(crate) fn beside_ignored(colliders: &[Self], statics: &BodyIndex, beside: &mut Vec<bool>) {
        debug_assert!(colliders.is_sorted_by_key(|collider| collider.id));
        beside.clear();
        beside.extend(colliders.iter().map(|one| {
            let Some(id) = one.ignores else {
                return false;
            };
            let Ok(at) = colliders.binary_search_by_key(&id, |other| other.id) else {
                return statics.any_near(one.walker(), one.point, one.fixed_space(), |body| {
                    body.id == id && body.layers.holds(one.layers.own()) && one.covers(body)
                });
            };
            let other = &colliders[at];
            one.layers.meets(other.layers)
                && Overlap::of(one.point, other.point, one.radius + other.radius).is_some()
        }));
    }

    /// Whether its body and the walker `other`'s overlap on the ground plane, exactly: touching
    /// is not overlap. Two of other layers have no contact, nor two that both pass.
    pub(crate) fn overlaps(&self, other: &Self) -> bool {
        self.overlap(other).is_some()
    }

    /// Whether its body overlaps `body`, which stands, on the ground plane, exactly: touching is
    /// not overlap.
    pub(crate) fn overlaps_fixed(&self, body: &IndexedBody) -> bool {
        self.may_part_from(body) && self.covers(body)
    }

    /// Whether its room overlaps `body`'s shape on the ground plane, exactly, whatever their
    /// layers and whether it walks into the body.
    fn covers(&self, body: &IndexedBody) -> bool {
        match body.shape {
            Shape::Box(boxed) => boxed
                .push_out(body.position, self.point, self.room)
                .is_some(),
            Shape::Circle(_) => {
                Overlap::of(self.point, body.position, self.room + body.shape.bound()).is_some()
            }
        }
    }

    /// Whether the two walkers may separate: they stand on one layer, not both pass, neither
    /// walks into the other, and they do not step another way, which pass through each other a
    /// moment (04-capabilities/navigation.md, Walkers that step pass those that step another
    /// way).
    fn may_separate(&self, other: &Self) -> bool {
        let crossing = (self.walking && other.walking) && self.stepping.crosses(other.stepping);
        self.layers.meets(other.layers)
            && !(self.passing && other.passing)
            && self.ignores != Some(other.id)
            && other.ignores != Some(self.id)
            && !crossing
    }

    /// Whether it may part from `body`, which stands: they are of one layer, and it does not
    /// walk into the body.
    fn may_part_from(&self, body: &IndexedBody) -> bool {
        body.layers.holds(self.layers.own()) && self.ignores != Some(body.id)
    }

    /// How `other` lies from `self`, two walkers, when the two overlap and may part, in bits of a
    /// `Num`: a position and a radius are within 2⁴⁵ bits, so squares fit i128.
    fn overlap(&self, other: &Self) -> Option<Overlap> {
        if !self.may_separate(other) {
            return None;
        }
        Overlap::of(self.point, other.point, self.radius + other.radius)
    }

    /// How it and `body`, a circle that stands, lie, when the two overlap and may part: from the
    /// lower by stable id to the other, as two walkers lie, so two on one spot part the same way.
    fn overlap_fixed(&self, body: &IndexedBody) -> Option<Overlap> {
        if !self.may_part_from(body) {
            return None;
        }
        let (from, to) = if self.id < body.id {
            (self.point, body.position)
        } else {
            (body.position, self.point)
        };
        Overlap::of(from, to, self.room + body.shape.bound())
    }

    fn separate(&mut self, other: &mut Self, pass: Pass) {
        let Some(overlap) = self.overlap(other) else {
            return;
        };
        let change = overlap.change();
        let went = (self.went_into(other), other.went_into(self));
        let moves = if went.0 != went.1 {
            went
        } else if self.walking != other.walking {
            (self.walking, other.walking)
        } else if self.pinned != other.pinned {
            (!self.pinned, !other.pinned)
        } else {
            (true, true)
        };
        let (own, others) = (self.weight.to_bits(), other.weight.to_bits());
        let mut back = change.map(|along| match moves {
            (true, true) => i128::from(others) * along / i128::from(own + others),
            (true, false) => along,
            _ => 0,
        });
        let mut ahead = [0, 1].map(|axis| change[axis] - back[axis]);
        let held = |way: Option<Direction<2>>| way.filter(|_| pass == Pass::Early);
        let ways = (held(self.way), held(other.way));
        if let Some(way) = ways.0 {
            back = Self::along(&way, back);
            if moves.1 && ways.1.is_none() {
                ahead = [0, 1].map(|axis| change[axis] - back[axis]);
            }
        }
        if let Some(way) = ways.1 {
            ahead = Self::along(&way, ahead);
            if moves.0 && ways.0.is_none() {
                back = [0, 1].map(|axis| change[axis] - ahead[axis]);
            }
        }
        self.point = Self::moved(self.point, back.map(|along| -along));
        other.point = Self::moved(other.point, ahead);
    }

    /// Moves it out of `body`, which stands and takes none of the overlap: out of a box by the
    /// box's nearest edge; from a circle along the line between the two, as from a walker that
    /// does not move, a unit that drives only along its facing but on the last pass.
    fn separate_fixed(&mut self, body: &IndexedBody, pass: Pass) {
        if let Shape::Box(boxed) = body.shape {
            if let Some(moved) = boxed.push_out(body.position, self.point, self.room) {
                self.point = moved;
            }
            return;
        }
        let Some(overlap) = self.overlap_fixed(body) else {
            return;
        };
        let change = overlap.change();
        let push = match self.way.filter(|_| pass == Pass::Early) {
            Some(way) => Self::along(&way, change),
            None => change,
        };
        // The change parts the lower from the higher by stable id, so the walker goes back
        // along it as the lower, and ahead as the higher.
        let by = if self.id < body.id {
            push.map(|along| -along)
        } else {
            push
        };
        self.point = Self::moved(self.point, by);
    }

    /// Whether it went into `other` this tick: it walks, and `other` lies within 45° of the way it
    /// faces, which a walker's step goes within 11.25° of.
    fn went_into(&self, other: &Self) -> bool {
        self.going.is_some_and(|way| {
            Bearing::of(&way, self.point.ground_offset_bits(other.point)).in_cone()
        })
    }

    /// `push`, in bits along x and z, along `way` alone: its part along the way, rounded to
    /// nearest.
    fn along(way: &Direction<2>, push: [i128; 2]) -> [i128; 2] {
        let length = way.along(push);
        let scaled = way.scaled_away(length.abs());
        if length < 0 {
            scaled.map(|axis| -axis)
        } else {
            scaled
        }
    }

    /// `point` moved by `by` bits along x and z; its height stays.
    fn moved(point: Vec3, by: [i128; 2]) -> Vec3 {
        let bits = |along: i128| i64::try_from(along).expect("a push is shorter than two radii");
        Vec3::new(
            Num::from_bits(point.x.to_bits() + bits(by[0])),
            point.y,
            Num::from_bits(point.z.to_bits() + bits(by[1])),
        )
    }
}

#[cfg(test)]
mod tests;
