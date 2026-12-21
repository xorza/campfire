use std::collections::{BTreeMap, BTreeSet, VecDeque};

use campfire_actions::{
    ActionKeys, ActionKind, ActionRange, CooldownHolder, ListHook, RangeField, Targeting,
    UnitCommand,
};
use campfire_airfields::AirfieldData;
use campfire_client_files::{ActionDoor, DoorDrive};
use campfire_codec::{TomlTable, TomlValue};
use campfire_combat::DeathActionData;
use campfire_common::DeclaredName;
use campfire_math::{Num, Rounding};
use campfire_production::{
    BuildData, BuildStart, ConstructData, DockDrive, RequiredUnit, RequiresData, ResearchData,
    ResearchHolder, SellData, TrainData,
};
use campfire_stats::StartActionData;
use campfire_values::{FilterData, Number, Ranked, Share, TextId};
use serde::Serialize;

use crate::zero_hour::error::{NameClash, NameError, ZeroHourError};
use crate::zero_hour::format::csf::string_table::StringTable;
use crate::zero_hour::format::ini::command_button_ini::{ButtonCommand, CommandButton};
use crate::zero_hour::format::ini::object_ini::ini_build::IniParking;
use crate::zero_hour::format::ini::object_ini::ini_power_module::PowerFields;
use crate::zero_hour::format::ini::object_ini::ini_supply::OverTime;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_module::UpgradeEffect;
use crate::zero_hour::format::ini::object_ini::object_kinds::ObjectKind;
use crate::zero_hour::format::ini::upgrade_ini::UpgradeKind;
use crate::zero_hour::loss::button_drop_cause::ButtonDropCause;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::panel_drop_cause::PanelDropCause;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::loss::supply_drop_cause::SupplyDropCause;
use crate::zero_hour::modifiers::mode_modifiers::{ModifierClash, ModifierSource};
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::uplink_frames::UplinkFrames;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::combat_import::converted_shot::{ConvertedShot, WeaponShot};
use crate::zero_hour::stages::combat_import::strike_detonations::StrikeDetonations;
use crate::zero_hour::stages::laid_field::LaidField;
use crate::zero_hour::stages::panel_import::PanelButtons;
use crate::zero_hour::stages::production_cx::ProductionCx;
use crate::zero_hour::stages::production_import::ability_cast::AbilityCast;
use crate::zero_hour::stages::production_import::ability_import::{AbilityAt, AbilityImport};
use crate::zero_hour::stages::production_import::button_plan::{ButtonPlan, Making};
use crate::zero_hour::stages::production_import::cash_bounty::CashBounty;
use crate::zero_hour::stages::production_import::disable_landing::DisableLanding;
use crate::zero_hour::stages::production_import::exit_points::ExitPoints;
use crate::zero_hour::stages::production_import::hole_rebuild::HoleRebuild;
use crate::zero_hour::stages::production_import::overcharge_toggle::OverchargeToggle;
use crate::zero_hour::stages::production_import::plan_cast::PlanCast;
use crate::zero_hour::stages::production_import::plan_import::PlanImport;
use crate::zero_hour::stages::production_import::power_cast::PowerCast;
use crate::zero_hour::stages::production_import::power_import::{MadePower, PowerImport};
use crate::zero_hour::stages::production_import::power_strike::{
    PowerStrike, StrafeShot, StrikeDrop, StrikeGas, StrikeMissile, StrikeParadrop,
};
use crate::zero_hour::stages::production_import::script_button::{
    ButtonGives, ButtonOrders, NamedOrder, ScriptButton,
};
use crate::zero_hour::stages::production_import::script_press::{
    PressTakes, PressedOrder, PressedOrders, PressedPower, ScriptPress,
};
use crate::zero_hour::stages::production_import::switch_cast::SwitchCast;
use crate::zero_hour::stages::production_import::switch_import::SwitchImport;
use crate::zero_hour::stages::production_import::zone_drop::{ZoneDrop, ZoneDropCause, ZoneEntry};
use crate::zero_hour::stages::supply_import::{
    self, DOCK_RANGE, DockPoints, Spawning, SupplyImport,
};
use crate::zero_hour::types::additions::{Additions, TypeAdditions};
use crate::zero_hour::types::import_names::NamedObject;
use crate::zero_hour::types::mode_texts::ModeTexts;
use crate::zero_hour::types::needed_upgrades::NeededUpgrades;
use crate::zero_hour::types::upgrade_tag;

/// Zero Hour's trains, builds and researches (09-zero-hour.md, Every command set's trains and
/// builds are imported; 04-capabilities/production.md, Research is an action kind of production):
/// each `UNIT_BUILD`, `DOZER_CONSTRUCT`, `PLAYER_UPGRADE` and `OBJECT_UPGRADE` button of the
/// command set of each unit type, and of each type a converted button makes, once for the whole
/// import; the names of their actions, as the string table gives their labels; and the supply of
/// each type it visits. It gives each producer its actions of the slot kind `command`, its
/// `production` and its `sell`, each airfield its `airfield`, and each marker its area, as
/// additions, and writes the buttons and the powers it drops to the losses.
#[derive(Debug, Default)]
pub(crate) struct ProductionImport {
    pub(crate) actions: BTreeMap<DeclaredName, ImportedAction>,
    pub(crate) texts: ModeTexts,
    /// The docks, supply centers, gatherers and free units of the types it visits.
    pub(crate) supply: SupplyImport,
    /// The places of each producer's buttons on its panel, and their faces.
    pub(crate) panel: PanelButtons,
    /// What it reads of the models: the helipad an airfield's trains leave from, each airfield's
    /// places and runways, which its jets take, and each dock's point.
    /// The `ParkingPlaceBehavior` of each producer of one it visits.
    parkings: BTreeMap<TypeName, IniParking>,
    /// The sciences its trains, builds and researches need, by their names in the game, whose perks
    /// give their modifiers (04-capabilities/progression.md, A perk's modifier is a player
    /// modifier).
    pub(crate) sciences: BTreeSet<String>,
    /// The powers it converts to casts and the overcharges to toggles.
    pub(crate) powers: PowerImport,
    /// The action of each power of a special power button, by its producer and the power's name
    /// in the game, which an unpause names.
    powered: BTreeMap<(TypeName, String), DeclaredName>,
    /// The door of each producer whose `MissileLauncherBuildingUpdate` a power it converts drives
    /// (12-client.md, A door may follow its action's cooldown).
    pub(crate) doors: BTreeMap<TypeName, ActionDoor>,
    /// The switches it converts to casts.
    switches: SwitchImport,
    /// The special abilities it converts to casts.
    abilities: AbilityImport,
    /// The battle plans it converts to casts, and their members.
    pub(crate) plans: PlanImport,
    /// The upgrades its buttons need, and the tags their producers hold for them.
    needed: NeededUpgrades,
    /// The actions each producer's upgraded command sets alone make, which its base does not
    /// make, as its own set is what it starts with (09-zero-hour.md, A base start).
    upgraded_actions: BTreeMap<TypeName, BTreeSet<DeclaredName>>,
    /// The types it visits of each command set, by its name, their own.
    of_sets: BTreeMap<String, Vec<TypeName>>,
}

