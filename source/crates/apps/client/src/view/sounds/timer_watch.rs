use campfire_actions::PublicTimers;
use campfire_client_files::Whose;
use campfire_common::{PlayerSlot, Tick};
use campfire_sim::StableId;
use campfire_values::ActionId;

/// The public cooldowns the client watches for its announcer (02-engine-core.md, An announcement
/// tells what its player's client sees): every player's, as each step finds them, up to `MOST`,
/// and the moments of the last step, each of its cooldown's action and whose it is. A cooldown
/// new to a player the client saw before comes, as Zero Hour's superweapon is detected as its
/// building completes; one ready that is not starts, as its power is launched; and one not ready
/// that is ends, as `InGameUI` tells it ready. A player's first sight comes with no moment, as the
/// client then learns of what came before.
#[derive(Debug)]
pub(super) struct TimerWatch {
    known: Vec<WatchedTimer>,
    fresh: Vec<WatchedTimer>,
    seen: Vec<PlayerSlot>,
    moments: Vec<TimerMoment>,
}

/// A player's public cooldowns, as a step reads them: its player slot, whose it is to the client's
/// player, and its timers.
#[derive(Debug, Clone, Copy)]
pub(super) struct PlayerTimers<'a> {
    pub(super) player: PlayerSlot,
    pub(super) whose: Whose,
    pub(super) timers: &'a PublicTimers,
}

/// A moment of a public cooldown: what came of it, its action, and whose it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TimerMoment {
    pub(super) kind: MomentKind,
    pub(super) action: ActionId,
    pub(super) whose: Whose,
}

/// What came of a public cooldown: it came to its player, it started, or it ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MomentKind {
    Came,
    Used,
    Ready,
}

/// A cooldown watched: its player, its unit, its slot and its action, which name it, and whether
/// it was ready.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WatchedTimer {
    key: TimerKey,
    ready: bool,
}

/// What names a cooldown watched, in the order the watch keeps them: its player, its unit, its
/// slot and its action, which a slot that changes its action makes another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct TimerKey {
    player: PlayerSlot,
    unit: StableId,
    slot: u8,
    action: ActionId,
}

impl TimerWatch {
    /// The most cooldowns watched, and the most players seen: past them, a cooldown or a player
    /// is not watched, and tells no moment.
    pub(super) const MOST: usize = 256;

    /// A watch of nothing seen yet.
    pub(super) fn new() -> Self {
        Self {
            known: Vec::with_capacity(Self::MOST),
            fresh: Vec::with_capacity(Self::MOST),
            seen: Vec::with_capacity(Self::MOST),
            moments: Vec::with_capacity(2 * Self::MOST),
        }
    }

    /// Steps the watch at `now` over `players`' cooldowns, a player once each: each cooldown's
    /// moments since the last step, a ready one ready at `now`.
    pub(super) fn step<'a>(
        &mut self,
        now: Tick,
        players: impl IntoIterator<Item = PlayerTimers<'a>>,
    ) {
        self.fresh.clear();
        self.moments.clear();
        for of in players {
            let seen = self.seen.contains(&of.player);
            if !seen && self.seen.len() < Self::MOST {
                self.seen.push(of.player);
            }
            for timer in of.timers.iter() {
                if self.fresh.len() == Self::MOST {
                    break;
                }
                let key = TimerKey {
                    player: of.player,
                    unit: timer.unit,
                    slot: timer.slot,
                    action: timer.action,
                };
                let ready = timer.ready_by(now) <= now;
                self.fresh.push(WatchedTimer { key, ready });
                let mut moment = |kind| {
                    self.moments.push(TimerMoment {
                        kind,
                        action: timer.action,
                        whose: of.whose,
                    });
                };
                match self.known.binary_search_by_key(&key, |known| known.key) {
                    Ok(at) => match (self.known[at].ready, ready) {
                        (true, false) => moment(MomentKind::Used),
                        (false, true) => moment(MomentKind::Ready),
                        _ => {}
                    },
                    Err(_) if seen => {
                        moment(MomentKind::Came);
                        if ready {
                            moment(MomentKind::Ready);
                        }
                    }
                    Err(_) => {}
                }
            }
        }
        self.fresh.sort_unstable_by_key(|timer| timer.key);
        std::mem::swap(&mut self.known, &mut self.fresh);
    }

    /// The moments of the last step, by player and in each player's order of its cooldowns.
    pub(super) fn moments(&self) -> &[TimerMoment] {
        &self.moments
    }
}

