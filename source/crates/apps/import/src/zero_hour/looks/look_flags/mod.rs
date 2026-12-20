use std::collections::BTreeSet;

use campfire_airfields::Airfields;
use campfire_client_files::{
    AttackPhase, ConditionTest, DoorStage, LifeShare, OwnCondition, SiteStage, SteerStage,
};
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_production::Production;
use campfire_units::OnWings;

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::game_data_ini::GameDataIni;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_module::UpgradeEffect;
use crate::zero_hour::format::ini::object_ini::set_condition::{SetCondition, SetKind};
use crate::zero_hour::looks::own_look::OwnLook;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::types::upgrade_tag;

/// What each condition flag of Zero Hour's draw modules tests of a unit, as its looks' conditions
/// name them (09-zero-hour.md, A condition is the game's name for a test): `NIGHT` and `SNOW` the
/// map's; `DAMAGED` and `REALLYDAMAGED` its life above and at most the shares of
/// `UnitDamagedThreshold` and `UnitReallyDamagedThreshold`, each apart from the other, as
/// `calcDamageState` sets one damage state; `MOVING` its walk; `ATTACKING` its attack target;
/// `CAPTURED` its owner, as only `TechBuildingBehavior` sets it, while a playable player holds its
/// object (`TechBuildingBehavior::update`); `DYING` and `RUBBLE` its death, which a slow death
/// keeps it for, as `RUBBLE` is the damage state of no life; `AWAITING_CONSTRUCTION` and
/// `PARTIALLY_CONSTRUCTED` a site before and after a builder first built it, and
/// `ACTIVELY_BEING_CONSTRUCTED` the engine's tag of a site that grew in the tick, as a dozer's
/// `DozerAIUpdate` sets them; `PREATTACK_<slot>`, `FIRING_<slot>`, `BETWEEN_FIRING_SHOTS_<slot>`
/// and `RELOADING_<slot>` each phase of an attack of the weapons of the slot `A`, `B` or `C`, the
/// look's group at that slot's place, and `USING_WEAPON_<slot>` any of them;
/// `WEAPONSET_PLAYER_UPGRADE` the tag of a `WeaponSetUpgrade`; `CONTINUOUS_FIRE_MEAN`,
/// `CONTINUOUS_FIRE_FAST` and `CONTINUOUS_FIRE_SLOW` the tags of a streak's stages and of its fall,
/// which their modifiers give; `AFLAME` and `SMOLDERING` the tags of a burning and of a unit burned
/// out, as `FlammableUpdate` sets them (09-zero-hour.md, Aflame is a modifier, burned a tag);
/// `UNPACKING`, `DEPLOYED` and `PACKING` its deploy's stages (02-engine-core.md, A door may follow
/// its action's cooldown); `JETEXHAUST` the engine tag `on_wings` and `JETAFTERBURNER` the engine
/// tag `afterburner` (04-capabilities/airfields.md, A jet's exhaust and afterburners are tags);
/// `CENTER_TO_LEFT`, `LEFT_TO_CENTER`, `CENTER_TO_RIGHT` and `RIGHT_TO_CENTER` its steer's stages
/// (02-engine-core.md, A look may steer); a flag an upgrade module of an object sets the tag of its
/// name, which the module's modifier gives, and `POWER_PLANT_UPGRADING`, which a plant's rods hold
/// before its `PowerPlantUpgrade`'s (09-zero-hour.md, An upgrade's look is a tag; 09-zero-hour.md,
/// The rods extend for a time); and any other flag none, a condition no test says, which a set
/// counts (02-engine-core.md, A set counts the conditions no test says).
#[derive(Debug)]
pub(crate) struct LookFlags {
    damaged: LifeShare,
    really_damaged: LifeShare,
    weapon_upgrade: DeclaredName,
    continuous_fire: [DeclaredName; 3],
    aflame: DeclaredName,
    burned: DeclaredName,
    riders: [DeclaredName; 8],
    upgraded: BTreeSet<DeclaredName>,
    night: OwnCondition,
    snow: OwnCondition,
}

/// A flag's condition: its name, and its test, none for a condition no test says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FlagCondition {
    pub(crate) name: DeclaredName,
    pub(crate) test: Option<ConditionTest>,
}

