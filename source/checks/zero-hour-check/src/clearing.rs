use bevy_ecs::world::EntityRef;
use campfire_harness::MatchUnits;
use campfire_interaction::Riding;
use campfire_math::{Num, Vec3};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::StableId;
use campfire_units::{GroundPoint, Life, MapRegion};
use campfire_values::UnitTags;

use crate::failure::CheckFailure;
use crate::match_play::MatchPlay;
use crate::mission_tools::MissionTools;
use crate::pins::HZ;

/// An assault a play keeps up a look at a time: each look, its units attack the foe on its ground
/// nearest them, by an attack when near and else by an attack-move to it, ordered again as the
/// foe or its nearness changes, and each 10 s.
#[derive(Debug)]
pub(crate) struct Clearing<'a> {
    tools: MissionTools,
    assault: Assault<'a>,
    ground: Ground,
    /// The foe of its last order and whether it was near, and the ticks it looked.
    last: Option<(StableId, bool)>,
    ticks: u64,
}

/// Ground the person's units of `types` clear of the units of the sides `foes` that hold `tag`
/// and none of `spares`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Assault<'a> {
    pub(crate) ground: AssaultGround,
    pub(crate) foes: &'a [u32],
    pub(crate) tag: &'static str,
    pub(crate) spares: &'static [&'static str],
    pub(crate) types: &'static [&'static str],
    pub(crate) from: AssaultFrom,
}

/// The ground an assault clears: an area the map's scripts name, or the circle round a point.
#[derive(Debug, Clone, Copy)]
pub(crate) enum AssaultGround {
    Area(&'static str),
    Circle { at: [i32; 2], radius: i32 },
}

/// Which of its units the person sends on an assault: all of the map, or those on its ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AssaultFrom {
    Map,
    Ground,
}

/// The ground of an assault as the play reads it: the area's region, or a circle.
#[derive(Debug, Clone)]
enum Ground {
    Region(MapRegion),
    Circle { at: Vec3, radius: Num },
}

/// The foe nearest the assault's units, where it stands and whether they stand near it.
#[derive(Debug, Clone, Copy)]
struct NearestFoe {
    id: StableId,
    at: Vec3,
    near: bool,
}

impl<'a> Clearing<'a> {
    const LOOK: u64 = HZ * 2;
    const ORDER_AGAIN: u64 = HZ * 10;
    const NEAR: Num = Num::int(150);

    /// The clearing of `assault` by the person of `tools`; a failure for an area the map lacks.
    pub(crate) fn new(
        tools: MissionTools,
        play: &MatchPlay<'_>,
        packages: &ModePackages,
        assault: Assault<'a>,
    ) -> Result<Self, CheckFailure> {
        let ground = match assault.ground {
            AssaultGround::Area(area) => {
                Ground::Region(MissionTools::region(play, packages, area)?)
            }
            AssaultGround::Circle { at: [x, z], radius } => Ground::Circle {
                at: Vec3::new(Num::int(x.into()), Num::ZERO, Num::int(z.into())),
                radius: Num::int(radius.into()),
            },
        };
        Ok(Self {
            tools,
            assault,
            ground,
            last: None,
            ticks: 0,
        })
    }

    /// Its look of the tick, once each 2 s: whether its ground held a foe as it last looked.
    pub(crate) fn look(&mut self, play: &mut MatchPlay<'_>) -> Result<bool, CheckFailure> {
        let tick = self.ticks;
        self.ticks += 1;
        if !tick.is_multiple_of(Self::LOOK) {
            return Ok(true);
        }
        let foes = self.foes(play);
        if foes.is_empty() {
            return Ok(false);
        }
        let mut army = self.tools.army(play, self.assault.types)?;
        if self.assault.from == AssaultFrom::Ground {
            let units = MatchUnits::of(play.game());
            army.retain(|&unit| self.ground.holds(units.position(unit)));
        }
        if let Some(foe) = Self::nearest(play, &army, &foes)
            && (self.last != Some((foe.id, foe.near)) || tick.is_multiple_of(Self::ORDER_AGAIN))
        {
            self.last = Some((foe.id, foe.near));
            let to = GroundPoint {
                x: foe.at.x,
                z: foe.at.z,
            };
            let directive = if foe.near {
                OrdersDirective::Attack { target: foe.id }
            } else {
                OrdersDirective::AttackMove { to }
            };
            self.tools.order(play, &army, directive);
        }
        Ok(true)
    }

