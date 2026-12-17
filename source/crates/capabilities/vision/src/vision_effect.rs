use bevy_ecs::world::World;
use campfire_common::Ticks;
use campfire_math::{Distance, Num, Vec3};
use campfire_script::{Effect, EffectKind, Frame};
use campfire_sim::{EntityIndex, StableId};
use campfire_units::{Dead, Disguise, Owner};
use campfire_values::{Team, UnitType};

use crate::error::TooManyReveals;
use crate::refused_reveals::RefusedReveals;
use crate::reveals::{Reveal, Reveals};
use crate::vision_book::VisionBook;

/// A change to what the teams see that a call queued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VisionEffect {
    /// A reveal to `team`'s vision group, of the cells within `radius` of `position`, in `ticks`
    /// Vision stages from the tick it applies in.
    Reveal {
        team: Team,
        position: Vec3,
        radius: Num,
        ticks: Ticks,
    },
    /// `unit` seen as `of` is seen, until a detection, or its attack target within
    /// `reveal_range` of it, ends it (04-capabilities/vision.md, A disguise is a look and a pass).
    Disguise {
        unit: StableId,
        of: StableId,
        reveal_range: Option<Distance>,
    },
}

impl Effect for VisionEffect {
    const KIND: EffectKind = EffectKind::Change;

    fn apply(self, world: &mut World, frame: &mut Frame) {
        match self {
            Self::Reveal {
                team,
                position,
                radius,
                ticks,
            } => Self::reveal(
                world,
                Reveal {
                    team,
                    position,
                    radius,
                    last: frame.now().after(Ticks::new(ticks.get() - 1)),
                },
            ),
            Self::Disguise {
                unit,
                of,
                reveal_range,
            } => Self::disguise(world, [unit, of], reveal_range),
        }
    }
}

impl VisionEffect {
    // A match with no grid sees nothing, so it keeps no reveal; one that holds its most under
    // way takes no more, and counts the reveal it refused.
    fn reveal(world: &mut World, reveal: Reveal) {
        if world.resource::<VisionBook>().grid().is_none() {
            return;
        }
        let pushed = world.resource_mut::<Reveals>().push(reveal);
        if pushed == Err(TooManyReveals) {
            let mut refused = world.resource_mut::<RefusedReveals>();
            let count = refused.get().saturating_add(1);
            refused.set(count);
        }
    }

    // A unit that died since its call takes no disguise; one of a unit gone, none either. A
    // disguised unit's look is its disguise, which a unit disguised as it takes, as Zero Hour's
    // `disguiseAsObject` takes its target's disguise.
    fn disguise(world: &mut World, [unit, of]: [StableId; 2], reveal_range: Option<Distance>) {
        let index = world.resource::<EntityIndex>();
        let (Some(unit), Some(of)) = (index.get(unit), index.get(of)) else {
            return;
        };
        if world.entity(unit).contains::<Dead>() {
            return;
        }
        let of = world.entity(of);
        let look = match of.get::<Disguise>() {
            Some(&disguise) => Some(Disguise {
                reveal_range,
                ..disguise
            }),
            None => (of.get::<UnitType>().zip(of.get::<Team>())).map(|(&unit_type, &team)| {
                let player_slot = of.get::<Owner>().map(|owner| owner.player_slot());
                Disguise {
                    unit_type,
                    team,
                    player_slot,
                    reveal_range,
                }
            }),
        };
        if let Some(disguise) = look {
            world.entity_mut(unit).insert(disguise);
        }
    }
}
