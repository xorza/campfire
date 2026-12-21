use std::cmp::Ordering;

use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Allow, Has, Or, With, Without};
use bevy_ecs::system::{Query, Res, SystemParam};
use campfire_declarations::{ById, ServerForm};
use campfire_geometry::{Metric, Placed, Shape, Volume};
use campfire_math::{Distance, Num, Vec3};
use campfire_players::OnMatch;
use campfire_script::LivingUnit;
use campfire_sim::{EntityIndex, Position, StableId, Unpredicted};
use campfire_units::{
    Body, BodyUnit, Dead, Disguise, Life, MatchDecks, MatchGround, UnitLife, UnitSight,
};
use campfire_values::{Block, Relation, Relations, TagSet, Team, UnitTags, UnitType};

use crate::action_range::ActionRange;
use crate::attack_aim::AttackAim;
use crate::range_fit::RangeFit;
use crate::rank_values::RankValues;
use crate::reach_book::ReachBook;

/// The units an attack may target: units with a life that live by `stats`' living test, whose
/// tags let them be targets, those a client holds and does not predict among them, where the
/// server last had them. Every capability that chooses or checks a target goes through it, so all
/// agree on what a valid target is, a client that does not hold an enemy's life among them. A
/// unit that hides is no target for a team that does not see it, as `S` tells: the server's form
/// by its vision, a predicting client's by the units it holds, as the server sends it none its
/// team does not see.
#[derive(SystemParam, Debug)]
pub struct Targets<'w, 's, S: UnitSight = ServerForm> {
    index: Res<'w, EntityIndex>,
    relations: OnMatch<'w, 's, Relations>,
    ground: Res<'w, MatchGround>,
    decks: Res<'w, MatchDecks>,
    reach: Res<'w, ReachBook>,
    lives: Option<Res<'w, ById<UnitType, Life>>>,
    disguises: Query<'w, 's, &'static Disguise, Allow<Unpredicted>>,
    seen: Query<'w, 's, <S as UnitSight>::Seen, Allow<Unpredicted>>,
    units: Query<
        'w,
        's,
        (
            &'static StableId,
            &'static Position,
            &'static Team,
            (
                Has<BodyUnit>,
                Option<&'static UnitType>,
                Option<&'static Life>,
            ),
            Option<&'static Body>,
            Option<&'static UnitTags>,
        ),
        // A unit of a body whose life a client does not hold, or one of a life: never a delivery
        // of no life, which a flight moves.
        (
            Or<(With<Life>, With<BodyUnit>)>,
            Without<Dead>,
            Allow<Unpredicted>,
        ),
    >,
}

/// A row of the units `Targets` holds.
type TargetRow<'a> = (
    &'a StableId,
    &'a Position,
    &'a Team,
    (bool, Option<&'a UnitType>, Option<&'a Life>),
    Option<&'a Body>,
    Option<&'a UnitTags>,
);

/// What an attack's aim names, as its attacker regards it: the unit, none for the ground, where
/// it lies, its body, its tags and the relation a weapon's filter selects it by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AimedTarget {
    pub unit: Option<StableId>,
    pub position: Vec3,
    pub shape: Shape,
    pub tags: TagSet,
    pub relation: Relation,
}

impl AimedTarget {
    pub const fn placed(self) -> Placed {
        Placed::new(self.position, self.shape)
    }

    /// What a weapon's filter selects it by.
    pub const fn selected(self) -> (Relation, TagSet) {
        (self.relation, self.tags)
    }
}

impl<S: UnitSight> Targets<'_, '_, S> {
    /// What `aim` names when a unit of `team` may attack it: a living enemy; a living unit that may
    /// be a target, which a forced aim regards as hostile whatever its team; or the ground's point,
    /// a target of no body and no tags regarded as hostile (04-capabilities/combat.md, A forced
    /// attack regards its target as an enemy).
    pub fn aimed(&self, team: Team, aim: AttackAim) -> Option<AimedTarget> {
        let of = |unit: LivingUnit, relation| AimedTarget {
            unit: Some(unit.id),
            position: unit.position,
            shape: unit.shape,
            tags: unit.tags,
            relation,
        };
        match aim {
            AttackAim::Enemy(unit) => self
                .enemy(team, unit)
                .map(|unit| of(unit, self.relation(team, unit.team))),
            AttackAim::Forced(unit) => self
                .target_for(team, unit)
                .map(|unit| of(unit, Relation::Hostile)),
            AttackAim::Ground(at) => {
                let (relation, tags) = AttackAim::GROUND;
                Some(AimedTarget {
                    unit: None,
                    position: at,
                    shape: Shape::POINT,
                    tags,
                    relation,
                })
            }
        }
    }