#[cfg(test)]
mod tests {
    use campfire_actions::{PublicTimer, SlotTime};

    use super::*;

    #[test]
    fn a_cooldown_comes_starts_and_ends_and_a_players_first_sight_tells_nothing() {
        let (own, enemy) = (PlayerSlot::new(0), PlayerSlot::new(1));
        let action = |id| ActionId::new(id);
        let timer = |unit: u32, slot, id, ready_at| PublicTimer {
            unit: StableId::of_player(PlayerSlot::new(10 + unit)),
            slot,
            action: action(id),
            time: SlotTime {
                ready_at: Tick::new(ready_at),
                charges: None,
                toggle: false,
                waits_from: None,
            },
        };
        let mut watch = TimerWatch::new();
        let mut step = |now, own_timers: &[PublicTimer], enemy_timers: &[PublicTimer]| {
            let [own_timers, enemy_timers] =
                [own_timers, enemy_timers].map(|timers| PublicTimers::sorted(timers.to_vec()));
            let players = [
                PlayerTimers {
                    player: own,
                    whose: Whose::Own,
                    timers: &own_timers,
                },
                PlayerTimers {
                    player: enemy,
                    whose: Whose::Enemy,
                    timers: &enemy_timers,
                },
            ];
            watch.step(Tick::new(now), players);
            watch.moments().to_vec()
        };
        let moment = |kind, id, whose| TimerMoment {
            kind,
            action: action(id),
            whose,
        };
        // First seen, the enemy's nuke cooling and the own scud storm ready tell nothing.
        let nuke = timer(1, 0, 7, 100);
        let storm = timer(2, 1, 8, 0);
        assert_eq!(step(10, &[storm], &[nuke]), []);
        // The nuke ready at 100, not before; the own storm launched, to 400.
        assert_eq!(step(99, &[storm], &[nuke]), []);
        let launched = timer(2, 1, 8, 400);
        assert_eq!(
            step(100, &[launched], &[nuke]),
            [
                moment(MomentKind::Used, 8, Whose::Own),
                moment(MomentKind::Ready, 7, Whose::Enemy),
            ]
        );
        // A new cannon of the enemy's, cooling, comes; a captured one, ready, comes ready; and a
        // slot of another action is another cooldown.
        let cannon = timer(3, 0, 9, 900);
        let captured = timer(4, 0, 9, 0);
        let changed = timer(2, 1, 10, 400);
        assert_eq!(
            step(101, &[changed], &[nuke, cannon, captured]),
            [
                moment(MomentKind::Came, 10, Whose::Own),
                moment(MomentKind::Came, 9, Whose::Enemy),
                moment(MomentKind::Came, 9, Whose::Enemy),
                moment(MomentKind::Ready, 9, Whose::Enemy),
            ]
        );
        // Unchanged, a step tells nothing; a cooldown gone goes silently.
        assert_eq!(step(102, &[changed], &[nuke, cannon, captured]), []);
        assert_eq!(step(103, &[], &[cannon]), []);
        // A cooldown back after it went comes again.
        assert_eq!(
            step(104, &[], &[nuke, cannon]),
            [
                moment(MomentKind::Came, 7, Whose::Enemy),
                moment(MomentKind::Ready, 7, Whose::Enemy)
            ]
        );
    }
}
