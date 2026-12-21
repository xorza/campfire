use std::collections::{BTreeMap, BTreeSet};

use campfire_actions::{ActionKeys, ListHook, Targeting};
use campfire_codec::{TomlTable, TomlValue};
use campfire_combat::DeathActionData;
use campfire_common::DeclaredName;
use campfire_interaction::{PickupActionData, PickupData};
use campfire_math::{Distance, Num};
use campfire_values::{FilterData, FilterTag, Number, RelationSet, TagFilterData};

use crate::zero_hour::error::{NameError, ZeroHourError};
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::ini_crate_collide::{CrateGift, IniCrateCollide};
use crate::zero_hour::format::ini::object_ini::ini_crate_template::IniCrateTemplate;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::object_kinds::{KindMask, ObjectKind};
use crate::zero_hour::format::ini::object_ini::set_condition::{SetCondition, SetKind};
use crate::zero_hour::loss::crate_drop_cause::CrateDropCause;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::ModifierSource;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::crate_import::crate_effect::{CrateEffect, CrateOutcome};
use crate::zero_hour::stages::crate_import::pilot_entry::PilotEntry;
use crate::zero_hour::stages::crate_import::salvage_gift::SalvageGift;
use crate::zero_hour::stages::veterancy_import::VeterancyImport;
use crate::zero_hour::types::import_names::{
    NamedType, PlannedType, ProductionNames, ProjectileNames,
};
use crate::zero_hour::types::import_team::ImportTeam;
use crate::zero_hour::types::stores::Stores;

mod crate_effect;
mod pilot_entry;
mod salvage_gift;

/// The import's crates (09-zero-hour.md, A crate object is a pickup; 09-zero-hour.md, A crate
/// template is a death action): the actions of the kinds `pickup` and `death` it gives the mode, by
/// their names, and the sciences they test, by their names in the game, whose perks give their tags
/// (09-zero-hour.md, A science a crate tests is a tag).
#[derive(Debug, Default)]
pub(crate) struct CrateImport {
    pub(crate) actions: BTreeMap<DeclaredName, TomlTable>,
    pub(crate) sciences: BTreeSet<String>,
}

/// The crate objects typed as production ends, by their objects' names, which `convert` gives
/// their pickups once the veterancy is known, the sciences their takers test, and the pilots, by
/// their objects' names, whose entries `convert` gives the vehicles they enter.
#[derive(Debug, Default)]
pub(crate) struct CratePlan<'r> {
    crates: BTreeMap<&'r str, PlannedCrate<'r>>,
    sciences: BTreeSet<String>,
    pilots: BTreeMap<&'r str, PilotEntry>,
}

/// A crate object typed: its type's name, its object, and its pickup.
#[derive(Debug)]
struct PlannedCrate<'r> {
    name: TypeName,
    object: &'r IniObject,
    pickup: CratePickup,
}

/// A crate's pickup, its numbers checked: the units that take it and how near, the least and the
/// most of its life in milliseconds, none of no end, and what it gives.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CratePickup {
    takers: FilterData,
    radius: Distance,
    life_ms: Option<[u64; 2]>,
    gift: PlannedGift,
}

/// What a crate gives: a salvage's cases, a money crate's money, a level, and a unit crate's
/// units, by their type.
#[derive(Debug, Clone, PartialEq, Eq)]
enum PlannedGift {
    Salvage(SalvageGift),
    Money(u32),
    Level,
    Unit { unit_type: DeclaredName, count: u32 },
}

