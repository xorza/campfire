use std::collections::{BTreeMap, BTreeSet};
use std::mem;
use std::num::{NonZeroU8, NonZeroU32};

use campfire_actions::{ActionKeys, CooldownHolder, Targeting};
use campfire_airfields::RunEdge;
use campfire_common::DeclaredName;
use campfire_math::{Distance, Num};
use campfire_production::{
    BuildData, BuildStart, ConstructData, DriveData, DriveFastData, DrivenData,
};
use campfire_values::{AnyOf, FilterData, Number, Ranked, Share, Stat, TagFilterData};

use crate::zero_hour::error::NameError;
use crate::zero_hour::format::ini::creation_list_ini::{Creation, CreationNugget, IniAttack};
use crate::zero_hour::format::ini::death_type::DeathTypes;
use crate::zero_hour::format::ini::object_ini::ini_auto_heal::IniAutoHeal;
use crate::zero_hour::format::ini::object_ini::ini_cash_hack::IniCashHack;
use crate::zero_hour::format::ini::object_ini::ini_grant_stealth::IniGrantStealth;
use crate::zero_hour::format::ini::object_ini::ini_gunship_deployment::IniGunshipDeployment;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::ini_power::{CreateLocation, IniOclPower};
use crate::zero_hour::format::ini::object_ini::ini_power_module::PowerFields;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_module::UpgradeEffect;
use crate::zero_hour::format::ini::object_ini::ini_uplink_cannon::IniUplinkCannon;
use crate::zero_hour::format::ini::object_ini::ini_weapon_bonus::IniWeaponBonus;
use crate::zero_hour::format::ini::object_ini::neutron_blast::NeutronBlast;
use crate::zero_hour::format::ini::object_ini::object_kinds::{KindMask, ObjectKind, ObjectKinds};
use crate::zero_hour::format::ini::object_ini::uplink_beam::UplinkBeam;
use crate::zero_hour::format::ini::special_power_ini::IniSpecialPower;
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;
use crate::zero_hour::format::{game_float, game_frames};
use crate::zero_hour::looks::object_flight::ObjectFlight;
use crate::zero_hour::loss::button_drop_cause::ButtonDropCause;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::ModifierSource;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::uplink_frames::UplinkFrames;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::combat_import::CombatImport;
use crate::zero_hour::stages::production_cx::ProductionCx;
use crate::zero_hour::stages::production_import::gunship_run::GunshipRun;
use crate::zero_hour::stages::production_import::overcharge_toggle::OverchargeToggle;
use crate::zero_hour::stages::production_import::ping_scan::PingScan;
use crate::zero_hour::stages::production_import::power_cast::{
    BlastSpawn, PowerCast, PowerNames, PowerReload, PowerSweep,
};
use crate::zero_hour::stages::production_import::power_landing::{
    Landing, LandingPulse, PowerLanding,
};
use crate::zero_hour::stages::production_import::power_level::PowerLevel;
use crate::zero_hour::stages::production_import::power_spawn::{
    PowerSpawn, SpawnShape, SpawnedUnits,
};
use crate::zero_hour::stages::production_import::power_steal::PowerSteal;
use crate::zero_hour::stages::production_import::power_strike::PowerStrike;
use crate::zero_hour::stages::production_import::strike_list::{StrikeAim, StrikeList};
use crate::zero_hour::stages::production_import::{
    ImportedAction, MadeSection, NamedButton, ProductionImport, action_message,
};
use crate::zero_hour::types::area_write::AreaWrite;
use crate::zero_hour::types::import_names::{NamedObject, PlannedType};
use crate::zero_hour::types::needed_upgrades::NeededUpgrades;
use crate::zero_hour::types::spy_filters;

/// The special powers and the overcharges production converts, each action made once: what the
/// perks of the powers' sciences give for them, by the perks' names, the stats of their heals,
/// and the modifiers the overcharges hold while on, by their names, which the mode takes as the
/// walk ends.
#[derive(Debug, Default)]
pub(crate) struct PowerImport {
    pub(crate) modifiers: BTreeMap<DeclaredName, ImportedModifier>,
    pub(crate) stats: BTreeSet<Stat>,
    overcharges: BTreeMap<DeclaredName, ImportedModifier>,
    /// The module each power is made of, its first producer's, by the power's name.
    lists: BTreeMap<String, Vec<IniOclPower>>,
    /// The cash hack each power of a steal is made of, its first producer's, by the power's name.
    cash_hacks: BTreeMap<String, IniCashHack>,
    /// The cannon each power of a beam is made of and its object's name, its first producer's,
    /// by the power's name.
    beams: BTreeMap<String, (String, IniUplinkCannon)>,
    /// The overcharges' toggles made, by their ids.
    toggles: BTreeSet<DeclaredName>,
    /// The slots the attacks of powers lock.
    locks: BTreeSet<WeaponSlot>,
    /// The modifiers the areas of powers apply, by their names.
    landings: BTreeMap<DeclaredName, ImportedModifier>,
    /// The spy each power of a spy is made of, its first producer's, by the power's name, and
    /// the modifiers the spies give their casters, by their names.
    spies: BTreeMap<String, SpyPower>,
    spied: BTreeMap<DeclaredName, ImportedModifier>,
    /// The deployments each power of a gunship is made of, its first producer's, by the power's
    /// name.
    gunships: BTreeMap<String, Vec<IniGunshipDeployment>>,
    /// The sweep each power of a cleanup's area is made of, its first producer's, by the power's
    /// name.
    sweeps: BTreeMap<String, PowerSweep>,
}

/// A `SpyVisionSpecialPower` as its cast takes it: how long its spy stays on, and the kinds its
/// object's `SpyVisionUpdate` spies on.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SpyPower {
    on_ms: f32,
    kinds: KindMask,
}

/// The one object a power's list makes, which the cast's area is: of a single-burst
/// `AutoHealBehavior` that starts on; of a `WeaponBonusUpdate` of a condition whose object its
/// `DeletionUpdate` deletes before it gives again, a bonus's one pulse; of a
/// `GrantStealthBehavior`, a grant; or of a `DynamicShroudClearingRangeUpdate`, a ping.
#[derive(Debug, Clone, Copy)]
enum Marker<'r> {
    Burst(&'r IniObject, &'r IniAutoHeal),
    Bonus(&'r IniObject, &'r IniWeaponBonus),
    Grant(&'r IniObject, &'r IniGrantStealth),
    Ping(&'r IniObject),
}

impl<'r> Marker<'r> {
    /// The marker the list `list` of `rules` makes; none for a list of other than one object of
    /// either, or of an object that moves, a unit as the Spy Drone is, though it clears the shroud
    /// as a ping does.
    fn of(rules: &'r ZeroHourRules, list: &str) -> Option<Self> {
        let nuggets = rules.creation_lists.lists().get(list)?;
        let [CreationNugget::Objects(creation)] = &**nuggets else {
            return None;
        };
        let [object] = &*creation.names else {
            return None;
        };
        let object = rules.objects.named(object)?;
        if creation.count != 1 || !object.locomotors().is_empty() {
            return None;
        }
        let burst = object
            .auto_heals()
            .last()
            .filter(|(_, heal)| heal.single_burst && heal.starts_active);
        if let Some((_, heal)) = burst {
            return Some(Self::Burst(object, heal));
        }
        if let Some(bonus) = object
            .weapon_bonus()
            .filter(|bonus| bonus.condition.is_some())
        {
            let once = (object.deletion_ms()).is_some_and(|[_, most]| most < bonus.delay_ms);
            return once.then_some(Self::Bonus(object, bonus));
        }
        if let Some(grant) = object.grant_stealth() {
            return Some(Self::Grant(object, grant));
        }
        object.shroud_change().map(|_| Self::Ping(object))
    }
}

/// A special power's button as its conversion finds it: the power's name and its template, the
/// producer's module of it, an `OCLSpecialPower` or a cannon, and the button.
#[derive(Debug)]
struct PowerAt<'r, 'b, M = &'r IniOclPower> {
    name: &'b str,
    power: &'r IniSpecialPower,
    module: M,
    button: NamedButton<'b>,
}

