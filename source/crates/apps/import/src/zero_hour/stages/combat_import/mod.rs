use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::num::{NonZeroU8, NonZeroU16};

use campfire_client_files::{ClientUnit, FireBarrel, FireBone, LookDraw};
use campfire_codec::TomlTable;
use campfire_combat::{
    ArmorShare, AssistsData, BarrelData, BarrelsData, ClipRefill, DefenseData, MineData, PulseData,
    SpreadData, SwellData, TargetModifierData,
};
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_projectiles::ProjectileDeliveryData;
use campfire_values::{FilterData, FilterTag, Number, RelationSet, Stat, TagFilterData};

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::error::{NameClash, NameError, NameSpace};
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::game_frames;
use crate::zero_hour::format::ini::battle_plan::BattlePlan;
use crate::zero_hour::format::ini::damage_type::DamageType;
use crate::zero_hour::format::ini::death_type::DeathTypes;
use crate::zero_hour::format::ini::object_ini::ini_contain::ContainClass;
use crate::zero_hour::format::ini::object_ini::ini_demo_trap::IniDemoTrap;
use crate::zero_hour::format::ini::object_ini::ini_eject_pilot::IniEjectPilot;
use crate::zero_hour::format::ini::object_ini::ini_fire_weapon::IniFireWeapon;
use crate::zero_hour::format::ini::object_ini::ini_minefield::IniMinefield;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::ini_point_defense::IniPointDefense;
use crate::zero_hour::format::ini::object_ini::ini_status_test::{IniStatusTest, ObjectStatus};
use crate::zero_hour::format::ini::object_ini::object_kinds::{KindMask, ObjectKind, ObjectKinds};
use crate::zero_hour::format::ini::object_ini::set_condition::{
    SetCondition, SetConditions, SetKind,
};
use crate::zero_hour::format::ini::weapon_ini::IniWeapon;
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;
use crate::zero_hour::looks::carried_structure::CarriedStructure;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::eject_drop_cause::EjectDropCause;
use crate::zero_hour::loss::hole_drop_cause::HoleDropCause;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::loss::upgrade_drop_cause::UpgradeDropCause;
use crate::zero_hour::loss::weapon_drop_cause::WeaponDropCause;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::{ModeModifiers, ModifierSource};
use crate::zero_hour::rules::claimed_names::ClaimedNames;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::uplink_frames::UplinkFrames;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::combat_import::converted_shot::{ConvertedShot, WeaponShot};
use crate::zero_hour::stages::combat_import::converted_shots::ConvertedShots;
use crate::zero_hour::stages::combat_import::death_fire::DeathFire;
use crate::zero_hour::stages::combat_import::ejection::Ejection;
use crate::zero_hour::stages::combat_import::hole_death::HoleDeath;
use crate::zero_hour::stages::combat_import::strike_detonations::StrikeDetonations;
use crate::zero_hour::types::ability_lock::AbilityLock;
use crate::zero_hour::types::additions::Additions;
use crate::zero_hour::types::carried_look::CarriedLook;
use crate::zero_hour::types::import_names::{NamedType, ProjectileNames};
use crate::zero_hour::types::imported_type::ImportedType;
use crate::zero_hour::types::needed_upgrades::NeededUpgrades;
use crate::zero_hour::types::set_choice::{SetChoice, SetTest};
use crate::zero_hour::types::slot_lock::SlotLock;
use crate::zero_hour::types::stores::Stores;
use crate::zero_hour::types::weapon_switch::WeaponSwitch;

pub(crate) mod converted_shot;
pub(crate) mod converted_shots;
pub(crate) mod converted_weapon;
pub(crate) mod death_fire;
pub(crate) mod ejection;
mod fire_error;
mod fire_spread;
mod fire_touch;
mod hole_death;
pub(crate) mod imported_weapon;
pub(crate) mod object_fire;
mod set_weapon;
pub(crate) mod strike_detonations;
pub(crate) mod weapon_designation;
pub(crate) mod weapon_end;
mod weapon_key;
pub(crate) mod weapon_poison;

use crate::zero_hour::stages::combat_import::converted_weapon::{
    ConvertedWeapon, DamageBonus, FiredProjectile,
};
use crate::zero_hour::stages::combat_import::fire_error::FireError;
use crate::zero_hour::stages::combat_import::fire_touch::{FireTouch, TouchShot};
use crate::zero_hour::stages::combat_import::imported_weapon::{ImportedWeapon, WeaponSpawn};
use crate::zero_hour::stages::combat_import::object_fire::ObjectFire;
use crate::zero_hour::stages::combat_import::set_weapon::SetWeapon;
use crate::zero_hour::stages::combat_import::weapon_end::WeaponEnd;
use crate::zero_hour::stages::combat_import::weapon_key::{CarriedWeapons, WeaponForm, WeaponKey};

/// Zero Hour's combat (04-capabilities/combat.md, Armor by damage kind; 09-zero-hour.md, Life is
/// the original's; 09-zero-hour.md, A weapon converts when it hits one target at once;
/// 09-zero-hour.md, The import converts shells, splash, scatter, pitch, turrets and slow weapons;
/// 09-zero-hour.md, Zero Hour's upgrade flags are tags and stats; 09-zero-hour.md, The import
/// compiles the best match into tests): the weapons of each unit type's weapon sets that convert,
/// as attack actions, once for the whole import and each test of its set conditions under which
/// the original chooses a set that holds it, each in its type's slot kind `weapon`; the stats
/// their upgrades' damage bonuses name, each with what a `WeaponBonusUpgrade` adds to it; every
/// armor, the share of each damage kind it does not take whole; the projectile types of a
/// weapon's own, each with the object whose look it takes. It gives each type its actions of
/// the slot kind `weapon`, and the same actions by the place of their slot in its sets, which its
/// look's attack conditions test, as additions, gives the mode the modifiers of the weapons'
/// stages of continuous fire, `[modifiers.<weapon>_mean]`, `_fast` and `_slow`, each of what it
/// adds to the rate of fire and the tag of its condition (09-zero-hour.md, Continuous fire
/// converts), and writes to the losses the weapons it drops, the objects whose body it gives no
/// life or that start below their most life, and the weapons whose preference goes.
#[derive(Debug, Default)]
pub(crate) struct CombatImport {
    pub(crate) actions: BTreeMap<DeclaredName, ImportedWeapon>,
    /// The actions of the poisons' and the burnings' modifiers, by their ids.
    pub(crate) modifier_actions: BTreeMap<DeclaredName, TomlTable>,
    /// The death actions of the types' death weapons, by their ids.
    pub(crate) deaths: BTreeMap<DeclaredName, TomlTable>,
    /// The upgrades the death weapons' tests name, and the tags their holders hold while they
    /// hold them.
    needed: NeededUpgrades,
    /// The game's weapon each action converts, by the action.
    sources: BTreeMap<DeclaredName, String>,
    /// The bone of its unit's model each defense's beam starts at, its weapon's `LaserBoneName`
    /// in the case the import names a model's nodes, by the defense's action.
    laser_bones: BTreeMap<DeclaredName, String>,
    /// The types a weapon of their starting set arms.
    armed: BTreeSet<TypeName>,
    /// Whether a weapon it converted designates its target.
    designates: bool,
    /// The mode's target modifiers: of a designated target, when a weapon designates one and the
    /// game's bonus of `TARGET_FAERIE_FIRE` changes the rate of fire.
    pub(crate) target_modifiers: Vec<TargetModifierData>,
    pub(crate) bonuses: BTreeMap<Stat, Number>,
    pub(crate) armors: BTreeMap<DeclaredName, BTreeMap<DeclaredName, ArmorShare>>,
    projectile_looks: Vec<ProjectileLook>,
}

/// A type whose object fires weapons as it dies: its name, its object, whether it lives, whether
/// it is a projectile, and the rules its weapons are of.
#[derive(Debug, Clone, Copy)]
struct DeathsOf<'a, 'r> {
    unit: &'a TypeName,
    object: &'r IniObject,
    lives: bool,
    projectile: bool,
    rules: &'r ZeroHourRules,
}

/// What a weapon its holder fires as it dies does at its place: its attack, none for one that
/// strikes no unit, and the spawns of the objects it creates.
#[derive(Debug)]
struct DeathShot<'r> {
    attack: Option<ConvertedWeapon<'r>>,
    spawns: Vec<WeaponSpawn>,
}