impl CrateImport {
    /// The crate objects of `rules` as unit types, each one of exactly one crate collide that
    /// converts, its type made in `names`, the sciences their takers test, and the pilots' entries,
    /// of an object of one crate collide, a pilot's, which no type is made for; each crate and
    /// pilot dropped, and each money crate's boost, goes to `losses`. An error for a crate's name
    /// another object took.
    pub(crate) fn plan<'r>(
        rules: &'r ZeroHourRules,
        names: &mut ProductionNames<'r>,
        losses: &mut LossLog,
    ) -> Result<CratePlan<'r>, ZeroHourError> {
        let typed = names.typed_objects().into_iter();
        let cx = CrateCx {
            rules,
            typed: typed.map(|named| named.name).collect(),
        };
        let mut plan = CratePlan::default();
        for object in rules.objects.objects() {
            let collide = match object.crate_collides() {
                [] => continue,
                [collide] => collide,
                _ => {
                    losses.drop(Dropped::of(&object.name, CrateDropCause::Collides));
                    continue;
                }
            };
            match PilotEntry::of(collide) {
                Some(Ok(entry)) => {
                    plan.pilots.insert(&object.name, entry);
                    continue;
                }
                Some(Err(cause)) => {
                    losses.drop(Dropped::of(&object.name, cause));
                    continue;
                }
                None => {}
            }
            let planned = cx.pickup(object, collide)?.and_then(|pickup| {
                let typed = PlannedType::of(object, rules).map_err(|_| CrateDropCause::NoType)?;
                Ok((pickup, typed))
            });
            let (pickup, planned) = match planned {
                Ok(planned) => planned,
                Err(cause) => {
                    losses.drop(Dropped::of(&object.name, cause));
                    continue;
                }
            };
            if matches!(collide.gift, CrateGift::Money { boosted: true, .. }) {
                losses.drop(Dropped::of(&object.name, CrateDropCause::Boost));
            }
            plan.sciences.extend(collide.science.iter().cloned());
            let name = names.admit(planned).map_err(NameError::from)?.name.clone();
            let planned = PlannedCrate {
                name,
                object,
                pickup,
            };
            plan.crates.insert(&object.name, planned);
        }
        Ok(plan)
    }

    /// The tags of the kinds of `mask`, each `negated` or not, by `names`; `Kinds` for a mask of a
    /// kind the import does not read or of no tag.
    fn kind_tags(
        mask: KindMask,
        negated: bool,
        names: &RulesNames,
    ) -> Result<Vec<FilterTag>, CrateDropCause> {
        names.mask_tags(mask, negated).ok_or(CrateDropCause::Kinds)
    }
}

/// What a crate's pickup is read with: the rules, and the unit types production made, by their
/// names, of which a unit crate's units are.
#[derive(Debug)]
struct CrateCx<'r> {
    rules: &'r ZeroHourRules,
    typed: BTreeSet<TypeName>,
}