/// A button of a command set, by its name in `CommandButton.ini`.
#[derive(Debug, Clone, Copy)]
struct NamedButton<'b> {
    name: &'b str,
    button: &'b CommandButton,
}

/// What a button of a producer's set made.
#[derive(Debug, Default)]
struct ButtonMade<'r> {
    /// The action the button added to its producer's commands; none when it added none, as for a
    /// button its set holds twice.
    action: Option<DeclaredName>,
    /// The object of the unit type its action makes, or of the area its power lands.
    unit: Option<NamedObject<'r>>,
}

/// A train, a build or a research as the mode's data writes it, `[actions.<id>]`: the
/// pipeline's keys it gives, and its kind's section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImportedAction {
    keys: ActionKeys,
    made: MadeSection,
}

/// The section of what a train, a build or a research makes, of its kind.
#[derive(Debug, Clone, PartialEq, Eq)]
enum MadeSection {
    Train(TrainData),
    Build(BuildData),
    Research(ResearchData),
    Cast(PowerCast),
    Strike(PowerStrike),
    Drop(StrikeDrop),
    Paradrop(StrikeParadrop),
    Missile(StrikeMissile),
    /// A drop that fires a weapon's own projectile at its point, whose end sets off the weapon,
    /// as an orbit's second fires `SpectreGunshipUpdate`'s howitzer (09-zero-hour.md, The Spectre
    /// Gunship is a run that orbits).
    Shell(StrikeMissile),
    Strafe(StrafeShot),
    Gas(StrikeGas),
    Zone(ZoneDrop),
    Toggle,
    Switch(SwitchCast),
    Ability(AbilityCast),
    Plan(PlanCast),
    /// A start action that applies the modifier it names at its carrier, as a battle plan's chain
    /// steps (09-zero-hour.md, A battle plan is a cast and a chain of modifiers).
    Applies(DeclaredName),
    /// A death action that spawns a unit of the type it names where its unit died, as Sneak
    /// Attack's start becomes its tunnel (04-capabilities/production.md, A start becomes its
    /// tunnel).
    Becomes(DeclaredName),
    /// A death action that lays a field where its unit died, as the cluster mines' bomb lays its
    /// mines (04-capabilities/actions.md, A minefield may ring a point).
    Field(LaidField),
    /// A strike's bomb's death that lands an area that disables, as a leaflet drop and an EMP
    /// disable (09-zero-hour.md, A leaflet's and a pulse's ends disable).
    Disable(DisableLanding),
    /// A start action that raises its carrier's player's bounty share, as a `CashBountyPower`
    /// does (04-capabilities/games.md, A bounty is its center's upgrade).
    Bounty(CashBounty),
}

impl ImportedAction {
    /// Its table under `[actions]`.
    pub(crate) fn table(&self) -> TomlTable {
        match &self.made {
            MadeSection::Train(train) => self.keys.table(train),
            MadeSection::Build(build) => self.keys.table(build),
            MadeSection::Research(research) => self.keys.table(research),
            MadeSection::Cast(cast) => cast.table(&self.keys),
            MadeSection::Strike(strike) => strike.table(&self.keys),
            MadeSection::Drop(drop) => drop.table(&self.keys),
            MadeSection::Paradrop(drop) => drop.table(&self.keys),
            MadeSection::Missile(drop) | MadeSection::Shell(drop) => drop.table(&self.keys),
            MadeSection::Strafe(shot) => shot.table(&self.keys),
            MadeSection::Gas(gas) => gas.table(&self.keys),
            MadeSection::Zone(zone) => zone.table(&self.keys),
            MadeSection::Toggle => OverchargeToggle::table(&self.keys),
            MadeSection::Switch(switch) => switch.table(&self.keys),
            MadeSection::Ability(ability) => ability.table(&self.keys),
            MadeSection::Plan(plan) => plan.table(&self.keys),
            MadeSection::Applies(modifier) => {
                #[derive(Debug, Serialize)]
                struct Applied<'a> {
                    modifier: Modifier<'a>,
                }
                #[derive(Debug, Serialize)]
                struct Modifier<'a> {
                    id: &'a DeclaredName,
                }
                let mut table = self.keys.table(&StartActionData {});
                let applied = Applied {
                    modifier: Modifier { id: modifier },
                };
                ListHook::OnResolve.insert(&mut table, TomlValue::of(&[applied]));
                table
            }
            MadeSection::Field(field) => field.death_table(&self.keys),
            MadeSection::Disable(landing) => landing.death_table(&self.keys),
            MadeSection::Bounty(bounty) => bounty.table(&self.keys),
            MadeSection::Becomes(unit_type) => {
                #[derive(Debug, Serialize)]
                struct Becomes<'a> {
                    spawn: Spawned<'a>,
                    to: &'static str,
                }
                #[derive(Debug, Serialize)]
                struct Spawned<'a> {
                    unit_type: &'a DeclaredName,
                }
                let mut table = self.keys.table(&DeathActionData::default());
                let becomes = Becomes {
                    spawn: Spawned { unit_type },
                    to: "source",
                };
                ListHook::OnResolve.insert(&mut table, TomlValue::of(&[becomes]));
                table
            }
        }
    }

    /// The start action that applies `modifier` at its carrier.
    fn applying(modifier: &DeclaredName) -> Self {
        Self {
            keys: ActionKeys::new(Targeting::Unit(vec![FilterData::all()])),
            made: MadeSection::Applies(modifier.clone()),
        }
    }

    /// The modifier it gives, when it is a research.
    pub(crate) const fn researched(&self) -> Option<&DeclaredName> {
        match &self.made {
            MadeSection::Research(research) => Some(&research.modifier),
            MadeSection::Train(_)
            | MadeSection::Build(_)
            | MadeSection::Cast(_)
            | MadeSection::Strike(_)
            | MadeSection::Drop(_)
            | MadeSection::Paradrop(_)
            | MadeSection::Missile(_)
            | MadeSection::Shell(_)
            | MadeSection::Strafe(_)
            | MadeSection::Gas(_)
            | MadeSection::Zone(_)
            | MadeSection::Toggle
            | MadeSection::Switch(_)
            | MadeSection::Ability(_)
            | MadeSection::Plan(_)
            | MadeSection::Applies(_)
            | MadeSection::Becomes(_)
            | MadeSection::Field(_)
            | MadeSection::Disable(_)
            | MadeSection::Bounty(_) => None,
        }
    }
}

impl ProductionImport {
    /// A sale's milliseconds, as `BuildAssistant::update` runs one at the game's 30 frames a
    /// second: 45 frames of scaffold, then its construction percent down from 99.9 by 100 over
    /// 90 frames until −50, 135 frames, 180 in all.
    const SELL_MS: u32 = 6_000;

