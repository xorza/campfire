use campfire_actions::ActionBook;
use campfire_common::{DeclaredName, PlayerSlot, Ticks};
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_math::Num;
use campfire_names::{Filter, Filters};
use campfire_stats::ModifierBook;
use campfire_units::{Life, UnitTypes, WorkingRider};
use campfire_values::{
    ActionId, ModifierId, Named, Relation, Share, TagSet, TimeTooLarge, TypeScope, UnitType,
    UnknownName,
};

use crate::enter_data::{EnterData, FireData, RiderCount};

/// A container type's `enter` as a match reads it, package data and not state
/// (04-capabilities/interaction.md, A container says who rides): its entry, how many it holds and
/// how it counts them, the riders it takes, the ticks between two exits, the share of each rider's
/// life most its death deals it, the share of its own life at or below which it holds none, whether
/// it takes its first rider's player, the riders it spawns with, where its riders fire from,
/// whether they see from inside, the modifier each rider holds inside, the share of its life above
/// which its riders assault, whether it heals its riders whole, whether it shares its riders
/// with its player's network, the modifiers it holds by its first rider's type, the ticks after
/// its last rider left alive that it dies, the actions its riders work by their types, the
/// paths its riders leave by, in turn, and whether it lets its riders out as it lands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnterSpec {
    pub action: ActionId,
    pub capacity: u32,
    pub counts: RiderCount,
    pub riders: Filters,
    pub exit: Ticks,
    pub damage: Share,
    pub full: Share,
    pub capture: bool,
    pub payload: Box<[RiderPayload]>,
    pub fire: FireSpec,
    pub fire_when: Option<Filter>,
    pub sight: bool,
    pub modifier: Option<ModifierId>,
    pub open: Option<Filter>,
    pub assault: Option<Share>,
    pub heals: bool,
    pub network: bool,
    pub changes: Box<[RiderChange]>,
    pub scuttle: Option<Ticks>,
    pub work: Box<[RiderWork]>,
    pub exit_paths: Box<[ExitPathSpec]>,
    pub lands: bool,
}

/// A path a container's riders leave by: its start and its end, `[x, z]` of its frame, and the tags
/// it holds while it lets them out by it, any when absent (04-capabilities/interaction.md, An exit
/// path may wait for its container's tags).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitPathSpec {
    pub start: [Num; 2],
    pub end: [Num; 2],
    pub when: Option<Filter>,
}

/// A rider's work inside a container: the action, of no target, a rider of `unit_type` casts as
/// it enters and runs while it rides (04-capabilities/interaction.md, A rider may work inside).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RiderWork {
    pub unit_type: UnitType,
    pub action: ActionId,
}

/// A change of a container by its rider: the modifier it holds while its first rider is of
/// `unit_type` (04-capabilities/interaction.md, A rider may change its container).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RiderChange {
    pub unit_type: UnitType,
    pub modifier: ModifierId,
}

/// Where a container's riders fire from, its names resolved (04-capabilities/combat.md, A container
/// may let its riders fire).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FireSpec {
    None,
    /// Its own place, its riders whose tags the filter selects.
    Center(Filter),
    /// Its fire points, `[x, z]` of its frame, one at least: each rider fires from the free one
    /// nearest its target.
    Points(Box<[[Num; 2]]>),
}

impl FireSpec {
    /// Its fire points, none but for a container of points.
    pub fn points(&self) -> &[[Num; 2]] {
        match self {
            Self::Points(points) => points,
            Self::None | Self::Center(_) => &[],
        }
    }

    /// Whether a rider of `tags` fires from the container.
    pub fn fires(&self, tags: TagSet) -> bool {
        match self {
            Self::None => false,
            Self::Center(filter) => filter.selects_tags(tags),
            Self::Points(_) => true,
        }
    }
}

/// Riders a container spawns with: `count` of `unit_type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RiderPayload {
    pub unit_type: UnitType,
    pub count: u32,
}

