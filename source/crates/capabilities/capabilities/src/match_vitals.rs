use core::fmt;

use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::query::Allow;
use bevy_ecs::system::{Query, Res, ResMut, SystemParam};
use campfire_navigation::{CollisionWork, Progress, RouteBudget, RouteWork};
use campfire_production::{ActivityParts, ActivityQuery};
use campfire_script::{ScriptOperations, ScriptWork};
use campfire_sim::{MatchRate, StableId, Unpredicted};
use campfire_vitals::SampleWindow;
use serde::{Deserialize, Serialize};

use crate::match_probe::MatchProbe;
use crate::match_probe::probe_counts::ProbeCounts;

/// What a sample reads of a match's work and units, none of a part the match lacks: the counts
/// its modules keep outside its state, and its units by what they do, read at the sample, as
/// their count walks every unit (02-engine-core.md, Work is counted where it is done).
#[derive(SystemParam)]
pub struct MatchVitals<'w, 's> {
    scripts: Option<ResMut<'w, ScriptWork>>,
    routes: Option<ResMut<'w, RouteBudget>>,
    collisions: Option<ResMut<'w, CollisionWork>>,
    rate: Option<Res<'w, MatchRate>>,
    units: Query<'w, 's, UnitQuery, (Allow<Disabled>, Allow<Unpredicted>)>,
}

/// What a unit's state reads: its id, its walk's progress and its activity's parts.
type UnitQuery = (&'static StableId, Option<&'static Progress>, ActivityQuery);

/// A match's deterministic work in a window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkSection {
    pub scripts: ScriptOperations,
    pub routes: RouteWork,
    pub contact_pairs: u64,
}

impl fmt::Debug for MatchVitals<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MatchVitals").finish_non_exhaustive()
    }
}

impl MatchVitals<'_, '_> {
    /// The work in `window`.
    pub fn take_work(&mut self, window: SampleWindow) -> WorkSection {
        WorkSection {
            scripts: (self.scripts.as_mut()).map_or_else(ScriptOperations::default, |work| {
                work.bypass_change_detection().take(window)
            }),
            routes: (self.routes.as_mut()).map_or_else(RouteWork::default, |budget| {
                budget.bypass_change_detection().take_work(window)
            }),
            contact_pairs: (self.collisions.as_mut())
                .map_or(0, |work| work.bypass_change_detection().take(window)),
        }
    }

    /// The units by what they do now; none before the match starts.
    pub fn units(&self) -> ProbeCounts {
        let mut states = ProbeCounts::default();
        let Some(rate) = self.rate.as_deref() else {
            return states;
        };
        let stuck_after = Progress::stuck_after(*rate);
        for (id, progress, parts) in &self.units {
            if !id.is_allocated() {
                continue;
            }
            let doing = ActivityParts::from(parts).activity();
            let stuck = progress.map(Progress::stuck_ticks);
            states.count(doing, MatchProbe::walks_stuck(doing, stuck, stuck_after));
        }
        states
    }
}