impl<'r, M> PowerAt<'r, '_, M> {
    /// When its cast may be cast again: after its `ReloadTime`, on its player's timer under
    /// `SharedSyncedTimer`, else its caster's, which every player sees under `PublicTimer`.
    const fn reload(&self) -> PowerReload {
        let holder = if self.power.shared {
            CooldownHolder::Player
        } else {
            CooldownHolder::Unit
        };
        PowerReload {
            reload_ms: self.power.reload_ms,
            holder,
            public: self.power.public,
        }
    }

    /// What its button made: the cast `cast` of the id `id`, while its producer's tags pass
    /// `when`, as `reload` says, of `sciences`, and its marker `unit`, if it has one.
    fn made(
        &self,
        cx: &ProductionCx<'r, '_>,
        id: DeclaredName,
        when: Option<TagFilterData>,
        cast: PowerCast,
        sciences: Vec<String>,
        unit: Option<NamedObject<'r>>,
    ) -> MadePower<'r> {
        let message = action_message(&id);
        let keys = cast.keys(when, self.reload(), &message);
        let action = ImportedAction {
            keys,
            made: MadeSection::Cast(cast),
        };
        self.made_action(cx, id, action, sciences, unit)
    }

    /// What its button made: `action` of the id `id`, of `sciences`, and its `unit`, if it has
    /// one.
    fn made_action(
        &self,
        cx: &ProductionCx<'r, '_>,
        id: DeclaredName,
        action: ImportedAction,
        sciences: Vec<String>,
        unit: Option<NamedObject<'r>>,
    ) -> MadePower<'r> {
        let message = action_message(&id);
        let text = ProductionImport::text(&cx.rules.strings, self.button.button, self.name);
        MadePower {
            action: Some(action),
            run_actions: BTreeMap::new(),
            id,
            message,
            text,
            sciences,
            unit,
        }
    }
}

/// How the object a construct button places ends (04-capabilities/production.md, A start becomes
/// its tunnel): its fixed `LifetimeUpdate` time, `life_ms`, after which it becomes the one object
/// `becomes` that its one `CreateObjectDie`, of every death, makes by its list `list` where it
/// died, and whether that takes the damage it had, `TransferPreviousHealth`.
#[derive(Debug, Clone, Copy)]
struct StartEnd<'r> {
    life_ms: NonZeroU32,
    becomes: &'r IniObject,
    list: &'r str,
    transfers_health: bool,
}

impl<'r> StartEnd<'r> {
    /// How `start` ends, of `rules`; `Construct` for a start of no fixed life, or one that
    /// becomes other than one object where it died, for every death, at any level and status.
    fn of(start: &'r IniObject, rules: &'r ZeroHourRules) -> Result<Self, PowerDropCause> {
        let [least, most] = start.lifetime_ms().ok_or(PowerDropCause::Construct)?;
        if least != most {
            return Err(PowerDropCause::Construct);
        }
        let ms = game_time::of_duration(least).map_err(|_| PowerDropCause::Construct)?;
        let life_ms = u32::try_from(ms).ok().and_then(NonZeroU32::new);
        let life_ms = life_ms.ok_or(PowerDropCause::Construct)?;
        let [die] = start.create_dies() else {
            return Err(PowerDropCause::Construct);
        };
        if die.mux.deaths != DeathTypes::ALL || die.mux.filtered() {
            return Err(PowerDropCause::Construct);
        }
        let list = die.list.as_deref().ok_or(PowerDropCause::Construct)?;
        let nuggets = rules.creation_lists.lists().get(list);
        let Some([CreationNugget::Objects(creation)]) = nuggets.map(|nuggets| &**nuggets) else {
            return Err(PowerDropCause::Construct);
        };
        let [becomes] = &*creation.names else {
            return Err(PowerDropCause::Construct);
        };
        if creation.count != 1 || creation.offset != [0.0; 3] || creation.inside {
            return Err(PowerDropCause::Construct);
        }
        let becomes = rules
            .objects
            .named(becomes)
            .ok_or(PowerDropCause::Construct)?;
        Ok(Self {
            life_ms,
            becomes,
            list,
            transfers_health: die.transfers_health,
        })
    }
}

/// What a power's, an overcharge's or a switch's button made: its action's id, its message and its
/// text, the action and the actions its runs deliver by, their drops and their bombs' deaths, by
/// their ids, the first time it is made, the sciences it needs, and the object its marker is,
/// which production visits as it does a trained unit.
#[derive(Debug)]
pub(super) struct MadePower<'r> {
    pub(super) id: DeclaredName,
    pub(super) message: String,
    pub(super) text: String,
    pub(super) action: Option<ImportedAction>,
    pub(super) run_actions: BTreeMap<DeclaredName, ImportedAction>,
    pub(super) sciences: Vec<String>,
    pub(super) unit: Option<NamedObject<'r>>,
}

