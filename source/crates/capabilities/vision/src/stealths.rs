use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::query::Without;
use bevy_ecs::system::{Query, Res};
use campfire_actions::ActionProgress;
use campfire_common::Ticks;
use campfire_declarations::ById;
use campfire_sim::{Position, SimTick};
use campfire_units::{BreakTicks, Dead, StatusTags};
use campfire_values::{UnitTags, UnitType};

use crate::Vision;
use crate::breaks::Breaks;
use crate::stealth::Stealth;
use crate::stealth_clock::StealthClock;
use crate::stealth_data::StealthBreak;

/// The stealth's pass, which hides and shows the units of a stealth.
#[derive(Debug)]
pub struct Stealths;

/// What lasts a tick past its own, as a shot or a strike, as Zero Hour tests a weapon's last
/// shot and a body's last damage against the frame before.
const AN_EVENT_HOLDS: Ticks = Ticks::new(1);

impl Stealths {
    /// Gives each living unit of a stealth the `hiding` tag while none of its breaks has held
    /// for its delay and its tags pass the stealth's, and takes it while one has: a target its
    /// attacks aim at, a cast under way, a step past its stealth's, a rider attacking from it, as
    /// this tick finds them, and a shot of its or a strike on it, in this tick or the last
    /// (04-capabilities/vision.md, A type may hide; 04-capabilities/vision.md, The breaks).
    pub(crate) fn hide(
        (tick, book): (Res<'_, SimTick>, Res<'_, ById<UnitType, Stealth>>),
        mut units: Query<
            '_,
            '_,
            (
                (&UnitType, &Position, &mut StealthClock, &BreakTicks),
                Option<&ActionProgress>,
                Option<&UnitTags>,
                &mut StatusTags,
            ),
            Without<Dead>,
        >,
    ) {
        let now = tick.start();
        for ((&unit_type, position, mut clock, ticks), progress, tags, mut status) in &mut units {
            let stealth = book.get(unit_type).expect("a unit of a stealth's type");
            let moved = clock.step_to(position.get(), stealth.step_max);
            let doing = progress
                .map_or_else(Breaks::default, Breaks::of_progress)
                .with(StealthBreak::Move, moved)
                .with(StealthBreak::Riders, ticks.riders_attacking() == Some(now));
            let tags = tags.map_or_else(Default::default, |tags| tags.tags);
            if stealth.breaks.meets(doing) || !stealth.requires.selects_tags(tags) {
                clock.expose(now);
            }
            let events = [
                (StealthBreak::Fire, ticks.fired()),
                (StealthBreak::Damage, ticks.struck()),
            ];
            for (of, at) in events {
                if let Some(at) = at.filter(|_| stealth.breaks.holds(of)) {
                    clock.expose(at.after(AN_EVENT_HOLDS));
                }
            }
            let turned = status.turned(Vision::HIDING, clock.hides(now, stealth.delay));
            status.set_if_neq(turned);
        }
    }
}