    /// The trains, builds and supply of `cx`'s rules, from the unit types its names hold, each type
    /// a converted button makes or its variations hold, a building frees, or its object's
    /// prerequisites name, named there, and its own command set's buttons and supply converted in
    /// turn, of the points its additions give, and the buttons of `added`, those the maps' scripts
    /// add. An error for a type a button makes or requires whose name another object took.
    pub(crate) fn of<'r>(
        mut cx: ProductionCx<'r, '_>,
        added: &BTreeSet<ScriptButton>,
    ) -> Result<Self, ZeroHourError> {
        let rules = cx.rules;
        let mut import = Self::default();
        let mut queued: VecDeque<NamedObject<'r>> = cx.names.typed_objects().into();
        // A type is visited once, by its name, as several parents may field one variation.
        let mut seen: BTreeSet<TypeName> = queued.iter().map(|named| named.name.clone()).collect();
        let mut vehicles = Vec::new();
        let mut holes = Vec::new();
        while let Some(producer) = queued.pop_front() {
            let kinds = producer.object.kinds();
            if kinds.holds(ObjectKind::Vehicle) && !kinds.holds(ObjectKind::Drone) {
                vehicles.push(producer.name.clone());
            }
            if let Some(parking) = producer.object.build().parking {
                import.parkings.insert(producer.name.clone(), parking);
            }
            let set = producer.object.build().command_set.as_deref();
            let buttons = set.and_then(|set| rules.sets.buttons(set));
            let mut made: Vec<NamedObject<'r>> = Vec::new();
            for (place, button_name) in buttons.into_iter().flatten() {
                let ButtonMade { action, unit } = import
                    .button(&mut cx, &producer, button_name)
                    .map_err(NameError::from)?;
                made.extend(unit);
                if let Some(button) = rules.buttons.get(button_name) {
                    if button.command == ButtonCommand::Sell {
                        import.sell(&mut cx, &producer);
                    }
                    import.panel.place(
                        &mut cx.stores.losses,
                        &rules.strings,
                        &producer.name,
                        (place, button_name),
                        button,
                        action,
                    );
                }
            }
            if let Some(set) = set {
                let of_set = import.of_sets.entry(set.to_owned()).or_default();
                of_set.push(producer.name.clone());
                let added =
                    (added.iter()).filter(|added| Self::set_of(rules, &added.object) == Some(set));
                for button in added {
                    let unit = import.add_button(&mut cx, &producer, set, button);
                    made.extend(unit.map_err(NameError::from)?);
                }
            }
            made.extend(
                import
                    .upgraded_panels(&mut cx, &producer)
                    .map_err(NameError::from)?,
            );
            made.extend(import.supply_of(&mut cx, &producer));
            import.bounties(&mut cx, &producer)?;
            holes.extend(HoleRebuild::admit(&mut cx, &producer).map_err(NameError::from)?);
            made.extend(cx.names.take_fresh());
            for named in made {
                if seen.insert(named.name.clone()) {
                    queued.push_back(named);
                }
            }
        }
        // A hole's builder is known once every builder's command set is (09-zero-hour.md, A
        // hole's builder builds its building).
        for hole in &holes {
            hole.convert(&import.actions, rules, cx.stores);
        }
        import.abilities.unman_by_blasts(rules);
        let crew = import
            .abilities
            .crew(&rules.names, &vehicles, &mut cx.stores.additions);
        import.actions.extend(crew);
        import.airfields(&rules.names, &mut cx.stores.additions);
        for (name, modifier) in import.powers.take_overcharges() {
            (cx.stores.modifiers).insert(ModifierSource::Overcharge, name, modifier)?;
        }
        for (name, modifier) in import.powers.take_landings() {
            (cx.stores.modifiers).insert(ModifierSource::PowerArea, name, modifier)?;
        }
        for (name, modifier) in import.powers.take_spies() {
            (cx.stores.modifiers).insert(ModifierSource::Spy, name, modifier)?;
        }
        let planned = import
            .plans
            .chain(&rules.names, &rules.game_data.plan_bonuses)
            .map_err(|_| ZeroHourError::BattlePlan)?;
        import.actions.extend(planned.starts);
        for (name, modifier) in planned.modifiers {
            (cx.stores.modifiers).insert(ModifierSource::BattlePlan, name, modifier)?;
        }
        let switched = import.switches.take_modifiers(&rules.names);
        let hacked = import.abilities.take_modifiers(&rules.names);
        let attacks = import.powers.take_locks(&rules.names);
        let needed = import.needed.take_modifiers();
        for (from, name, modifier) in switched.chain(hacked).chain(attacks).chain(needed) {
            (cx.stores.modifiers).insert(from, name, modifier)?;
        }
        Ok(import)
    }

    /// Converts each `CashBountyPower` of `center`, as `CashBounty::convert` does: its action
    /// made, its modifier given the mode, its entry its type and its science needed, or what
    /// drops it, under its power's name; an error for a modifier another stage gave its name.
    fn bounties(
        &mut self,
        cx: &mut ProductionCx<'_, '_>,
        center: &NamedObject<'_>,
    ) -> Result<(), ModifierClash> {
        for module in center.object.power_modules() {
            let (PowerFields::CashBounty { share }, Some(power)) = (&module.class, &module.power)
            else {
                continue;
            };
            let converted = match CashBounty::convert(cx.rules, power, *share) {
                Ok(Some(converted)) => converted,
                Ok(None) => continue,
                Err(cause) => {
                    cx.stores.losses.drop(Dropped::of(power, cause));
                    continue;
                }
            };
            (cx.stores.modifiers).insert(
                ModifierSource::Bounty,
                converted.id.clone(),
                converted.modifier,
            )?;
            let entries = cx.stores.additions.type_mut(&center.name).upgrades_mut();
            entries.push(converted.entry);
            self.actions.insert(converted.id, converted.action);
            self.sciences.insert(converted.science);
        }
        Ok(())
    }

    /// Converts `over_time`, an `OCLUpdate` of `zone` by its index, as `ZoneDrop::convert` does:
    /// its actions made, its modifiers given the mode and its entries its type, or what drops it,
    /// and what it loses, under its object's name.
    fn zone<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        zone: &NamedObject<'r>,
        over_time: (usize, &OverTime),
    ) {
        let name = &zone.object.name;
        let converted = match ZoneDrop::convert(cx, zone, over_time) {
            Ok(converted) => converted,
            Err(ZoneDropCause::Module(cause)) => {
                return cx.stores.losses.drop(Dropped::of(name, cause));
            }
            Err(ZoneDropCause::Delivery(cause)) => {
                return cx.stores.losses.drop(Dropped::of(name, cause));
            }
        };
        self.actions.extend(converted.actions);
        for ZoneEntry { entry, modifier } in converted.entries {
            let modifiers = &mut cx.stores.modifiers;
            let given =
                modifiers.insert(ModifierSource::DropZone, entry.modifier.clone(), modifier);
            given.expect("a drop zone's modifier is named for its object alone");
            let additions = &mut cx.stores.additions;
            additions.type_mut(&zone.name).upgrades_mut().push(entry);
        }
        for cause in converted.losses {
            cx.stores.losses.drop(Dropped::of(name, cause));
        }
        for cause in converted.module_losses {
            cx.stores.losses.drop(Dropped::of(name, cause));
        }
        let disabled = SupplyDropCause::OverTimeDisabled;
        cx.stores.losses.drop(Dropped::of(name, disabled));
    }

    /// The command set of the template `object`.
    fn set_of<'r>(rules: &'r ZeroHourRules, object: &str) -> Option<&'r str> {
        let object = rules.objects.named(object)?;
        object.build().command_set.as_deref()
    }

    /// Converts `added`, a button a map's script adds to the panel of `producer`, of the set `set`,
    /// when the set holds it not: its action, which no player may order until the script runs, at
    /// its place where the set holds none there, else at the first the set holds none at
    /// (campaign.md, An added button waits barred); the object of the unit type it makes.
    fn add_button<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        producer: &NamedObject<'r>,
        set: &str,
        added: &ScriptButton,
    ) -> Result<Option<NamedObject<'r>>, NameClash> {
        let rules = cx.rules;
        let held: BTreeMap<u8, &str> = rules.sets.buttons(set).into_iter().flatten().collect();
        let (Some(place), Some(button)) = (added.place, rules.buttons.get(&added.button)) else {
            return Ok(None);
        };
        if held.values().any(|&name| name == added.button) {
            return Ok(None);
        }
        let ButtonMade { action, unit } = self.button(cx, producer, &added.button)?;
        let Some(action) = action else {
            return Ok(unit);
        };
        let additions = cx.stores.additions.type_mut(&producer.name);
        additions.barred.push(action.clone());
        // The place past the panel's last, which drops the button, of a panel with none free.
        let free = (1..=PanelButtons::PLACES).find(|place| !held.contains_key(place));
        let place = if held.contains_key(&place) {
            free.unwrap_or(PanelButtons::PLACES + 1)
        } else {
            place
        };
        self.panel.place(
            &mut cx.stores.losses,
            &rules.strings,
            &producer.name,
            (place, &added.button),
            button,
            Some(action),
        );
        Ok(unit)
    }

    /// What the button `named` of a map's script orders, of each type whose command set is its
    /// template's, as a script's change of a set changes every such type's panel
    /// (`GameLogic::setControlBarOverride`), and what the button at its place does, of one it adds.
    pub(crate) fn script_button(
        &self,
        rules: &ZeroHourRules,
        named: &ScriptButton,
    ) -> ButtonOrders {
        let Some(set) = Self::set_of(rules, &named.object) else {
            return ButtonOrders::default();
        };
        let mut buttons = rules.sets.buttons(set).into_iter().flatten();
        let replaced = (named.place)
            .and_then(|place| buttons.find(|&(at, _)| at == place))
            .filter(|&(_, held)| held != named.button);
        ButtonOrders {
            orders: self.orders(rules, set, &named.button),
            replaced: replaced.map_or_else(Vec::new, |(_, held)| self.orders(rules, set, held)),
        }
    }

    /// What the button `name` orders of each type of the command set `set`: the action it made, or
    /// its command, of those a player may be barred from.
    fn orders(&self, rules: &ZeroHourRules, set: &str, name: &str) -> Vec<NamedOrder> {
        let Some(button) = rules.buttons.get(name) else {
            return Vec::new();
        };
        let command = match button.command {
            ButtonCommand::Sell => Some(UnitCommand::Sell),
            ButtonCommand::AttackMove => Some(UnitCommand::AttackMove),
            ButtonCommand::Guard => Some(UnitCommand::Guard),
            _ => None,
        };
        // What an AI asks its set for: a unit to train (`BuildAssistant::isPossibleToMakeUnit`) and
        // an upgrade (`Object::canProduceUpgrade`).
        let bots = matches!(
            button.command,
            ButtonCommand::UnitBuild | ButtonCommand::PlayerUpgrade | ButtonCommand::ObjectUpgrade
        );
        (self.of_sets.get(set).into_iter().flatten())
            .filter_map(|producer| {
                let gives = match command {
                    Some(command) => ButtonGives::Command { command },
                    None => ButtonGives::Action {
                        action: self.panel.made_of(producer, name)?,
                    },
                };
                Some(NamedOrder {
                    unit_type: producer.declared().clone(),
                    gives,
                    bots,
                })
            })
            .collect()
    }

    /// What `press`, of a map's script, orders: a button, what it orders of each type of every set
    /// that holds it, as a unit presses a button its own set holds alone
    /// (`Object::doCommandButton`), and a power, the action each type's button made of it; none of
    /// a build, which is placed, and of a command that is no attack-move.
    pub(crate) fn script_press(&self, rules: &ZeroHourRules, press: &ScriptPress) -> PressedOrders {
        let orders = match press {
            ScriptPress::Button(name) => {
                let holds = |set: &&String| {
                    let mut buttons = rules.sets.buttons(set).into_iter().flatten();
                    buttons.any(|(_, held)| held == name)
                };
                (self.of_sets.keys().filter(holds))
                    .flat_map(|set| self.orders(rules, set, name))
                    .filter_map(|order| match order.gives {
                        ButtonGives::Command {
                            command: UnitCommand::AttackMove,
                        } => Some(PressedOrder {
                            unit_type: order.unit_type,
                            gives: order.gives,
                            takes: PressTakes::Point,
                            power: None,
                        }),
                        ButtonGives::Command { .. } => None,
                        ButtonGives::Action { action } => {
                            let mut powers = self.powered.iter();
                            let power = powers.any(|((producer, _), made)| {
                                *producer.declared() == order.unit_type && *made == action
                            });
                            self.pressed(order.unit_type, action, power)
                        }
                    })
                    .collect()
            }
            ScriptPress::Power(name) => (self.powered.iter())
                .filter(|((_, power), _)| power == name)
                .filter_map(|((producer, _), action)| {
                    self.pressed(producer.declared().clone(), action.clone(), true)
                })
                .collect(),
        };
        PressedOrders { orders }
    }

    /// The press of `action` by a unit of `unit_type`, a special power's as `power` says.
    fn pressed(
        &self,
        unit_type: DeclaredName,
        action: DeclaredName,
        power: bool,
    ) -> Option<PressedOrder> {
        let imported = self.actions.get(&action)?;
        if matches!(imported.made, MadeSection::Build(_)) {
            return None;
        }
        let keys = &imported.keys;
        let takes = match keys.targeting {
            Targeting::None => PressTakes::None,
            Targeting::Point => PressTakes::Point,
            Targeting::Unit(_) => PressTakes::Unit,
            Targeting::Direction => return None,
        };
        let global = Ranked::One(RangeField::Range(ActionRange::Global));
        let power = power.then(|| PressedPower {
            at_once: keys.range.as_ref() == Some(&global) && keys.windup_ms.is_none(),
            own: keys.cooldown_holder == CooldownHolder::Unit,
        });
        Some(PressedOrder {
            unit_type,
            gives: ButtonGives::Action { action },
            takes,
            power,
        })
    }

    /// Places the panel of each `CommandSetUpgrade` of `producer` that names its set, which the
    /// upgrade's tag swaps in for its own (12-client.md, An upgrade swaps a look's panel), its
    /// buttons its own set does not hold converted as its own set's are, once each, so it builds
    /// what it shows (09-zero-hour.md, An upgrade's set builds what it shows); the other set one
    /// also names is dropped. The unit types its buttons make, or an error for one whose name
    /// another object took.
    fn upgraded_panels<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        producer: &NamedObject<'r>,
    ) -> Result<Vec<NamedObject<'r>>, NameClash> {
        let rules = cx.rules;
        let own = producer.object.build().command_set.as_deref();
        let own: BTreeSet<&str> = (own.and_then(|set| rules.sets.buttons(set)).into_iter())
            .flatten()
            .map(|(_, name)| name)
            .collect();
        let mut converted = BTreeSet::new();
        let mut made = Vec::new();
        for module in producer.object.upgrades() {
            let UpgradeEffect::CommandSet {
                set: Some(set),
                alt,
            } = &module.effect
            else {
                continue;
            };
            let Ok(Some(tag)) = upgrade_tag::of(module) else {
                continue;
            };
            if let Some(alt) = alt {
                (cx.stores.losses).drop(Dropped::of(alt, PanelDropCause::OtherSet));
            }
            let mut places = Vec::new();
            for (place, name) in rules.sets.buttons(set).into_iter().flatten() {
                let action = if own.contains(name) || !converted.insert(name) {
                    self.panel.made_of(&producer.name, name)
                } else {
                    let ButtonMade { action, unit } = self.button(cx, producer, name)?;
                    made.extend(unit);
                    if let Some(action) = &action {
                        (self.upgraded_actions.entry(producer.name.clone()))
                            .or_default()
                            .insert(action.clone());
                    }
                    action
                };
                let Some(button) = rules.buttons.get(name) else {
                    continue;
                };
                let losses = &mut cx.stores.losses;
                let placed = (place, name);
                places.extend((self.panel).upgraded_place(
                    losses,
                    &rules.strings,
                    &producer.name,
                    placed,
                    button,
                    action,
                ));
            }
            (self.panel).upgrade(&mut cx.stores.losses, &producer.name, (tag, set), places);
        }
        Ok(made)
    }

    /// Gives `seller`, whose command set holds a sale, its `sell` section: its `RefundValue` of
    /// money, or else its cost times the game's `SellPercentage`, rounded down, as
    /// `BuildAssistant::update` pays it, over `SELL_MS` (04-capabilities/production.md, A building
    /// may be sold).
    fn sell(&self, cx: &mut ProductionCx<'_, '_>, seller: &NamedObject<'_>) {
        let rules = cx.rules;
        let build = seller.object.build();
        #[expect(
            clippy::cast_sign_loss,
            reason = "`REAL_TO_UNSIGNEDINT` truncates, and a share below 0 gives back nothing"
        )]
        let refund = if build.refund == 0 {
            (f32::from(build.cost) * rules.game_data.sell_share) as u32
        } else {
            u32::from(build.refund)
        };
        let money = (refund > 0).then(|| (rules.names.money.clone(), refund));
        let sale = SellData {
            refund: money.into_iter().collect(),
            time_ms: Self::SELL_MS,
        };
        cx.stores.additions.type_mut(&seller.name).sell = Some(sale);
    }

    /// Converts the supply of `producer`, a unit type of `names`, its buttons converted: its
    /// node, its drop-off, its gather and its hack, the last of its command slots, its deliveries
    /// over time, and the units it frees and keeps as its production's, a building that spawns and
    /// trains nothing taking the production of its `ProductionUpdate` (09-zero-hour.md, A spawner
    /// takes its production update); the names of the objects it frees and keeps.
    fn supply_of<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        named: &NamedObject<'r>,
    ) -> Vec<NamedObject<'r>> {
        let points = (cx.stores.additions.get(&named.name)).map(|added| DockPoints {
            at: added.dock.and_then(exit_points::frame),
            drive: added.dock_drive.and_then(|[start, end]| {
                Some(DockDrive {
                    start: exit_points::frame(start)?,
                    end: exit_points::frame(end)?,
                })
            }),
            waiting: added
                .waiting
                .iter()
                .map_while(|&point| exit_points::frame(point))
                .collect(),
        });
        supply_import::dock(cx, named, points.unwrap_or_default());
        let NamedObject {
            name,
            object: producer,
        } = named;
        for over_time in producer.supply().over_time.iter().enumerate() {
            self.zone(cx, named, over_time);
        }
        let gather = self.supply.gather(cx, producer);
        let hack = self.supply.hack(cx, producer);
        for command in [gather, hack].into_iter().flatten() {
            cx.stores.additions.type_mut(name).commands.push(command);
        }
        // A leader keeps its spawns with no production section, as they bud from each other
        // (04-capabilities/production.md, A later spawn buds from the nearest spawn).
        let spawning = if cx.names.imported(name).leads() {
            Spawning::Led
        } else {
            Spawning::ByExit
        };
        let supply = producer.supply();
        let kept = supply.kept().is_some() && spawning == Spawning::ByExit;
        let produces = |additions: &Additions| {
            let added = additions.get(name);
            added.is_some_and(|added| added.production.is_some())
        };
        if (kept || supply.one_shots().next().is_some())
            && !produces(&cx.stores.additions)
            && let Some(section) =
                ExitPoints::of(&cx.stores.additions, name).section(producer.build())
        {
            cx.stores.additions.type_mut(name).production = Some(section);
        }
        let exits = produces(&cx.stores.additions);
        let mut freed = if exits {
            let freed = supply_import::free(cx, producer);
            let section = cx.stores.additions.type_mut(name).production.as_mut();
            section.expect("a producer exits by its section").free = freed
                .iter()
                .map(|unit| unit.name.declared().clone())
                .collect();
            freed
        } else {
            supply_import::strand(cx, producer);
            Vec::new()
        };
        freed.extend(supply_import::keep(cx, named, spawning));
        freed
    }

    /// Converts the button `button_name` of the set of `producer`: its action, made once, and
    /// the producer's slot; what it made, nothing for a button it drops and for one that is no
    /// train, build, research or power. An error for a train or a build whose type's name, or a
    /// required type's, another object took.
    fn button<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        producer: &NamedObject<'r>,
        button_name: &str,
    ) -> Result<ButtonMade<'r>, NameClash> {
        let rules = cx.rules;
        let Some(button) = rules.buttons.get(button_name) else {
            (cx.stores.losses).drop(Dropped::of(button_name, ButtonDropCause::NoObject));
            return Ok(ButtonMade::default());
        };
        let named = NamedButton {
            name: button_name,
            button,
        };
        let making = match button.command {
            ButtonCommand::UnitBuild => Making::Train,
            ButtonCommand::DozerConstruct => Making::Build,
            ButtonCommand::PlayerUpgrade | ButtonCommand::ObjectUpgrade => {
                return Ok(ButtonMade {
                    action: self.research(cx, producer, named),
                    unit: None,
                });
            }
            ButtonCommand::SpecialPower => {
                let power = button.power.as_deref();
                let plan = producer.object.battle_plan();
                let planned = |power| plan.is_some_and(|plan| plan.power.as_deref() == Some(power));
                if power.is_some_and(planned) {
                    let made = (self.plans).plan(cx, &mut self.needed, producer, named);
                    return Ok(made.map_or_else(ButtonMade::default, |made| {
                        self.take(cx, producer, named, made)
                    }));
                }
                let ability = power.and_then(|power| {
                    let module = producer.object.special_ability(power)?;
                    Some(AbilityAt { power, module })
                });
                let made = match ability {
                    Some(at) => (self.abilities).ability(cx, &mut self.needed, producer, named, at),
                    None => self.powers.power(cx, &mut self.needed, producer, named),
                };
                return Ok(made.map_or_else(ButtonMade::default, |made| {
                    self.take(cx, producer, named, made)
                }));
            }
            ButtonCommand::SpecialPowerConstruct => {
                let made = self.powers.construct(cx, producer, named);
                return Ok(made.map_or_else(ButtonMade::default, |made| {
                    self.take(cx, producer, named, made)
                }));
            }
            ButtonCommand::ToggleOvercharge => {
                let made = self.powers.overcharge(cx, producer, named);
                return Ok(made.map_or_else(ButtonMade::default, |made| {
                    self.take(cx, producer, named, made)
                }));
            }
            ButtonCommand::FireWeapon => {
                let made = self
                    .abilities
                    .fire_weapon(cx, &mut self.needed, producer, named);
                return Ok(made.map_or_else(ButtonMade::default, |made| {
                    self.take(cx, producer, named, made)
                }));
            }
            ButtonCommand::HijackVehicle => {
                let made = self.abilities.hijack(cx, &mut self.needed, producer, named);
                return Ok(made.map_or_else(ButtonMade::default, |made| {
                    self.take(cx, producer, named, made)
                }));
            }
            ButtonCommand::ConvertToCarBomb => {
                let made = self
                    .abilities
                    .car_bomb(cx, &mut self.needed, producer, named);
                return Ok(made.map_or_else(ButtonMade::default, |made| {
                    self.take(cx, producer, named, made)
                }));
            }
            ButtonCommand::SabotageBuilding => {
                let made = self
                    .abilities
                    .sabotage(cx, &mut self.needed, producer, named);
                return Ok(made.map_or_else(ButtonMade::default, |made| {
                    self.take(cx, producer, named, made)
                }));
            }
            // The hack its unit's supply makes, of its `HackInternetAIUpdate`, whose button the
            // panel places (09-zero-hour.md, A hack is a channel with no end).
            ButtonCommand::HackInternet => {
                return Ok(ButtonMade {
                    action: self.supply.hack(cx, producer.object),
                    unit: None,
                });
            }
            ButtonCommand::SwitchWeapon => {
                let made = self.switches.switch(cx, &mut self.needed, producer, named);
                return Ok(made.map_or_else(ButtonMade::default, |made| {
                    self.take(cx, producer, named, made)
                }));
            }
            // The panel's commands make nothing; the panel places them, and drops a purchase.
            ButtonCommand::Sell
            | ButtonCommand::Stop
            | ButtonCommand::AttackMove
            | ButtonCommand::SetRallyPoint
            | ButtonCommand::ExitContainer
            | ButtonCommand::Evacuate
            | ButtonCommand::Guard
            | ButtonCommand::GuardFlyingUnitsOnly
            | ButtonCommand::PurchaseScience
            | ButtonCommand::SpecialPowerFromShortcut
            | ButtonCommand::Other => return Ok(ButtonMade::default()),
        };
        let points = ExitPoints::of(&cx.stores.additions, &producer.name);
        // A button in several sets is reported once for each cause it drops by.
        match ButtonPlan::of(rules, producer, (making, button), points) {
            Ok(plan) => self.make(cx, producer, button, plan),
            Err(cause) => {
                cx.stores.losses.drop(Dropped::of(button_name, cause));
                Ok(ButtonMade::default())
            }
        }
    }

    /// Makes what `plan` planned of `button`, of the set of `producer`: its unit type and those it
    /// requires, its action, made once, with its text, the sciences it needs, and the producer's
    /// slot and section. An error for a type whose name another object took.
    fn make<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        producer: &NamedObject<'r>,
        button: &CommandButton,
        plan: ButtonPlan<'r>,
    ) -> Result<ButtonMade<'r>, NameClash> {
        let rules = cx.rules;
        let ButtonPlan {
            making,
            id,
            made,
            requires,
            sciences,
            modifiers,
            section,
            windup_ms,
        } = plan;
        let mut units = Vec::with_capacity(requires.len());
        for line in requires {
            let mut any = Vec::with_capacity(line.len());
            for required in line {
                any.push(cx.names.admit(required)?.name.declared().clone());
            }
            units.push(RequiredUnit::any_of(any).expect("a prerequisite line names an object"));
        }
        let object = made.object();
        let typed = cx.names.admit(made)?;
        let message = action_message(&id);
        if !self.texts.holds(&message) {
            let text = Self::text(&rules.strings, button, &object.name);
            self.texts.insert(message.clone(), text.into());
        }
        self.sciences
            .extend(sciences.into_iter().map(str::to_owned));
        let requires = (!units.is_empty() || !modifiers.is_empty())
            .then_some(RequiresData { units, modifiers });
        let made_section = match making {
            Making::Train => MadeSection::Train(TrainData {
                unit_type: typed.name.declared().clone(),
                requires,
                // A jet is made at a place of its airfield (04-capabilities/production.md, A jet
                // holds a place).
                at_place: typed.imported.sortie().is_some(),
            }),
            Making::Build => MadeSection::Build(BuildData {
                start_life: typed.imported.life().map(Self::one_life),
                unit_type: typed.name.declared().clone(),
                requires,
                construct: ConstructData::Builder,
                start: BuildStart::Order,
                cancel_refund: None,
                placement: None,
                life_ms: None,
            }),
        };
        let money = rules.names.money.clone();
        let cost = object.build().cost;
        let cost = (cost > 0).then(|| (money, Self::number(i64::from(cost))));
        self.actions.entry(id.clone()).or_insert_with(|| {
            let targeting = match making {
                Making::Train => Targeting::None,
                Making::Build => Targeting::Point,
            };
            let keys = ActionKeys {
                name: Some(message.clone()),
                cost: cost.into_iter().collect(),
                windup_ms: Some(Self::number(windup_ms)),
                range: (making == Making::Build)
                    .then(|| Ranked::One(RangeField::Range(ActionRange::meters(DOCK_RANGE)))),
                ..ActionKeys::new(targeting)
            };
            ImportedAction {
                keys,
                made: made_section,
            }
        });
        let unit = NamedObject {
            name: typed.name.clone(),
            object: typed.object,
        };
        let added = cx.stores.additions.type_mut(&producer.name);
        if let Some(section) = section {
            added.production = Some(section);
        }
        Ok(ButtonMade {
            action: Self::command(added, id),
            unit: Some(unit),
        })
    }

    /// What the power `power` of `producer`, converted to `action`, drives of its look: a
    /// `MissileLauncherBuildingUpdate`'s door of the power, or a `ParticleUplinkCannonUpdate`'s
    /// antenna, its deploy, which rises over its `RaiseAntennaTime` up to its `ReadyDelayTime`
    /// before the power is ready, stands deployed through its beam's firing and shrink from the
    /// fire, and packs over its beam's travel, as `setLogicalStatus` sets `UNPACKING`, `DEPLOYED`
    /// and `PACKING` (12-client.md, A door may follow its action's cooldown); none for a
    /// producer of neither, or an antenna of times past what a door holds.
    fn door(producer: &NamedObject<'_>, power: &str, action: &DeclaredName) -> Option<ActionDoor> {
        let of_power = |of: Option<&str>| of == Some(power);
        if let Some(door) =
            (producer.object.launcher_door()).filter(|door| of_power(door.power.as_deref()))
        {
            return Some(ActionDoor {
                action: action.clone(),
                drives: DoorDrive::FirstDoor,
                lead_ms: 0,
                opening_ms: door.opening_ms,
                open_ms: door.open_ms,
                closing_ms: door.closing_ms,
            });
        }
        let cannon =
            (producer.object.uplink_cannon()).filter(|cannon| of_power(cannon.power.as_deref()))?;
        let frames = UplinkFrames::of(cannon).ok()?;
        let ms = |frames: u64| u32::try_from(UplinkFrames::ms(frames)).ok();
        Some(ActionDoor {
            action: action.clone(),
            drives: DoorDrive::Deploy,
            lead_ms: ms(frames.ready_delay)?,
            opening_ms: ms(frames.raise)?,
            open_ms: ms(frames.beam())?,
            closing_ms: ms(frames.travel)?,
        })
    }

    /// Takes what a power's or an overcharge's button `named` `made` of the set of `producer`:
    /// its text, its action, made once, the sciences it needs, and the producer's slot; of a
    /// button of a power, its action as the power's, which an unpause names, and the door it
    /// opens; what it made. Of a power `producer` starts paused, its cast needs the tag every
    /// upgrade that unpauses it gives, as a paused countdown never readies
    /// (`SpecialPowerModule::pauseCountdown`; 04-capabilities/actions.md, A recharge may name its
    /// actions); nothing, the button dropped, for a tag past the most a name holds.
    fn take<'r>(
        &mut self,
        cx: &mut ProductionCx<'r, '_>,
        producer: &NamedObject<'r>,
        named: NamedButton<'_>,
        made: MadePower<'r>,
    ) -> ButtonMade<'r> {
        let MadePower {
            id,
            message,
            text,
            mut action,
            run_actions,
            sciences,
            unit,
        } = made;
        if let Some(power) = named.button.power.as_deref() {
            if let Some(action) = &mut action
                && producer.object.starts_paused(power)
            {
                let Ok(when) = NeededUpgrades::unpaused_when(action.keys.when.take(), &id) else {
                    cx.stores
                        .losses
                        .drop(Dropped::of(named.name, PowerDropCause::LongName));
                    return ButtonMade::default();
                };
                action.keys.when = Some(when);
            }
            let at = (producer.name.clone(), power.to_owned());
            self.powered.insert(at, id.clone());
            if let Some(door) = Self::door(producer, power, &id) {
                self.doors.insert(producer.name.clone(), door);
            }
        }
        if !self.texts.holds(&message) {
            self.texts.insert(message, text.into());
        }
        if let Some(action) = action {
            self.actions.insert(id.clone(), action);
        }
        self.actions.extend(run_actions);
        self.sciences.extend(sciences);
        ButtonMade {
            action: Self::command(cx.stores.additions.type_mut(&producer.name), id),
            unit,
        }
    }

    /// Whether `action` of `producer`'s command slots comes of its upgraded command sets alone.
    pub(crate) fn upgraded_only(&self, producer: &DeclaredName, action: &DeclaredName) -> bool {
        (self.upgraded_actions.get(producer)).is_some_and(|actions| actions.contains(action))
    }

    /// The action of each power whose list fires a game's weapon, by the weapon's name, and the
    /// projectile type it fires (09-zero-hour.md, The Nuclear Missile is a cast of its missile).
    pub(crate) fn fired_shots(&self) -> impl Iterator<Item = (&str, ConvertedShot<'_>)> {
        self.actions
            .iter()
            .filter_map(|(action, imported)| match &imported.made {
                MadeSection::Cast(PowerCast::Missile {
                    weapon, missile, ..
                }) => Some((
                    weapon.as_str(),
                    ConvertedShot {
                        action,
                        shot: WeaponShot::Projectile(missile),
                    },
                )),
                _ => None,
            })
    }

    /// The game's weapons its strikes' drops set off where they end, each once
    /// (04-capabilities/combat.md, A detonation may go off at a point).
    pub(crate) fn detonations(&self) -> StrikeDetonations<'_> {
        let mut detonations = StrikeDetonations::default();
        for action in self.actions.values() {
            match &action.made {
                MadeSection::Missile(drop) => detonations.payloads.insert(drop.payload.as_str()),
                MadeSection::Strafe(shot) => detonations.payloads.insert(shot.payload.as_str()),
                MadeSection::Shell(drop) => detonations.shells.insert(drop.payload.as_str()),
                _ => continue,
            };
        }
        detonations
    }

    /// The action of the power `power` of the producer `producer` made, as the game names the
    /// power; none for a power no button of the producer made.
    pub(crate) fn power_action(&self, producer: &TypeName, power: &str) -> Option<&DeclaredName> {
        self.powered.get(&(producer.clone(), power.to_owned()))
    }

    /// Each power of each producer, as the game names it, and the action a button of the
    /// producer made of it, of each action it made, in order.
    pub(crate) fn power_actions(&self) -> impl Iterator<Item = (&str, &DeclaredName)> {
        (self.powered.iter())
            .filter(|(_, action)| self.actions.contains_key(*action))
            .map(|((_, power), action)| (power.as_str(), action))
    }

    /// Converts the research button `named` of the set of `producer`: its action,
    /// made once, of the modifier its upgrade's name gives, for its producer's player or for its
    /// producer as the upgrade's type says, at its cost and after its time, and the producer's
    /// slot, unless it drops the button, which then leaves nothing (04-capabilities/production.md,
    /// Research is an action kind of production); the action, when the producer did not hold it.
    fn research(
        &mut self,
        cx: &mut ProductionCx<'_, '_>,
        producer: &NamedObject<'_>,
        named: NamedButton<'_>,
    ) -> Option<DeclaredName> {
        let (rules, button_name, button) = (cx.rules, named.name, named.button);
        let mut drop = |cause| {
            cx.stores.losses.drop(Dropped::of(button_name, cause));
            None
        };
        let named = button.upgrade.as_deref();
        let upgrade = named.and_then(|name| Some((name, rules.upgrades.get(name)?)));
        let Some((name, upgrade)) = upgrade else {
            return drop(ButtonDropCause::NoObject);
        };
        let modifiers = button.sciences.iter();
        let modifiers = modifiers.map(|science| ImportName::latin(science).declared());
        let Ok(modifiers) = modifiers.collect::<Result<Vec<_>, NameError>>() else {
            return drop(ButtonDropCause::LongName);
        };
        let points = ExitPoints::of(&cx.stores.additions, &producer.name);
        let Some(section) = points.section(producer.object.build()) else {
            return drop(ButtonDropCause::NoQueue);
        };
        let Ok(windup_ms) = game_time::of_build_seconds(upgrade.time) else {
            return drop(ButtonDropCause::BadTime);
        };
        let upgrade_name = ImportName::latin(name);
        let (Ok(id), Ok(modifier)) = (
            upgrade_name.id(ActionKind::Research.name()),
            upgrade_name.declared(),
        ) else {
            return drop(ButtonDropCause::LongName);
        };
        self.sciences.extend(button.sciences.iter().cloned());
        let message = action_message(&id);
        if !self.texts.holds(&message) {
            let text = Self::text(&rules.strings, button, name);
            self.texts.insert(message.clone(), text.into());
        }
        let money = rules.names.money.clone();
        let cost = (upgrade.cost > 0).then(|| (money, Self::number(i64::from(upgrade.cost))));
        let windup_ms = i64::try_from(windup_ms).expect("a windup of an `Int` of frames fits");
        let holder = match upgrade.kind {
            UpgradeKind::Player => ResearchHolder::Player,
            UpgradeKind::Object => ResearchHolder::Producer,
        };
        self.actions
            .entry(id.clone())
            .or_insert_with(|| ImportedAction {
                keys: ActionKeys {
                    name: Some(message.clone()),
                    cost: cost.into_iter().collect(),
                    windup_ms: Some(Self::number(windup_ms)),
                    ..ActionKeys::new(Targeting::None)
                },
                made: MadeSection::Research(ResearchData {
                    modifier,
                    holder,
                    requires: (!modifiers.is_empty()).then(|| RequiresData {
                        units: Vec::new(),
                        modifiers,
                    }),
                }),
            });
        let added = cx.stores.additions.type_mut(&producer.name);
        added.production = Some(section);
        Self::command(added, id)
    }

    /// Gives `added`, a producer's, the action `id` of its slot kind `command`, once; the action,
    /// when the producer did not hold it.
    fn command(added: &mut TypeAdditions, id: DeclaredName) -> Option<DeclaredName> {
        if added.commands.contains(&id) {
            return None;
        }
        added.commands.push(id.clone());
        Some(id)
    }

    /// Gives each producer of `additions` whose production makes units at places its `airfield`
    /// (09-zero-hour.md, The import flies a winged locomotor), of its bones, which docks the
    /// hurt aircraft of `names` as it heals.
    fn airfields(&self, names: &RulesNames, additions: &mut Additions) {
        for (name, added) in additions.iter_mut() {
            let parks = added.production.as_ref();
            if parks.is_none_or(|data| data.places.is_empty()) {
                continue;
            }
            let Some(bones) = &added.airfield_bones else {
                continue;
            };
            let parking = self.parkings.get(name).copied().unwrap_or_default();
            // An airfield that heals docks every allied aircraft above the ground, as
            // `canGetRepairedAt` takes one at an `FS_AIRFIELD` (04-capabilities/airfields.md, A
            // hurt aircraft lands at its airfield to heal).
            added.airfield = exit_points::airfield(bones, parking).map(|data| AirfieldData {
                docks: data.heal.map(|_| names.allied_aircraft_aloft.clone()),
                ..data
            });
        }
    }

    /// The share of a life of `most` that is 1 life, as the original's site starts at 1 hit point
    /// (`DozerAIUpdate::construct`): rounded up to the billionths a share holds, so the life it
    /// gives is at least 1 and past it by less than `most / 10⁹`; all of a life of at most 1.
    fn one_life(most: Num) -> Share {
        const BILLION: i128 = 1_000_000_000;
        let bits = i128::from(most.to_bits());
        let one = 1_i128 << Num::FRAC_BITS;
        let billionths = Rounding::Ceiling.divide(BILLION * one, bits).min(BILLION);
        let billionths = u32::try_from(billionths).expect("a share's billionths fit u32");
        Share::billionths(billionths).expect("a share of at most a billion billionths")
    }

    /// `value` at every rank.
    fn number(value: i64) -> Ranked<Number> {
        Ranked::One(Number::from(value))
    }

    /// The name of the action of `button`, which makes or researches `made`: the text of its
    /// label, its hotkey's marker dropped, `&&` an `&`; `made`'s name when the table lacks the
    /// label.
    fn text(strings: &StringTable, button: &CommandButton, made: &str) -> String {
        let Some(text) = button.label.as_deref().and_then(|label| strings.get(label)) else {
            return made.to_owned();
        };
        let mut out = String::with_capacity(text.len());
        let mut chars = text.chars().peekable();
        while let Some(char) = chars.next() {
            match char {
                '&' if chars.peek() == Some(&'&') => {
                    chars.next();
                    out.push('&');
                }
                '&' => {}
                _ => out.push(char),
            }
        }
        out
    }
}