impl CrateCx<'_> {
    /// The pickup of `object`'s crate collide `collide`; the cause of a crate the engine's pickup
    /// does not take alike, or an error for a science's name past the bytes a declared name
    /// holds.
    fn pickup(
        &self,
        object: &IniObject,
        collide: &IniCrateCollide,
    ) -> Result<Result<CratePickup, CrateDropCause>, ZeroHourError> {
        let science = collide.science.as_deref();
        let science = science.map(|science| ImportName::latin(science).declared());
        Ok(self.taken(object, collide, science.transpose()?))
    }

    /// The pickup of `object`'s crate collide `collide`, as `pickup` gives it, its takers'
    /// players holding the perk of the tag `science`.
    fn taken(
        &self,
        object: &IniObject,
        collide: &IniCrateCollide,
        science: Option<DeclaredName>,
    ) -> Result<CratePickup, CrateDropCause> {
        let (rules, names) = (self.rules, &self.rules.names);
        if collide.forbid_owner || collide.human_only || collide.multi_pickup {
            return Err(CrateDropCause::Takers);
        }
        // A projectile has no body, so it takes none, as every crate of `Crate.ini` forbids it
        // (09-zero-hour.md, A crate object is a pickup).
        let mut forbidden = collide.forbidden;
        forbidden.kinds = forbidden.kinds.without(ObjectKind::Projectile);
        let mut tags = CrateImport::kind_tags(collide.required, false, names)?;
        tags.extend(CrateImport::kind_tags(forbidden, true, names)?);
        let tag = |name: &DeclaredName, negated| FilterTag {
            name: name.clone(),
            negated,
        };
        if !collide.building_pickup && !collide.required.kinds.holds(ObjectKind::Structure) {
            tags.push(tag(&names.structure, true));
        }
        tags.push(tag(&names.parachute, true));
        if let Some(science) = &science {
            tags.push(tag(science, false));
        }
        let gift = match &collide.gift {
            &CrateGift::Salvage {
                weapon_chance,
                level_chance,
                money: [least, most],
            } => {
                // `SalvageCrateCollide::isValidToExecute` takes a salvager alone.
                tags.push(tag(&names.salvager, false));
                let money = |amount| u32::try_from(amount).map_err(|_| CrateDropCause::BadNumber);
                let [least, most] = [money(least)?, money(most)?];
                if least > most {
                    return Err(CrateDropCause::BadNumber);
                }
                PlannedGift::Salvage(SalvageGift {
                    weapon_chance: Self::chance(weapon_chance)?,
                    level_chance: Self::chance(level_chance)?,
                    money: [least, most],
                })
            }
            &CrateGift::Money { provided, .. } => {
                PlannedGift::Money(u32::try_from(provided).map_err(|_| CrateDropCause::BadNumber)?)
            }
            &CrateGift::Veterancy {
                range, adds_owner, ..
            } => {
                if adds_owner {
                    return Err(CrateDropCause::Owner);
                }
                if range != 0 {
                    return Err(CrateDropCause::Range);
                }
                // `VeterancyCrateCollide::isValidToExecute` refuses a unit that is not trainable
                // or is heroic.
                tags.push(tag(&names.trainable, false));
                let heroic = names.set_condition(SetKind::Weapon, SetCondition::Hero);
                tags.push(tag(heroic, true));
                PlannedGift::Level
            }
            CrateGift::Unit { count, name } => {
                let unit = name.as_deref().and_then(|name| rules.objects.named(name));
                let unit_type = unit
                    .and_then(|unit| TypeName::of(unit).ok())
                    .filter(|unit_type| self.typed.contains(unit_type))
                    .ok_or(CrateDropCause::NoUnit)?;
                let count = u32::try_from(*count)
                    .ok()
                    .filter(|&count| count > 0)
                    .ok_or(CrateDropCause::BadNumber)?;
                PlannedGift::Unit {
                    unit_type: unit_type.declared().clone(),
                    count,
                }
            }
        };
        let radius = game_float::to_num(object.geometry().major).ok();
        let radius = radius
            .and_then(Distance::new)
            .ok_or(CrateDropCause::BadNumber)?;
        let life_ms = object
            .deletion_ms()
            .map(|[least, most]| {
                let ms = |ms| game_time::of_duration(ms).map_err(|_| CrateDropCause::BadNumber);
                Ok::<_, CrateDropCause>([ms(least)?, ms(most)?])
            })
            .transpose()?;
        Ok(CratePickup {
            takers: FilterData {
                relations: RelationSet::All,
                tags,
            },
            radius,
            life_ms,
            gift,
        })
    }

    /// The chance `share` of 1 draws, none for a draw that always passes; `BadNumber` for one below
    /// 0 or of no number the engine holds.
    fn chance(share: f32) -> Result<Option<Num>, CrateDropCause> {
        if share >= 1.0 {
            return Ok(None);
        }
        let chance = game_float::to_num(share).map_err(|_| CrateDropCause::BadNumber)?;
        if chance < Num::ZERO {
            return Err(CrateDropCause::BadNumber);
        }
        Ok(Some(chance))
    }
}