    /// `target`, when it is a living unit `team` may attack: of a team it may attack, and, of a
    /// disguise, of a disguise's team it may attack too (04-capabilities/vision.md, A disguise is a
    /// look and a pass), that does not hide from `team` (04-capabilities/vision.md, A hiding unit
    /// is no target for those it hides from).
    pub fn enemy(&self, team: Team, target: StableId) -> Option<LivingUnit> {
        let entity = self.index.get(target)?;
        let unit = self.target_at(entity)?;
        let looks = self
            .disguises
            .get(entity)
            .map_or(unit.team, |disguise| disguise.team);
        let may = |of| self.relation(team, of).may_attack();
        (may(unit.team) && may(looks) && !self.hides_from(entity, team)).then_some(unit)
    }

    /// Whether the unit of `entity` hides from `team`: its tags hide it, and `S` tells that `team`
    /// does not see it, as Zero Hour's `getAbleToAttackSpecificObject` refuses a stealthed victim
    /// its attacker's side has not detected, whoever ordered the attack; one no stage has told of
    /// hides from none (04-capabilities/vision.md, A hiding unit is no target for those it hides
    /// from).
    fn hides_from(&self, entity: Entity, team: Team) -> bool {
        let tags = self.units.get(entity).ok().and_then(|row| row.5);
        let sees = (self.seen.get(entity).ok()).and_then(|seen| S::sees(seen, team));
        Self::hides(tags, sees)
    }

    /// Whether a unit of `tags` that a team `sees`, as `UnitSight::sees` tells, hides from that
    /// team: its tags hide it and the team does not see it. This is the one rule of a hiding
    /// target, which a script's cast reads too.
    pub fn hides(tags: Option<&UnitTags>, sees: Option<bool>) -> bool {
        tags.is_some_and(|tags| tags.properties.is_hidden()) && sees == Some(false)
    }

    pub fn metric(&self) -> Metric {
        self.ground.metric()
    }

    /// How `of` regards `other`.
    pub fn relation(&self, of: Team, other: Team) -> Relation {
        self.relations.get().between(of, other)
    }

    /// Whether `range` from the body `from` reaches `target`: within range in the map's metric,
    /// exactly, from each body as the mode's `[reach]` measures it.
    pub fn reaches(&self, from: Placed, range: Distance, target: &LivingUnit) -> bool {
        let target = Placed::new(target.position, target.shape);
        let [from, target] = [from, target].map(|body| self.reach.from().measured(body));
        self.ground.metric().reaches(from, range, target)
    }

    /// How the volume `to` lies from the volume `from` against the range and the minimum range
    /// of `values`, exactly, from each body as the mode's `[reach]` measures it, and the line from
    /// `from`'s top to `to`'s center against the ground, when `values` need it clear: beyond a
    /// range of meters, or past the ground's line, nearer than the minimum, or within its reach
    /// (04-capabilities/combat.md, A blocked target is out of reach).
    pub fn reach(&self, from: Volume, values: &RankValues, to: Volume) -> RangeFit {
        let metric = self.ground.metric();
        let [placed, other] = [from.base(), to.base()].map(|body| self.reach.from().measured(body));
        if let ActionRange::Meters(range) = values.range
            && metric.order(placed, range, other) == Ordering::Greater
        {
            return RangeFit::Far;
        }
        if (values.min_range).is_some_and(|min| metric.order(placed, min, other) == Ordering::Less)
        {
            return RangeFit::Near;
        }
        let blocked =
            |slack: Distance| !self.ground.clear_line(from.top(), to.center(), slack.get());
        if values.clear_line.is_some_and(blocked) {
            return RangeFit::Far;
        }
        RangeFit::Within
    }

    /// Where the body `from` walks to bring the body `to`, which lies `fit` from it, within the
    /// reach of `values`: to `to`'s place beyond its range, and straight away from it to halfway
    /// between its minimum and its range nearer than its minimum; none within reach.
    pub fn walk_to(
        &self,
        from: Placed,
        to: Placed,
        values: &RankValues,
        fit: RangeFit,
    ) -> Option<Vec3> {
        match fit {
            RangeFit::Within => None,
            RangeFit::Far => Some(to.position),
            RangeFit::Near => values.midway().map(|gap| self.away(from, to, gap)),
        }
    }

    /// The point the body `from` walks to so that its bound touches the bound of the body `to`,
    /// along the line between them.
    pub fn touching(&self, from: Placed, to: Placed) -> Vec3 {
        self.away(from, to, Num::ZERO)
    }

    /// The point the body `from` walks to straight away from the body `to`, so that their bounds
    /// lie `gap` apart, as Zero Hour's `computeApproachTarget` steps a unit back from a victim
    /// within its weapon's minimum range; along the first axis from bodies at one place.
    fn away(&self, from: Placed, to: Placed, gap: Num) -> Vec3 {
        let metric = self.ground.metric();
        let way = metric
            .direction(metric.offset(to.position, from.position))
            .unwrap_or(Vec3::new(Num::ONE, Num::ZERO, Num::ZERO));
        to.position + way * (gap + from.shape.bound() + to.shape.bound())
    }

    /// Whether `range` from the body `from` reaches the point `position`, from the body as the
    /// mode's `[reach]` measures it, exactly.
    pub(crate) fn reaches_point(&self, from: Placed, range: Distance, position: Vec3) -> bool {
        self.ground.metric().reaches(
            self.reach.from().measured(from),
            range,
            Placed::point(position),
        )
    }

