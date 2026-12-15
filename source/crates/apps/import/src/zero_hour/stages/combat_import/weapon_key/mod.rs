use campfire_common::DeclaredName;
use campfire_values::{FilterTag, TagFilterData};

use crate::zero_hour::format::ini::object_ini::fight_data::PreferredKinds;
use crate::zero_hour::format::ini::object_ini::set_condition::SetKind;
use crate::zero_hour::loss::weapon_drop_cause::WeaponDropCause;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::types::set_choice::SetTest;
use crate::zero_hour::types::slot_lock::SlotLock;

/// All that decides a weapon's action but the weapon's own numbers (09-zero-hour.md, A weapon
/// action's id holds all that decides it): the weapon's name, the form its holder holds it in,
/// whether its holder needs a clear line for it, and the kinds its holder's slot prefers it
/// against, so two holders of one weapon share an action only when they hold it alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct WeaponKey<'a> {
    weapon: &'a str,
    form: WeaponForm<'a>,
    clear: bool,
    /// The kinds of the slot's `PreferredAgainst` that have a tag, at least one.
    prefers: Option<PreferredKinds>,
}

/// How a unit type holds a weapon: in its own sets, under a test of its set conditions, for a
/// type that switches its weapons, of its slot's lock, and, for one whose turret a tag enables, of
/// that tag, `armed`, as a battle plan enables its center's turret; by a portable structure it carries; as a
/// pulse, which it fires at its own place, a `FireWeaponUpdate`'s; as a death's, which it fires at
/// its own place as it dies, a `FireWeaponWhenDeadBehavior`'s or a slow death's; as a defense,
/// which it fires at what its scan tracks, a `PointDefenseLaserUpdate`'s; as a strike's
/// payload, which its missile detonates where it ends, a `VisiblePayloadWeaponTemplate`; as a
/// touch's, which it fires at each object that touches it, a `FireWeaponCollide`'s; or as a
/// cleanup's, in its own sets under a test of its set conditions, which it fires at the hazards
/// its scan finds alone, a `CleanupHazardUpdate`'s (09-zero-hour.md, An ambulance cleans what
/// its scan finds).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WeaponForm<'a> {
    Own {
        test: SetTest,
        lock: Option<SlotLock>,
        armed: Option<&'a DeclaredName>,
    },
    Carried(&'a CarriedWeapons),
    Pulse,
    Death,
    Defense,
    Mine,
    Payload,
    Touch,
    Cleanup {
        test: SetTest,
    },
}

/// The weapons of a portable structure its carrier holds: the structure's name, which each of its
/// actions takes after the weapon's, and the tag of the upgrade that makes it, which arms them,
/// none for its carrier's payload, armed always.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CarriedWeapons {
    pub(super) by: DeclaredName,
    pub(super) tag: Option<DeclaredName>,
}

impl<'a> WeaponKey<'a> {
    /// The key of `weapon` held as `form` in a slot whose `PreferredAgainst` is `preferred`, with
    /// no need of a clear line: it prefers no target for no line, for a line of no kind, as
    /// `KINDOFMASK_ANY_SET` gates the preference (`WeaponSet::chooseBestWeaponForTarget`), and for
    /// a kind of no tag, as `BALLISTIC_MISSILE`, which no unit of the engine's is, so no target is
    /// of all its kinds.
    pub(super) fn new(
        weapon: &'a str,
        form: WeaponForm<'a>,
        preferred: Option<PreferredKinds>,
    ) -> Self {
        let tagged = |kinds: &PreferredKinds| {
            let PreferredKinds {
                infantry,
                vehicle,
                structure,
                aircraft,
                other,
            } = *kinds;
            !other && (infantry || vehicle || structure || aircraft)
        };
        Self {
            weapon,
            form,
            clear: false,
            prefers: preferred.filter(tagged),
        }
    }

    /// `weapon_<name>`, the name every action of the weapon starts with, which the modifiers of
    /// its stages take; a long name past the bytes a name holds.
    pub(super) fn base(&self) -> Result<DeclaredName, WeaponDropCause> {
        ImportName::latin(self.weapon)
            .id("weapon")
            .map_err(|_| WeaponDropCause::LongName)
    }

    /// The action's name: `base`; then for a weapon of its own sets that tests anything, `if` and
    /// the codes of its set test and of its lock, as `if_u_ls`, then its arming tag's name, a
    /// carried one's structure's name, `pulse` for a pulse's or `defense` for a defense's, and
    /// `cleanup` for a cleanup's, after its set test's `if` and codes for one that tests anything; then `_clear` for one that needs a clear
    /// line; then `_vs_` and a letter for each kind it prefers, of `i`, `v`, `s` and `a`, in that
    /// order. A long name past the bytes a name holds.
    pub(super) fn id(&self) -> Result<DeclaredName, WeaponDropCause> {
        let form = match self.form {
            WeaponForm::Own { test, lock, armed } => {
                let mut suffix = "if".to_owned();
                test.push_codes(&mut suffix);
                if let Some(lock) = lock {
                    lock.push_codes(&mut suffix);
                }
                if let Some(armed) = armed {
                    suffix.push('_');
                    suffix.push_str(armed.as_str());
                }
                (suffix.len() > "if".len()).then_some(suffix)
            }
            WeaponForm::Carried(carried) => Some(carried.by.as_str().to_owned()),
            WeaponForm::Pulse => Some("pulse".to_owned()),
            WeaponForm::Death => Some("death".to_owned()),
            WeaponForm::Defense => Some("defense".to_owned()),
            WeaponForm::Mine => Some("mine".to_owned()),
            WeaponForm::Payload => Some("payload".to_owned()),
            WeaponForm::Touch => Some("touch".to_owned()),
            WeaponForm::Cleanup { test } => {
                let mut suffix = "if".to_owned();
                test.push_codes(&mut suffix);
                Some(if suffix.len() > "if".len() {
                    suffix + "_cleanup"
                } else {
                    "cleanup".to_owned()
                })
            }
        };
        let versus = self.prefers.map(|kinds| {
            let letters = [
                (kinds.infantry, 'i'),
                (kinds.vehicle, 'v'),
                (kinds.structure, 's'),
                (kinds.aircraft, 'a'),
            ];
            let letters = letters.into_iter().filter(|&(holds, _)| holds);
            let mut versus = "vs_".to_owned();
            versus.extend(letters.map(|(_, letter)| letter));
            versus
        });
        let mut id = self.base()?;
        let clear = self.clear.then(|| "clear".to_owned());
        for suffix in form.iter().chain(&clear).chain(&versus) {
            id = ImportName::of(id.as_str().as_bytes())
                .suffixed(suffix)
                .map_err(|_| WeaponDropCause::LongName)?;
        }
        Ok(id)
    }

