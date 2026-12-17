use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// What an object gives supply, as its modules read it: the boxes of its
/// `SupplyWarehouseDockUpdate`, its `SupplyCenterDockUpdate`, which takes a gatherer's boxes, the
/// numbers of its gatherer's AI module, its `SpawnBehavior`s, and its
/// `OCLUpdate`s, which create objects over time, as America's supply drop zone sends a cargo plane
/// of crates; its `AutoDepositUpdate`, which pays its player over time; and its
/// `HackInternetAIUpdate`, whose hack pays its player while it stands.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct IniSupply {
    pub(crate) dock: Option<SupplyDock>,
    pub(crate) center: Option<SupplyCenter>,
    pub(crate) gatherer: Option<SupplyGatherer>,
    pub(crate) spawns: Vec<IniSpawn>,
    pub(crate) over_time: Vec<OverTime>,
    pub(crate) deposit: Option<AutoDeposit>,
    pub(crate) hacker: Option<InternetHack>,
    pub(crate) crippling: Option<SelfHeal>,
}

/// A `SupplyWarehouseCripplingBehavior`, as `SupplyWarehouseCripplingBehaviorModuleData` reads
/// it: its `SelfHealAmount` every `SelfHealDelay` milliseconds, from `SelfHealSupression`
/// milliseconds after its last damage, each 0 by default.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct SelfHeal {
    pub(crate) amount: f32,
    pub(crate) delay_ms: f32,
    pub(crate) suppression_ms: f32,
}

/// A `HackInternetAIUpdate`, as `HackInternetAIUpdateModuleData` reads it: its `UnpackTime`,
/// `PackTime`, `CashUpdateDelay` and `CashUpdateDelayFast` in milliseconds, its
/// `PackUnpackVariationFactor`, its `RegularCashAmount`, `VeteranCashAmount`, `EliteCashAmount`
/// and `HeroicCashAmount`, by veterancy from regular, and its `XpPerCashUpdate`, each 0 by
/// default.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct InternetHack {
    pub(crate) unpack_ms: i32,
    pub(crate) pack_ms: i32,
    pub(crate) cash_delay_ms: i32,
    pub(crate) cash_delay_fast_ms: i32,
    pub(crate) variation: f32,
    pub(crate) cash: [i32; 4],
    pub(crate) xp_per_cash: i32,
}

/// An `AutoDepositUpdate`: its `DepositTiming` in milliseconds, its `DepositAmount`, its
/// `InitialCaptureBonus`, and whether it pays money, its `ActualMoney`, yes by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AutoDeposit {
    pub(crate) timing_ms: i32,
    pub(crate) amount: i32,
    pub(crate) capture: i32,
    pub(crate) actual_money: bool,
}

/// An `OCLUpdate`, as `OCLUpdateModuleData` reads it: its list, `OCL`, the lists of each faction,
/// `FactionOCL`, in order, its `MinDelay` and `MaxDelay` in milliseconds, 0 by default, whether
/// it makes its list at the play area's edge nearest it, `CreateAtEdge`, and whether it waits for
/// a player to take it and makes its player's faction's list, `FactionTriggered`, neither by
/// default.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct OverTime {
    pub(crate) list: Option<String>,
    pub(crate) faction_lists: Vec<FactionList>,
    pub(crate) delay_ms: [f32; 2],
    pub(crate) at_edge: bool,
    pub(crate) faction_triggered: bool,
}

/// A `FactionOCL` of an `OCLUpdate`: the `Side` of the players whose list it is, of its case, as
/// `OCLUpdate::update` compares it, and its list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FactionList {
    pub(crate) side: String,
    pub(crate) list: String,
}

/// A `SupplyWarehouseDockUpdate`: its `StartingBoxes`, whether its object goes as its last box
/// goes, its `DeleteWhenEmpty`, its `NumberApproachPositions`, 0 by default, −1 for a dock
/// of no waiting places, which any number approach, and whether its gatherer drives through it,
/// its `AllowsPassthrough`, yes by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SupplyDock {
    pub(crate) boxes: i32,
    pub(crate) delete_when_empty: bool,
    pub(crate) approaches: i32,
    pub(crate) passes: bool,
}

/// A `SupplyCenterDockUpdate`: whether its gatherer drives through it, its `AllowsPassthrough`,
/// yes by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SupplyCenter {
    pub(crate) passes: bool,
}

/// A gatherer's AI module, `SupplyTruckAIUpdate`, `WorkerAIUpdate` or `ChinookAIUpdate`, by its
/// class: its `MaxBoxes`, its `SupplyCenterActionDelay` and `SupplyWarehouseActionDelay` in
/// milliseconds, its `SupplyWarehouseScanDistance`, and its `UpgradedSupplyBoost`, 0 by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SupplyGatherer {
    pub(crate) class: GathererClass,
    pub(crate) max_boxes: i32,
    pub(crate) center_delay_ms: i32,
    pub(crate) warehouse_delay_ms: i32,
    pub(crate) scan_distance: f32,
    pub(crate) boost: i32,
}

