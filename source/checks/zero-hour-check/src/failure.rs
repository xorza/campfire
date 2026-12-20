use std::any::Any;

use campfire_bots::{BotScriptError, OrderScriptError, ThinkError};
use campfire_capabilities::ProbeRefusal;
use campfire_common::{DeclaredName, ErrorReport};
use campfire_harness::ProbeWriteError;
use campfire_math::{Num, Vec3};
use campfire_mode::PickError;
use campfire_orders::OrdersDirective;
use derive_more::Display;

use crate::decal_ground::DecalGround;
use crate::pins::{
    AircraftTicks, AllianceEnd, AvengerSteps, BikeSteps, BotBase, BotMatchEnd, BountySteps,
    BridgeCounts, CaptureSteps, CombatSteps, ConstructSteps, ContainedCounts, CrateCounts,
    CrushSteps, DefenseTicks, DemolitionsSteps, DeploySteps, DisableSteps, DockSteps, DrivenCounts,
    DroneSteps, DropZoneSteps, EffectCounts, EndCounts, EntrySteps, FactorySteps, FenceSteps,
    FightSteps, Fingerprints, FireWallSteps, FoughtCounts, FrenzySteps, GarrisonSteps,
    GunshipSteps, HealCounts, HelicopterSteps, HijackSteps, HoleSteps, JetTicks, LightningSteps,
    LineSteps, LookCounts, MapCounts, MapScriptCounts, MinesSteps, MissileTicks, MissionSteps,
    OrdersSteps, PanelCounts, PathSteps, PilotSteps, PlanSteps, PowerSteps, ProducedCounts,
    ProductionSteps, RangerLook, RepairSteps, RoadCounts, SaleSteps, SalvageSteps, ScienceSteps,
    ScramblerSteps, SetsSteps, ShellCounts, ShieldSteps, SidesSteps, SkirmishAiBases,
    SkirmishAiCounts, SoundCounts, SpawnSteps, SpySteps, StealSteps, StealthCounts, StealthSteps,
    SuperweaponSteps, SuppliedCounts, SupplySteps, TerrainDrawn, ToxinSteps, TransportSteps,
    TunnelGuardSteps, TunnelSteps, UpgradeSteps, UpgradedCounts, WallSteps, WorkerSteps,
};
use crate::play::Play;
use crate::play_work::PlayWork;