/// A weapon its holder fires at its own place: the game's weapon, how its holder holds it, and the
/// cause the import drops it for when it would strike no unit there.
#[derive(Debug, Clone, Copy)]
struct AtPlace<'a> {
    weapon: &'a str,
    form: WeaponForm<'a>,
    strike: WeaponDropCause,
}

/// A projectile type named for one of the ways its object is fired, and the object whose look it
/// takes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ProjectileLook {
    unit_type: TypeName,
    object: TypeName,
}

impl CombatImport {
    /// The least life a minefield that grows its mines back keeps as it spends its last,
    /// `MinefieldBehavior.cpp`'s `MIN_HEALTH`.
    const MINE_LEAST_LIFE: f32 = 0.1;

    /// Whether a weapon it converted arms `unit` as it starts, before any upgrade or switch: one of
    /// its starting set and its starting slot, as a unit armed by its upgrade set alone attacks
    /// nothing until its upgrade.
    pub(crate) fn arms(&self, unit: &DeclaredName) -> bool {
        self.armed.contains(unit)
    }

    /// The combat of `rules`, of the unit types `names` made, each type's weapons given it in the
    /// additions of `stores`, and the weapons the strikes' drops set off, `detonations`, as
    /// `CombatImport::payload_id` and `CombatImport::shell_id` convert them; the projectile types
    /// its weapons fire join
    /// `names`. An error for a
    /// type whose armor no file defines by the name of its case, which the game's debug build
    /// stops at as wrong data and its release build takes as no armor
    /// (`INI::parseArmorTemplate`), and for a projectile type's name another object took.
    pub(crate) fn of<'r>(
        rules: &'r ZeroHourRules,
        names: &mut ProjectileNames<'r>,
        stores: &mut Stores,
        detonations: &StrikeDetonations<'_>,
    ) -> Result<Self, ZeroHourError> {
        let Stores {
            additions,
            modifiers,
            losses,
        } = stores;
        let mut import = Self::default();
        let mut armors = BTreeMap::new();
        let mut armor_names = ClaimedNames::new(NameSpace::Armor);
        for (name, armor) in rules.armors.iter() {
            let id = armor_names.claim(name)?;
            let mut shares = BTreeMap::new();
            for kind in DamageType::ALL {
                let share = armor.share(kind);
                if share == 1.0 {
                    continue;
                }
                let share = game_float::to_num(share)
                    .ok()
                    .and_then(ArmorShare::new)
                    .ok_or_else(|| ZeroHourError::ArmorShare(name.to_owned()))?;
                shares.insert(kind.kind(), share);
            }
            armors.insert(id, shares);
        }
        // Each converted weapon's projectile, by its action.
        let mut fired = BTreeMap::<DeclaredName, FiredProjectile<'_>>::new();
        for NamedType {
            name: type_name,
            object,
            imported: typed,
        } in names.types()
        {
            let fight = object.fight();
            // A type of an armor lives, and its armors are its object's sets' armors.
            let armors = fight
                .armor_sets
                .iter()
                .filter_map(|set| set.armor.as_deref());
            if typed.armor().is_some() || !typed.tagged_armors().is_empty() {
                for armor in armors {
                    if rules.armors.get(armor).is_none() {
                        return Err(ZeroHourError::NoArmor {
                            object: object.name.clone(),
                            armor: armor.to_owned(),
                        });
                    }
                }
            }
            match (fight.body, typed.life()) {
                (Some(body), Some(_)) if body.initial < body.max => {
                    losses.drop(ImportLoss::Wounded(object.name.clone()));
                }
                (Some(_), None) if !typed.leads() => {
                    losses.drop(ImportLoss::Unliving(object.name.clone()));
                }
                _ => {}
            }
            // A living type's burning (04-capabilities/combat.md, A type answers the damage it
            // takes).
            let flammable = object.flammable().filter(|_| typed.life().is_some());
            let fire = flammable.and_then(|flammable| {
                ObjectFire::of(flammable, object.fire_spread())
                    .map_err(|FireError| {
                        losses.drop(ImportLoss::Unflammable(object.name.clone()));
                    })
                    .ok()
                    .flatten()
            });
            if let Some(fire) = fire {
                let names = &rules.names;
                additions
                    .type_mut(type_name)
                    .responses
                    .push(fire.response(names));
                import.burn(fire, names, modifiers)?;
            }
            // What its burning fires at what touches it (09-zero-hour.md, A burning object burns
            // what touches it).
            for module in object.fire_collides() {
                let Some(weapon) = module.weapon.as_deref() else {
                    continue;
                };
                let touch = FireTouch::radius(module, fire.is_some(), object.geometry())
                    .and_then(|radius| TouchShot::of(weapon, radius, rules));
                let TouchShot { converted, touch } = match touch {
                    Ok(shot) => shot,
                    Err(cause) => {
                        losses.drop(Dropped::of(weapon, cause));
                        continue;
                    }
                };
                import.insert(converted, weapon, &mut fired, (modifiers, &rules.names))?;
                let entry = touch.entry(&rules.names.aflame);
                additions.type_mut(type_name).upgrades_mut().push(entry);
                for (id, modifier) in touch.modifiers(&rules.names) {
                    modifiers.insert(ModifierSource::Fire, id, modifier)?;
                }
                import.modifier_actions.extend([touch.action()]);
            }
            // A type's pulses, in its modules' order (04-capabilities/combat.md, A type may fire at
            // its place). A module of no weapon fires nothing. A cannon's beam widens over its
            // grow from its first pulse and narrows over as long before it dies, as
            // `LaserRadiusUpdate` scales it, and spreads its pulses over its firing and shrink
            // (04-capabilities/combat.md, A pulse may swell; 04-capabilities/combat.md, A pulse may
            // spread its shots).
            let beam = object.beam_of.as_ref().map(|cannon| {
                let frames = UplinkFrames::of(cannon)
                    .expect("a beam is typed by its power alone, whose conversion its times pass");
                let grow_ms = UplinkFrames::ms(frames.grow);
                let swell = SwellData {
                    grow_ms,
                    shrink_ms: grow_ms,
                };
                let spread = SpreadData {
                    count: u16::try_from(cannon.pulses)
                        .ok()
                        .and_then(NonZeroU16::new)
                        .expect("a beam is made of a cannon of pulses a spread counts"),
                    over_ms: UplinkFrames::ms(frames.beam()),
                };
                (swell, spread)
            });
            for module in object.fire_weapons() {
                let Some(weapon) = module.weapon.as_deref() else {
                    continue;
                };
                match import.pulse(module, weapon, rules) {
                    Ok((converted, delay_ms)) => {
                        if module.exclusive_ms > 0.0 {
                            losses.drop(ImportLoss::Exclusive(object.name.clone()));
                        }
                        let id = import.insert(
                            converted,
                            weapon,
                            &mut fired,
                            (modifiers, &rules.names),
                        )?;
                        let pulse = PulseData {
                            weapon: id,
                            delay_ms,
                            swell: beam.map(|(swell, _)| swell),
                            spread: beam.map(|(_, spread)| spread),
                        };
                        additions.type_mut(type_name).pulses.push(pulse);
                    }
                    Err(cause) => losses.drop(Dropped::of(weapon, cause)),
                }
            }
            // A type's defenses, in its modules' order (04-capabilities/combat.md, A type may
            // defend with a weapon of its own). A module of no weapon fires nothing.
            for module in object.point_defenses() {
                let Some(weapon) = module.weapon.as_deref() else {
                    continue;
                };
                match import.defense(module, weapon, typed.life().is_some(), rules) {
                    Ok((converted, defense)) => {
                        import.insert(converted, weapon, &mut fired, (modifiers, &rules.names))?;
                        additions.type_mut(type_name).defenses.push(defense);
                    }
                    Err(cause) => losses.drop(Dropped::of(weapon, cause)),
                }
            }
            // A demo trap's proximity mode, a defense that spends its unit
            // (09-zero-hour.md, A demo trap is a defense that spends its unit).
            if let Some(trap) = object.demo_trap() {
                match Self::demo_trap(object, trap, typed.life().is_some(), rules) {
                    Ok(Some((converted, defense))) => {
                        let name = &object.name;
                        import.insert(converted, name, &mut fired, (modifiers, &rules.names))?;
                        additions.type_mut(type_name).defenses.push(defense);
                    }
                    Ok(None) => {}
                    Err(cause) => losses.drop(Dropped::of(&object.name, cause)),
                }
            }
            // A minefield's mines (04-capabilities/combat.md, A mine is a unit its toucher sets
            // off).
            if let Some(field) = object.minefield() {
                match import.mine(object, field, typed.life().is_some(), rules) {
                    Ok((converted, mine)) => {
                        let weapon = field.weapon.as_deref().expect("a converted mine fires one");
                        import.insert(converted, weapon, &mut fired, (modifiers, &rules.names))?;
                        additions.type_mut(type_name).mine = Some(mine);
                    }
                    Err(cause) => losses.drop(Dropped::of(&object.name, cause)),
                }
            }
            // A type's death weapons, its `FireWeaponWhenDeadBehavior`s' and its slow deaths', each
            // a death action (09-zero-hour.md, A death weapon is a death action).
            let holder = DeathsOf {
                unit: type_name,
                object,
                lives: typed.life().is_some(),
                projectile: typed.is_projectile(),
                rules,
            };
            import.death_fires(holder, &mut fired, (additions, modifiers, losses))?;
            // A type's pilot ejections, each a death action of a level (09-zero-hour.md, An
            // ejection is a death action).
            import.ejections(holder, additions, losses)?;
            // A building's hole, a death action (09-zero-hour.md, A hole is its building's
            // death).
            if let Some(expose) = object.hole_expose() {
                match HoleDeath::of(object, expose, rules, names) {
                    Ok(hole) => {
                        if expose.transfers {
                            losses.drop(Dropped::of(&object.name, HoleDropCause::Attackers));
                        }
                        let id = ImportName::object(object).suffixed("hole")?;
                        import
                            .deaths
                            .insert(id.clone(), hole.table(&rules.names.built));
                        additions.type_mut(type_name).deaths.push(id);
                    }
                    Err(cause) => losses.drop(Dropped::of(&object.name, cause)),
                }
            }
            // A leader of spawns fights by them: its own weapon, as a mob's harmless one, goes
            // (09-zero-hour.md, The import converts a mob); so does a gunship's, which its update
            // fires apart, as `SpectreGunshipUpdate` fires its howitzer as a weapon of no slot
            // (09-zero-hour.md, The Spectre Gunship is a run that orbits). A portable structure it
            // carries adds its starting set, of the slots past its own, armed by its upgrade's tag,
            // or always as its payload (09-zero-hour.md, A portable structure is a part of its
            // carrier; 09-zero-hour.md, A payload's portable structure is a part of its carrier).
            let sets = &fight.weapon_sets;
            let switch = WeaponSwitch::of(object, rules);
            let ability = AbilityLock::of(object, rules);
            // A battle plan's center fires its own weapons only under Bombardment, as
            // `BattlePlanUpdate::enableTurret` enables its turret (09-zero-hour.md, A plan's
            // bonuses are its player's modifier).
            let bombardment = &rules.names.plans[BattlePlan::Bombardment.index()];
            let armed = object.battle_plan().map(|_| bombardment);
            let mut sources = Vec::new();
            if !typed.leads() && object.gunship().is_none() && !sets.is_empty() {
                let Some(choice) = SetChoice::of(&fight.weapon_conditions()) else {
                    losses.drop(Dropped::of(&object.name, UpgradeDropCause::Set));
                    continue;
                };
                sources.push((SetWeapon::of(sets, &choice), None, object));
            }
            for CarriedStructure { structure, tag } in CarriedStructure::of(rules, object)? {
                let carried_sets = &structure.fight().weapon_sets;
                let choice = SetChoice::of(&structure.fight().weapon_conditions());
                let Some(set) = choice.map(|choice| &carried_sets[choice.starting()]) else {
                    continue;
                };
                let carried = CarriedWeapons {
                    by: ImportName::latin(&structure.name).declared()?,
                    tag,
                };
                // A carrier's weapon slots are numbered by a `u8`, so a structure whose slots would
                // pass them arms none of its weapons.
                let first_slot = WeaponSlot::ALL.len() * sources.len();
                let held = std::slice::from_ref(set);
                let gated = SetChoice::of(&[set.conditions])
                    .map_or_else(Vec::new, |alone| SetWeapon::of(held, &alone));
                let fits = u8::try_from(first_slot + WeaponSlot::ALL.len() - 1).is_ok();
                let Some(first_slot) = u8::try_from(first_slot).ok().filter(|_| fits) else {
                    for weapon in &gated {
                        losses.drop(Dropped::of(weapon.weapon, WeaponDropCause::Slots));
                    }
                    continue;
                };
                for look in &mut additions.type_mut(type_name).carried {
                    look.arm(&carried.by, first_slot);
                }
                sources.push((gated, Some(carried), structure));
            }
            // A type that answers calls for help fires its assisting slot alone while it assists,
            // as a switch's lock (04-capabilities/combat.md, An attack may ask for help).
            let assist = object
                .assist()
                .filter(|_| typed.life().is_some() && !typed.leads());
            let assist = assist.and_then(|assist| {
                let shots = u8::try_from(assist.shots).ok().and_then(NonZeroU8::new);
                // Its slot holds a weapon of its own set, and no switch locks its slots.
                let armed = sources.first().is_some_and(|(gated, carried, _)| {
                    carried.is_none() && gated.iter().any(|weapon| weapon.slot == assist.slot)
                });
                let shots = shots.filter(|_| switch.is_none() && armed);
                if shots.is_none() {
                    losses.drop(ImportLoss::Unassisting(object.name.clone()));
                }
                Some((assist.slot, shots?))
            });
            let gated = sources
                .iter()
                .enumerate()
                .flat_map(|(at, (gated, carried, holder))| {
                    gated.iter().map(move |gated| {
                        (WeaponSlot::ALL.len() * at, gated, carried.as_ref(), *holder)
                    })
                });
            for (
                offset,
                &SetWeapon {
                    slot,
                    weapon,
                    preferred,
                    locked,
                    test,
                },
                carried,
                holder,
            ) in gated
            {
                // A switched type's own weapon fires by its slot's lock, whatever chooses it
                // (09-zero-hour.md, A lock is a tag of a slot).
                let lock = carried.is_none().then(|| match (switch, assist, ability) {
                    (Some(switch), _, _) => Some(switch.lock(slot)),
                    (None, Some((assisting, _)), _) => Some(SlotLock::assisting(assisting, slot)),
                    (None, None, Some(ability)) => Some(ability.lock(slot)),
                    (None, None, None) => None,
                });
                let lock = lock.flatten();
                // A cleanup's slot holds a weapon no other source chooses, which fires at the
                // hazards its scan finds (09-zero-hour.md, An ambulance cleans what its scan
                // finds).
                let cleanup = (object.cleanup()).filter(|cleanup| cleanup.slot == slot);
                let cleans = locked && lock.is_none() && carried.is_none() && cleanup.is_some();
                if locked && lock.is_none() && !cleans {
                    losses.drop(Dropped::of(weapon, WeaponDropCause::Locked));
                    continue;
                }
                let form = match carried {
                    Some(carried) => WeaponForm::Carried(carried),
                    None if cleans => WeaponForm::Cleanup { test },
                    None => WeaponForm::Own { test, lock, armed },
                };
                let ini = rules.weapons.get(weapon);
                // The need of a clear line of the object that fires it, the carrier or its
                // structure, holds for each weapon that tests the line (09-zero-hour.md,
                // `ATTACK_NEEDS_LINE_OF_SIGHT` needs a clear line).
                let key = WeaponKey::new(weapon, form, preferred);
                let key = if holder.needs_clear_line() && ini.is_some_and(IniWeapon::tests_line) {
                    key.cleared()
                } else {
                    key
                };
                let converted = ini
                    .ok_or(WeaponDropCause::NoWeapon)
                    .and_then(|ini| ConvertedWeapon::of(&key, ini, rules))
                    .and_then(|converted| {
                        import.take_bonus(converted.bonus.as_ref())?;
                        Ok(converted)
                    });
                match converted {
                    Ok(converted) => {
                        if preferred.is_some_and(|kinds| kinds.other) {
                            losses.drop(ImportLoss::Unpreferred(weapon.to_owned()));
                        }
                        let id = import.insert(
                            converted,
                            weapon,
                            &mut fired,
                            (modifiers, &rules.names),
                        )?;
                        let added = additions.type_mut(type_name);
                        let slots = &mut added.weapon_slots;
                        let place = offset + slot.index();
                        if slots.len() <= place {
                            slots.resize_with(place + 1, Vec::new);
                        }
                        if !slots[place].contains(&id) {
                            slots[place].push(id.clone());
                        }
                        if !added.weapons.contains(&id) {
                            added.weapons.push(id);
                        }
                        // The engine's scan reaches as far as its widest weapon, so a cleanup's
                        // scan of another reach scans as far as its weapon.
                        let reach = cleanup.map(|cleanup| cleanup.range);
                        if cleans && reach != ini.map(|ini| ini.range) {
                            losses.drop(ImportLoss::CleanupReach(object.name.clone()));
                        }
                        let unlocked = lock.is_none_or(SlotLock::holds_at_start);
                        if test.held == SetConditions::NONE
                            && carried.is_none()
                            && unlocked
                            && !cleans
                        {
                            import.armed.insert(type_name.clone());
                        }
                    }
                    Err(cause) => losses.drop(Dropped::of(weapon, cause)),
                }
            }
            // An assist answers by its slot's weapon, held while its slot's lock is, which none is
            // of a slot that converted none.
            if let Some((slot, shots)) = assist {
                let added = additions.type_mut(type_name);
                let armed = added.weapon_slots.get(slot.index());
                if armed.is_some_and(|weapons| !weapons.is_empty()) {
                    let lock = rules.names.weapon_lock(slot).clone();
                    let modifier = ImportedModifier::tagged(&lock);
                    modifiers.insert(ModifierSource::WeaponLock, lock.clone(), modifier)?;
                    added.assists = Some(AssistsData {
                        shots,
                        modifier: Some(lock),
                    });
                } else {
                    losses.drop(ImportLoss::Unassisting(object.name.clone()));
                }
            }
        }
        // The weapons the strikes' missiles set off where they end, and those the orbits' shells
        // do (04-capabilities/combat.md, A detonation may go off at a point).
        for &weapon in &detonations.payloads {
            let converted = Self::payload(weapon, rules);
            let converted = converted.expect("a strike's payload converts, as its strike checks");
            import.insert(converted, weapon, &mut fired, (modifiers, &rules.names))?;
        }
        for &weapon in &detonations.shells {
            let converted = Self::shell(weapon, rules);
            let converted = converted.expect("an orbit's shell converts, as its run checks");
            import.insert(converted, weapon, &mut fired, (modifiers, &rules.names))?;
        }
        for (from, name, modifier) in import.needed.take_modifiers() {
            modifiers.insert(from, name, modifier)?;
        }
        import.armors = armors;
        import.name_projectiles(fired, names, rules)?;
        import.target_designated(rules, modifiers)?;
        Ok(import)
    }

    /// Keeps the action of `converted`, of the game's `weapon`, its projectile in `fired`, and
    /// the modifiers of its stages, of its poison and of its designation, by `names`, in
    /// `modifiers`: its id. One key converts to
    /// one action; two keys give one id where their names differ only in what a name drops, as
    /// their case, which the import refuses unless they convert alike.
    fn insert<'r>(
        &mut self,
        converted: ConvertedWeapon<'r>,
        weapon: &str,
        fired: &mut BTreeMap<DeclaredName, FiredProjectile<'r>>,
        (modifiers, names): (&mut ModeModifiers, &RulesNames),
    ) -> Result<DeclaredName, ZeroHourError> {
        let id = converted.id;
        // A blast is its object's alone, so each weapon that sets it off holds the same.
        if let Some(blast) = converted.blast {
            let held = (self.actions.entry(blast.id)).or_insert_with(|| blast.weapon.clone());
            debug_assert_eq!(*held, blast.weapon, "one object's blast is one attack");
        }
        match self.actions.entry(id.clone()) {
            Entry::Occupied(held) => {
                let alike = match (fired.get(&id), &converted.fired) {
                    (Some(held), Some(fired)) => held.alike(fired),
                    (held, fired) => held.is_none() && fired.is_none(),
                };
                if *held.get() != converted.weapon || !alike {
                    // A blast set off at a projectile's end converts no weapon of the game.
                    let first = self.sources.get(&id).map_or(id.as_str(), String::as_str);
                    let clash = NameClash {
                        space: NameSpace::Weapon,
                        first: first.to_owned(),
                        second: weapon.to_owned(),
                    };
                    return Err(NameError::from(clash).into());
                }
            }
            Entry::Vacant(new) => {
                new.insert(converted.weapon);
                self.sources.insert(id.clone(), weapon.to_owned());
                if let Some(projectile) = converted.fired {
                    fired.insert(id.clone(), projectile);
                }
                for (name, stage) in converted.modifiers {
                    modifiers.insert(ModifierSource::WeaponStage, name, stage)?;
                }
                if let Some(poison) = converted.poison {
                    let name = poison.modifier_id();
                    modifiers.insert(ModifierSource::Poison, name, poison.modifier())?;
                    self.modifier_actions
                        .insert(poison.action_id(), poison.action());
                }
                if let Some(designation) = converted.designation {
                    let name = designation.modifier_id();
                    let modifier = designation.modifier(names);
                    modifiers.insert(ModifierSource::Designation, name, modifier)?;
                    self.designates = true;
                }
            }
        }
        Ok(id)
    }

    /// Gives the mode, when a weapon designates, the modifier a shot at a designated target gives
    /// its shooter, of what `GameData.ini`'s bonus of `TARGET_FAERIE_FIRE` adds to its rate of
    /// fire, and its target modifier, which gives it, as `FiringTracker::shotFired` sets the
    /// condition (09-zero-hour.md, A designator marks its target); none for a bonus
    /// of 1, which adds nothing.
    fn target_designated(
        &mut self,
        rules: &ZeroHourRules,
        modifiers: &mut ModeModifiers,
    ) -> Result<(), ZeroHourError> {
        let rate = rules.game_data.faerie_fire_rate;
        if !self.designates || rate == 1.0 {
            return Ok(());
        }
        let names = &rules.names;
        let added = game_float::to_num(rate - 1.0).map_err(|_| ZeroHourError::FaerieFire)?;
        let modifier = ImportedModifier::adding([(names.designated_rate.clone(), added.into())]);
        let name = names.target_designated.clone();
        modifiers.insert(ModifierSource::Designation, name.clone(), modifier)?;
        let designated = FilterTag {
            name: names.designated.clone(),
            negated: false,
        };
        self.target_modifiers.push(TargetModifierData {
            when: TagFilterData::new([designated]),
            modifier: name,
        });
        Ok(())
    }

    /// Keeps the burning of `fire` in `modifiers`, its interval's action among its own, the
    /// modifier that burns a unit out once `fire` burns one out, and its spread's timer and
    /// actions; a burning given alike again is the one burning.
    fn burn(
        &mut self,
        fire: ObjectFire,
        names: &RulesNames,
        modifiers: &mut ModeModifiers,
    ) -> Result<(), ZeroHourError> {
        modifiers.insert(ModifierSource::Fire, fire.aflame_id(), fire.aflame(names))?;
        if fire.burns_out() {
            let burned = ObjectFire::burned(names);
            modifiers.insert(ModifierSource::Fire, names.burned.clone(), burned)?;
        }
        if let Some((id, table)) = fire.interval_action(names) {
            self.modifier_actions.insert(id, table);
        }
        if let Some(spread) = fire.spread() {
            modifiers.insert(ModifierSource::Fire, spread.timer_id(), spread.timer())?;
            self.modifier_actions.extend(spread.actions(names));
        }
        Ok(())
    }

    /// The pulse of `module`, a `FireWeaponUpdate` of an object of `rules`, of life or none: its
    /// weapon's attack, converted once for every holder, with its delay; why the import drops the
    /// weapon, when it does not convert, or it would strike no unit at its holder's place
    /// (04-capabilities/combat.md, A type may fire at its place; 04-capabilities/combat.md, A type
    /// of no life may pulse).
    fn pulse<'r>(
        &mut self,
        module: &IniFireWeapon,
        weapon: &str,
        rules: &'r ZeroHourRules,
    ) -> Result<(ConvertedWeapon<'r>, u64), WeaponDropCause> {
        let delay_ms = game_time::of_duration(module.delay_ms)?;
        let at_place = AtPlace {
            weapon,
            form: WeaponForm::Pulse,
            strike: WeaponDropCause::PulseStrike,
        };
        Ok((self.at_place(at_place, rules)?, delay_ms))
    }

    /// The weapon `at_place` fires at its holder's place, of `rules`, its attack converted once
    /// for every holder; why the import drops the weapon, when it does not convert, or its
    /// `strike` when it would strike no unit at its holder's place: a weapon of no splash, of a
    /// projectile, or whose clip refills at home (04-capabilities/combat.md, A type may fire at its
    /// place).
    fn at_place<'r>(
        &mut self,
        at_place: AtPlace<'_>,
        rules: &'r ZeroHourRules,
    ) -> Result<ConvertedWeapon<'r>, WeaponDropCause> {
        let AtPlace {
            weapon,
            form,
            strike,
        } = at_place;
        let ini = rules.weapons.get(weapon).ok_or(WeaponDropCause::NoWeapon)?;
        let key = WeaponKey::new(weapon, form, None);
        let converted = ConvertedWeapon::of(&key, ini, rules)?;
        let attack = &converted.weapon.attack;
        let home = (attack.clip.as_ref()).is_some_and(|clip| clip.refill == ClipRefill::Home);
        if attack.splash.is_none() || converted.fired.is_some() || home {
            return Err(strike);
        }
        self.take_bonus(converted.bonus.as_ref())?;
        Ok(converted)
    }

    /// The id of the attack of `weapon`, of `rules`, that a strike's missile sets off where it
    /// ends, as `MissileAIUpdate` detonates its `VisiblePayloadWeaponTemplate`; none for a weapon
    /// that does not convert, or of no splash, of a projectile or of an upgrade's bonus, which a
    /// detonation does not hold (04-capabilities/combat.md, A detonation may go off at a point).
    pub(crate) fn payload_id(weapon: &str, rules: &ZeroHourRules) -> Option<DeclaredName> {
        Self::payload(weapon, rules).map(|converted| converted.id)
    }

    /// The slot the ability lock of `object` locks, by `rules`, when each weapon its own sets hold
    /// in it converts, as its type holds it: so a power that orders the slot's fire orders a
    /// weapon that fires, where the production import, which makes the power, runs before this
    /// one (09-zero-hour.md, A lock is a tag of a slot).
    pub(crate) fn fired_lock(object: &IniObject, rules: &ZeroHourRules) -> Option<WeaponSlot> {
        let slot = AbilityLock::of(object, rules)?.slot();
        let always = SetTest {
            held: SetConditions::NONE,
            lacked: SetConditions::NONE,
        };
        let form = WeaponForm::Own {
            test: always,
            lock: None,
            armed: None,
        };
        let mut weapons = (object.fight().weapon_sets.iter())
            .filter_map(|set| set.weapons[slot.index()].as_deref());
        weapons
            .all(|name| {
                let key = WeaponKey::new(name, form, None);
                let ini = rules.weapons.get(name);
                ini.is_some_and(|ini| ConvertedWeapon::of(&key, ini, rules).is_ok())
            })
            .then_some(slot)
    }

    /// The attack `CombatImport::payload_id` names.
    fn payload<'r>(weapon: &str, rules: &'r ZeroHourRules) -> Option<ConvertedWeapon<'r>> {
        let ini = rules.weapons.get(weapon)?;
        let key = WeaponKey::new(weapon, WeaponForm::Payload, None);
        let converted = ConvertedWeapon::of(&key, ini, rules).ok()?;
        let detonates = converted.weapon.attack.splash.is_some()
            && converted.fired.is_none()
            && converted.bonus.is_none();
        detonates.then_some(converted)
    }

    /// The id of the attack of `weapon`, of `rules`, that its projectile sets off where it ends,
    /// as a shell an orbit's second fires, `SpectreGunshipUpdate`'s howitzer, whose drop flies
    /// the projectile; none for a weapon that does not convert, of no projectile, of no splash, of
    /// an upgrade's bonus, or whose projectile's end sets off more than the weapon
    /// (04-capabilities/combat.md, A detonation may go off at a point).
    pub(crate) fn shell_id(weapon: &str, rules: &ZeroHourRules) -> Option<DeclaredName> {
        Self::shell(weapon, rules).map(|converted| converted.id)
    }

    /// The attack `CombatImport::shell_id` names: the weapon's own, its projectile left to the
    /// drop that flies it.
    fn shell<'r>(weapon: &str, rules: &'r ZeroHourRules) -> Option<ConvertedWeapon<'r>> {
        let ini = rules.weapons.get(weapon)?;
        let key = WeaponKey::new(weapon, WeaponForm::Payload, None);
        let mut converted = ConvertedWeapon::of(&key, ini, rules).ok()?;
        let detonates = converted.weapon.attack.splash.is_some()
            && converted.fired.is_some()
            && converted.bonus.is_none()
            && converted.blast.is_none()
            && converted.weapon.spawns.is_empty()
            && converted.weapon.detonates.is_none();
        converted.fired = None;
        converted.weapon.delivery = None;
        detonates.then_some(converted)
    }

    /// The attack of `weapon`, of `rules`, its holder fires at its place as it dies, and the spawns
    /// of the objects it creates there as it fires: no attack for a weapon of no projectile whose
    /// radii deal nothing, so strike no unit; why the import drops the weapon, when it does not
    /// convert, or it neither strikes nor creates.
    fn death_shot<'r>(
        &mut self,
        weapon: &str,
        rules: &'r ZeroHourRules,
    ) -> Result<DeathShot<'r>, WeaponDropCause> {
        let ini = rules.weapons.get(weapon).ok_or(WeaponDropCause::NoWeapon)?;
        let spawns = WeaponEnd::fired_spawns(ini, rules)?;
        let primary = ini.radius > 0.0 && ini.damage != 0.0;
        let secondary = ini.secondary_radius > 0.0 && ini.secondary_damage != 0.0;
        if ini.projectile.is_none() && !primary && !secondary {
            return if spawns.is_empty() {
                Err(WeaponDropCause::DeathStrike)
            } else {
                Ok(DeathShot {
                    attack: None,
                    spawns,
                })
            };
        }
        let at_place = AtPlace {
            weapon,
            form: WeaponForm::Death,
            strike: WeaponDropCause::DeathStrike,
        };
        Ok(DeathShot {
            attack: Some(self.at_place(at_place, rules)?),
            spawns,
        })
    }

    /// Gives `holder`'s type a death action of each weapon its object fires as it dies, in
    /// `additions`, each weapon's attack kept as `insert` keeps it, of its projectile in `fired`
    /// and its modifiers in `modifiers`: each `FireWeaponWhenDeadBehavior`'s, in its modules'
    /// order, of its deaths, under a test of the tags of its upgrades, each trigger's held but
    /// for one that starts active, none of its conflicts', and of a structure no construction, as
    /// `onDie` tests them; then the weapons of each slow death, the first of each phase, of its
    /// deaths, but of one a death draws among others; then a booby trap's
    /// `GeometryBasedDamageWeapon`, of every death, past its host's body. A module that is never
    /// active, or of no death, fires nothing; `losses` takes each weapon the import drops. An
    /// error for a name past the most a name holds (09-zero-hour.md, A death weapon is a
    /// death action; 04-capabilities/actions.md, A booby trap goes off as its building is used).
    fn death_fires<'r>(
        &mut self,
        holder: DeathsOf<'_, 'r>,
        fired: &mut BTreeMap<DeclaredName, FiredProjectile<'r>>,
        (additions, modifiers, losses): (&mut Additions, &mut ModeModifiers, &mut LossLog),
    ) -> Result<(), ZeroHourError> {
        let DeathsOf {
            unit,
            object,
            lives,
            projectile,
            rules,
        } = holder;
        // Each weapon, the deaths it fires on, and its test, or why the import drops it.
        let mut planned = Vec::new();
        for module in object.death_weapons() {
            let Some(weapon) = module.weapon.as_deref() else {
                continue;
            };
            if !module.starts_active && module.triggers.is_empty() || module.deaths.is_empty() {
                continue;
            }
            let status = status_tags(&module.status, object, &rules.names);
            // A projectile holds no upgrade, so its type tests none.
            if projectile && module.starts_active && !module.conflicts.is_empty() {
                losses.drop(Dropped::of(weapon, WeaponDropCause::DeathUpgrade));
            }
            let test = if !module.regular {
                Err(WeaponDropCause::DeathCondition)
            } else if projectile && !module.starts_active {
                Err(WeaponDropCause::DeathUpgrade)
            } else if module.triggers.len() > 1 && !module.all {
                Err(WeaponDropCause::DeathTriggers)
            } else if let Ok(mut tags) = status {
                let triggers = (!module.starts_active).then_some(&module.triggers);
                let triggers = triggers.into_iter().flatten().map(|name| (name, false));
                let conflicts = module.conflicts.iter().filter(|_| !projectile);
                let conflicts = conflicts.map(|name| (name, true));
                for (upgrade, negated) in triggers.chain(conflicts) {
                    let name = self.needed.held(additions, unit, upgrade)?;
                    tags.push(FilterTag { name, negated });
                }
                // A structure under construction fires none.
                if object.kinds().holds(ObjectKind::Structure) {
                    tags.push(FilterTag {
                        name: rules.names.constructing.clone(),
                        negated: true,
                    });
                }
                Ok((!tags.is_empty()).then(|| TagFilterData::new(tags)))
            } else {
                Err(WeaponDropCause::DeathCondition)
            };
            planned.push((weapon, module.deaths, test, false));
        }
        let slow_deaths = object.slow_deaths();
        for (at, death) in slow_deaths.clone().enumerate() {
            if death.deaths.is_empty() {
                continue;
            }
            // `SlowDeathBehavior::onDie` draws one of the slow deaths that apply by their weights,
            // and two of statuses no object holds at once never apply together.
            let mut others = slow_deaths
                .clone()
                .enumerate()
                .filter(|&(other, _)| other != at);
            let drawn = others.any(|(_, other)| {
                other.regular
                    && !other.status.excludes(&death.status)
                    && other.deaths.overlaps(death.deaths)
            });
            let test = if !death.regular {
                Err(WeaponDropCause::DeathCondition)
            } else if drawn {
                Err(WeaponDropCause::DeathChoice)
            } else {
                let tags = status_tags(&death.status, object, &rules.names);
                tags.map(|tags| (!tags.is_empty()).then(|| TagFilterData::new(tags)))
            };
            for phase in &death.phases {
                let Some((first, drawn)) = phase.weapons.split_first() else {
                    continue;
                };
                for weapon in drawn {
                    losses.drop(Dropped::of(weapon, WeaponDropCause::DeathDraw));
                }
                planned.push((first.as_str(), death.deaths, test.clone(), false));
            }
        }
        // A booby trap's weapon goes off past its host's body as it dies, of any death.
        let geometry = object
            .sticky()
            .and_then(|sticky| sticky.geometry_weapon.as_deref());
        if let Some(weapon) = geometry {
            planned.push((weapon, DeathTypes::ALL, Ok(None), true));
        }
        let mut fires = Vec::new();
        for (weapon, deaths, test, past_host) in planned {
            let converted = (if lives {
                test
            } else {
                Err(WeaponDropCause::DeathHolder)
            })
            .and_then(|when| Ok((self.death_shot(weapon, rules)?, when)));
            match converted {
                Ok((DeathShot { attack, spawns }, when)) => {
                    let strike = attack
                        .map(|attack| self.insert(attack, weapon, fired, (modifiers, &rules.names)))
                        .transpose()?;
                    fires.push(DeathFire {
                        strike,
                        spawns,
                        deaths,
                        when,
                        past_host,
                    });
                }
                Err(cause) => losses.drop(Dropped::of(weapon, cause)),
            }
        }
        for (at, fire) in fires.iter().enumerate() {
            let id = ImportName::object(object).suffixed(&format!("death_{}", at + 1))?;
            self.deaths.insert(id.clone(), fire.table());
            additions.type_mut(unit).deaths.push(id);
        }
        Ok(())
    }

    /// Gives `holder`'s type a death action for each level each `EjectPilotDie` of its object
    /// ejects at, in `additions`, of the module's deaths, under a test of the level's tag and,
    /// for a module that exempts `HIJACKED`, none of `hijacked`, which spawns the pilot of its
    /// ground list at the dead unit's level, as `onDie` creates its list and `InheritsVeterancy`
    /// sets its level; one that ejects at every level tests no level. `losses` takes each module
    /// the import drops; an error for a name past the most a name holds (09-zero-hour.md, An
    /// ejection is a death action).
    fn ejections(
        &mut self,
        holder: DeathsOf<'_, '_>,
        additions: &mut Additions,
        losses: &mut LossLog,
    ) -> Result<(), ZeroHourError> {
        let DeathsOf {
            unit,
            object,
            lives,
            projectile: _,
            rules,
        } = holder;
        let names = &rules.names;
        let levels = [
            (1, SetCondition::Veteran),
            (2, SetCondition::Elite),
            (3, SetCondition::Hero),
        ];
        let every = (1 << IniEjectPilot::VETERANCY_LEVELS.len()) - 1;
        for module in object.eject_pilots() {
            let pilot = Ejection::pilot(module, rules).and_then(|pilot| {
                if !lives || module.deaths.is_empty() {
                    return Err(EjectDropCause::NoDeath);
                }
                let regular = module.levels & 1 != 0;
                if module.status || regular && module.levels != every {
                    return Err(EjectDropCause::Filtered);
                }
                Ok(pilot)
            });
            let pilot = match pilot {
                Ok(pilot) => pilot,
                Err(cause) => {
                    losses.drop(Dropped::of(&object.name, cause));
                    continue;
                }
            };
            let hijacked = module.spares_hijacked.then(|| FilterTag {
                name: names.hijacked.clone(),
                negated: true,
            });
            let tested: Vec<Option<(SetCondition, &str)>> = if module.levels == every {
                vec![None]
            } else {
                levels
                    .iter()
                    .filter(|&&(bit, _)| module.levels & (1 << bit) != 0)
                    .map(|&(bit, level)| Some((level, IniEjectPilot::VETERANCY_LEVELS[bit])))
                    .collect()
            };
            for test in tested {
                let level = test.map(|(level, _)| FilterTag {
                    name: names.set_condition(SetKind::Weapon, level).clone(),
                    negated: false,
                });
                let tags: Vec<FilterTag> = level.into_iter().chain(hijacked.clone()).collect();
                let ejection = Ejection {
                    pilot: pilot.name().declared().clone(),
                    deaths: module.deaths,
                    when: (!tags.is_empty()).then(|| TagFilterData::new(tags)),
                };
                let suffix =
                    test.map_or_else(|| "eject".to_owned(), |(_, name)| format!("eject_{name}"));
                let id = ImportName::object(object).suffixed(&suffix)?;
                self.deaths
                    .insert(id.clone(), ejection.table(&names.veterancy));
                additions.type_mut(unit).deaths.push(id);
            }
        }
        Ok(())
    }

    /// The weapon `weapon` of `module`, a `PointDefenseLaserUpdate` of a type that `lives` or not,
    /// converted, and its defense of the converted weapon's action: its targets of its primary
    /// kinds, then of its secondary kinds where it names any, each kind an enemy of its tag, of a
    /// missile's a projectile too, and its scan. A cause for a type of no life, a weapon that
    /// cannot strike at once, or kinds of no tag.
    fn defense<'r>(
        &mut self,
        module: &IniPointDefense,
        weapon: &str,
        lives: bool,
        rules: &'r ZeroHourRules,
    ) -> Result<(ConvertedWeapon<'r>, DefenseData), WeaponDropCause> {
        if !lives {
            return Err(WeaponDropCause::PulseHolder);
        }
        let ini = rules.weapons.get(weapon).ok_or(WeaponDropCause::NoWeapon)?;
        if !ini.anti_ground {
            return Err(WeaponDropCause::DefenseTargets);
        }
        let key = WeaponKey::new(weapon, WeaponForm::Defense, None);
        let converted = ConvertedWeapon::of(&key, ini, rules)?;
        let attack = &converted.weapon.attack;
        let home = (attack.clip.as_ref()).is_some_and(|clip| clip.refill == ClipRefill::Home);
        if converted.fired.is_some() || attack.speed.is_some() || home {
            return Err(WeaponDropCause::DefenseStrike);
        }
        let mut targets = vec![Self::defense_targets(module.primary, &rules.names)?];
        if module.secondary != KindMask::NONE {
            targets.push(Self::defense_targets(module.secondary, &rules.names)?);
        }
        let scan_range = game_float::to_num(module.scan_range)
            .ok()
            .filter(|range| *range >= Num::ZERO)
            .ok_or(WeaponDropCause::BadNumber)?;
        let defense = DefenseData {
            weapon: converted.id.clone(),
            targets,
            scan_ms: game_time::of_duration(module.scan_ms)?,
            scan_range,
        };
        self.take_bonus(converted.bonus.as_ref())?;
        if let Some(bone) = &ini.laser_bone {
            let bone = bone.to_ascii_lowercase();
            self.laser_bones.insert(converted.id.clone(), bone);
        }
        Ok((converted, defense))
    }

    /// The defense of `trap`, the `DemoTrapUpdate` of `object`, a type that `lives` or not, of
    /// `rules`, and its attack, `<type>_proximity`: its scan every `ScanRate` within its
    /// `TriggerDetonationRange` for an enemy on the ground, a projectile never, while its unit's
    /// switch holds its proximity slot's lock, or always for a type of no switch, as
    /// `DemoTrapUpdate::update` scans while its weapon is its proximity slot's; none for a trap
    /// that starts in its manual mode and has no switch, which never scans. A cause for a type of
    /// no life, and for a trap the conversion does not say.
    fn demo_trap<'r>(
        object: &IniObject,
        trap: &IniDemoTrap,
        lives: bool,
        rules: &'r ZeroHourRules,
    ) -> Result<Option<(ConvertedWeapon<'r>, DefenseData)>, WeaponDropCause> {
        if !lives {
            return Err(WeaponDropCause::PulseHolder);
        }
        let ignored = KindMask::of(ObjectKinds::of(&[
            ObjectKind::Projectile,
            ObjectKind::Unattackable,
        ]));
        let ignores_others = trap.ignored.unread
            || trap.ignored.kinds.intersection(ignored.kinds) != trap.ignored.kinds;
        if trap.weapon.is_some() || !trap.friendly || ignores_others {
            return Err(WeaponDropCause::DemoTrap);
        }
        let switch = WeaponSwitch::of(object, rules);
        let when = match switch {
            Some(switch) => {
                let tags = switch.lock(trap.proximity).tags(&rules.names);
                Some(TagFilterData::new(tags))
            }
            None if trap.first_mode() == trap.proximity => None,
            None => return Ok(None),
        };
        let range = game_float::to_num(trap.range)
            .ok()
            .filter(|range| *range >= Num::ZERO)
            .ok_or(WeaponDropCause::BadNumber)?;
        let id = ImportName::object(object).suffixed("proximity");
        let id = id.map_err(|_| WeaponDropCause::LongName)?;
        let names = &rules.names;
        let converted = ConvertedWeapon::trap_trigger(id, range, when, names)?;
        let defense = DefenseData {
            weapon: converted.id.clone(),
            targets: vec![vec![names.enemies_on_ground.clone()]],
            scan_ms: game_time::of_duration(trap.scan_ms)?,
            scan_range: range,
        };
        Ok(Some((converted, defense)))
    }

    /// The mine of `field`, the `MinefieldBehavior` of `object`, a type that `lives` or not, of
    /// `rules`, and its weapon's attack, `<weapon>_mine`, of no speed when it crosses the object's
    /// bounding circle within a frame, or the neutron blast its weapon places: set off by a unit of its `DetonatedBy`, but a
    /// structure, which the original's immobile objects never collide with, and a worker, a unit
    /// of both `infantry` and `dozer`, but for `WorkersDetonate`, as `onCollide` skips them; its
    /// mines spent by `unresistable` damage, as `detonateOnce` lowers its health, down to
    /// `MIN_HEALTH`, 0.1, for a minefield that `Regenerates`, and to none for one that does not,
    /// which `destroyObject` takes; and one that regenerates and `StopsRegenAfterCreatorDies`
    /// drains its `DegenPercentPerSecondAfterCreatorDies` once orphaned, as `update` drains it
    /// (04-capabilities/combat.md, A mine regrows while its maker stands). A cause for a type of no
    /// life, a weapon that does not convert
    /// or strikes at once no unit, and a minefield the conversion does not say.
    fn mine<'r>(
        &mut self,
        object: &IniObject,
        field: &IniMinefield,
        lives: bool,
        rules: &'r ZeroHourRules,
    ) -> Result<(ConvertedWeapon<'r>, MineData), WeaponDropCause> {
        if !lives {
            return Err(WeaponDropCause::PulseHolder);
        }
        let detonators = field.detonated_by;
        let relations =
            ConvertedWeapon::relations(detonators.allies, detonators.enemies, detonators.neutral);
        let count = u16::try_from(field.count).ok().and_then(NonZeroU16::new);
        let (Some(weapon), Some(relations), Some(count), None) = (
            field.weapon.as_deref(),
            relations,
            count,
            &field.creation_list,
        ) else {
            return Err(WeaponDropCause::Minefield);
        };
        let ini = rules.weapons.get(weapon).ok_or(WeaponDropCause::NoWeapon)?;
        let mut converted = if let Some(blast) = ConvertedWeapon::placed_blast(ini, rules)? {
            blast
        } else {
            let key = WeaponKey::new(weapon, WeaponForm::Mine, None);
            ConvertedWeapon::of(&key, ini, rules)?
        };
        // A mine's shot goes off within its body, whose bound its weapon's speed crosses in less
        // than a frame for each mine of the game, which `fireWeaponTemplate` deals at once.
        let instant = object.geometry().bounding_circle() < ini.speed * game_frames::SECONDS;
        let attack = &mut converted.weapon.attack;
        if attack.speed.is_some() && instant {
            attack.speed = None;
        }
        if converted.fired.is_some() || converted.weapon.attack.speed.is_some() {
            return Err(WeaponDropCause::Minefield);
        }
        let names = &rules.names;
        let not = |name: &DeclaredName| FilterTag {
            name: name.clone(),
            negated: true,
        };
        let toucher = |tags: &[&DeclaredName]| FilterData {
            relations,
            tags: [&names.structure]
                .iter()
                .chain(tags)
                .map(|tag| not(tag))
                .collect(),
        };
        let touchers = if field.workers {
            vec![toucher(&[])]
        } else {
            vec![toucher(&[&names.infantry]), toucher(&[&names.dozer])]
        };
        let moved = game_float::to_num(field.moved)
            .ok()
            .filter(|moved| *moved >= Num::ZERO)
            .ok_or(WeaponDropCause::BadNumber)?;
        let least = field
            .regenerates
            .then(|| game_float::to_num(Self::MINE_LEAST_LIFE))
            .transpose()
            .map_err(|_| WeaponDropCause::BadNumber)?;
        let drain = (field.regenerates && field.stops_regen)
            .then(|| {
                game_float::to_num(field.drain)
                    .ok()
                    .filter(|drain| *drain >= Num::ZERO)
                    .ok_or(WeaponDropCause::BadNumber)
            })
            .transpose()?;
        let mine = MineData {
            weapon: converted.id.clone(),
            touchers,
            count,
            moved,
            spend: DamageType::Unresistable.kind(),
            least,
            drain,
        };
        self.take_bonus(converted.bonus.as_ref())?;
        Ok((converted, mine))
    }

    /// The filters of `mask`, a defense's kinds, by the tags of `names`: an enemy of each kind's
    /// tag, a missile's kind's of the tag `projectile` too, as a filter selects a projectile only
    /// when it names it. `DefenseTargets` for no kind, or one the import does not read or no tag
    /// says.
    fn defense_targets(
        mask: KindMask,
        names: &RulesNames,
    ) -> Result<Vec<FilterData>, WeaponDropCause> {
        let kinds = names
            .mask_kinds(mask)
            .ok_or(WeaponDropCause::DefenseTargets)?;
        let tag = |name: &DeclaredName| FilterTag {
            name: name.clone(),
            negated: false,
        };
        let filters: Vec<FilterData> = kinds
            .map(|(kind, name)| {
                let missile = matches!(
                    kind,
                    ObjectKind::SmallMissile | ObjectKind::BallisticMissile
                );
                let projectile = missile.then(|| tag(&names.projectile));
                FilterData {
                    relations: RelationSet::Enemies,
                    tags: projectile.into_iter().chain([tag(name)]).collect(),
                }
            })
            .collect();
        if filters.is_empty() {
            return Err(WeaponDropCause::DefenseTargets);
        }
        Ok(filters)
    }

    /// Keeps the stat of `bonus`, a weapon's, with what an upgrade adds to it; a bad number for a
    /// stat another weapon's bonus of another percent named, as two percents round to one name.
    fn take_bonus(&mut self, bonus: Option<&DamageBonus>) -> Result<(), WeaponDropCause> {
        let Some(DamageBonus { stat, added }) = bonus else {
            return Ok(());
        };
        match self.bonuses.entry(stat.clone()) {
            Entry::Occupied(held) if held.get() != added => Err(WeaponDropCause::BadNumber),
            Entry::Occupied(_) => Ok(()),
            Entry::Vacant(new) => {
                new.insert(added.clone());
                Ok(())
            }
        }
    }

    /// Names the projectile type of each of `fired`, by its action, in `names`, of the life its
    /// object gives in `rules`, and delivers it from its action: an object's own name when every
    /// action that fires it fires it alike, else the object's name and a number for each way it is
    /// fired, from 1 in the order of the actions' names, which takes the object's look
    /// (09-zero-hour.md, The import converts shells, splash, scatter, pitch, turrets and slow
    /// weapons).
    fn name_projectiles<'r>(
        &mut self,
        fired: BTreeMap<DeclaredName, FiredProjectile<'r>>,
        names: &mut ProjectileNames<'r>,
        rules: &ZeroHourRules,
    ) -> Result<(), ZeroHourError> {
        // The ways each object is fired, each with the actions that fire it so.
        let mut by_object = BTreeMap::<&str, Vec<(FiredProjectile<'_>, Vec<DeclaredName>)>>::new();
        for (action, projectile) in fired {
            let ways = by_object.entry(&projectile.object.name).or_default();
            match ways.iter_mut().find(|(way, _)| way.alike(&projectile)) {
                Some((_, actions)) => actions.push(action),
                None => ways.push((projectile, vec![action])),
            }
        }
        for ways in by_object.into_values() {
            let one = ways.len() == 1;
            for (number, (fired, actions)) in (1..).zip(ways) {
                let FiredProjectile {
                    object,
                    projectile,
                    fx: _,
                } = fired;
                let own = TypeName::of(object)?;
                let imported =
                    ImportedType::projectile(projectile, object, rules).map_err(|error| {
                        ZeroHourError::ProjectileType {
                            object: object.name.clone(),
                            error,
                        }
                    })?;
                let unit_type = if one {
                    names.projectile(own, object, imported)?
                } else {
                    let name = format!("{}_{number}", object.name);
                    let name = TypeName::new(&ImportName::latin(&name))?;
                    let named = names.projectile(name, object, imported)?;
                    self.projectile_looks.push(ProjectileLook {
                        unit_type: named.clone(),
                        object: own,
                    });
                    named
                };
                for action in actions {
                    let held = self.actions.get_mut(&action);
                    let held = held.expect("a projectile's action is converted");
                    let unit_type = unit_type.declared().clone();
                    held.delivery = Some(ProjectileDeliveryData::one(unit_type));
                }
            }
        }
        Ok(())
    }

    /// Gives each projectile type named by a number, in the unit looks `looks`, the look of the
    /// object it fires, when that object has one; then each type's look its weapons by the places
    /// of their slots in `additions`, which its attack conditions test (09-zero-hour.md, A
    /// condition is the game's name for a test), and the barrels and rounds of its carried
    /// structures' models at those slots (02-engine-core.md, A carried model's barrels are its
    /// carrier's); then a group of each of its defenses, after its slots', of the barrel at its
    /// weapon's `LaserBoneName`.
    pub(crate) fn complete_looks(
        &self,
        additions: &Additions,
        looks: &mut BTreeMap<DeclaredName, ClientUnit>,
    ) {
        for ProjectileLook { unit_type, object } in &self.projectile_looks {
            if let Some(look) = looks.get(object.declared()) {
                let look = look.clone();
                looks.insert(unit_type.declared().clone(), look);
            }
        }
        for (unit_type, added) in additions {
            let Some(look) = looks.get_mut(unit_type.declared()) else {
                continue;
            };
            if !added.weapon_slots.is_empty() {
                look.weapons.clone_from(&added.weapon_slots);
            }
            for carried in &added.carried {
                carried.carry(look);
            }
            for defense in &added.defenses {
                let slot = u8::try_from(look.weapons.len()).expect("a look's weapons fit a u8");
                look.weapons.push(vec![defense.weapon.clone()]);
                if let Some(bone) = self.laser_bones.get(&defense.weapon) {
                    Self::defend_from(look, slot, bone);
                }
            }
        }
    }

    /// Gives each state of `look`'s draws and its variations' the barrel `bone` of its own model,
    /// the first it holds at no bone, for the weapons of `slot`, a defense's: its shot's effect
    /// and its beam start there (02-engine-core.md, A beam is a look of its shot).
    /// A state of no model of its own holds none, and a model that lacks the bone draws its
    /// shots from its unit.
    fn defend_from(look: &mut ClientUnit, slot: u8, bone: &str) {
        let variations = look.variations.iter_mut();
        let draws = look
            .draws
            .iter_mut()
            .chain(variations.flat_map(|variation| &mut variation.draws));
        for state in draws.flat_map(LookDraw::states_mut) {
            let Some(model) = state.models.iter().position(|model| model.bone.is_none()) else {
                continue;
            };
            state.fire_bones.push(FireBone {
                slot,
                model: u8::try_from(model).expect("a state's models fit a u8"),
                barrels: vec![FireBarrel {
                    bone: Some(bone.to_owned()),
                    flash: None,
                }],
            });
        }
    }

    /// Each action it converts, and how it shoots, by the game's weapon it converts, one weapon to
    /// an action of each set it serves (09-zero-hour.md, A look follows its converted
    /// action).
    pub(crate) fn converted_shots(&self) -> ConvertedShots<'_> {
        let shots = self.sources.iter().map(|(action, weapon)| {
            let shot = match &self.actions[action].delivery {
                Some(delivery) => WeaponShot::Projectile(&delivery.projectile),
                None => WeaponShot::Shot,
            };
            (weapon.as_str(), ConvertedShot { action, shot })
        });
        shots.collect()
    }

    /// Gives each type of `additions` the barrels of its weapons that fire a projectile: of each
    /// weapon slot of the type, the barrels its model's bones give the slot, or the model of the
    /// structure it carries whose weapons take the slot, as Zero Hour launches the slot's weapon
    /// of each set from them (04-capabilities/combat.md, A shot leaves its weapon's barrel;
    /// 02-engine-core.md, A carried model's barrels are its carrier's); a weapon in two slots
    /// takes the first's.
    pub(crate) fn barrels(&self, additions: &mut Additions) {
        for (_, added) in additions.iter_mut() {
            let own = added.bones.iter().flat_map(|bones| {
                (0..)
                    .zip(&bones.barrels)
                    .map(|(slot, barrels)| (slot, barrels.as_slice()))
            });
            let carried = added.carried.iter().flat_map(CarriedLook::launches);
            let mut slots: Vec<(usize, &[BarrelData])> = own.chain(carried).collect();
            slots.sort_by_key(|&(slot, _)| slot);
            let mut of_type = BarrelsData::default();
            let slotted = slots
                .iter()
                .filter_map(|&(slot, of_slot)| Some((added.weapon_slots.get(slot)?, of_slot)));
            for (weapons, of_slot) in slotted.filter(|(_, of_slot)| !of_slot.is_empty()) {
                let launches = |weapon: &&DeclaredName| {
                    let fired = self.actions.get(*weapon);
                    fired.is_some_and(|weapon| weapon.delivery.is_some())
                };
                for weapon in weapons.iter().filter(launches) {
                    of_type
                        .0
                        .entry(weapon.clone())
                        .or_insert_with(|| of_slot.to_vec());
                }
            }
            if !of_type.0.is_empty() {
                added.barrels = Some(of_type);
            }
        }
    }
}