mod ability_cast;
mod ability_import;
mod bomb_end;
mod button_plan;
mod cash_bounty;
mod disable_landing;
pub(crate) mod exit_points;
pub(crate) mod faction_base;
mod gunship_run;
mod hole_rebuild;
mod overcharge_toggle;
mod plan_cast;
pub(crate) mod plan_import;
mod plan_names;
pub(crate) mod power_cast;
mod power_import;
mod power_landing;
mod power_level;
mod power_spawn;
mod power_steal;
mod power_strike;
pub(crate) mod script_button;
pub(crate) mod script_press;
mod strike_list;
mod switch_cast;
mod switch_import;
mod zone_drop;

/// The id of the message that names the action `id`, as the engine's action names look one up:
/// `action-` and the id, its `_` as `-`.
fn action_message(id: &DeclaredName) -> TextId {
    let message = format!("action-{}", id.as_str().replace('_', "-"));
    TextId::new(&message).expect("an action's id spells a message id")
}

#[cfg(test)]
pub(crate) mod samples {
    use campfire_actions::{ActionKeys, ActionKind, Targeting};
    use campfire_common::DeclaredName;
    use campfire_production::{ResearchData, ResearchHolder};

    use crate::zero_hour::rules::import_name::ImportName;
    use crate::zero_hour::rules::type_name::TypeName;
    use crate::zero_hour::stages::production_import::{
        ImportedAction, MadeSection, ProductionImport,
    };

