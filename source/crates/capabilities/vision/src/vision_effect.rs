use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::query::With;
use bevy_ecs::world::World;
use campfire_common::Ticks;
use campfire_math::Distance;
use campfire_players::Player;
use campfire_script::{Effect, EffectKind, Frame};
use campfire_sim::{EntityIndex, StableId};
use campfire_stats::{StatBook, UnitStats};
use campfire_units::{Dead, Disguise, Owner, PlayArea};
use campfire_values::{Team, UnitType};

use crate::error::TooManyReveals;
use crate::explored_cells::ExploredCells;
use crate::own_sight::OwnSight;
use crate::own_watch::OwnWatch;
use crate::refused_reveals::RefusedReveals;
use crate::reveals::{Reveal, RevealArea, RevealLasts, Reveals};
use crate::sight::Sight;
use crate::vision_book::VisionBook;
use crate::watch::Watch;

/// A change to what the teams see that a call queued.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VisionEffect {
    /// A reveal of `area` to `team`'s vision group, in `ticks` Vision stages from the tick it
    /// applies in, or, for none, to `team` alone until a call ends it.
    Reveal {
        team: Team,
        area: RevealArea,
        ticks: Option<Ticks>,
    },
    /// The end of the first reveal of `area` to `team` made to last until one.
    EndReveal { team: Team, area: RevealArea },
    /// The cells of `area` explored by `team`'s players when `known`, else by none of them.
    Explored {
        team: Team,
        area: RevealArea,
        known: bool,
    },
    /// `unit` seen as `of` is seen, until a detection, or its attack target within
    /// `reveal_range` of it, ends it (04-capabilities/vision.md, A disguise is a look and a pass).
    Disguise {
        unit: StableId,
        of: StableId,
        reveal_range: Option<Distance>,
    },
    /// `unit` seeing `sight` in place of its type's sight (04-capabilities/vision.md, A call may
    /// give a unit its own sight).
    OwnSight { unit: StableId, sight: Sight },
    /// `unit` watching to `watch` in place of its type's watch (04-capabilities/vision.md, A unit
    /// watches to its own range).
    OwnWatch { unit: StableId, watch: Watch },
}

impl Effect for VisionEffect {
    const KIND: EffectKind = EffectKind::Change;

    fn apply(self, world: &mut World, frame: &mut Frame) {
        match self {
            Self::Reveal { team, area, ticks } => {
                let lasts = ticks.map_or(RevealLasts::Held, |ticks| {
                    RevealLasts::To(frame.running().now.after(Ticks::new(ticks.get() - 1)))
                });
                Self::reveal(world, Reveal { team, area, lasts });
            }
            Self::EndReveal { team, area } => world.resource_mut::<Reveals>().end(team, area),
            Self::Explored { team, area, known } => Self::explored(world, team, area, known),
            Self::Disguise {
                unit,
                of,
                reveal_range,
            } => Self::disguise(world, [unit, of], reveal_range),
            Self::OwnSight { unit, sight } => Self::own_sight(world, unit, sight),
            Self::OwnWatch { unit, watch } => Self::own_watch(world, unit, watch),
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

    // A map that starts known keeps no cells explored; the cells the team sees come back in the
    // tick's Vision stage.
    fn explored(world: &mut World, team: Team, area: RevealArea, known: bool) {
        let Some(grid) = world.resource::<VisionBook>().grid() else {
            return;
        };
        if !grid.shroud {
            return;
        }
        let play = grid.grid.span_of(PlayArea::of_match(world));
        let mut runs = Vec::with_capacity(play.rows().len());
        area.runs(grid, &play, &mut Vec::new(), |run| runs.push(run));
        let mut players = world.query_filtered::<(&Team, &mut ExploredCells), With<Player>>();
        for (&of, mut explored) in players.iter_mut(world) {
            if of != team {
                continue;
            }
            let cells = &mut explored.bypass_change_detection().0;
            let puts = runs.iter().map(|run| cells.put(run.clone(), known));
            if puts.fold(false, |changed, put| changed | put) {
                explored.set_changed();
            }
        }
    }

    // A unit gone takes none; one of no sight takes one. Its stats scale it at once, in a mode
    // that scales sight, as they scale it again whenever they change.
    fn own_sight(world: &mut World, unit: StableId, sight: Sight) {
        let Some(unit) = world.resource::<EntityIndex>().get(unit) else {
            return;
        };
        let book = world.get_resource::<StatBook>();
        let stats = world.get::<UnitStats>(unit);
        let scaled = book
            .zip(stats)
            .and_then(|(book, stats)| book.sight(stats.values(), sight.range()));
        let seen = scaled.map_or(sight, |range| {
            Sight::new(range).expect("a scaled sight is at least 0")
        });
        world.entity_mut(unit).insert((OwnSight(sight), seen));
    }

    fn own_watch(world: &mut World, unit: StableId, watch: Watch) {
        let Some(unit) = world.resource::<EntityIndex>().get(unit) else {
            return;
        };
        let book = world.get_resource::<StatBook>();
        let stats = world.get::<UnitStats>(unit);
        let scaled = book
            .zip(stats)
            .and_then(|(book, stats)| book.sight(stats.values(), watch.range()));
        let watching = scaled.map_or(watch, |range| {
            Watch::new(range).expect("a scaled watch is at least 0")
        });
        world.entity_mut(unit).insert((OwnWatch(watch), watching));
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
