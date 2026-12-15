use core::fmt;

use bevy_ecs::archetype::Archetypes;
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entities;
use bevy_ecs::system::{ResMut, SystemParam};
use campfire_capabilities::{MatchVitals, ProbeCounts, WorkSection};
use campfire_script::ScriptFailures;
use campfire_sim::{ClockSection, StageClock, UnreadCommands, UnreadCounts};
use campfire_vitals::SampleWindow;
use serde::{Deserialize, Serialize};

/// An app's sim in a window: its ticks, their work, its units by what they do, its entities and
/// archetypes as the window ends, and what its ticks reported, which a server plays on past: the
/// commands nothing read and the script calls that failed (02-engine-core.md, The tick's reports
/// are counted).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimSection {
    pub clock: ClockSection,
    pub work: WorkSection,
    pub units: ProbeCounts,
    pub entities: u64,
    pub archetypes: u64,
    pub unread: UnreadCounts,
    pub script_failures: u64,
}

/// What a sample reads of an app's sim, none of a part before its match holds it.
#[derive(SystemParam)]
pub struct SimVitals<'w, 's> {
    clock: Option<ResMut<'w, StageClock>>,
    unread: Option<ResMut<'w, UnreadCommands>>,
    failures: Option<ResMut<'w, ScriptFailures>>,
    matched: MatchVitals<'w, 's>,
    entities: &'w Entities,
    archetypes: &'w Archetypes,
}

impl fmt::Debug for SimVitals<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SimVitals").finish_non_exhaustive()
    }
}

impl SimVitals<'_, '_> {
    /// The sim in `window`.
    pub fn take(&mut self, window: SampleWindow) -> SimSection {
        SimSection {
            clock: (self.clock.as_mut()).map_or_else(ClockSection::default, |clock| {
                clock.bypass_change_detection().take(window)
            }),
            work: self.matched.take_work(window),
            units: self.matched.units(),
            entities: u64::from(self.entities.len()),
            archetypes: u64::try_from(self.archetypes.len()).expect("archetypes fit 64 bits"),
            unread: (self.unread.as_mut()).map_or_else(UnreadCounts::default, |unread| {
                unread.bypass_change_detection().take_counts(window)
            }),
            script_failures: (self.failures.as_mut()).map_or(0, |failures| {
                failures.bypass_change_detection().take_count(window)
            }),
        }
    }

    /// Ends the app's frame for its sim's clock, which counts the ticks each frame ran; a system
    /// each app runs every frame, before its sample.
    pub fn end_frame(clock: Option<ResMut<'_, StageClock>>) {
        if let Some(mut clock) = clock {
            clock.bypass_change_detection().frame_ended();
        }
    }
}