    /// Clears its ground: steps until it holds no foe, within `limit` ticks.
    pub(crate) fn clear(
        mut self,
        play: &mut MatchPlay<'_>,
        limit: u64,
    ) -> Result<(), CheckFailure> {
        for _ in 0..limit {
            if !self.look(play)? {
                return Ok(());
            }
            play.step();
        }
        Err(CheckFailure::NoStep(self.assault.ground.name()))
    }

    /// Steps until `done` holds, at most `limit` ticks, while it keeps its ground: whether `done`
    /// came to hold.
    pub(crate) fn hold(
        &mut self,
        play: &mut MatchPlay<'_>,
        limit: u64,
        done: impl Fn(&MatchPlay<'_>) -> bool,
    ) -> Result<bool, CheckFailure> {
        for _ in 0..limit {
            if done(play) {
                return Ok(true);
            }
            self.look(play)?;
            play.step();
        }
        Ok(false)
    }

    /// The living units of its foes that hold its tag and stand on its ground, each that rides by
    /// its container, which shields it from every attack but one on the container; none of
    /// those, its rider's container or itself, holds a tag it spares.
    fn foes(&self, play: &MatchPlay<'_>) -> Vec<StableId> {
        let units = MatchUnits::of(play.game());
        let tag = units.tag(self.assault.tag).expect("a tag of the mode");
        let spared: Vec<_> = (self.assault.spares.iter())
            .map(|name| units.tag(name).expect("a tag of the mode"))
            .collect();
        let held = |unit: &EntityRef<'_>, tag| {
            (unit.get::<UnitTags>()).is_some_and(|tags| tags.tags.contains(tag))
        };
        let mut foes: Vec<StableId> = (units.all())
            .filter(|(_, unit)| {
                (self.assault.foes.iter()).any(|&foe| MatchUnits::owned_by(unit, foe))
                    && held(unit, tag)
                    && unit.get::<Life>().is_none_or(|life| !life.is_empty())
            })
            .map(|(id, unit)| unit.get::<Riding>().map_or(id, |riding| riding.container()))
            .filter(|&id| !spared.iter().any(|&tag| held(&units.unit(id), tag)))
            .filter(|&id| self.ground.holds(units.position(id)))
            .collect();
        foes.sort_unstable();
        foes.dedup();
        foes
    }

    /// The one of `foes` nearest any of `army`, the first of those as near; none of no army.
    fn nearest(play: &MatchPlay<'_>, army: &[StableId], foes: &[StableId]) -> Option<NearestFoe> {
        let units = MatchUnits::of(play.game());
        let nearest = foes.iter().filter_map(|&id| {
            let at = units.position(id);
            let off = |&unit: &StableId| units.position(unit).ground_offset(at).length();
            Some((army.iter().map(off).min()?, id, at))
        });
        let (off, id, at) = nearest.min_by_key(|&(off, id, _)| (off, id))?;
        Some(NearestFoe {
            id,
            at,
            near: off < Self::NEAR,
        })
    }
}

impl Ground {
    /// Whether it holds `at` on the ground plane.
    fn holds(&self, at: Vec3) -> bool {
        match self {
            Self::Region(region) => region.contains(at),
            Self::Circle { at: center, radius } => center.ground_offset(at).length() <= *radius,
        }
    }
}

impl AssaultGround {
    /// What a failure to clear it names.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Area(area) => area,
            Self::Circle { .. } => "a circle of ground",
        }
    }
}