impl CratePlan<'_> {
    /// The crates' pickups and actions, of the track of `veterancy`, each pickup given its type
    /// in the additions of `stores`, the levels of a salvage its modifiers, and each death of a
    /// type of `names` whose object's `CreateCrateDie` converts the actions of its templates;
    /// what it drops goes to the losses. An error for a name past the bytes a declared name
    /// holds, and for a modifier's name another stage gave.
    pub(crate) fn convert(
        mut self,
        rules: &ZeroHourRules,
        names: &ProjectileNames<'_>,
        veterancy: &VeterancyImport,
        stores: &mut Stores,
    ) -> Result<CrateImport, ZeroHourError> {
        let rules_names = &rules.names;
        let track = veterancy.track.as_ref().map(|(track, _)| track);
        let mut import = CrateImport {
            actions: BTreeMap::new(),
            sciences: std::mem::take(&mut self.sciences),
        };
        let mut salvaged = false;
        let mut untracked = Vec::new();
        for (&crate_name, planned) in &self.crates {
            let object = planned.object;
            let no_track = || Dropped::of(&object.name, CrateDropCause::NoTrack);
            let on_resolve = match &planned.pickup.gift {
                PlannedGift::Salvage(salvage) => {
                    salvaged = true;
                    if track.is_none() {
                        stores.losses.drop(no_track());
                    }
                    salvage.list(track, rules_names)
                }
                &PlannedGift::Money(amount) => {
                    vec![CrateEffect::on_source(CrateOutcome::Resource {
                        name: rules_names.money.clone(),
                        amount: Number::from(i64::from(amount)),
                        amount_max: None,
                    })]
                }
                PlannedGift::Level => {
                    let Some(track) = track else {
                        stores.losses.drop(no_track());
                        untracked.push(crate_name);
                        continue;
                    };
                    vec![CrateEffect::on_source(CrateOutcome::level(track))]
                }
                PlannedGift::Unit { unit_type, count } => {
                    let spawn = CrateOutcome::Spawn {
                        unit_type: unit_type.clone(),
                        team: None,
                        duration_ms: None,
                        duration_ms_max: None,
                    };
                    let count = usize::try_from(*count).expect("a count of units fits a usize");
                    vec![CrateEffect::on_source(spawn); count]
                }
            };
            let action = ImportName::object(object).id("pickup")?;
            let keys = ActionKeys::new(Targeting::Unit(vec![FilterData::all()]));
            let mut table = keys.table(&PickupActionData {});
            ListHook::OnResolve.insert(&mut table, TomlValue::of(&on_resolve));
            import.actions.insert(action.clone(), table);
            stores.additions.type_mut(&planned.name).pickup = Some(PickupData {
                action,
                takers: planned.pickup.takers.clone(),
                radius: planned.pickup.radius,
            });
        }
        // A template of a crate that gives nothing drops as one of no crate.
        for crate_name in untracked {
            self.crates.remove(crate_name);
        }
        if salvaged {
            for (name, condition) in SalvageGift::levels()
                .into_iter()
                .zip(SalvageGift::CONDITIONS)
            {
                let tag = rules_names.set_condition(SetKind::Weapon, condition);
                let modifier = ImportedModifier::tagged(tag);
                (stores.modifiers).insert(ModifierSource::Crate, name, modifier)?;
            }
        }
        self.pilots(rules_names, names, track, &mut import, stores);
        let mut templates = BTreeMap::<&str, Result<DeclaredName, CrateDropCause>>::new();
        for NamedType {
            name,
            object,
            imported,
        } in names.types()
        {
            if imported.is_projectile() {
                continue;
            }
            let mut deaths = Vec::new();
            for die in object.crate_dies() {
                if die.filtered {
                    let dropped = Dropped::of(&object.name, CrateDropCause::Filtered);
                    stores.losses.drop(dropped);
                    continue;
                }
                for template in &die.templates {
                    let action = if let Some(converted) = templates.get(template.as_str()) {
                        converted.clone()
                    } else {
                        let converted = self.death(template, rules, &mut import)?;
                        templates.insert(template, converted.clone());
                        converted
                    };
                    match action {
                        Ok(action) if !deaths.contains(&action) => deaths.push(action),
                        Ok(_) => {}
                        Err(cause) => stores.losses.drop(Dropped::of(&object.name, cause)),
                    }
                }
            }
            if !deaths.is_empty() {
                stores.additions.type_mut(name).deaths.extend(deaths);
            }
        }
        Ok(import)
    }

    /// Gives each pilot's type of `names` the tag `pilot`, and each vehicle type the pilots
    /// enter the pilots' use, after its other uses, of the action it adds to `import`'s, which
    /// gives levels on `track`; a pilot whose vehicles are not the first pilot's, or of no track,
    /// goes to `stores`' losses (09-zero-hour.md, A pilot's entry is a use).
    fn pilots(
        &self,
        rules_names: &RulesNames,
        names: &ProjectileNames<'_>,
        track: Option<&DeclaredName>,
        import: &mut CrateImport,
        stores: &mut Stores,
    ) {
        let Some(&entry) = self.pilots.values().next() else {
            return;
        };
        let drop = |pilot: &str, cause| Dropped::of(pilot, cause);
        let Some(track) = track else {
            for &pilot in self.pilots.keys() {
                stores.losses.drop(drop(pilot, CrateDropCause::NoTrack));
            }
            return;
        };
        for (&pilot, _) in self.pilots.iter().filter(|&(_, &other)| other != entry) {
            stores.losses.drop(drop(pilot, CrateDropCause::Pilot));
        }
        let types = || {
            names
                .types()
                .filter(|named| !named.imported.is_projectile())
        };
        let mut piloted = false;
        for NamedType { name, object, .. } in types() {
            if self.pilots.get(object.name.as_str()) == Some(&entry) {
                stores
                    .additions
                    .type_mut(name)
                    .tags
                    .push(rules_names.pilot.clone());
                piloted = true;
            }
        }
        if !piloted {
            return;
        }
        for NamedType { name, object, .. } in types() {
            if entry.enters(object) {
                let uses = &mut stores.additions.type_mut(name).uses.0;
                uses.push(PilotEntry::used(rules_names));
            }
        }
        let table = PilotEntry::table(rules_names, track);
        import.actions.insert(PilotEntry::action(), table);
    }

    /// The death action of the template `name` of `rules`, of one of its crates, its table given
    /// `import`'s actions and its killer's science its sciences; the cause of a template no death
    /// action holds alike, or an error for an action's name past the bytes a declared name holds.
    fn death(
        &self,
        name: &str,
        rules: &ZeroHourRules,
        import: &mut CrateImport,
    ) -> Result<Result<DeclaredName, CrateDropCause>, ZeroHourError> {
        let names = &rules.names;
        let Some(template) = rules.objects.crate_template(name) else {
            return Ok(Err(CrateDropCause::NoTemplate));
        };
        let IniCrateTemplate {
            chance,
            level,
            killed_by,
            killer_science,
            crates: choices,
            owned_by_maker,
        } = template;
        let [choice] = &**choices else {
            return Ok(Err(CrateDropCause::Drawn));
        };
        if *chance < 1.0 || choice.chance < 1.0 {
            return Ok(Err(CrateDropCause::Drawn));
        }
        let Some(planned) = self.crates.get(choice.name.as_str()) else {
            return Ok(Err(CrateDropCause::NoCrate));
        };
        let mut killer = match CrateImport::kind_tags(*killed_by, false, names) {
            Ok(tags) => tags,
            Err(cause) => return Ok(Err(cause)),
        };
        if let Some(science) = killer_science {
            killer.push(FilterTag {
                name: ImportName::latin(science).declared()?,
                negated: false,
            });
            import.sciences.insert(science.clone());
        }
        let when = level.map(|level| Self::level_test(level, names));
        let team = (!owned_by_maker).then(|| ImportTeam::Neutral.name());
        let life = planned.pickup.life_ms;
        let ms = |ms: u64| Number::from(i64::try_from(ms).expect("a life of frames fits an i64"));
        let spawn = CrateOutcome::Spawn {
            unit_type: planned.name.declared().clone(),
            team,
            duration_ms: life.map(|[least, _]| ms(least)),
            duration_ms_max: life
                .filter(|[least, most]| most > least)
                .map(|[_, most]| ms(most)),
        };
        // A death of an ally's kill makes no crate, as `CreateCrateDie::onDie` refuses one
        // (04-capabilities/combat.md, A death action tests its unit and its killer).
        let targeting = Targeting::Unit(vec![FilterData {
            relations: RelationSet::Enemies,
            tags: killer,
        }]);
        let keys = ActionKeys {
            when,
            ..ActionKeys::new(targeting)
        };
        let mut table = keys.table(&DeathActionData::default());
        let on_resolve = [CrateEffect::on_source(spawn)];
        ListHook::OnResolve.insert(&mut table, TomlValue::of(&on_resolve));
        let action = ImportName::latin(name).id("crate")?;
        import.actions.insert(action.clone(), table);
        Ok(Ok(action))
    }

    /// The test of a unit at `level`, from 0 for regular: of its level's set tag, or of none of
    /// them for regular, as a level holds its set tag alone (09-zero-hour.md, A level holds its set
    /// tag).
    fn level_test(level: u8, names: &RulesNames) -> TagFilterData {
        let conditions = [
            SetCondition::Veteran,
            SetCondition::Elite,
            SetCondition::Hero,
        ];
        let tag = |condition, negated| FilterTag {
            name: names.set_condition(SetKind::Weapon, condition).clone(),
            negated,
        };
        match level.checked_sub(1) {
            None => TagFilterData::new(conditions.map(|condition| tag(condition, true))),
            Some(at) => TagFilterData::new([tag(conditions[usize::from(at)], false)]),
        }
    }
}

#[cfg(test)]
mod tests;