/// The class of a gatherer's AI module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GathererClass {
    SupplyTruck,
    Worker,
    Chinook,
}

/// A gatherer's boost: the upgrade its class names, and its `UpgradedSupplyBoost`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SupplyBoost {
    pub(crate) upgrade: &'static str,
    pub(crate) amount: i32,
}

impl SupplyGatherer {
    /// Its boost: of a class that names an upgrade, and of an `UpgradedSupplyBoost` other than
    /// 0, which joins each delivery while its player holds the upgrade.
    pub(crate) fn boost(self) -> Option<SupplyBoost> {
        let upgrade = self.class.boost_upgrade()?;
        (self.boost != 0).then_some(SupplyBoost {
            upgrade,
            amount: self.boost,
        })
    }
}

impl GathererClass {
    /// The upgrade whose player its `UpgradedSupplyBoost` joins each delivery of, as its
    /// `getUpgradedSupplyBoost` names it in the code; none for a supply truck, whose boost is
    /// none.
    pub(crate) const fn boost_upgrade(self) -> Option<&'static str> {
        match self {
            Self::SupplyTruck => None,
            Self::Worker => Some("Upgrade_GLAWorkerShoes"),
            Self::Chinook => Some("Upgrade_AmericaSupplyLines"),
        }
    }
}

/// A `SpawnBehavior`: its `SpawnNumber`, whether it spawns once, its `OneShot`, its
/// `SpawnReplaceDelay` in milliseconds, its `SpawnTemplateName`s, in order, whether its spawner's
/// health is its spawns', its `AggregateHealth`, and whether they act on their own, its
/// `SlavesHaveFreeWill`, each false by default, as `SpawnBehaviorModuleData` sets them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct IniSpawn {
    pub(crate) number: i32,
    pub(crate) one_shot: bool,
    pub(crate) replace_ms: i32,
    pub(crate) templates: Vec<String>,
    pub(crate) aggregate_health: bool,
    pub(crate) free_will: bool,
}

impl IniSpawn {
    /// Whether its spawner leads its spawns, as a mob's nexus does: it lives by them, and they
    /// take its orders (09-zero-hour.md, The import converts a mob).
    pub(crate) const fn leads(&self) -> bool {
        self.aggregate_health && !self.free_will
    }
}

/// A behavior module whose fields supply reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SupplyModule {
    Dock,
    Center,
    Gatherer(GathererClass),
    Spawn,
    Deposit,
    Hacker,
    OverTime,
    Crippling,
}

impl IniSupply {
    /// Starts the behavior module `module`, as the game starts it.
    pub(crate) fn open(&mut self, module: SupplyModule) {
        match module {
            SupplyModule::Dock => {
                self.dock = Some(SupplyDock {
                    boxes: 1,
                    delete_when_empty: false,
                    approaches: 0,
                    passes: true,
                });
            }
            SupplyModule::Center => self.center = Some(SupplyCenter { passes: true }),
            SupplyModule::Gatherer(class) => {
                self.gatherer = Some(SupplyGatherer {
                    class,
                    max_boxes: 0,
                    center_delay_ms: 0,
                    warehouse_delay_ms: 0,
                    scan_distance: 100.0,
                    boost: 0,
                });
            }
            SupplyModule::Spawn => self.spawns.push(IniSpawn::default()),
            SupplyModule::Deposit => {
                self.deposit = Some(AutoDeposit {
                    timing_ms: 0,
                    amount: 0,
                    capture: 0,
                    actual_money: true,
                });
            }
            SupplyModule::Hacker => self.hacker = Some(InternetHack::default()),
            SupplyModule::OverTime => self.over_time.push(OverTime::default()),
            SupplyModule::Crippling => self.crippling = Some(SelfHeal::default()),
        }
    }