    /// The same key, its holder needing a clear line for it.
    #[must_use]
    pub(super) const fn cleared(self) -> Self {
        Self {
            clear: true,
            ..self
        }
    }

    /// Whether its holder fires it at its own place, as a pulse, as it dies, or as a missile that
    /// ends.
    pub(super) const fn fires_at_place(&self) -> bool {
        matches!(
            self.form,
            WeaponForm::Pulse | WeaponForm::Death | WeaponForm::Payload
        )
    }

    /// Whether a projectile sets it off, as a strike's missile sets off its payload's weapon, so
    /// its blast's source is the projectile and not the unit it came from
    /// (`WeaponStore::handleProjectileDetonation`).
    pub(super) const fn set_off_by_projectile(&self) -> bool {
        matches!(self.form, WeaponForm::Payload)
    }

    /// Whether its holder fires it as it dies.
    pub(super) const fn fires_at_death(&self) -> bool {
        matches!(self.form, WeaponForm::Death)
    }

    /// Whether its holder fires it once at each time it goes off, whatever its period, as
    /// `createAndFireTempWeapon` fires a weapon: as it dies, as a mine of it goes off, as a
    /// missile detonates it, or as a touch fires it, which `FireWeaponCollide::onCollide` loads
    /// again before each shot.
    pub(super) const fn fires_once(&self) -> bool {
        matches!(
            self.form,
            WeaponForm::Death | WeaponForm::Mine | WeaponForm::Payload | WeaponForm::Touch
        )
    }

    /// Whether its holder fires it at hazards alone, as a cleanup's.
    pub(super) const fn cleans(&self) -> bool {
        matches!(self.form, WeaponForm::Cleanup { .. })
    }

    /// Whether its holder needs a clear line for it.
    pub(super) const fn needs_clear_line(&self) -> bool {
        self.clear
    }

    /// The test of its holder's tags the action takes: its set test's of `names`' tags of the set
    /// conditions, then its lock's, then its arming tag, for a weapon of its own sets, and its set
    /// test's for a cleanup's, none when they test nothing; the tag of the upgrade that makes its structure for a carried one, none
    /// for its carrier's payload; and none for a pulse, a death's, a defense, a mine or a
    /// strike's payload, which no slot holds.
    pub(super) fn when(&self, names: &RulesNames) -> Option<TagFilterData> {
        match self.form {
            WeaponForm::Own { test, lock, armed } => {
                let locks = lock.into_iter().flat_map(|lock| lock.tags(names));
                let armed = armed.map(|armed| FilterTag {
                    name: armed.clone(),
                    negated: false,
                });
                let tags = test.tags(SetKind::Weapon, names).chain(locks).chain(armed);
                let mut tags = tags.peekable();
                tags.peek().is_some().then(|| TagFilterData::new(tags))
            }
            WeaponForm::Cleanup { test } => {
                let mut tags = test.tags(SetKind::Weapon, names).peekable();
                tags.peek().is_some().then(|| TagFilterData::new(tags))
            }
            WeaponForm::Carried(carried) => carried.tag.as_ref().map(|tag| {
                TagFilterData::new([FilterTag {
                    name: tag.clone(),
                    negated: false,
                }])
            }),
            WeaponForm::Pulse
            | WeaponForm::Death
            | WeaponForm::Defense
            | WeaponForm::Mine
            | WeaponForm::Payload
            | WeaponForm::Touch => None,
        }
    }

    /// The filter of the targets of all the kinds it prefers, by their tags of `names`, as
    /// `isKindOfMulti` tests the mask (09-zero-hour.md, The import converts what the choice and the
    /// answer read).
    pub(super) fn prefers(&self, names: &RulesNames) -> Option<TagFilterData> {
        let kinds = self.prefers?;
        let tags = [
            (kinds.infantry, &names.infantry),
            (kinds.vehicle, &names.vehicle),
            (kinds.structure, &names.structure),
            (kinds.aircraft, &names.aircraft),
        ];
        let tags = tags
            .into_iter()
            .filter(|&(holds, _)| holds)
            .map(|(_, tag)| FilterTag {
                name: tag.clone(),
                negated: false,
            });
        Some(TagFilterData::new(tags))
    }
}

#[cfg(test)]
mod tests;