impl PowerImport {
    /// Converts the special power button `named` of the set of `producer` to a cast of its
    /// producer, made once (09-zero-hour.md, A power is a cast of its building): of an
    /// `OCLSpecialPower` of its power made where its player aims, whose list makes a marker, a
    /// heal's burst or a scan's ping, or at the play area's edge nearest it or farthest from the
    /// aim, whose list delivers a strike from the air, and of the power's first producer's lists
    /// alone; its action and the
    /// marker's object, which the cast's area is, unless it drops the button
    /// (09-zero-hour.md, A strike power is a cast of a run).
    pub(super) fn power<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        named: NamedButton<'_>,
    ) -> Option<MadePower<'r>> {
        let made = self.convert(cx, needed, producer, named);
        made.map_err(|cause| cx.stores.losses.drop(Dropped::of(named.name, cause)))
            .ok()
    }

    /// Converts the special power construct button `named` of the set of `producer` to a build of
    /// its producer, made once (04-capabilities/production.md, A power that constructs is a build):
    /// of an `OCLSpecialPower` made where its player aims, whose list makes one object, which the
    /// build places as a builder's order places its building, whole at once, on its player's timer
    /// under `SharedSyncedTimer`, while its producer holds the tag of the power's science; its
    /// action and the object, unless it drops the button.
    pub(super) fn construct<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        producer: &NamedObject<'r>,
        named: NamedButton<'_>,
    ) -> Option<MadePower<'r>> {
        let made = self.constructed(cx, producer, named);
        made.map_err(|cause| cx.stores.losses.drop(Dropped::of(named.name, cause)))
            .ok()
    }

    /// What the construct button `named` makes, or why it drops the button.
    fn constructed<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        producer: &NamedObject<'r>,
        named: NamedButton<'_>,
    ) -> Result<MadePower<'r>, PowerDropCause> {
        let rules = cx.rules;
        let power = named.button.power.as_deref();
        let held = power.and_then(|name| Some((name, rules.powers.named(name)?)));
        let (name, power) = held.ok_or(PowerDropCause::NoPower)?;
        let mut modules = producer.object.powers().ocl.iter();
        let module = modules.find(|module| module.power.as_deref() == Some(name));
        let module = module.ok_or(PowerDropCause::NoPower)?;
        if !matches!(
            module.location,
            CreateLocation::AtLocation | CreateLocation::AboveLocation
        ) {
            return Err(PowerDropCause::NotAtLocation);
        }
        let variants = self.lists.get(name).map_or(&[][..], Vec::as_slice);
        let made_before = match variants.iter().position(|made| made == module) {
            Some(_) => true,
            None if variants.is_empty() => false,
            None => return Err(PowerDropCause::OtherLists),
        };
        let at = PowerAt {
            name,
            power,
            module,
            button: named,
        };
        let list = module.list.as_deref().ok_or(PowerDropCause::Construct)?;
        let nuggets = rules.creation_lists.lists().get(list);
        let Some([CreationNugget::Objects(creation)]) = nuggets.map(|nuggets| &**nuggets) else {
            return Err(PowerDropCause::Construct);
        };
        let [object] = &*creation.names else {
            return Err(PowerDropCause::Construct);
        };
        let object = rules
            .objects
            .named(object)
            .ok_or(PowerDropCause::Construct)?;
        if creation.count != 1 || creation.offset != [0.0; 3] || !module.upgrades.is_empty() {
            return Err(PowerDropCause::Construct);
        }
        let science = (power.science.as_deref()).ok_or(PowerDropCause::NoScience)?;
        let names = PowerNames::of(name).map_err(|_| PowerDropCause::LongName)?;
        let perk = ImportName::latin(science).declared();
        let perk = perk.map_err(|_| PowerDropCause::LongName)?;
        let typed = cx.names.unit_type(object, rules);
        let typed = typed.map_err(|_| PowerDropCause::Construct)?;
        if !made_before {
            names.grant(&mut self.modifiers, perk);
        }
        let reload = at.reload();
        let message = action_message(&names.id);
        let keys = ActionKeys {
            windup_ms: Some(Ranked::One(Number::from(0))),
            ..reload.keys(Some(names.when()), &message)
        };
        let unit = NamedObject {
            name: typed.name.clone(),
            object: typed.object,
        };
        let end = StartEnd::of(object, rules)?;
        let becomes = cx.names.unit_type(end.becomes, rules);
        let becomes = becomes.map_err(|_| PowerDropCause::Construct)?.name.clone();
        let death = ImportName::latin(end.list).id("death");
        let death = death.map_err(|_| PowerDropCause::LongName)?;
        let build = BuildData {
            unit_type: unit.name.declared().clone(),
            requires: None,
            construct: ConstructData::Alone,
            start: BuildStart::Order,
            start_life: Some(Share::ALL),
            cancel_refund: None,
            placement: None,
            life_ms: Some(end.life_ms),
        };
        let action = ImportedAction {
            keys,
            made: MadeSection::Build(build),
        };
        let deaths = &mut cx.stores.additions.type_mut(&unit.name).deaths;
        if !deaths.contains(&death) {
            deaths.push(death.clone());
        }
        if end.transfers_health {
            let lost = Dropped::of(&unit.object.name, PowerDropCause::ConstructHealth);
            cx.stores.losses.drop(lost);
        }
        let id = names.id.clone();
        let mut made = at.made_action(cx, id, action, vec![science.to_owned()], Some(unit));
        if made_before {
            made.action = None;
        } else {
            self.lists
                .entry(name.to_owned())
                .or_default()
                .push(module.clone());
            let becomes = ImportedAction {
                keys: ActionKeys::new(Targeting::None),
                made: MadeSection::Becomes(becomes.declared().clone()),
            };
            made.run_actions.insert(death, becomes);
        }
        Ok(made)
    }

    /// What `power` makes, or why it drops the button.
    fn convert<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        named: NamedButton<'_>,
    ) -> Result<MadePower<'r>, PowerDropCause> {
        let rules = cx.rules;
        let power = named.button.power.as_deref();
        let held = power.and_then(|name| Some((name, rules.powers.named(name)?)));
        let (name, power) = held.ok_or(PowerDropCause::NoPower)?;
        // A cannon's power fires its beam (09-zero-hour.md, The Particle Cannon's beam is a unit
        // its building drives).
        let cannon = producer.object.uplink_cannon();
        if let Some(cannon) = cannon.filter(|cannon| cannon.power.as_deref() == Some(name)) {
            let at = PowerAt {
                name,
                power,
                module: cannon,
                button: named,
            };
            return self.beam(cx, needed, producer, &at);
        }
        let hack = producer.object.power_modules().iter().find_map(|module| {
            let PowerFields::CashHack(hack) = &module.class else {
                return None;
            };
            (module.power.as_deref() == Some(name)).then_some(hack)
        });
        if let Some(hack) = hack {
            let at = PowerAt {
                name,
                power,
                module: hack,
                button: named,
            };
            return self.cash_hack(cx, &at);
        }
        let spy = producer.object.power_modules().iter().find_map(|module| {
            let PowerFields::SpyVision {
                base_ms, bonus_ms, ..
            } = module.class
            else {
                return None;
            };
            (module.power.as_deref() == Some(name)).then_some((base_ms, bonus_ms))
        });
        if let Some((base_ms, bonus_ms)) = spy {
            // The power turns on its object's first `SpyVisionUpdate`, as `findUpdateModule`
            // finds it, for its base time and its riders' bonus, which an object of no contain
            // never holds (`SpyVisionSpecialPower::doSpecialPower`).
            let update =
                producer
                    .object
                    .upgrades()
                    .iter()
                    .find_map(|module| match &module.effect {
                        UpgradeEffect::SpyVision(update) => Some(update),
                        _ => None,
                    });
            let update = update.ok_or(PowerDropCause::SpyVision)?;
            if bonus_ms != 0.0 && producer.object.contain().is_some() {
                return Err(PowerDropCause::SpyVision);
            }
            let at = PowerAt {
                name,
                power,
                module: SpyPower {
                    on_ms: base_ms,
                    kinds: update.kinds,
                },
                button: named,
            };
            return self.spy(cx, needed, producer, &at);
        }
        let area = producer.object.power_modules().iter().find_map(|module| {
            let PowerFields::CleanupArea { move_range } = module.class else {
                return None;
            };
            (module.power.as_deref() == Some(name)).then_some(move_range)
        });
        if let Some(move_range) = area {
            let at = PowerAt {
                name,
                power,
                module: move_range,
                button: named,
            };
            return self.cleanup_area(cx, needed, producer, &at);
        }
        // A gunship's deployments send its run (09-zero-hour.md, The Spectre Gunship is a run
        // that orbits).
        let deployments: Vec<_> = (producer.object.deployments().iter())
            .filter(|deployment| deployment.power.as_deref() == Some(name))
            .collect();
        if !deployments.is_empty() {
            let at = PowerAt {
                name,
                power,
                module: deployments.as_slice(),
                button: named,
            };
            return self.gunship(cx, &at);
        }
        let module = producer.object.powers().ocl.iter();
        let module = module
            .into_iter()
            .find(|module| module.power.as_deref() == Some(name))
            .ok_or(PowerDropCause::NoPower)?;
        // A list at the play area's edge is a strike's, from the side nearest the building or
        // the corner farthest from the aim (04-capabilities/airfields.md, A run may enter at the
        // corner farthest from its target).
        let edge = match module.location {
            CreateLocation::AtLocation | CreateLocation::AboveLocation => None,
            CreateLocation::EdgeNearSource => Some(RunEdge::NearSource),
            CreateLocation::EdgeFarthestFromTarget => Some(RunEdge::FarFromTarget),
            _ => return Err(PowerDropCause::NotAtLocation),
        };
        // A power is one action of each producer's lists, of its first producer's alone but for a
        // spawn of units, whose actions share one cooldown; a producer of other lists drops its
        // button, written down (09-zero-hour.md, A power is a cast of its building;
        // 04-capabilities/actions.md, A power's producers share one cooldown).
        let variants = self.lists.get(name).map_or(&[][..], Vec::as_slice);
        let variant = variants.iter().position(|made| made == module);
        let made_before = variant.is_some();
        let variant = variant.unwrap_or(variants.len());
        let at = PowerAt {
            name,
            power,
            module,
            button: named,
        };
        // A list that orders an attack orders its building's, at the aim wherever the list is
        // made, as `AttackNugget::create` attacks its secondary point.
        let first = variant == 0;
        let mut made = if let Some(attack) = module.attack(&rules.creation_lists) {
            if !first {
                return Err(PowerDropCause::OtherLists);
            }
            self.attack(cx, needed, producer, &at, attack)?
        } else if let Some(weapon) = module.fired(&rules.creation_lists) {
            if !first {
                return Err(PowerDropCause::OtherLists);
            }
            Self::fired(cx, needed, producer, &at, weapon)?
        } else if let Some(edge) = edge {
            if !first {
                return Err(PowerDropCause::OtherLists);
            }
            let list = module.list.as_deref().ok_or(PowerDropCause::NoDelivery)?;
            self.strike(cx, needed, producer, &at, (list, edge))?
        } else {
            let list = module.list.as_deref().ok_or(PowerDropCause::NoMarker)?;
            match Marker::of(rules, list) {
                Some(_) if !first => return Err(PowerDropCause::OtherLists),
                Some(Marker::Burst(object, heal)) => self.burst(cx, &at, object, heal)?,
                Some(Marker::Bonus(object, bonus)) => self.bonus(cx, &at, object, bonus)?,
                Some(Marker::Grant(object, grant)) => self.grant(cx, &at, object, grant)?,
                Some(Marker::Ping(object)) => Self::ping(cx, needed, producer, &at, object)?,
                None => self.units(cx, &at, list, variant)?,
            }
        };
        // Each of a power's actions is made once, of the first producer that holds its lists.
        if made_before {
            made.action = None;
            made.run_actions.clear();
        } else {
            let variants = self.lists.entry(name.to_owned()).or_default();
            variants.push(module.clone());
        }
        Ok(made)
    }

    /// The cast of the cash hack `at` (09-zero-hour.md, A cash hack is a steal): at an enemy's
    /// cash generating structure anywhere, of the power's science, whose perk gives the producer
    /// the cast's tag, and each `UpgradeMoneyAmount` science's perk its own tag, which picks its
    /// amount, in the order the module gives them, as `findAmountToSteal` takes the first; of the
    /// power's first producer's amounts alone, as a power is one action.
    fn cash_hack<'r>(
        &mut self,
        cx: &ProductionCx<'r, '_>,
        at: &PowerAt<'r, '_, &'r IniCashHack>,
    ) -> Result<MadePower<'r>, PowerDropCause> {
        let made_before = self.cash_hacks.get(at.name);
        if made_before.is_some_and(|made| made != at.module) {
            return Err(PowerDropCause::OtherLists);
        }
        let made_before = made_before.is_some();
        let science = (at.power.science.as_deref()).ok_or(PowerDropCause::NoScience)?;
        let names = PowerNames::of(at.name).map_err(|_| PowerDropCause::LongName)?;
        let perk = |science: &str| {
            let perk = ImportName::latin(science).declared();
            perk.map_err(|_| PowerDropCause::LongName)
        };
        let amount = |amount: i32| u32::try_from(amount).map_err(|_| PowerDropCause::CashHack);
        let first_perk = perk(science)?;
        let own = amount(at.module.amount)?;
        let levels = (at.module.upgrades.iter())
            .map(|upgrade| {
                Ok(PowerLevel {
                    tag: perk(&upgrade.science)?,
                    then: amount(upgrade.amount)?,
                })
            })
            .collect::<Result<Vec<_>, PowerDropCause>>()?;
        if !made_before {
            names.grant(&mut self.modifiers, first_perk);
            for level in &levels {
                level.grant(&mut self.modifiers);
            }
        }
        let mut sciences = vec![science.to_owned()];
        sciences.extend(
            at.module
                .upgrades
                .iter()
                .map(|upgrade| upgrade.science.clone()),
        );
        let cast = PowerCast::Steal {
            targets: cx.rules.names.cash_hacked.clone(),
            steal: PowerSteal {
                resource: cx.rules.names.money.clone(),
                own,
                levels,
            },
        };
        let mut made = at.made(
            cx,
            names.id.clone(),
            Some(names.when()),
            cast,
            sciences,
            None,
        );
        if made_before {
            made.action = None;
        } else {
            (self.cash_hacks).insert(at.name.to_owned(), at.module.clone());
        }
        Ok(made)
    }

    /// The cast of the spy `at` (09-zero-hour.md, The CIA's intelligence is a timed spy): of no
    /// target, which gives its caster the modifier of the tag `<power>_spy` for its time, for good
    /// of a time of 0, as `activateSpyVision` holds forever, and its producer's type the spies of
    /// its kinds by that tag, while its producer holds the tag of `needed` of the upgrade its
    /// button needs, if any; of the power's first producer's time alone, as a power is one action.
    fn spy<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        at: &PowerAt<'r, '_, SpyPower>,
    ) -> Result<MadePower<'r>, PowerDropCause> {
        let made_before = self.spies.get(at.name);
        if made_before.is_some_and(|made| made.on_ms != at.module.on_ms) {
            return Err(PowerDropCause::OtherLists);
        }
        let made_before = made_before.is_some();
        if !producer.object.sees() {
            return Err(PowerDropCause::SpyVision);
        }
        let names = PowerNames::of(at.name).map_err(|_| PowerDropCause::LongName)?;
        let tag = ImportName::latin(at.name).suffixed("spy");
        let tag = tag.map_err(|_| PowerDropCause::LongName)?;
        let spies = spy_filters::of(&cx.rules.names, at.module.kinds, &tag);
        let spies = spies.ok_or(PowerDropCause::SpyVision)?;
        let on_ms = game_time::of_duration(at.module.on_ms);
        let on_ms = on_ms.map_err(|_| PowerDropCause::SpyVision)?;
        let when = needed.when(&mut cx.stores.additions, &producer.name, at.button.button);
        let when = when.map_err(|_| PowerDropCause::LongName)?;
        let held = &mut cx.stores.additions.type_mut(&producer.name).spies;
        for spy in spies {
            if !held.contains(&spy) {
                held.push(spy);
            }
        }
        let duration_ms = (on_ms > 0)
            .then(|| Number::from(i64::try_from(on_ms).expect("a time of the game's frames")));
        let modifier = ImportedModifier {
            duration_ms,
            ..ImportedModifier::tagged(&tag)
        };
        let cast = PowerCast::Spy {
            modifier: tag.clone(),
        };
        let mut made = at.made(cx, names.id, when, cast, Vec::new(), None);
        if made_before {
            made.action = None;
        } else {
            self.spies.insert(at.name.to_owned(), at.module);
            self.spied.insert(tag, modifier);
        }
        Ok(made)
    }

    /// The cast of the cleanup's area `at`, whose module scans as much farther as it says
    /// (09-zero-hour.md, An ambulance cleans what its scan finds): at a point anywhere, which its
    /// caster sweeps, scanning as its `CleanupHazardUpdate` does, as far as that scan's reach and
    /// the module's past it, as `CleanupHazardUpdate::update` scans about the point, while its
    /// producer holds the tag of `needed` of the upgrade its button needs, if any; of the power's
    /// first producer's sweep alone, as a power is one action.
    fn cleanup_area<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        at: &PowerAt<'r, '_, f32>,
    ) -> Result<MadePower<'r>, PowerDropCause> {
        let cleanup = producer.object.cleanup();
        let cleanup = cleanup.ok_or(PowerDropCause::CleanupArea)?;
        let reach = game_float::to_num(cleanup.range + at.module);
        let reach = reach.map_err(|_| PowerDropCause::CleanupArea)?;
        let scan_ms = game_time::of_duration(cleanup.scan_ms);
        let scan_ms = scan_ms.map_err(|_| PowerDropCause::CleanupArea)?;
        let sweep = PowerSweep { reach, scan_ms };
        let made_before = self.sweeps.get(at.name);
        if made_before.is_some_and(|made| *made != sweep) {
            return Err(PowerDropCause::OtherLists);
        }
        let made_before = made_before.is_some();
        let names = PowerNames::of(at.name).map_err(|_| PowerDropCause::LongName)?;
        let when = needed.when(&mut cx.stores.additions, &producer.name, at.button.button);
        let when = when.map_err(|_| PowerDropCause::LongName)?;
        let cast = PowerCast::Sweep(sweep);
        let mut made = at.made(cx, names.id, when, cast, Vec::new(), None);
        if made_before {
            made.action = None;
        } else {
            self.sweeps.insert(at.name.to_owned(), sweep);
        }
        Ok(made)
    }

    /// The cast of the power `at`, whose marker `object` heals by `first` (09-zero-hour.md, The
    /// import converts a marker's burst): of the power's science, whose perk's modifier gives the
    /// producer the cast's tag and the heal, each `UpgradeOCL` science's what its list heals past
    /// the one below, each list a burst of vehicles.
    fn burst<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        at: &PowerAt<'r, '_>,
        object: &'r IniObject,
        first: &'r IniAutoHeal,
    ) -> Result<MadePower<'r>, PowerDropCause> {
        let rules = cx.rules;
        let upgrades =
            at.module
                .upgrades
                .iter()
                .map(|upgrade| match Marker::of(rules, &upgrade.list) {
                    Some(Marker::Burst(_, heal)) => Some((upgrade.science.as_str(), heal)),
                    Some(Marker::Bonus(..) | Marker::Grant(..) | Marker::Ping(_)) | None => None,
                });
        let upgrades = upgrades
            .collect::<Option<Vec<_>>>()
            .ok_or(PowerDropCause::NoMarker)?;
        let vehicle = KindMask::of(ObjectKinds::of(&[ObjectKind::Vehicle]));
        let vehicles = |heal: &IniAutoHeal| heal.kinds == vehicle;
        if !vehicles(first) || !upgrades.iter().all(|(_, heal)| vehicles(heal)) {
            return Err(PowerDropCause::Kind);
        }
        let science = at
            .power
            .science
            .as_deref()
            .ok_or(PowerDropCause::NoScience)?;
        let perk = |science: &str| ImportName::latin(science).declared();
        let named = PowerNames::of(at.name).and_then(|names| {
            let first = perk(science)?;
            let upgrades = upgrades
                .iter()
                .map(|&(science, heal)| Ok((perk(science)?, heal)))
                .collect::<Result<Vec<_>, NameError>>()?;
            Ok((names, first, upgrades))
        });
        let (power_names, first_perk, upgrades) = named.map_err(|_| PowerDropCause::LongName)?;
        let radius = game_float::to_num(first.radius).map_err(|_| PowerDropCause::NoMarker)?;
        let typed = cx.names.unit_type(object, rules);
        let typed = typed.map_err(|_| PowerDropCause::NoMarker)?;
        let mut sciences = vec![science.to_owned()];
        sciences.extend(
            at.module
                .upgrades
                .iter()
                .map(|upgrade| upgrade.science.clone()),
        );
        let area = typed.name.declared().clone();
        cx.stores.additions.type_mut(typed.name).area = Some(AreaWrite {
            radius,
            delay_ms: 0,
            duration_ms: 0,
            affects: Some(AnyOf::from(
                FilterData::parse("allies:vehicle").expect("a filter the import gives"),
            )),
        });
        let unit = NamedObject {
            name: typed.name.clone(),
            object: typed.object,
        };
        // What the sciences' perks give for the power, once.
        if !self.lists.contains_key(at.name) {
            power_names.give(&mut self.modifiers, (first_perk, first), &upgrades);
            self.stats.insert(power_names.heal.clone());
        }
        let cast = PowerCast::Heal {
            area,
            stat: power_names.heal.clone(),
        };
        Ok(at.made(
            cx,
            power_names.id.clone(),
            Some(power_names.when()),
            cast,
            sciences,
            Some(unit),
        ))
    }

    /// The cast of the power `at`, whose marker `object` gives the bonus `own`, a frenzy
    /// (09-zero-hour.md, A frenzy is an area's timed modifier): of the power's science, whose
    /// perk gives the producer the cast's tag, and each `UpgradeOCL` science's perk its own tag,
    /// which picks its marker; each marker an area of the allies of its kinds that applies its
    /// condition's modifier for its time, the modifier made once.
    fn bonus<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        at: &PowerAt<'r, '_>,
        object: &'r IniObject,
        own: &'r IniWeaponBonus,
    ) -> Result<MadePower<'r>, PowerDropCause> {
        let rules = cx.rules;
        let perk = |science: &str| {
            let perk = ImportName::latin(science).declared();
            perk.map_err(|_| PowerDropCause::LongName)
        };
        let science = (at.power.science.as_deref()).ok_or(PowerDropCause::NoScience)?;
        let names = PowerNames::of(at.name).map_err(|_| PowerDropCause::LongName)?;
        // Nothing is typed until every marker converts, so a dropped frenzy leaves no type.
        let own = (object, LandingPulse::frenzy(rules, own)?);
        let mut levels = Vec::new();
        for upgrade in &at.module.upgrades {
            let Some(Marker::Bonus(object, bonus)) = Marker::of(rules, &upgrade.list) else {
                return Err(PowerDropCause::NoMarker);
            };
            let pulse = LandingPulse::frenzy(rules, bonus)?;
            levels.push((
                upgrade.science.as_str(),
                perk(&upgrade.science)?,
                object,
                pulse,
            ));
        }
        let first_perk = perk(science)?;
        let own = self.land(cx, own)?;
        let mut sciences = vec![science.to_owned()];
        let mut bonus_levels = Vec::new();
        for (science, tag, object, pulse) in levels {
            sciences.push(science.to_owned());
            bonus_levels.push(PowerLevel {
                tag,
                then: self.land(cx, (object, pulse))?,
            });
        }
        if !self.lists.contains_key(at.name) {
            names.grant(&mut self.modifiers, first_perk);
            for level in &bonus_levels {
                level.grant(&mut self.modifiers);
            }
        }
        let reach = PowerDropCause::BonusReach;
        cx.stores.losses.drop(Dropped::of(at.button.name, reach));
        let cast = PowerCast::Landing(PowerLanding {
            own,
            levels: bonus_levels,
        });
        Ok(at.made(
            cx,
            names.id.clone(),
            Some(names.when()),
            cast,
            sciences,
            None,
        ))
    }

    /// The cast of the power `at`, whose marker `object` grants a stealth by `grant`
    /// (09-zero-hour.md, A grant is a modifier of no end): of the power's science, whose perk
    /// gives the producer the cast's tag; its marker an area of the allies of its kinds that
    /// applies the grant's modifier for good, the modifier made once.
    fn grant<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        at: &PowerAt<'r, '_>,
        object: &'r IniObject,
        grant: &'r IniGrantStealth,
    ) -> Result<MadePower<'r>, PowerDropCause> {
        if !at.module.upgrades.is_empty() {
            return Err(PowerDropCause::NoMarker);
        }
        let science = (at.power.science.as_deref()).ok_or(PowerDropCause::NoScience)?;
        let names = PowerNames::of(at.name).map_err(|_| PowerDropCause::LongName)?;
        let perk = ImportName::latin(science).declared();
        let perk = perk.map_err(|_| PowerDropCause::LongName)?;
        let pulse = LandingPulse::grant(&cx.rules.names, grant)?;
        let own = self.land(cx, (object, pulse))?;
        if !self.lists.contains_key(at.name) {
            names.grant(&mut self.modifiers, perk);
        }
        let reach = PowerDropCause::GrantReach;
        cx.stores.losses.drop(Dropped::of(at.button.name, reach));
        let cast = PowerCast::Landing(PowerLanding {
            own,
            levels: Vec::new(),
        });
        let sciences = vec![science.to_owned()];
        Ok(at.made(
            cx,
            names.id.clone(),
            Some(names.when()),
            cast,
            sciences,
            None,
        ))
    }

    /// The cast of the power `at`, whose list `list` creates units (09-zero-hour.md, A unit power
    /// is a spawn at the aim): of the power's science, whose perk gives the producer the cast's
    /// tag, and each `UpgradeOCL` science's perk its own tag, which picks its level's units, all
    /// of one object, whose type production visits as it does a trained unit; `NoMarker` for a
    /// list of no units, or levels of another object. The power's `variant`-th lists, past its
    /// first producer's, are a cast of their own, whose player keeps its cooldown under the
    /// first's (04-capabilities/actions.md, A power's producers share one cooldown).
    fn units<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        at: &PowerAt<'r, '_>,
        list: &str,
        variant: usize,
    ) -> Result<MadePower<'r>, PowerDropCause> {
        let rules = cx.rules;
        let created = |list: &str| Self::created(rules, list).ok_or(PowerDropCause::NoMarker);
        let (object, own) = created(list)?;
        let science = (at.power.science.as_deref()).ok_or(PowerDropCause::NoScience)?;
        let names = PowerNames::of(at.name).map_err(|_| PowerDropCause::LongName)?;
        let id = names.variant(variant).ok_or(PowerDropCause::LongName)?;
        let perk = |science: &str| {
            let perk = ImportName::latin(science).declared();
            perk.map_err(|_| PowerDropCause::LongName)
        };
        let first_perk = perk(science)?;
        let mut leftovers = Self::leftovers(own);
        let own = SpawnShape::of(own)?;
        let mut sciences = vec![science.to_owned()];
        let mut levels = Vec::new();
        for upgrade in &at.module.upgrades {
            let (other, creation) = created(&upgrade.list)?;
            if other.name != object.name {
                return Err(PowerDropCause::NoMarker);
            }
            leftovers |= Self::leftovers(creation);
            sciences.push(upgrade.science.clone());
            levels.push((perk(&upgrade.science)?, SpawnShape::of(creation)?));
        }
        // Nothing is typed until every list converts, so a dropped power leaves no type.
        let typed = cx.names.unit_type(object, rules);
        let typed = typed.map_err(|_| PowerDropCause::NoMarker)?;
        let unit_type = typed.name.declared().clone();
        let spawned = |shape| SpawnedUnits {
            unit_type: unit_type.clone(),
            shape,
        };
        let levels: Vec<_> = (levels.into_iter())
            .map(|(tag, shape)| PowerLevel {
                tag,
                then: spawned(shape),
            })
            .collect();
        if !self.lists.contains_key(at.name) {
            names.grant(&mut self.modifiers, first_perk);
            for level in &levels {
                level.grant(&mut self.modifiers);
            }
        }
        if leftovers {
            let leftovers = PowerDropCause::SpawnLeftovers;
            cx.stores
                .losses
                .drop(Dropped::of(at.button.name, leftovers));
        }
        let cast = PowerCast::Spawn(PowerSpawn {
            own: spawned(own),
            levels,
            open_within: at.module.open_within(),
        });
        let unit = NamedObject {
            name: typed.name.clone(),
            object: typed.object,
        };
        let mut made = at.made(cx, id, Some(names.when()), cast, sciences, Some(unit));
        let shared = at.reload().holder == CooldownHolder::Player && variant > 0;
        if let Some(action) = made.action.as_mut().filter(|_| shared) {
            action.keys.cooldown_of = Some(names.id);
        }
        Ok(made)
    }

    /// The object the list `list` of `rules` creates, and its creation, of one object that
    /// moves, a unit, where a marker stands; none for a list of anything else.
    fn created<'r>(rules: &'r ZeroHourRules, list: &str) -> Option<(&'r IniObject, &'r Creation)> {
        let nuggets = rules.creation_lists.lists().get(list)?;
        let [CreationNugget::Objects(creation)] = &**nuggets else {
            return None;
        };
        let [object] = &*creation.names else {
            return None;
        };
        let object = rules.objects.named(object)?;
        (!object.locomotors().is_empty()).then_some((object, creation))
    }

    /// Whether `creation` loses some of what it does: its objects' fade in, which the engine's
    /// spawn shows at once, a spread whose search the engine runs on bodies alone, and a death on
    /// water or a cliff, which no spawn holds (04-capabilities/actions.md, A scatter is free of
    /// bodies alone).
    const fn leftovers(creation: &Creation) -> bool {
        creation.fade_in || creation.spread.spreads || creation.dies_on_bad_land
    }

    /// The landing of the marker `object` of the pulse `pulse`: its type an area of the pulse's
    /// range and filters, and the pulse's modifier kept, once.
    fn land<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        (object, pulse): (&'r IniObject, LandingPulse),
    ) -> Result<Landing, PowerDropCause> {
        let typed = cx.names.unit_type(object, cx.rules);
        let typed = typed.map_err(|_| PowerDropCause::NoMarker)?;
        let area = typed.name.declared().clone();
        cx.stores.additions.type_mut(typed.name).area = Some(AreaWrite {
            radius: pulse.range,
            delay_ms: 0,
            duration_ms: 0,
            affects: Some(pulse.affects),
        });
        self.landings
            .entry(pulse.name.clone())
            .or_insert(pulse.modifier);
        Ok(Landing {
            area,
            modifier: pulse.name,
            duration_ms: pulse.duration_ms,
        })
    }

    /// The cast of the power `at`, whose marker `object` is a ping, a scan (09-zero-hour.md, A ping
    /// is a scan): its area sees by its type's sight for the time `PingScan` gives, while its
    /// producer holds the tag of `needed` of the upgrade its button needs, if any.
    fn ping<'r>(
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        at: &PowerAt<'r, '_>,
        object: &'r IniObject,
    ) -> Result<MadePower<'r>, PowerDropCause> {
        let rules = cx.rules;
        if !at.module.upgrades.is_empty() {
            return Err(PowerDropCause::NoMarker);
        }
        let scan = PingScan::of(object)?;
        let id = ImportName::latin(at.name).id("power");
        let id = id.map_err(|_| PowerDropCause::LongName)?;
        let when = needed.when(&mut cx.stores.additions, &producer.name, at.button.button);
        let when = when.map_err(|_| PowerDropCause::LongName)?;
        let typed = cx.names.unit_type(object, rules);
        let typed = typed.map_err(|_| PowerDropCause::NoMarker)?;
        let area = typed.name.declared().clone();
        cx.stores.additions.type_mut(typed.name).area = Some(AreaWrite {
            radius: scan.range,
            delay_ms: 0,
            duration_ms: scan.duration_ms,
            affects: None,
        });
        let unit = NamedObject {
            name: typed.name.clone(),
            object: typed.object,
        };
        let cast = PowerCast::Scan { area };
        Ok(at.made(cx, id, when, cast, Vec::new(), Some(unit)))
    }

    /// The cast of the power `at`, whose list orders its building's `attack` (09-zero-hour.md,
    /// The Scud Storm is an attack its power orders): of the point it is cast at, for the
    /// attack's shots, holding the lock of its slot, which the building's own weapons of the
    /// slot fire under alone, while its producer holds the tag of `needed` of the upgrade its
    /// button needs, if any.
    fn attack<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        at: &PowerAt<'r, '_>,
        attack: &IniAttack,
    ) -> Result<MadePower<'r>, PowerDropCause> {
        let rules = cx.rules;
        if CombatImport::fired_lock(producer.object, rules) != Some(attack.slot) {
            return Err(PowerDropCause::Attack);
        }
        let shots = u8::try_from(attack.shots).ok().and_then(NonZeroU8::new);
        let shots = shots.ok_or(PowerDropCause::Attack)?;
        let id = ImportName::latin(at.name).id("power");
        let id = id.map_err(|_| PowerDropCause::LongName)?;
        let when = needed.when(&mut cx.stores.additions, &producer.name, at.button.button);
        let when = when.map_err(|_| PowerDropCause::LongName)?;
        self.locks.insert(attack.slot);
        let cast = PowerCast::Attack {
            modifier: rules.names.weapon_lock(attack.slot).clone(),
            shots,
        };
        Ok(at.made(cx, id, when, cast, Vec::new(), None))
    }

    /// The cast of the power `at`, whose list fires `weapon` (09-zero-hour.md, The Nuclear Missile
    /// is a cast of its missile): of the point it is cast at, delivering the weapon's projectile
    /// from the producer, whose end spawns the blast of its neutron slow death, while its producer
    /// holds the tag of `needed` of the upgrade its button needs, if any; the losses of its flight
    /// and its blasts written down.
    fn fired<'r>(
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        at: &PowerAt<'r, '_>,
        weapon_name: &str,
    ) -> Result<MadePower<'r>, PowerDropCause> {
        let rules = cx.rules;
        let weapon = rules
            .weapons
            .get(weapon_name)
            .ok_or(PowerDropCause::Fired)?;
        let object = weapon.projectile.as_deref();
        let object = object.and_then(|name| rules.objects.named(name));
        let object = object.ok_or(PowerDropCause::Fired)?;
        let death = NeutronBlast::death(object).ok_or(PowerDropCause::Fired)?;
        let blast = rules.objects.named(&NeutronBlast::name(&object.name));
        let blast = blast.ok_or(PowerDropCause::Fired)?;
        let flight = ObjectFlight::of(object, &rules.locomotors).ok_or(PowerDropCause::Fired)?;
        let gravity = rules.game_data.gravity;
        let projectile = flight.projectile(weapon, object, &rules.names, gravity);
        let projectile = projectile.map_err(|_| PowerDropCause::Fired)?;
        let missile = PlannedType::projectile(object, projectile, rules);
        let missile = missile.map_err(|_| PowerDropCause::Fired)?;
        let life_ms = Self::midpoint_ms(death.delay_ms).ok_or(PowerDropCause::Fired)?;
        let id = ImportName::latin(at.name).id("power");
        let id = id.map_err(|_| PowerDropCause::LongName)?;
        let when = needed.when(&mut cx.stores.additions, &producer.name, at.button.button);
        let when = when.map_err(|_| PowerDropCause::LongName)?;
        let missile = cx.names.admit(missile).map_err(|_| PowerDropCause::Fired)?;
        let missile = missile.name.declared().clone();
        let blast = cx
            .names
            .unit_type(blast, rules)
            .map_err(|_| PowerDropCause::Fired)?;
        let blast = blast.name.declared().clone();
        if matches!(flight, ObjectFlight::Neutron(_)) {
            let loss = Dropped::of(at.button.name, PowerDropCause::NeutronFlight);
            cx.stores.losses.drop(loss);
        }
        let loss = Dropped::of(at.button.name, PowerDropCause::NeutronBlast);
        cx.stores.losses.drop(loss);
        let cast = PowerCast::Missile {
            weapon: weapon_name.to_owned(),
            missile,
            blast: BlastSpawn {
                unit_type: blast,
                life_ms,
            },
        };
        Ok(at.made(cx, id, when, cast, Vec::new(), None))
    }

    /// The cast of the power `at`, whose producer's cannon fires its beam (09-zero-hour.md, The
    /// Particle Cannon's beam is a unit its building drives): of the point it is cast at, which
    /// spawns there the beam of the power's first producer's cannon, tied to its caster, for its
    /// travel, its firing and its shrink, while its producer holds the tag of `needed` of the
    /// upgrade its button needs, if any; the producer drives its beam at its cannon's speeds and
    /// ends it within its travel and shrink as it is disabled, and the beam goes from its travel
    /// on (04-capabilities/production.md, A tied unit may be driven). A producer of a cannon other
    /// than the first's but for its laser and its antenna drops its button; one of another laser
    /// fires the first's, a loss, and so are each beam's leftovers.
    fn beam<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        at: &PowerAt<'r, '_, &'r IniUplinkCannon>,
    ) -> Result<MadePower<'r>, PowerDropCause> {
        let rules = cx.rules;
        let cannon = at.module;
        let first = (producer.object.name.clone(), cannon.clone());
        let (first_name, first) = self.beams.get(at.name).unwrap_or(&first);
        let beam_rules = |cannon: &IniUplinkCannon| IniUplinkCannon {
            laser: None,
            raise_ms: 0.0,
            ready_delay_ms: 0.0,
            ..cannon.clone()
        };
        if beam_rules(first) != beam_rules(cannon) {
            return Err(PowerDropCause::OtherLists);
        }
        let beam = rules.objects.named(&UplinkBeam::name(first_name));
        let beam = beam.ok_or(PowerDropCause::Beam)?;
        let frames = UplinkFrames::of(cannon).map_err(|_| PowerDropCause::Beam)?;
        let speed = |speed: f32| {
            let speed = game_float::to_num(speed).ok();
            speed.and_then(Distance::new).ok_or(PowerDropCause::Beam)
        };
        let drive = DriveData {
            speed: speed(cannon.speed)?,
            fast: Some(DriveFastData {
                speed: speed(cannon.fast_speed)?,
                within_ms: game_time::of_duration(cannon.double_click_ms)
                    .map_err(|_| PowerDropCause::Beam)?,
            }),
            cut_ms: Some(UplinkFrames::ms(frames.travel + frames.grow)),
        };
        let id = ImportName::latin(at.name).id("power");
        let id = id.map_err(|_| PowerDropCause::LongName)?;
        let when = needed.when(&mut cx.stores.additions, &producer.name, at.button.button);
        let when = when.map_err(|_| PowerDropCause::LongName)?;
        let typed = cx.names.unit_type(beam, rules);
        let typed = typed.map_err(|_| PowerDropCause::Beam)?;
        let additions = &mut cx.stores.additions;
        additions.type_mut(typed.name).driven = Some(DrivenData {
            delay_ms: UplinkFrames::ms(frames.travel),
        });
        let beam = typed.name.declared().clone();
        additions.type_mut(&producer.name).drive = Some(drive);
        if first.laser != cannon.laser {
            let loss = Dropped::of(at.button.name, PowerDropCause::BeamLook);
            cx.stores.losses.drop(loss);
        }
        let loss = Dropped::of(at.button.name, PowerDropCause::BeamLeftovers);
        cx.stores.losses.drop(loss);
        let cast = PowerCast::Beam {
            beam,
            life_ms: UplinkFrames::ms(frames.life()),
        };
        let mut made = at.made(cx, id, when, cast, Vec::new(), None);
        // A power is made once, of the first producer that holds its button.
        if self.beams.contains_key(at.name) {
            made.action = None;
        } else {
            let first = (producer.object.name.clone(), cannon.clone());
            self.beams.insert(at.name.to_owned(), first);
        }
        Ok(made)
    }

    /// The least and the most milliseconds of a slow death's midpoint, of its `DestructionDelay`
    /// `delay_ms`: its frames' 0.35 and 0.65, each cut to a whole frame, as
    /// `SlowDeathBehavior::beginSlowDeath` passes them to `GameLogicRandomValue`; none for a delay
    /// of no count of frames.
    fn midpoint_ms(delay_ms: f32) -> Option<[u64; 2]> {
        game_time::of_duration(delay_ms).ok()?;
        let frames = (delay_ms * game_frames::PER_MS).ceil();
        #[expect(
            clippy::cast_sign_loss,
            reason = "a share of a count of frames below 2³¹ is at least 0"
        )]
        let share = |ratio: f32| (ratio * frames) as u64;
        Some([
            game_time::frames_ms(share(0.35)),
            game_time::frames_ms(share(0.65)),
        ])
    }

    /// The strike of the power `at`, whose list `list` delivers it from the play area's `edge`
    /// (09-zero-hour.md, A strike power is a cast of a run), as
    /// `StrikeList` converts it, and each `UpgradeOCL` a level of its list, whose science's perk
    /// gives its producer the level's tag, the perk's name (09-zero-hour.md, A strike's
    /// level is the first case its caster's tags hold); while its producer holds the tag of the
    /// power's science's perk, or else of the upgrade its button needs, if any. `losses` takes
    /// what each list loses.
    fn strike<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        needed: &mut NeededUpgrades,
        producer: &NamedObject<'r>,
        at: &PowerAt<'r, '_>,
        (list, edge): (&str, RunEdge),
    ) -> Result<MadePower<'r>, PowerDropCause> {
        let rules = cx.rules;
        let perk = |science: &str| {
            let perk = ImportName::latin(science).declared();
            perk.map_err(|_| PowerDropCause::LongName)
        };
        // Nothing is typed until every list converts, so a dropped strike leaves no type.
        let aim = StrikeAim {
            edge,
            open_within: at.module.open_within(),
        };
        let own = StrikeList::plan(rules, list, aim)?;
        let levels = at.module.upgrades.iter().map(|upgrade| {
            let list = StrikeList::plan(rules, &upgrade.list, aim)?;
            Ok((upgrade.science.as_str(), perk(&upgrade.science)?, list))
        });
        let levels = levels.collect::<Result<Vec<_>, PowerDropCause>>()?;
        let names = PowerNames::of(at.name).map_err(|_| PowerDropCause::LongName)?;
        let science = match at.power.science.as_deref() {
            Some(science) => Some((science, perk(science)?)),
            None => None,
        };
        let when = if science.is_some() {
            Some(names.when())
        } else {
            let when = needed.when(&mut cx.stores.additions, &producer.name, at.button.button);
            when.map_err(|_| PowerDropCause::LongName)?
        };
        let names_of = &rules.names;
        let mut typed = own.typed((cx.names, names_of), &mut cx.stores.additions)?;
        let mut strike_levels = Vec::new();
        let mut sciences: Vec<String> =
            science.iter().map(|(name, _)| (*name).to_owned()).collect();
        for (science, tag, list) in levels {
            let level = list.typed((cx.names, names_of), &mut cx.stores.additions)?;
            typed.actions.extend(level.actions);
            typed.modifiers.extend(level.modifiers);
            typed.losses.extend(level.losses);
            sciences.push(science.to_owned());
            strike_levels.push(PowerLevel {
                tag,
                then: level.runs,
            });
        }
        for &cause in &typed.losses {
            cx.stores.losses.drop(Dropped::of(at.button.name, cause));
        }
        for (name, modifier) in typed.modifiers {
            self.landings.entry(name).or_insert(modifier);
        }
        if !self.lists.contains_key(at.name) {
            if let Some((_, perk)) = &science {
                names.grant(&mut self.modifiers, perk.clone());
            }
            for level in &strike_levels {
                level.grant(&mut self.modifiers);
            }
        }
        let message = action_message(&names.id);
        let text = ProductionImport::text(&rules.strings, at.button.button, at.name);
        Ok(MadePower {
            action: Some(ImportedAction {
                keys: at.reload().keys(when, &message),
                made: MadeSection::Strike(PowerStrike::new(typed.runs, strike_levels)),
            }),
            run_actions: typed.actions,
            id: names.id,
            message,
            text,
            sciences,
            unit: None,
        })
    }

    /// The strike of the gunship power `at`, of its producer's deployments of it, in their order
    /// (09-zero-hour.md, The Spectre Gunship is a run that orbits): the run of the first that acts
    /// whatever its player's sciences, of no `RequiredScience` or the power's own, and before it
    /// each of a science of its own a level, whose science's perk gives its producer the level's
    /// tag, as `SpecialPowerModule::initiateIntentToDoSpecialPower` runs the first deployment
    /// whose science its player holds; of the power's first producer's deployments alone, as a
    /// power is one action.
    fn gunship<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        at: &PowerAt<'r, '_, &[&'r IniGunshipDeployment]>,
    ) -> Result<MadePower<'r>, PowerDropCause> {
        let rules = cx.rules;
        let deployments: Vec<_> = at.module.iter().map(|&module| module.clone()).collect();
        let made_before = self.gunships.get(at.name);
        if made_before.is_some_and(|made| *made != deployments) {
            return Err(PowerDropCause::OtherLists);
        }
        let made_before = made_before.is_some();
        let science = (at.power.science.as_deref()).ok_or(PowerDropCause::NoScience)?;
        let perk = |science: &str| {
            let perk = ImportName::latin(science).declared();
            perk.map_err(|_| PowerDropCause::LongName)
        };
        // Nothing is typed until every run converts, so a dropped power leaves no type.
        let mut levels = Vec::new();
        let mut own = None;
        for &deployment in at.module {
            let run = GunshipRun::plan(rules, deployment)?;
            match deployment.science.as_deref() {
                Some(level) if level != science => levels.push((level, perk(level)?, run)),
                _ => {
                    own = Some(run);
                    break;
                }
            }
        }
        let own = own.ok_or(PowerDropCause::Gunship)?;
        let names = PowerNames::of(at.name).map_err(|_| PowerDropCause::LongName)?;
        let mut run_actions = BTreeMap::new();
        let run = own.typed(cx.names, &mut run_actions)?;
        let mut sciences = vec![science.to_owned()];
        let mut strike_levels = Vec::new();
        for (level, tag, planned) in levels {
            let run = planned.typed(cx.names, &mut run_actions)?;
            sciences.push(level.to_owned());
            strike_levels.push(PowerLevel {
                tag,
                then: vec![run],
            });
        }
        let lost = Dropped::of(at.button.name, PowerDropCause::GunshipLeftovers);
        cx.stores.losses.drop(lost);
        if !made_before {
            names.grant(&mut self.modifiers, perk(science)?);
            for level in &strike_levels {
                level.grant(&mut self.modifiers);
            }
        }
        let message = action_message(&names.id);
        let text = ProductionImport::text(&rules.strings, at.button.button, at.name);
        let mut made = MadePower {
            action: Some(ImportedAction {
                keys: at.reload().keys(Some(names.when()), &message),
                made: MadeSection::Strike(PowerStrike::new(vec![run], strike_levels)),
            }),
            run_actions,
            id: names.id,
            message,
            text,
            sciences,
            unit: None,
        };
        if made_before {
            made.action = None;
            made.run_actions.clear();
        } else {
            self.gunships.insert(at.name.to_owned(), deployments);
        }
        Ok(made)
    }

    /// Converts the overcharge button `named` of the set of `producer` to a toggle of it, made
    /// once for each producer (09-zero-hour.md, An overcharge is a toggle of its plant): of its
    /// `OverchargeBehavior`'s drain and floor, and the modifier of its `EnergyBonus`; its action,
    /// unless it drops the button.
    pub(super) fn overcharge<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        producer: &NamedObject<'r>,
        named: NamedButton<'_>,
    ) -> Option<MadePower<'r>> {
        let (rules, button) = (cx.rules, named.button);
        let mut drop = |cause| {
            cx.stores.losses.drop(Dropped::of(named.name, cause));
            None
        };
        let Some(module) = producer.object.overcharge() else {
            return drop(ButtonDropCause::NoObject);
        };
        let share = |share: f32| {
            game_float::to_num(share)
                .ok()
                .filter(|&share| share >= Num::ZERO)
        };
        let (Some(drain), Some(floor)) = (share(module.drain), share(module.floor)) else {
            return drop(ButtonDropCause::BadNumber);
        };
        let Ok(id) = producer.name.id("overcharge") else {
            return drop(ButtonDropCause::LongName);
        };
        let bonus = producer.object.energy_bonus();
        let toggle = OverchargeToggle {
            drain,
            floor: (floor > Num::ZERO).then_some(floor),
            bonus: OverchargeToggle::bonus_name(bonus),
        };
        let modifier = OverchargeToggle::bonus_modifier(bonus, &rules.names.power);
        self.overcharges.insert(toggle.bonus.clone(), modifier);
        let message = action_message(&id);
        let text = ProductionImport::text(&rules.strings, button, named.name);
        let action = self.toggles.insert(id.clone()).then(|| ImportedAction {
            keys: toggle.keys(&rules.names.life, &message),
            made: MadeSection::Toggle,
        });
        Some(MadePower {
            id,
            message,
            text,
            action,
            run_actions: BTreeMap::new(),
            sciences: Vec::new(),
            unit: None,
        })
    }

    /// The modifiers its spies give their casters, by their names, taken once.
    pub(super) fn take_spies(&mut self) -> BTreeMap<DeclaredName, ImportedModifier> {
        mem::take(&mut self.spied)
    }

    /// The modifiers the areas of its powers apply, by their names, taken once.
    pub(super) fn take_landings(&mut self) -> BTreeMap<DeclaredName, ImportedModifier> {
        mem::take(&mut self.landings)
    }

    /// The modifiers its overcharges hold while on, by their names, taken once.
    pub(super) fn take_overcharges(&mut self) -> BTreeMap<DeclaredName, ImportedModifier> {
        mem::take(&mut self.overcharges)
    }

    /// The modifiers its powers' attacks hold, taken once: each slot's lock, of its tag, by
    /// `names`.
    pub(super) fn take_locks(
        &mut self,
        names: &RulesNames,
    ) -> impl Iterator<Item = (ModifierSource, DeclaredName, ImportedModifier)> {
        mem::take(&mut self.locks).into_iter().map(|slot| {
            let tag = names.weapon_lock(slot).clone();
            let modifier = ImportedModifier::tagged(&tag);
            (ModifierSource::WeaponLock, tag, modifier)
        })
    }
}
