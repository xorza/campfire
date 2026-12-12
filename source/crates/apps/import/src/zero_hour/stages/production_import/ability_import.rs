use std::collections::BTreeSet;

use campfire_actions::ActionRange;
use campfire_common::DeclaredName;
use campfire_math::Distance;
use campfire_values::FilterData;

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::ini_special_ability::IniSpecialAbility;
use crate::zero_hour::format::ini::special_power_ini::SpecialPowerKind;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::stages::production_cx::ProductionCx;
use crate::zero_hour::stages::production_import::ability_cast::{AbilityCast, AbilityEffect};
use crate::zero_hour::stages::production_import::needed_upgrades::NeededUpgrades;
use crate::zero_hour::stages::production_import::power_import::MadePower;
use crate::zero_hour::stages::production_import::{
    ImportedAction, MadeSection, NamedButton, ProductionImport, action_message,
};
use crate::zero_hour::types::import_names::NamedObject;

/// The special abilities production converts to casts of their units, each action made once.
#[derive(Debug, Default)]
pub(crate) struct AbilityImport {
    /// The casts made, by their ids.
    made: BTreeSet<DeclaredName>,
}

/// A special power's button whose producer runs its power by a `SpecialAbilityUpdate`: the
/// power's name and the producer's module of it.
#[derive(Debug, Clone, Copy)]
pub(super) struct AbilityAt<'r> {
    pub(super) power: &'r str,
    pub(super) module: &'r IniSpecialAbility,
}

impl AbilityImport {
    /// Converts the special power button `named` of the set of `producer`, whose module of its
    /// power is `at`'s, to a cast of the producer, made once for each producer
    /// (capture-hack-and-sabotage.md, A special ability is a cast): of the effect of its power's
    /// `Enum`, and, under `NEED_UPGRADE`, of the tag of `needed` its producer holds while it or
    /// its player holds the upgrade (09-zero-hour.md, A button needs its upgrade by a tag); its
    /// action, unless it drops the button.
    pub(super) fn ability<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        named: NamedButton<'_>,
        at: AbilityAt<'_>,
    ) -> Option<MadePower<'r>> {
        let made = self.convert(cx, needed, producer, named, at);
        made.map_err(|cause| cx.stores.losses.drop(Dropped::of(named.name, cause)))
            .ok()
    }

    /// What the ability `at` makes, or why it drops the button.
    fn convert<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        named: NamedButton<'_>,
        at: AbilityAt<'_>,
    ) -> Result<MadePower<'r>, PowerDropCause> {
        let rules = cx.rules;
        let power = rules
            .powers
            .named(at.power)
            .ok_or(PowerDropCause::NoPower)?;
        let (effect, kind) = match power.kind {
            SpecialPowerKind::CaptureBuilding => (AbilityEffect::Capture, "capture"),
            SpecialPowerKind::Other => return Err(PowerDropCause::Ability),
        };
        let cast = Self::cast(
            at.module,
            power.reload_ms,
            effect,
            rules.names.captured.to_vec(),
        )?;
        let id = producer
            .name
            .id(kind)
            .map_err(|_| PowerDropCause::LongName)?;
        let when = needed.when(&mut cx.stores.additions, &producer.name, named.button);
        let when = when.map_err(|_| PowerDropCause::LongName)?;
        if at.module.pack_ms > 0 {
            let lost = Dropped::of(&producer.object.name, PowerDropCause::AbilityPack);
            cx.stores.losses.drop(lost);
        }
        let message = action_message(&id);
        let text = ProductionImport::text(&rules.strings, named.button, named.name);
        let action = self.made.insert(id.clone()).then(|| ImportedAction {
            keys: cast.keys(when, &message),
            made: MadeSection::Ability(cast),
        });
        Ok(MadePower {
            id,
            message,
            text,
            action,
            sciences: Vec::new(),
            unit: None,
        })
    }

    /// The cast of `module`, its power ready again after `reload_ms`, that does `effect` at a unit
    /// of `targets`: its range its `StartAbilityRange`, everywhere for the original's of no
    /// bound, and its windup its unpack and its preparation, each in the game's frames; a cause
    /// for a range below 0 or a time below 0 or past what the game counts.
    fn cast(
        module: &IniSpecialAbility,
        reload_ms: u32,
        effect: AbilityEffect,
        targets: Vec<FilterData>,
    ) -> Result<AbilityCast, PowerDropCause> {
        let range = if module.start_range >= IniSpecialAbility::NO_RANGE {
            ActionRange::Global
        } else {
            let meters = game_float::to_num(module.start_range).ok();
            let meters = meters.and_then(Distance::new);
            ActionRange::Meters(meters.ok_or(PowerDropCause::AbilityNumber)?)
        };
        let ms = |ms| game_time::of_ms(ms).map_err(|_| PowerDropCause::AbilityNumber);
        Ok(AbilityCast {
            targets,
            range,
            windup_ms: ms(module.unpack_ms)? + ms(module.prep_ms)?,
            reload_ms,
            effect,
        })
    }
}