    /// A field of the open module `module`.
    pub(crate) fn module_field(
        &mut self,
        module: SupplyModule,
        word: &str,
        at: &IniLine<'_>,
    ) -> Result<(), IniError> {
        match module {
            SupplyModule::Dock => {
                let dock = self.dock.as_mut().expect("a dock's module is open");
                match word {
                    "startingboxes" => dock.boxes = at.int()?,
                    "deletewhenempty" => dock.delete_when_empty = at.yes()?,
                    "numberapproachpositions" => dock.approaches = at.int()?,
                    "allowspassthrough" => dock.passes = at.yes()?,
                    _ => {}
                }
            }
            SupplyModule::Center => {
                let center = self.center.as_mut().expect("a center's module is open");
                if word == "allowspassthrough" {
                    center.passes = at.yes()?;
                }
            }
            SupplyModule::Gatherer(_) => {
                let gatherer = self.gatherer.as_mut().expect("a gatherer's module is open");
                match word {
                    "maxboxes" => gatherer.max_boxes = at.int()?,
                    "supplycenteractiondelay" => gatherer.center_delay_ms = at.int()?,
                    "supplywarehouseactiondelay" => gatherer.warehouse_delay_ms = at.int()?,
                    "supplywarehousescandistance" => gatherer.scan_distance = at.real()?,
                    "upgradedsupplyboost" => gatherer.boost = at.int()?,
                    _ => {}
                }
            }
            SupplyModule::Deposit => {
                let deposit = self.deposit.as_mut().expect("a deposit's module is open");
                match word {
                    "deposittiming" => deposit.timing_ms = at.int()?,
                    "depositamount" => deposit.amount = at.int()?,
                    "initialcapturebonus" => deposit.capture = at.int()?,
                    "actualmoney" => deposit.actual_money = at.yes()?,
                    _ => {}
                }
            }
            SupplyModule::Hacker => {
                let hacker = self.hacker.as_mut().expect("a hacker's module is open");
                match word {
                    "unpacktime" => hacker.unpack_ms = at.int()?,
                    "packtime" => hacker.pack_ms = at.int()?,
                    "cashupdatedelay" => hacker.cash_delay_ms = at.int()?,
                    "cashupdatedelayfast" => hacker.cash_delay_fast_ms = at.int()?,
                    "packunpackvariationfactor" => hacker.variation = at.real()?,
                    "regularcashamount" => hacker.cash[0] = at.int()?,
                    "veterancashamount" => hacker.cash[1] = at.int()?,
                    "elitecashamount" => hacker.cash[2] = at.int()?,
                    "heroiccashamount" => hacker.cash[3] = at.int()?,
                    "xppercashupdate" => hacker.xp_per_cash = at.int()?,
                    _ => {}
                }
            }
            SupplyModule::Crippling => {
                let heal = self
                    .crippling
                    .as_mut()
                    .expect("a crippling's module is open");
                match word {
                    "selfhealamount" => heal.amount = at.real()?,
                    "selfhealdelay" => heal.delay_ms = at.real()?,
                    "selfhealsupression" => heal.suppression_ms = at.real()?,
                    _ => {}
                }
            }
            SupplyModule::OverTime => {
                let over_time = self.over_time.last_mut();
                let over_time = over_time.expect("an `OCLUpdate`'s module is open");
                match word {
                    "ocl" => over_time.list = Some(at.value()?.to_owned()),
                    "factionocl" => {
                        let [side, list] = at.names_by(["Faction", "OCL"])?;
                        over_time.faction_lists.push(FactionList {
                            side: side.to_owned(),
                            list: list.to_owned(),
                        });
                    }
                    "mindelay" => over_time.delay_ms[0] = at.real()?,
                    "maxdelay" => over_time.delay_ms[1] = at.real()?,
                    "createatedge" => over_time.at_edge = at.yes()?,
                    "factiontriggered" => over_time.faction_triggered = at.yes()?,
                    _ => {}
                }
            }
            SupplyModule::Spawn => {
                let spawn = self.spawns.last_mut().expect("a spawn's module is open");
                match word {
                    "spawnnumber" => spawn.number = at.int()?,
                    "oneshot" => spawn.one_shot = at.yes()?,
                    "spawnreplacedelay" => spawn.replace_ms = at.int()?,
                    "aggregatehealth" => spawn.aggregate_health = at.yes()?,
                    "slaveshavefreewill" => spawn.free_will = at.yes()?,
                    // `parseAsciiStringVectorAppend` adds each name of each line.
                    "spawntemplatename" => {
                        at.value()?;
                        let names = at.tokens[1..].iter().map(|&name| name.to_owned());
                        spawn.templates.extend(names);
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// The spawns its object keeps: its first `SpawnBehavior` of no `OneShot` that names a
    /// template (09-zero-hour.md, A kept `SpawnBehavior` converts to spawns).
    pub(crate) fn kept(&self) -> Option<&IniSpawn> {
        self.spawns
            .iter()
            .find(|spawn| !spawn.one_shot && !spawn.templates.is_empty())
    }

    /// The objects its one-shot spawns make as its object is made, in order: each spawn's
    /// `SpawnNumber`, its templates taken in turn from the first, as `SpawnBehavior::createSpawn`
    /// steps through them.
    pub(crate) fn one_shots(&self) -> impl Iterator<Item = &str> {
        self.spawns
            .iter()
            .filter(|spawn| spawn.one_shot && !spawn.templates.is_empty())
            .flat_map(|spawn| {
                let count = usize::try_from(spawn.number).unwrap_or(0);
                spawn
                    .templates
                    .iter()
                    .cycle()
                    .take(count)
                    .map(String::as_str)
            })
    }
}