impl LookFlags {
    /// The lives of a damaged and a really damaged unit, of `game_data`'s thresholds, as
    /// `ActiveBody::calcDamageState` takes them: a life above 0 is really damaged at or below
    /// `UnitReallyDamagedThreshold` of its most, and damaged above it, at or below
    /// `UnitDamagedThreshold`; an error for thresholds that do not fall from 1 to above 0.
    pub(crate) fn damage_bands(game_data: &GameDataIni) -> Result<[LifeShare; 2], ZeroHourError> {
        let share = |threshold: f32| {
            game_float::to_num(threshold).map_err(|_| ZeroHourError::DamageThresholds)
        };
        let damaged = share(game_data.damaged_threshold)?;
        let really_damaged = share(game_data.really_damaged_threshold)?;
        let bands =
            LifeShare::new(really_damaged, damaged).zip(LifeShare::new(Num::ZERO, really_damaged));
        let (damaged, really_damaged) = bands.ok_or(ZeroHourError::DamageThresholds)?;
        Ok([damaged, really_damaged])
    }

    /// The shares of its most life at or below which a unit is damaged and really damaged.
    pub(crate) const fn damage_shares(&self) -> [Num; 2] {
        [self.damaged.at_most(), self.really_damaged.at_most()]
    }

    /// `MOVING` clears once its object is held up for more than a quarter of a second,
    /// `getNumFramesBlocked() > LOGICFRAMES_PER_SECOND / 4` (`AIInternalMoveToState::update`).
    pub(crate) const STILL_MS: u32 = 250;

    /// The flags' tests of `game_data`'s thresholds, the tags of `names`, and the flags the
    /// upgrade modules of `objects` set; an error for thresholds that do not fall from 1 to above
    /// 0.
    pub(crate) fn of(
        game_data: &GameDataIni,
        names: &RulesNames,
        objects: &ObjectIni,
    ) -> Result<Self, ZeroHourError> {
        let [damaged, really_damaged] = Self::damage_bands(game_data)?;
        let modules = objects.objects().flat_map(IniObject::upgrades);
        let flags = modules.filter(|module| {
            matches!(
                module.effect,
                UpgradeEffect::PowerPlant | UpgradeEffect::ModelCondition { .. }
            )
        });
        let mut upgraded: BTreeSet<DeclaredName> = flags
            .filter_map(|module| upgrade_tag::of(module).ok().flatten())
            .collect();
        // A plant's rods extend under their own condition before its upgrade's (09-zero-hour.md,
        // The rods extend for a time).
        if upgraded.contains(&upgrade_tag::extended()) {
            upgraded.insert(upgrade_tag::extending());
        }
        Ok(Self {
            damaged,
            really_damaged,
            weapon_upgrade: names.weapon_upgrade.clone(),
            continuous_fire: [
                names.continuous_fire[0].clone(),
                names.continuous_fire[1].clone(),
                names.continuous_fire_slow.clone(),
            ],
            aflame: names.aflame.clone(),
            burned: names.burned.clone(),
            riders: [
                SetCondition::Rider1,
                SetCondition::Rider2,
                SetCondition::Rider3,
                SetCondition::Rider4,
                SetCondition::Rider5,
                SetCondition::Rider6,
                SetCondition::Rider7,
                SetCondition::Rider8,
            ]
            .map(|rider| names.set_condition(SetKind::Weapon, rider).clone()),
            upgraded,
            night: OwnLook::night(names),
            snow: OwnLook::snow(names),
        })
    }

    /// The test of `flag` when it is an attack's phase of a weapon slot, or its use at any phase,
    /// as `WeaponSet::getModelConditionForWeaponSlot` sets `USING_WEAPON_<slot>` beside each.
    fn attack(flag: &str) -> Option<ConditionTest> {
        let phases = [
            ("preattack_", Some(AttackPhase::PreAttack)),
            ("firing_", Some(AttackPhase::Firing)),
            ("between_firing_shots_", Some(AttackPhase::Between)),
            ("reloading_", Some(AttackPhase::Reloading)),
            ("using_weapon_", None),
        ];
        phases.into_iter().find_map(|(prefix, phase)| {
            let group = match flag.strip_prefix(prefix)? {
                "a" => 0,
                "b" => 1,
                "c" => 2,
                _ => return None,
            };
            Some(ConditionTest::Attack { group, phase })
        })
    }