impl ExitPathSpec {
    /// Whether a container of `tags` lets its riders out by it.
    pub fn opens(&self, tags: TagSet) -> bool {
        self.when.is_none_or(|when| when.selects_tags(tags))
    }
}

impl EnterSpec {
    /// Whether its riders' filters take a unit of `tags` whose team the container's regards
    /// with `relation`.
    pub fn admits(&self, relation: Relation, tags: TagSet) -> bool {
        self.riders.selects(relation, tags)
    }

    /// Whether a rider of `rider` fires from a container of it of `tags`: one its fire takes,
    /// while the container's tags pass its `fire_when` (04-capabilities/interaction.md, A rider's
    /// fire follows its container's tags).
    pub fn rider_fires(&self, rider: TagSet, tags: TagSet) -> bool {
        self.fire.fires(rider)
            && self
                .fire_when
                .as_ref()
                .is_none_or(|when| when.selects_tags(tags))
    }

    /// The work of a rider of `unit_type` inside a container of it, none for a type of no work
    /// (04-capabilities/interaction.md, A rider may work inside).
    pub fn work_of(&self, unit_type: UnitType) -> Option<WorkingRider> {
        let work = self.work.iter().find(|work| work.unit_type == unit_type)?;
        Some(WorkingRider::new(work.action))
    }

    /// Whether a container of it of `tags` takes riders: one of no `open`, or of tags it selects
    /// (04-capabilities/interaction.md, A bunker is an entry a tag opens).
    pub fn opens(&self, tags: TagSet) -> bool {
        self.open
            .as_ref()
            .is_none_or(|open| open.selects_tags(tags))
    }

    /// Whether it takes a rider of `life`: any, or into a container that heals, one below its most
    /// life, as Zero Hour's `canEnterObject` refuses a whole rider a `HealContain`
    /// (04-capabilities/interaction.md, A container may heal its riders whole).
    pub fn takes_life(&self, life: Option<&Life>) -> bool {
        !self.heals || life.is_some_and(|life| !life.is_whole())
    }

    /// Whether a rider of `rider`'s player may enter a container of it that `held_by`'s player
    /// holds, `holding` riders or none: one of its own player's, or a building of `capture` that
    /// stands empty (04-capabilities/interaction.md, A rider may enter its own player's container,
    /// or an empty building).
    pub fn sides(
        &self,
        held_by: Option<PlayerSlot>,
        holding: bool,
        rider: Option<PlayerSlot>,
    ) -> bool {
        if held_by == rider {
            held_by.is_some() || self.capture
        } else {
            self.capture && !holding
        }
    }
}

impl PerId<UnitType> for EnterSpec {
    const SCRIPTS_ONLY: bool = false;
}