/// What the import holds other than the original gives it: what Tournament Desert holds, or a
/// map that does not load in the imported mode.
#[derive(Debug, Display)]
pub(crate) enum CheckFailure {
    /// The import's fingerprints differ from the pinned.
    #[display("it gave {_0}")]
    Fingerprints(Box<Differs<Fingerprints>>),
    /// Tournament Desert's heights, units, client objects, markers or walls differ from the
    /// pinned.
    #[display("its map holds {_0}")]
    Map(Box<Differs<MapCounts>>),
    /// Its terrain file holds other than its expected quads, overlays, decals, copies and wraps.
    #[display("its terrain holds {_0}")]
    Terrain(Box<Differs<TerrainDrawn>>),
    /// Its road pieces drawn by kind, or its segments dropped by cause, differ from the pinned.
    #[display("its roads draw {_0}")]
    Roads(Box<Differs<RoadCounts>>),
    /// Decal vertices of its terrain stand off the ground plus the float.
    #[display("{} of its decal vertices stand off the ground, by up to {}", _0.off, _0.most)]
    OffGround(DecalGround),
    /// The maps' bridges, their decks, their towers or the drawn bridges dropped by cause differ
    /// from the pinned.
    #[display("its maps' bridges hold {_0}")]
    Bridges(Box<Differs<BridgeCounts>>),
    /// Road segments of its maps are of no type.
    #[display("{_0} road segments of its maps are of no type")]
    UntypedRoads(usize),
    /// Cells it draws have a tile with no texture.
    #[display("{_0} of its drawn cells have a tile with no texture")]
    Untextured(usize),
    /// The import's varied looks, its empty looks, its states, its sets of untested conditions, its
    /// maps of night and snow, and its animations converted and dropped by cause differ from the
    /// pinned.
    #[display("it has {_0}")]
    Looks(Box<Differs<LookCounts>>),
    /// The animations the Ranger's look plays differ from the pinned.
    #[display("its Ranger plays {_0}")]
    Ranger(Box<Differs<RangerLook>>),
    /// The import's trains, builds and dropped buttons by cause differ from the pinned.
    #[display("it converted {_0}")]
    Produced(Box<Differs<ProducedCounts>>),
    /// The import's researches, upgrade entries and dropped modules by cause differ from the
    /// pinned.
    #[display("it upgraded {_0}")]
    Upgraded(Box<Differs<UpgradedCounts>>),
    /// The import's nodes, drop-offs, gathers, hacks and dropped supply by cause differ from the
    /// pinned.
    #[display("it supplied {_0}")]
    Supplied(Box<Differs<SuppliedCounts>>),
    /// The import's transports, garrisons, riders and dropped contain modules by cause differ
    /// from the pinned.
    #[display("it contained {_0}")]
    Contained(Box<Differs<ContainedCounts>>),
    /// The import's pickups, types of death actions and dropped crates by cause differ from the
    /// pinned.
    #[display("it made crates {_0}")]
    Crates(Box<Differs<CrateCounts>>),
    /// The import's stealths, camouflages, detectors, their ranges and its dropped stealths by
    /// cause differ from the golden file's.
    #[display("it made stealths {_0}")]
    Stealth(Box<Differs<StealthCounts>>),
    /// The import's regenerating, healing and rider-healing types and dropped heals by cause
    /// differ from the pinned.
    #[display("it healed {_0}")]
    Heals(Box<Differs<HealCounts>>),
    /// The import's panel: its icons, keys, places, commands and drops by cause.
    #[display("it converted the panel as {_0}")]
    Panel(Box<Differs<PanelCounts>>),
    /// The import's end's screens: its layouts, windows, labels, rows, icons and drops by cause.
    #[display("it converted the end's screens as {_0}")]
    End(Box<Differs<EndCounts>>),
    /// The import's shell: its layouts, windows, labels, drop-downs and buttons.
    #[display("it converted the shell as {_0}")]
    Shell(Box<Differs<ShellCounts>>),
    /// The import's sounds: its events, what names them, its files, its music and its drops by
    /// cause.
    #[display("it converted the sounds as {_0}")]
    Sounds(Box<Differs<SoundCounts>>),
    /// The import's skirmish AI: its factions, build lists, scripts, groups and teams, and its
    /// drops by cause.
    #[display("it converted the skirmish AI as {_0}")]
    SkirmishAi(Box<Differs<SkirmishAiCounts>>),
    /// The import's maps' scripts: the maps of a file of them, their scripts, those of a group,
    /// their groups and calls, and the parts dropped by cause.
    #[display("it converted the maps' scripts as {_0}")]
    MapScripts(Box<Differs<MapScriptCounts>>),
    /// The import's particle systems, effect lists, their textures and the effects dropped by
    /// cause differ from the pinned.
    #[display("it converted effects as {_0}")]
    Effects(Box<Differs<EffectCounts>>),
    /// The imported mode has no unit type a play reads.
    #[display("the imported mode has no unit type {_0}")]
    NoType(&'static str),
    /// The imported mode declares no stat a play reads.
    #[display("the imported mode declares no stat {_0}")]
    NoStat(&'static str),
    /// The imported mode has no perk the science play learns, or the play's player did not
    /// learn it.
    #[display("the science play's player holds no perk {_0}")]
    NoPerk(&'static str),
    /// The science play's queue, points or ticks differ from the pinned.
    #[display("it played sciences as {_0}")]
    Science(Box<Differs<ScienceSteps>>),
    /// The imported mode lacks a modifier a play looks for.
    #[display("the mode has no modifier {_0}")]
    NoModifier(&'static str),
    /// A unit type of the imported mode lacks an action a play orders.
    #[display("the unit type {unit} has no action {action}")]
    NoAction {
        unit: &'static str,
        action: &'static str,
    },
    /// The imported mode has no player resource `money` for the production play to pay with.
    #[display("the imported mode has no money")]
    NoMoney,
    /// Tournament Desert's player 1 lacks a unit the production play orders.
    #[display("player 1 lacks a unit the production play orders")]
    ProductionStart,
    /// A step of the production play does not end within its limit.
    #[display("the production step {_0:?} does not end")]
    ProductionStep(OrdersDirective),
    /// The production play's ticks or money differ from the expected.
    #[display("it played production as {_0}")]
    Production(Box<Differs<ProductionSteps>>),
    /// The upgrade step's ticks, money, life, tags, weapons or object upgrade differ from the
    /// expected.
    #[display("it upgraded as {_0}")]
    Upgrades(Box<Differs<UpgradeSteps>>),
    /// The power plant's sale does not end within its limit.
    #[display("the power plant's sale does not end")]
    NoSale,
    /// The sale's ticks or refund differ from the expected.
    #[display("it sold the power plant as {_0}")]
    Sale(Box<Differs<SaleSteps>>),
    /// The factory's chain's ticks or money differ from the expected.
    #[display("it built the factory's chain as {_0}")]
    Factory(Box<Differs<FactorySteps>>),
    /// The mode takes no pick the play's host gives of its options.
    #[display("the mode takes no pick of {_0}")]
    Options(PickError),
    /// A bot's orders file is no order script.
    #[display("a bot's orders: {_0}")]
    BotOrders(OrderScriptError),
    /// A bot's orders name what the mode lacks.
    #[display("a bot's orders: {_0}")]
    BotNames(BotScriptError),
    /// The bot's base differs from the pinned.
    #[display("the bot built {_0}")]
    Bot(Box<Differs<BotBase>>),
    /// The bot lacks the command center or the dozer the fight reads.
    #[display("the bot lacks its command center or its dozer")]
    FightStart,
    /// The fight does not end the match within its limit.
    #[display("the fight does not end the match")]
    NoEnd,
    /// The supply play's ticks or money differ from the expected.
    #[display("it played supply as {_0}")]
    Supply(Box<Differs<SupplySteps>>),
    /// The Gattling Cannon's defense play's ticks differ from the pinned.
    #[display("it defended as {_0}")]
    Defense(Box<Differs<DefenseTicks>>),
    /// The Patriot battery's defense play's ticks differ from the pinned.
    #[display("its Patriot battery defended as {_0}")]
    Patriot(Box<Differs<DefenseTicks>>),
    /// The power play's steps differ from the pinned.
    #[display("it played power as {_0}")]
    Power(Box<Differs<PowerSteps>>),
    /// The Stinger site's defense play's ticks differ from the pinned.
    #[display("its Stinger site defended as {_0}")]
    Stinger(Box<Differs<DefenseTicks>>),
    /// The cannon's first hits came apart otherwise than the original's.
    #[display("the cannon's hits came apart as {_0}")]
    SpinUp(Box<Differs<[u64; 7]>>),
    /// A defense did not kill the bot's dozer within the limit.
    #[display("a defense did not kill the dozer within the limit")]
    Undefended,
    /// The missile play's ticks differ from the pinned.
    #[display("it fired missiles as {_0}")]
    Missile(Box<Differs<MissileTicks>>),
    /// The shield play's missiles shot down differ from the pinned.
    #[display("it shot missiles down as {_0}")]
    Shield(Box<Differs<ShieldSteps>>),
    /// The bot's dozer took damage before a steered missile flew.
    #[display("the dozer took damage before a steered missile flew")]
    Unsteered,
    /// The Tank Hunter did not kill the bot's dozer within the limit.
    #[display("the Tank Hunter did not kill the dozer within the limit")]
    NoMissileKill,
    /// The supply center freed no truck as it completed.
    #[display("the supply center freed no truck")]
    NoTruck,
    /// A play's player lacks a unit of this type at its start.
    #[display("player {} has no {unit} at its start", player_slot + 1)]
    NoStartUnit {
        player_slot: u32,
        unit: &'static str,
    },
    /// The mode's type of this name has no flight.
    #[display("the mode's {_0} does not fly")]
    NoFlight(&'static str),
    /// The Comanche did not climb to its height within the limit.
    #[display("the Comanche did not climb to its height within the limit")]
    NoClimb,
    /// The jet play's sortie did not reach this step within the limit.
    #[display("the Raptor's sortie did not reach {_0} within the limit")]
    NoJetStep(&'static str),
    /// The jet play's ticks or the target's life differ from the pinned.
    #[display("it flew a sortie as {_0}")]
    Jet(Box<Differs<JetTicks>>),
    /// An aircraft of the aircraft play died before this step.
    #[display("an aircraft died before {_0}")]
    AircraftDown(&'static str),
    /// The aircraft play's ticks, speeds or lives differ from the pinned.
    #[display("it played the aircraft as {_0}")]
    Aircraft(Box<Differs<AircraftTicks>>),
    /// The Chinook brought no load home within the limit.
    #[display("the Chinook brought no load home within the limit")]
    NoLoad,
    /// The Comanche was not shot down within the limit.
    #[display("the Comanche was not shot down within the limit")]
    NoShotDown,
    /// The helicopter play's ticks or load differ from the expected.
    #[display("it played helicopters as {_0}")]
    Helicopters(Box<Differs<HelicopterSteps>>),
    /// A play panicked, with its panic's message, as it read a unit gone from its match or an
    /// assert of the engine fired.
    #[display("it panicked: {_0}")]
    Panicked(String),
    /// A play did not reach this step within the limit.
    #[display("a play did not reach {_0} within the limit")]
    NoStep(&'static str),
    /// The combat play's ticks, weapons, returns or drive differ from the expected.
    #[display("it played combat as {_0}")]
    Combat(Box<Differs<CombatSteps>>),
    /// The orders play's ticks, scatter, path, aim, formation or guard differ from the expected.
    #[display("it played the orders as {_0}")]
    Orders(Box<Differs<OrdersSteps>>),
    /// The transport play's ticks, shot, fall or flight differ from the expected.
    #[display("it played transports as {_0}")]
    Transport(Box<Differs<TransportSteps>>),
    /// The entry play's ticks, riders or places differ from the expected.
    #[display("it played the entries as {_0}")]
    Entry(Box<Differs<EntrySteps>>),
    /// The repair play's ticks, repair, dock or ride differ from the expected.
    #[display("it played the repairs as {_0}")]
    Repair(Box<Differs<RepairSteps>>),
    /// The map holds no free building whose riders leave it before it dies.
    #[display("the map holds no free building whose riders leave it before it dies")]
    NoGarrison,
    /// The garrison play's ticks, side, fire or leave differ from the expected.
    #[display("it played the garrison as {_0}")]
    Garrison(Box<Differs<GarrisonSteps>>),
    /// The sets play's periods, lock or shots differ from the expected.
    #[display("it played the sets as {_0}")]
    Sets(Box<Differs<SetsSteps>>),
    /// The salvage play's crates or shots differ from the expected.
    #[display("it played the salvage as {_0}")]
    Salvage(Box<Differs<SalvageSteps>>),
    /// The line play's walk or strike differ from the expected.
    #[display("it played the line as {_0}")]
    LinePlay(Box<Differs<LineSteps>>),
    /// The line play found no place near the middle of the map whose line the ground blocks.
    #[display("the map has no ridge for the line play")]
    NoRidge,
    /// The crush play's crushes differ from the expected.
    #[display("it played the crush as {_0}")]
    CrushPlay(Box<Differs<CrushSteps>>),
    /// The fence play's fall or crossing differ from the expected.
    #[display("it played the fence as {_0}")]
    FencePlay(Box<Differs<FenceSteps>>),
    /// The dock play's docks hold otherwise than the expected.
    #[display("it played the docks as {_0}")]
    DockPlay(Box<Differs<DockSteps>>),
    /// The lightning play's volumes, flashes or fade differ from the expected.
    #[display("it played the lightning as {_0}")]
    LightningPlay(Box<Differs<LightningSteps>>),
    /// The wall play's wall or its arch differ from the expected.
    #[display("it played the wall as {_0}")]
    WallPlay(Box<Differs<WallSteps>>),
    /// The toxin play's poisons, field or kills differ from the expected.
    #[display("it played the toxin as {_0}")]
    ToxinPlay(Box<Differs<ToxinSteps>>),
    /// The fire wall play's ticks differ from the expected.
    #[display("it laid the fire wall as {_0}")]
    FireWallPlay(Box<Differs<FireWallSteps>>),
    /// The capture play's refusal or capture differ from the expected.
    #[display("it played the capture as {_0}")]
    CapturePlay(Box<Differs<CaptureSteps>>),
    /// The pathfinder play's flattened ground or drives past the gap differ from the expected.
    #[display("it played the pathfinder as {_0}")]
    PathPlay(Box<Differs<PathSteps>>),
    /// The pathfinder play found no point on its line whose ground rises under the war factory.
    #[display("the map has no slope for the pathfinder play")]
    NoSlope,
    /// The hole play's hole, rebuild or cost differ from the expected.
    #[display("it played the hole as {_0}")]
    HolePlay(Box<Differs<HoleSteps>>),
    /// The Avenger play's lasers differ from the expected.
    #[display("it played the Avenger as {_0}")]
    AvengerPlay(Box<Differs<AvengerSteps>>),
    /// The tunnel play's network or exit differ from the expected.
    #[display("it played the tunnels as {_0}")]
    TunnelPlay(Box<Differs<TunnelSteps>>),
    /// The worker play's shoes, sets or fake differ from the expected.
    #[display("it played the worker as {_0}")]
    WorkerPlay(Box<Differs<WorkerSteps>>),
    /// The combat cycle play's shot, seat or fall differ from the expected.
    #[display("it played the combat cycles as {_0}")]
    BikePlay(Box<Differs<BikeSteps>>),
    /// The steal play's money differs from the expected.
    #[display("it played the steal as {_0}")]
    StealPlay(Box<Differs<StealSteps>>),
    /// The bounty play's money differs from the expected.
    #[display("it played the bounty as {_0}")]
    BountyPlay(Box<Differs<BountySteps>>),
    /// The spy play's sight differs from the expected.
    #[display("it played the spy as {_0}")]
    SpyPlay(Box<Differs<SpySteps>>),
    /// The demolitions play's blasts, charge or disguise differ from the expected.
    #[display("it played the demolitions as {_0}")]
    DemolitionsPlay(Box<Differs<DemolitionsSteps>>),
    /// The mines play's field or its mine differ from the expected.
    #[display("it played the mines as {_0}")]
    MinesPlay(Box<Differs<MinesSteps>>),
    /// The Frenzy play's damage, its spared dozer or its time differ from the expected.
    #[display("it played Frenzy as {_0}")]
    FrenzyPlay(Box<Differs<FrenzySteps>>),
    /// The GPS Scrambler play's hiding, its spared center or its time differ from the expected.
    #[display("it played the GPS Scrambler as {_0}")]
    ScramblerPlay(Box<Differs<ScramblerSteps>>),
    /// A unit power's play's units differ from the expected.
    #[display("it played the unit power as {_0}")]
    SpawnPlay(Box<Differs<SpawnSteps>>),
    /// A disabling power's play's spared unit or its time differ from the expected.
    #[display("it played the disabling power as {_0}")]
    DisablePlay(Box<Differs<DisableSteps>>),
    /// The Spectre Gunship play's gunships, its aim or its kills differ from the expected.
    #[display("it played the Spectre Gunship as {_0}")]
    GunshipPlay(Box<Differs<GunshipSteps>>),
    /// The Sneak Attack play's start or tunnel differ from the expected.
    #[display("it played Sneak Attack as {_0}")]
    ConstructPlay(Box<Differs<ConstructSteps>>),
    /// A superweapon play's timers or strike differ from the expected.
    #[display("it played the superweapon as {_0}")]
    SuperweaponPlay(Box<Differs<SuperweaponSteps>>),
    /// The hijack play's hijack differs from the expected.
    #[display("it played the hijack as {_0}")]
    HijackPlay(Box<Differs<HijackSteps>>),
    /// The pilot play's levels differ from the expected.
    #[display("it played the pilot as {_0}")]
    PilotPlay(Box<Differs<PilotSteps>>),
    /// The deploy play's unpack, shot or pack differ from the expected.
    #[display("it played the deploy as {_0}")]
    DeployPlay(Box<Differs<DeploySteps>>),
    /// The drop zone play's build, planes, crates or interval differ from the expected.
    #[display("it played the drop zone as {_0}")]
    DropZonePlay(Box<Differs<DropZoneSteps>>),
    /// The drone play's launches, follow, weld, fire or fall differ from the expected.
    #[display("it played the drone as {_0}")]
    DronePlay(Box<Differs<DroneSteps>>),
    /// The battle plan play's plans or paralysis differ from the expected.
    #[display("it played the battle plans as {_0}")]
    PlanPlay(Box<Differs<PlanSteps>>),
    /// The stealth play's hiding, detection or strikes differ from the expected.
    #[display("it played the stealth as {_0}")]
    StealthPlay(Box<Differs<StealthSteps>>),
    /// The free truck delivered fewer loads than the supply play pins within its limit.
    #[display("the free truck delivered {_0} loads within the limit")]
    NoDelivery(usize),
    /// The fight's ticks, money or end differ from the expected.
    #[display("it fought as {_0}")]
    Fight(Box<Differs<FightSteps>>),
    /// The import's weapons, armors, damage kinds and bodies differ from the pinned.
    #[display("it converted {_0}")]
    Fought(Box<Differs<FoughtCounts>>),
    /// The import's movers differ from the pinned.
    #[display("it converted movers as {_0}")]
    Driven(Box<Differs<DrivenCounts>>),
    /// Tournament Desert lacks a start of player 1 or 2.
    #[display("it has no start of player 1 or of player 2")]
    NoStarts,
    /// Player 1 starts with other than one command center and one dozer.
    #[display(
        "player 1 starts with {buildings} command centers and {dozers} dozers, not one of each"
    )]
    StartUnits { buildings: usize, dozers: usize },
    /// Player 1's command center stands elsewhere than its start, at this place.
    #[display("player 1's command center stands at ({}, {}), not at its start", _0.x, _0.z)]
    BuildingPlace(Vec3),
    /// Player 1's dozer stands in its command center's box, at this place.
    #[display("player 1's dozer stands in its command center's box, at ({}, {})", _0.x, _0.z)]
    DozerInBuilding(Vec3),
    /// The dozer stood in a wall in this tick, at this place.
    #[display("the dozer stood in a wall in tick {tick}, at ({}, {})", position.x, position.z)]
    DozerInWall { tick: u64, position: Vec3 },
    /// The dozer's walk did not end within the check's limit of ticks.
    #[display("the dozer's walk did not end")]
    NeverArrived,
    /// The dozer's walk ended this far short of the other start.
    #[display("the dozer's walk ended {_0} m short of the other start")]
    DriveShort(Num),
    /// The dozer took other ticks to the other start than the pinned.
    #[display("the dozer took ticks to the other start: {_0}")]
    DriveTicks(Box<Differs<u64>>),
    /// The imported mode lacks a faction's base, its params, or an army in it.
    #[display("the imported mode has no base of {_0}")]
    NoBase(&'static str),
    /// The imported mode has no unit type of this name, which its base names.
    #[display("the imported mode has no unit type {_0}, which a base names")]
    BaseType(DeclaredName),
    /// A player slot of the base play holds none of a base building whole.
    #[display("player {} holds no {unit}", player_slot + 1)]
    BaseBuilding {
        player_slot: u32,
        unit: DeclaredName,
    },
    /// A player slot of the base play holds fewer of a base unit than its base's count.
    #[display("player {} holds {held} of {unit}", player_slot + 1)]
    BaseUnit {
        player_slot: u32,
        unit: DeclaredName,
        held: usize,
    },
    /// Bodies of the base play's player slots overlap a wall, or a body, this many times.
    #[display("the bases' bodies overlap {_0} times")]
    BaseOverlaps(usize),
    /// The imported mode names no bot of the name.
    #[display("the mode names no bot {_0}")]
    NoBot(&'static str),
    /// A think of a bot of the mode failed.
    #[display("a bot's think: {}", ErrorReport::of(_0))]
    BotThink(ThinkError),
    /// The base play's match stood otherwise than the pinned at its end or its limit.
    #[display("the bases' bots ended as {_0}")]
    Base(Box<Differs<BotMatchEnd>>),
    /// The attack play's match stood otherwise than the pinned at its end or its limit.
    #[display("the attacker and the builder ended as {_0}")]
    Attack(Box<Differs<BotMatchEnd>>),
    /// The alliance play's match stood otherwise than the pinned at its end or its limit.
    #[display("the allies ended as {_0}")]
    Alliance(Box<Differs<AllianceEnd>>),
    /// The skirmish AI play's bots stood otherwise than the pinned after its time.
    #[display("the skirmish AI's bots stood as {_0}")]
    SkirmishAiBases(Box<Differs<SkirmishAiBases>>),
    /// The sides play's sides started otherwise than the pinned.
    #[display("the sides started as {_0}")]
    Sides(Box<Differs<SidesSteps>>),
    /// A mission play went otherwise than the pinned.
    #[display("the {play} play's mission went as {steps}")]
    Mission {
        play: Play,
        steps: Box<Differs<MissionSteps>>,
    },
    /// The golden file pins no steps of a mission play.
    #[display("the golden file pins no steps of the {play} play's mission")]
    MissionUnpinned { play: Play },
    /// The tunnel guard play's guard played otherwise than the pinned.
    #[display("the tunnel guard played as {_0}")]
    TunnelGuard(Box<Differs<TunnelGuardSteps>>),
    /// A play's probe that its match refuses.
    #[display("{_0}")]
    Probe(ProbeRefusal),
    /// A play's probe whose file does not write, with why.
    #[display("{}", ErrorReport::of(_0))]
    ProbeWrite(ProbeWriteError),
    /// A failure a play found as it played, as its own display gave it: its type may hold a
    /// script's values, which stay on the play's thread.
    #[display("the {play} play: {report}")]
    Played { play: Play, report: String },
    /// A run that blesses failed before it measured every value the file pins, so it writes none.
    #[display("the run measured not every value it pins, so it writes no golden file")]
    Unmeasured,
    /// A play's match did other work than the golden file pins of it.
    #[display("the {play} play's work: {work}")]
    Work {
        play: Play,
        work: Box<Differs<PlayWork>>,
    },
    /// The golden file pins no work of a play.
    #[display("the golden file pins no work of the {play} play")]
    WorkUnpinned { play: Play },
}

/// What a check measured, and what it expected: the pinned value, or one of a closed form. A
/// failure boxes it, as it holds a measure twice.
#[derive(Debug, Display, Clone, PartialEq, Eq)]
#[display("{got:?}, not {expected:?}")]
pub(crate) struct Differs<T> {
    pub(crate) got: T,
    pub(crate) expected: T,
}

impl CheckFailure {
    /// A play's panic of the payload `payload`, its message where it is text, `Box<dyn Any>` as
    /// std prints one that is not.
    pub(crate) fn panicked(payload: &(dyn Any + Send)) -> Self {
        let text = (payload.downcast_ref::<&str>().copied())
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("Box<dyn Any>");
        Self::Panicked(text.to_owned())
    }
}

impl<T: PartialEq> Differs<T> {
    /// The difference of `got` from `expected`; none when they are one.
    pub(crate) fn of(got: T, expected: T) -> Option<Box<Self>> {
        (got != expected).then(|| Box::new(Self { got, expected }))
    }
}

#[cfg(test)]
mod tests {
    use std::panic;

    use crate::failure::CheckFailure;

    #[test]
    fn a_panic_fails_its_play_with_its_message_of_either_text() {
        let message = |run: fn()| {
            let payload = panic::catch_unwind(run).unwrap_err();
            CheckFailure::panicked(&*payload).to_string()
        };
        assert_eq!(
            message(|| panic!("a unit of the match")),
            "it panicked: a unit of the match"
        );
        assert_eq!(message(|| panic!("{} gone", 7)), "it panicked: 7 gone");
        assert_eq!(
            message(|| panic::panic_any(7_u8)),
            "it panicked: Box<dyn Any>"
        );
    }
}
