use core::ops::ControlFlow;

use campfire_actions::{ActionRange, Targets};
use campfire_common::Tick;
use campfire_declarations::ServerForm;
use campfire_geometry::Placed;
use campfire_math::Num;
use campfire_script::LivingUnit;
use campfire_sim::StableId;
use campfire_units::UnitsNear;
use campfire_values::Team;
use campfire_vision::SeenTargets;
use serde::{Deserialize, Serialize};

use crate::pulses::Defense;

/// What a unit's defenses choose their targets by: the unit, its team and its body where it
/// stands, the targets an attack may take, what its team sees and the grid of the units
/// (04-capabilities/combat.md, A type may defend with a weapon of its own).
#[derive(Debug, Clone, Copy)]
pub(crate) struct DefenseScan<'a, 'w, 's> {
    pub(crate) id: StableId,
    pub(crate) team: Team,
    pub(crate) from: Placed,
    pub(crate) targets: &'a Targets<'w, 's>,
    pub(crate) seen: &'a SeenTargets<'w, 's, ServerForm>,
    pub(crate) near: &'a UnitsNear<'w>,
}

/// A defense's scans and the unit it tracks: the tick of its next scan, and its target, if it
/// has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Track {
    pub(crate) scan: Tick,
    pub(crate) target: Option<Tracked>,
}

/// The unit a defense tracks, and whether it stood within the weapon's range when the defense
/// last looked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Tracked {
    pub(crate) unit: StableId,
    pub(crate) in_range: bool,
}

/// A unit a scan may take: outside the weapon's range or not, the place of the first rank of
/// targets that selects it, how far its center lies, squared, in bits, and its stable id, so the
/// least is the one Zero Hour's `scanClosestTarget` takes.
type Candidate = (bool, usize, u128, StableId);

impl DefenseScan<'_, '_, '_> {
    /// The unit `defense`, of a weapon of `range`, fires at now, if any, and the scans of `track`
    /// it makes: a scan when its time came, then, when the weapon is `ready`, its target while it
    /// stands within range, or, once it died, went or left the range it stood in, the target a
    /// scan made at once takes; a target found beyond the range is tracked until it comes within,
    /// as Zero Hour's `PointDefenseLaserUpdate::fireWhenReady` tracks it every frame, which scans
    /// again within 0 to 3 frames where this scans at once.
    pub(crate) fn defend(
        &self,
        defense: &Defense,
        range: ActionRange,
        track: &mut Track,
        ready: bool,
        now: Tick,
    ) -> Option<LivingUnit> {
        let mut scanned = track.scan <= now;
        if scanned {
            self.rescan(defense, range, track, now);
        }
        if !ready {
            return None;
        }
        loop {
            let tracked = track.target?;
            match self.targets.enemy(self.team, tracked.unit) {
                Some(unit) if self.within(range, &unit) => {
                    track.target = Some(Tracked {
                        in_range: true,
                        ..tracked
                    });
                    return Some(unit);
                }
                Some(_) if !tracked.in_range => return None,
                _ => {
                    // A scan's target stands where the scan found it, so a second scan in one
                    // tick never comes.
                    assert!(!scanned, "a scan's target stands as the scan found it");
                    self.rescan(defense, range, track, now);
                    scanned = true;
                }
            }
        }
    }

    /// Scans for `defense`, of a weapon of `range`, as `track` is due a scan at `now`: it tracks
    /// the unit `scan` takes, and scans next a period later.
    fn rescan(&self, defense: &Defense, range: ActionRange, track: &mut Track, now: Tick) {
        track.target = self.scan(defense, range);
        track.scan = now.after(defense.scan);
    }

    /// The enemy a scan of `defense`, of a weapon of `range`, takes: of the units its team sees
    /// within its scan range that a rank of its targets selects, the nearest within the weapon's
    /// range of the first rank that selects one, else of the next; when none stands within it,
    /// the nearest beyond it in the same order; the lower stable id at one distance. None when
    /// no unit stands within the scan range.
    fn scan(&self, defense: &Defense, range: ActionRange) -> Option<Tracked> {
        let metric = self.targets.metric();
        let bound = (defense.scan_range.get())
            .checked_add(self.from.shape.bound())
            .unwrap_or(Num::MAX);
        let mut best: Option<Candidate> = None;
        self.near
            .current()
            .visit_near(self.from.position, bound, |entry| {
                let other = entry.id;
                if other == self.id {
                    return ControlFlow::Continue(());
                }
                let Some(unit) = self.targets.enemy(self.team, other) else {
                    return ControlFlow::Continue(());
                };
                let relation = self.targets.relation(self.team, unit.team);
                let rank = defense
                    .targets
                    .iter()
                    .position(|filters| filters.selects(relation, unit.tags));
                let Some(rank) = rank else {
                    return ControlFlow::Continue(());
                };
                if !self.targets.reaches(self.from, defense.scan_range, &unit) {
                    return ControlFlow::Continue(());
                }
                let distance = metric
                    .offset(self.from.position, unit.position)
                    .length_squared_bits();
                let candidate = (!self.within(range, &unit), rank, distance, other);
                if best.is_some_and(|best| candidate >= best) || !self.seen.sees(self.team, other) {
                    return ControlFlow::Continue(());
                }
                best = Some(candidate);
                ControlFlow::Continue(())
            });
        best.map(|(beyond, _, _, unit)| Tracked {
            unit,
            in_range: !beyond,
        })
    }

    /// Whether a weapon of `range` reaches `unit` from the defending unit's edge.
    fn within(&self, range: ActionRange, unit: &LivingUnit) -> bool {
        match range {
            ActionRange::Meters(range) => self.targets.reaches(self.from, range, unit),
            ActionRange::Global => true,
        }
    }
}