    /// The point `step` from `from` toward `to` in the map's metric, or `to` when it is nearer.
    pub fn toward(&self, from: Vec3, to: Vec3, step: Num) -> Vec3 {
        self.ground.metric().step_toward(from, to, step)
    }

    /// `target`, when it is a living unit that may be a target.
    pub fn target(&self, target: StableId) -> Option<LivingUnit> {
        self.target_at(self.index.get(target)?)
    }

    /// `target`, when it is a living unit that may be a target of a unit of `team`: one that does
    /// not hide from `team` (04-capabilities/vision.md, A hiding unit is no target for those it
    /// hides from).
    pub fn target_for(&self, team: Team, target: StableId) -> Option<LivingUnit> {
        let entity = self.index.get(target)?;
        let unit = self.target_at(entity)?;
        (!self.hides_from(entity, team)).then_some(unit)
    }

    /// Whether a unit, `dead` or not, of `life` and `tags`, may be a target: it has a life and
    /// lives, as `UnitLife::holds_living_life` says, so a held life at 0 that has not died yet is none, and its
    /// tags let it be one. This is the one rule of a target, which the script view reads too.
    pub fn targetable(dead: bool, life: UnitLife<'_>, tags: Option<&UnitTags>) -> bool {
        life.holds_living_life(dead)
            && !tags.is_some_and(|tags| tags.properties.blocks(Block::Target))
    }

    /// The life of a unit that holds `held`, or else is a `body` unit or not, of `unit_type`, as
    /// the types' book of lives says.
    fn life<'a>(
        &self,
        held: Option<&'a Life>,
        body: bool,
        unit_type: Option<&UnitType>,
    ) -> UnitLife<'a> {
        let lives = self.lives.as_deref();
        let typed = unit_type
            .is_some_and(|&unit_type| lives.is_some_and(|lives| lives.get(unit_type).is_some()));
        UnitLife::of(held, body, typed)
    }

    /// `unit`, when a living unit with the life pool, whatever its tags let it be.
    pub fn living(&self, unit: StableId) -> Option<LivingUnit> {
        self.living_at(self.index.get(unit)?)
    }

    /// The unit type of `entity`, a unit the targets hold, when it has one.
    pub fn unit_type_at(&self, entity: Entity) -> Option<UnitType> {
        let (_, _, _, (_, unit_type, _), _, _) = self.units.get(entity).ok()?;
        unit_type.copied()
    }

    /// The unit of `entity`, when a living unit with the life pool, whose tags may block it as a
    /// target: one an area reaches.
    pub fn living_at(&self, entity: Entity) -> Option<LivingUnit> {
        let row = self.units.get(entity).ok()?;
        let (_, _, _, (body, unit_type, held), _, _) = row;
        // The query holds no unit that died.
        let life = self.life(held, body, unit_type);
        life.holds_living_life(false)
            .then(|| Self::living_unit(row))
    }

    /// The unit of `entity`, when a living unit that may be a target.
    pub fn target_at(&self, entity: Entity) -> Option<LivingUnit> {
        let row = self.units.get(entity).ok()?;
        let (_, _, _, (body, unit_type, held), _, tags) = row;
        // The query holds no unit that died.
        let life = self.life(held, body, unit_type);
        Self::targetable(false, life, tags).then(|| Self::living_unit(row))
    }

    /// The volume of `target`, when it is a living unit that may be a target, as `Body::volume`
    /// gives it.
    pub fn volume_of(&self, target: StableId) -> Option<Volume> {
        let entity = self.index.get(target)?;
        self.target_at(entity)?;
        self.volume_at(entity)
    }

    /// The volume of what `aimed` names: its unit's, while it may be a target, or a point of the
    /// ground's.
    pub fn aimed_volume(&self, aimed: AimedTarget) -> Option<Volume> {
        match aimed.unit {
            Some(unit) => self.volume_of(unit),
            None => Some(Body::volume(None, aimed.position, &self.ground)),
        }
    }

    /// The volume of the unit of `entity`, of any unit it holds, whatever its life: what a caller
    /// found by `target_at` or `living_at`.
    pub fn volume_at(&self, entity: Entity) -> Option<Volume> {
        let (_, position, _, _, body, _) = self.units.get(entity).ok()?;
        Some(Body::volume(body, position.get(), &self.ground))
    }

    /// The ground the units stand on.
    pub fn ground(&self) -> &MatchGround {
        &self.ground
    }

    /// The decks over it.
    pub fn decks(&self) -> &MatchDecks {
        &self.decks
    }

    /// The unit of `row`.
    fn living_unit((&id, &position, &team, _, body, tags): TargetRow<'_>) -> LivingUnit {
        LivingUnit {
            id,
            position: position.get(),
            team,
            shape: Body::shape_of(body),
            tags: tags.map_or_else(TagSet::default, |tags| tags.tags),
        }
    }
}