/// The tags of a death's `test` of `object`'s statuses, by the engine's tags that say them: a site
/// for `UNDER_CONSTRUCTION`, and the rider's weapon set condition its rider change gives for a
/// rider's status; each status the test exempts negated. A status no tag says drops the death's
/// weapon (09-zero-hour.md, A death weapon is a death action).
fn status_tags(
    test: &IniStatusTest,
    object: &IniObject,
    names: &RulesNames,
) -> Result<Vec<FilterTag>, WeaponDropCause> {
    let changes = object
        .contain()
        .filter(|contain| contain.class == ContainClass::RiderChange);
    let changes = changes.map_or(&[][..], |contain| &contain.changes);
    let tag = |status: ObjectStatus| match status {
        ObjectStatus::UnderConstruction => Some(names.constructing.clone()),
        ObjectStatus::Aflame => Some(names.aflame.clone()),
        ObjectStatus::Rider(_) => (changes.iter())
            .find(|change| change.status == Some(status))
            .and_then(|change| change.weapon)
            .map(|condition| names.set_condition(SetKind::Weapon, condition).clone()),
        ObjectStatus::Unread => None,
    };
    let required = test.required.iter().map(|&status| (status, false));
    let exempt = test.exempt.iter().map(|&status| (status, true));
    required
        .chain(exempt)
        .map(|(status, negated)| {
            let name = tag(status).ok_or(WeaponDropCause::DeathCondition)?;
            Ok(FilterTag { name, negated })
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod reach_in {
    use crate::zero_hour::rules::type_name::TypeName;
    use crate::zero_hour::stages::combat_import::CombatImport;

    impl CombatImport {
        /// Arms `unit` as it starts, as a weapon of its starting set the conversion gives it does.
        pub(crate) fn arm(&mut self, unit: TypeName) {
            self.armed.insert(unit);
        }
    }
}

#[cfg(test)]
mod tests;