impl EnterSpec {
    /// The `enter` of each container type that stands, its entry among its package's actions,
    /// its riders and its fire's filter among the match's tags, its payload among its package's
    /// types and its modifier among its package's; an error for a name the package or the match
    /// does not have, or an exit too long to count in ticks.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let actions = cx.book::<ActionBook>()?;
        let modifiers = cx.book_if::<ModifierBook>()?;
        let tags = cx.fact::<UnitTypes>()?.tags();
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<EnterData>() else {
                continue;
            };
            let unknown = |name| unit.at().unknown(name);
            let action = actions
                .names()
                .try_named((unit.package, data.action.as_str()))
                .map_err(unknown)?;
            let riders = Filters::resolve(&data.riders, tags).map_err(unknown)?;
            let exit = cx.rate().ticks(u64::from(data.exit_ms));
            let exit = exit.ok_or_else(|| unit.at().rule(TimeTooLarge))?;
            let scope = TypeScope::of_package(unit.package);
            let payload = data.payload.iter().map(|payload| {
                let unit_type = cx.type_named(scope, payload.unit.as_str());
                let unit_type = unit_type
                    .ok_or_else(|| unknown(UnknownName::new(UnitType::NAMES, &payload.unit)))?;
                Ok(RiderPayload {
                    unit_type,
                    count: payload.count,
                })
            });
            let fire = match &data.fire {
                FireData::None => FireSpec::None,
                FireData::Center(filter) => {
                    FireSpec::Center(Filter::resolve(filter.filter(), tags).map_err(unknown)?)
                }
                FireData::Points(points) => FireSpec::Points(points.iter().copied().collect()),
            };
            let open = data
                .open
                .as_ref()
                .map(|open| Filter::resolve(open.filter(), tags));
            let fire_when = data
                .fire_when
                .as_ref()
                .map(|when| Filter::resolve(when.filter(), tags));
            let named_modifier = |name: &DeclaredName| {
                let modifier =
                    modifiers.and_then(|book| book.names().named((unit.package, name.as_str())));
                modifier.ok_or_else(|| unknown(UnknownName::new(ModifierId::NAMES, name)))
            };
            let modifier = data.modifier.as_ref().map(named_modifier);
            let changes = data.changes.iter().map(|change| {
                let unit_type = cx.type_named(scope, change.unit.as_str());
                let unit_type = unit_type
                    .ok_or_else(|| unknown(UnknownName::new(UnitType::NAMES, &change.unit)))?;
                Ok(RiderChange {
                    unit_type,
                    modifier: named_modifier(&change.modifier)?,
                })
            });
            let work = data.work.iter().map(|work| {
                let unit_type = cx.type_named(scope, work.unit.as_str());
                let unit_type = unit_type
                    .ok_or_else(|| unknown(UnknownName::new(UnitType::NAMES, &work.unit)))?;
                let action = actions
                    .names()
                    .try_named((unit.package, work.action.as_str()))
                    .map_err(unknown)?;
                Ok(RiderWork { unit_type, action })
            });
            let exit_paths = data.exit_paths.iter().map(|path| {
                let when = path.when.as_ref();
                let when = when.map(|when| Filter::resolve(when.filter(), tags));
                Ok(ExitPathSpec {
                    start: path.start,
                    end: path.end,
                    when: when.transpose()?,
                })
            });
            let scuttle = data.scuttle_ms.map(|ms| {
                let ticks = cx.rate().ticks(u64::from(ms));
                ticks.ok_or_else(|| unit.at().rule(TimeTooLarge))
            });
            let spec = Self {
                action,
                capacity: data.capacity,
                counts: data.counts,
                riders,
                exit,
                damage: data.damage,
                full: data.full,
                capture: data.capture,
                payload: payload.collect::<Result<_, BookError>>()?,
                fire,
                fire_when: fire_when.transpose().map_err(unknown)?,
                sight: data.sight,
                modifier: modifier.transpose()?,
                open: open.transpose().map_err(unknown)?,
                assault: data.assault,
                heals: data.heals,
                network: data.network,
                changes: changes.collect::<Result<_, BookError>>()?,
                scuttle: scuttle.transpose()?,
                work: work.collect::<Result<_, BookError>>()?,
                exit_paths: exit_paths.collect::<Result<_, _>>().map_err(unknown)?,
                lands: data.lands,
            };
            book.set(unit.unit_type, spec);
        }
        Ok(book.build())
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use campfire_common::Ticks;
    use campfire_names::{Filter, Filters};
    use campfire_values::{ActionId, ModifierId, Share};

    use crate::enter_data::RiderCount;
    use crate::enter_spec::{
        EnterSpec, ExitPathSpec, FireSpec, RiderChange, RiderPayload, RiderWork,
    };

    impl EnterSpec {
        /// The builder of the spec of entry `action` and `capacity`.
        pub fn builder(action: ActionId, capacity: u32) -> EnterSpecBuilder {
            EnterSpecBuilder(Self {
                action,
                capacity,
                counts: RiderCount::Size,
                riders: Filters::default(),
                exit: Ticks::ZERO,
                damage: Share::NONE,
                full: Share::NONE,
                capture: false,
                payload: Box::new([]),
                fire: FireSpec::None,
                fire_when: None,
                sight: false,
                modifier: None,
                open: None,
                assault: None,
                heals: false,
                network: false,
                changes: Box::new([]),
                scuttle: None,
                work: Box::new([]),
                exit_paths: Box::new([]),
                lands: false,
            })
        }
    }

    /// An `EnterSpec` of its entry and capacity, each other field as a container of no `enter`
    /// field set has it: riders counted by size, none selected, no exit time, no damage or full
    /// share, no capture, payload, fire, sight, modifier, open tags or assault, no heal, no
    /// network, no change, no scuttle, no work and no exit path.
    #[derive(Debug, Clone)]
    pub struct EnterSpecBuilder(EnterSpec);

    impl EnterSpecBuilder {
        #[must_use]
        pub const fn counts(mut self, counts: RiderCount) -> Self {
            self.0.counts = counts;
            self
        }

        #[must_use]
        pub fn riders(mut self, riders: Filters) -> Self {
            self.0.riders = riders;
            self
        }

        #[must_use]
        pub const fn exit(mut self, exit: Ticks) -> Self {
            self.0.exit = exit;
            self
        }

        #[must_use]
        pub const fn damage(mut self, damage: Share) -> Self {
            self.0.damage = damage;
            self
        }

        #[must_use]
        pub const fn full(mut self, full: Share) -> Self {
            self.0.full = full;
            self
        }

        #[must_use]
        pub const fn capture(mut self, capture: bool) -> Self {
            self.0.capture = capture;
            self
        }

        #[must_use]
        pub fn payload(mut self, payload: Box<[RiderPayload]>) -> Self {
            self.0.payload = payload;
            self
        }

        #[must_use]
        pub fn fire(mut self, fire: FireSpec) -> Self {
            self.0.fire = fire;
            self
        }

        #[must_use]
        pub const fn fire_when(mut self, fire_when: Option<Filter>) -> Self {
            self.0.fire_when = fire_when;
            self
        }

        #[must_use]
        pub const fn sight(mut self, sight: bool) -> Self {
            self.0.sight = sight;
            self
        }

        #[must_use]
        pub const fn modifier(mut self, modifier: Option<ModifierId>) -> Self {
            self.0.modifier = modifier;
            self
        }

        #[must_use]
        pub const fn open(mut self, open: Option<Filter>) -> Self {
            self.0.open = open;
            self
        }

        #[must_use]
        pub const fn assault(mut self, assault: Option<Share>) -> Self {
            self.0.assault = assault;
            self
        }

        #[must_use]
        pub const fn heals(mut self, heals: bool) -> Self {
            self.0.heals = heals;
            self
        }

        #[must_use]
        pub const fn lands(mut self, lands: bool) -> Self {
            self.0.lands = lands;
            self
        }

        #[must_use]
        pub const fn network(mut self, network: bool) -> Self {
            self.0.network = network;
            self
        }

        #[must_use]
        pub fn changes(mut self, changes: Box<[RiderChange]>) -> Self {
            self.0.changes = changes;
            self
        }

        #[must_use]
        pub const fn scuttle(mut self, scuttle: Option<Ticks>) -> Self {
            self.0.scuttle = scuttle;
            self
        }

        #[must_use]
        pub fn work(mut self, work: Box<[RiderWork]>) -> Self {
            self.0.work = work;
            self
        }

        #[must_use]
        pub fn exit_paths(mut self, exit_paths: Box<[ExitPathSpec]>) -> Self {
            self.0.exit_paths = exit_paths;
            self
        }

        /// The spec, as a test gives it, with no rule of the load held.
        pub fn build(self) -> EnterSpec {
            self.0
        }
    }
}
