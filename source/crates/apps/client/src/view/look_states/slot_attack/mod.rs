use std::num::NonZeroU16;

use campfire_actions::{ActionProgress, ActionSlots, InProgress, SlotTimes};
use campfire_client_files::AttackPhase;
use campfire_combat::ClipShots;
use campfire_common::Tick;

use crate::view::fire_seen::FireSeen;
use crate::view::weapon_clips::WeaponClips;

/// What an attack's phase reads of a unit at the tick `now`: its progress and its slots, its
/// slots' times and its clips' shots where its client holds them, the shots its drawing saw,
/// where it holds slots, the weapons' clips, and the tick its states were last picked at.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AttackParts<'a> {
    pub(crate) progress: &'a ActionProgress,
    pub(crate) slots: &'a ActionSlots,
    pub(crate) times: Option<&'a SlotTimes>,
    pub(crate) clips: Option<&'a ClipShots>,
    pub(crate) seen: Option<&'a FireSeen>,
    pub(crate) weapons: &'a WeaponClips,
    pub(crate) picked: Tick,
    pub(crate) now: Tick,
}

/// What an attack's phase reads of one slot at the tick `now`: whether its unit attacks; whether
/// it strikes, its attack under way, or its shot in this tick or in one since its states were
/// last picked, as a frame of several ticks shows a shot of each; the end of its pre-attack no shot
/// spent; the tick it is ready again, where its client holds it; whether its weapon fires in
/// clips and its clip is full, so its last shot emptied it; and the shots of its clip and those
/// it fired since its clip was last full, where its client holds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SlotAttack {
    pub(crate) attacking: bool,
    pub(crate) striking: bool,
    pub(crate) pre_attack_until: Option<Tick>,
    pub(crate) ready_at: Option<Tick>,
    pub(crate) reloads: bool,
    pub(crate) clip_shots: Option<NonZeroU16>,
    pub(crate) fired: u16,
    pub(crate) now: Tick,
}

impl AttackParts<'_> {
    /// What the phase of `slot` reads of the unit. Its shot's tick is the one its effect played
    /// in (02-engine-core.md, A shot plays in its tick's first prediction).
    pub(crate) fn slot(&self, slot: u8) -> SlotAttack {
        let under_way = matches!(
            self.progress.in_progress(),
            Some(InProgress::Attack { slot: of, .. }) if of == slot
        );
        let pre_attack = self.progress.pre_attack();
        let pre_attack = pre_attack.filter(|pre| pre.slot == slot && !pre.spent);
        let held = self.slots.slot(slot);
        let action = held.and_then(|held| held.action);
        let clipped = action.is_some_and(|action| self.weapons.has_clip(action));
        let full = action
            .zip(self.clips)
            .is_some_and(|(action, clips)| clips.is_full(action));
        let rank = held.and_then(|held| held.rank);
        let clip_shots = action
            .zip(rank)
            .and_then(|(action, rank)| self.weapons.shots(action, rank));
        let fired = action
            .zip(self.clips)
            .map_or(0, |(action, clips)| clips.fired(action));
        let fired_at = self.seen.and_then(|seen| seen.fired(slot));
        let shot = fired_at.is_some_and(|fired| fired > self.picked || fired == self.now);
        SlotAttack {
            attacking: self.progress.attack_target().is_some(),
            striking: under_way || shot,
            pre_attack_until: pre_attack.map(|pre| pre.done_at),
            ready_at: self
                .times
                .and_then(|times| times.iter().nth(usize::from(slot)))
                .map(|time| time.ready_at),
            reloads: clipped && full,
            clip_shots: clip_shots.filter(|_| self.clips.is_some()),
            fired,
            now: self.now,
        }
    }
}

/// The rounds the clip of a slot lacks, and whether it lacks them as it reloads, until its slot is
/// ready, so they come back with no change its client sees.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ClipLack {
    pub(crate) rounds: u16,
    pub(crate) reloads: bool,
}

impl SlotAttack {
    /// What its clip lacks, as Zero Hour gives its draw its clip's remaining ammo
    /// (`Object::adjustModelConditionForWeaponStatus`): every round while it reloads, until it is
    /// ready, else the shots it fired since its clip was last full; none for a weapon of no clip,
    /// or of a unit whose clips its client does not hold.
    pub(crate) fn lack(self) -> ClipLack {
        let Some(shots) = self.clip_shots else {
            return ClipLack::default();
        };
        let waits = self.ready_at.is_some_and(|ready_at| self.now < ready_at);
        if self.reloads && waits {
            return ClipLack {
                rounds: shots.get(),
                reloads: true,
            };
        }
        ClipLack {
            rounds: self.fired,
            reloads: false,
        }
    }

    /// Its phase, as `Object::updateDrawableWeaponState` sets its weapon's condition: none unless
    /// its unit attacks; its shot, which comes first; its pre-attack, until its end; the reload of
    /// its clip, until it is ready; the wait for its next shot until then; and none once it is
    /// ready.
    pub(crate) fn phase(self) -> Option<AttackPhase> {
        if !self.attacking {
            return None;
        }
        if self.striking {
            return Some(AttackPhase::Firing);
        }
        if self.pre_attack_until.is_some_and(|until| self.now < until) {
            return Some(AttackPhase::PreAttack);
        }
        let waits = self.ready_at.is_some_and(|ready_at| self.now < ready_at);
        waits.then_some(if self.reloads {
            AttackPhase::Reloading
        } else {
            AttackPhase::Between
        })
    }
}

#[cfg(test)]
mod tests;