    /// The test of `flag` when it is a production door's stage, `door_<n>_opening`,
    /// `door_<n>_waiting_open` or `door_<n>_closing` of the doors 1 to 4, as `ProductionUpdate`
    /// sets them (04-capabilities/production.md, A producer's door opens before its unit leaves).
    fn door(flag: &str) -> Option<ConditionTest> {
        let rest = flag.strip_prefix("door_")?;
        let (number, stage) = rest.split_once('_')?;
        let door = match number {
            "1" => 0,
            "2" => 1,
            "3" => 2,
            "4" => 3,
            _ => return None,
        };
        let stage = match stage {
            "opening" => DoorStage::Opening,
            "waiting_open" => DoorStage::Open,
            "closing" => DoorStage::Closing,
            _ => return None,
        };
        Some(ConditionTest::Door { door, stage })
    }

    /// The test of `flag` when it is a rider change's rider, `rider<n>` of the riders 1 to 8: the
    /// tag of its weapon set's `WEAPON_RIDER<n>`, which the change holds beside it
    /// (04-capabilities/interaction.md, A rider may change its container).
    fn rider(&self, flag: &str) -> Option<ConditionTest> {
        let number = flag.strip_prefix("rider")?.parse::<usize>().ok()?;
        let tag = self.riders.get(number.checked_sub(1)?)?;
        Some(ConditionTest::Tag { tag: tag.clone() })
    }

    /// The test of the engine tag of `name`.
    fn engine_tag(name: &str) -> ConditionTest {
        let tag = DeclaredName::new(name).expect("an engine tag's name is a name");
        ConditionTest::Tag { tag }
    }

    /// The condition of `flag`, a flag of a state in lowercase, and its test; an error for a
    /// flag that is no declared name.
    pub(crate) fn condition(&self, flag: &str) -> Result<FlagCondition, ZeroHourError> {
        let name =
            DeclaredName::new(flag).ok_or_else(|| ZeroHourError::ConditionFlag(flag.to_owned()))?;
        let test = match flag {
            attack if let Some(test) = Self::attack(attack) => test,
            door if let Some(test) = Self::door(door) => test,
            rider if let Some(test) = self.rider(rider) => test,
            "night" => ConditionTest::Map {
                own: Some(self.night.clone()),
            },
            "snow" => ConditionTest::Map {
                own: Some(self.snow.clone()),
            },
            "damaged" => ConditionTest::Life(self.damaged),
            "reallydamaged" => ConditionTest::Life(self.really_damaged),
            "dying" | "rubble" => ConditionTest::Dead,
            "attacking" => ConditionTest::Attacking,
            "captured" => ConditionTest::Owned,
            "unpacking" => ConditionTest::Deploy {
                stage: DoorStage::Opening,
            },
            "deployed" => ConditionTest::Deploy {
                stage: DoorStage::Open,
            },
            "packing" => ConditionTest::Deploy {
                stage: DoorStage::Closing,
            },
            "moving" => ConditionTest::Moving {
                still_ms: Self::STILL_MS,
            },
            "awaiting_construction" => ConditionTest::Site {
                stage: SiteStage::Waiting,
            },
            "partially_constructed" => ConditionTest::Site {
                stage: SiteStage::Started,
            },
            "actively_being_constructed" => Self::engine_tag(Production::BEING_BUILT.name()),
            "weaponset_player_upgrade" => ConditionTest::Tag {
                tag: self.weapon_upgrade.clone(),
            },
            "continuous_fire_mean" => ConditionTest::Tag {
                tag: self.continuous_fire[0].clone(),
            },
            "continuous_fire_fast" => ConditionTest::Tag {
                tag: self.continuous_fire[1].clone(),
            },
            "continuous_fire_slow" => ConditionTest::Tag {
                tag: self.continuous_fire[2].clone(),
            },
            "aflame" => ConditionTest::Tag {
                tag: self.aflame.clone(),
            },
            "smoldering" => ConditionTest::Tag {
                tag: self.burned.clone(),
            },
            "jetexhaust" => Self::engine_tag(OnWings::TAG.name()),
            "jetafterburner" => Self::engine_tag(Airfields::AFTERBURNER.name()),
            "center_to_left" => ConditionTest::Steer {
                stage: SteerStage::CenterToLeft,
            },
            "left_to_center" => ConditionTest::Steer {
                stage: SteerStage::LeftToCenter,
            },
            "center_to_right" => ConditionTest::Steer {
                stage: SteerStage::CenterToRight,
            },
            "right_to_center" => ConditionTest::Steer {
                stage: SteerStage::RightToCenter,
            },
            _ if self.upgraded.contains(&name) => ConditionTest::Tag { tag: name.clone() },
            _ => return Ok(FlagCondition { name, test: None }),
        };
        Ok(FlagCondition {
            name,
            test: Some(test),
        })
    }
}

#[cfg(test)]
mod tests;