    impl ProductionImport {
        /// Production that made the research of the player upgrade `upgrade` alone, as its button
        /// names the action and the modifier.
        pub(crate) fn researching(upgrade: &str) -> Self {
            let name = ImportName::latin(upgrade);
            let action = ImportedAction {
                keys: ActionKeys::new(Targeting::None),
                made: MadeSection::Research(ResearchData {
                    modifier: name.declared().unwrap(),
                    holder: ResearchHolder::Player,
                    requires: None,
                }),
            };
            let mut made = Self::default();
            (made.actions).insert(name.id(ActionKind::Research.name()).unwrap(), action);
            made
        }

        /// Production that made the action `action` of the power `power` of `producer` alone.
        pub(crate) fn powered(producer: TypeName, power: &str, action: DeclaredName) -> Self {
            let mut made = Self::default();
            made.powered.insert((producer, power.to_owned()), action);
            made
        }

        /// It with the action `action` that `producer`'s button `button` made.
        pub(crate) fn with_button(mut self, producer: &str, button: &str, action: &str) -> Self {
            (self.panel).made_sample(TypeName::named(producer), button, action);
            self
        }

        /// It with the action `action` made of the power `power` of `producer`, a toggle, as a
        /// reader of the powers' actions alone sees it.
        pub(crate) fn with_power(mut self, producer: &str, power: &str, action: &str) -> Self {
            let action = DeclaredName::new(action).unwrap();
            let made = ImportedAction {
                keys: ActionKeys::new(Targeting::None),
                made: MadeSection::Toggle,
            };
            self.actions.insert(action.clone(), made);
            (self.powered).insert((TypeName::named(producer), power.to_owned()), action);
            self
        }
    }
}

#[cfg(test)]
mod tests;
