//! What the check expects: what the game's data gives by a closed form, and the shapes of what
//! it measures, which `golden.toml` pins.

use std::collections::BTreeMap;

use campfire_bots::OrderUnsent;
use campfire_client_files::{ClientUnits, StateAnimation};
use campfire_common::{DeclaredName, PackageFingerprint, Tick};
use campfire_import::{
    AnimationDropCause, BridgeDropCause, ButtonDropCause, ContainDropCause, CrateDropCause,
    DecoyDropCause, EffectDropCause, HealDropCause, HoleDropCause, MapScriptDropCause,
    PanelDropCause, PowerDropCause, RoadDropCause, SkirmishDropCause, SoundDropCause,
    StateDropCause, StealthDropCause, SupplyDropCause, UpgradeDropCause, WeaponDropCause,
    WindowDropCause,
};
use campfire_math::Num;
use campfire_mode::{FadeBlend, MatchFade, MatchResult};
use campfire_orders::OrderDropCause;
use campfire_production::ProductionDropCause;
use campfire_progression::ProgressionDropCause;
use campfire_runner::BotInputDrop;
use campfire_values::Relation;
use derive_more::Display;
use serde::{Deserialize, Serialize};

use crate::cause_counts::CauseCounts;

/// The map the check plays.
pub(crate) const MAP: &str = "tournament_desert";

/// The map the alliance play plays, of four starts.
pub(crate) const ALLIANCE_MAP: &str = "tournament_tundra";

/// The map the fence play plays, of chain-link fences.
pub(crate) const FENCE_MAP: &str = "tournament_urban";

/// The map the wall play plays, of fortress walls it places indestructible.
pub(crate) const WALL_MAP: &str = "fallen_empire";

/// The lightning play's map, whose scripts flash and thunder in its rain.
pub(crate) const LIGHTNING_MAP: &str = "eastern_everglades";

/// The dock play's map, whose scripts set its supply docks' values.
pub(crate) const DOCK_MAP: &str = "tournament_desert";

/// The map of the sides play and the mission play, the USA's first mission, of fourteen named
/// sides.
pub(crate) const MISSION_MAP: &str = "md_usa01";

/// The map of the USA's second mission.
pub(crate) const USA02_MAP: &str = "md_usa02";

/// The map of the USA's third mission.
pub(crate) const USA03_MAP: &str = "md_usa03";

/// The ticks a second the plays run at.
pub(crate) const HZ: u64 = 30;

/// The ticks the command center's door takes to open, its 1,500 ms, which its dozer waits before
/// it leaves (04-capabilities/production.md, A producer's door opens before its unit leaves).
const CENTER_OPENING: u64 = (1500 * HZ).div_ceil(1000);

/// The ticks the war factory's door takes to open, its 3,250 ms rounded up, which each of its units
/// waits, as each train of 10 s outlasts the door's 3 s open and 4 s closing.
const FACTORY_OPENING: u64 = (3250 * HZ).div_ceil(1000);

/// The money of the 50,000 the host picks less the dozer's 1,000, then the barracks' 600, then
/// the ranger's 225.
const PRODUCTION_MONEY: [i64; 3] = [50_000 - 1000, 50_000 - 1600, 50_000 - 1825];

/// The money after the production less the power plant's 800, the supply center's 2,000 and the
/// war factory's 2,000.
const FACTORY_MONEY: i64 = PRODUCTION_MONEY[2] - 800 - 2000 - 2000;

/// The money after the crusaders' trains, each 900, the strategy center's 2,500, and the
/// researches' 2,000, 1,000, 800 and 500.
const UPGRADES_MONEY: i64 = FACTORY_MONEY - CRUSADERS_COST - 2500 - (2000 + 1000 + 800 + 500);

/// What the power plant's sale gives back: its 800 times `GameData.ini`'s `SellPercentage` of 50 %,
/// as it gives no `RefundValue` (04-capabilities/production.md, A building may be sold).
const SALE_REFUND: i64 = 800 / 2;
/// What `CRUSADERS` crusaders' trains cost, 900 each.
const CRUSADERS_COST: i64 = CRUSADERS as i64 * 900;

/// How many crusaders the war factory trains and sends to fight: enough to kill the bot's dozers
/// that repair its command center, and then the center, before the bot's army kills them.
pub(crate) const CRUSADERS: u16 = 6;

/// The unit types of the bot's base, which the play counts as player 1's attack starts.
pub(crate) const BOT_TYPES: [&str; 10] = [
    "americacommandcenter",
    "americavehicledozer",
    "americapowerplant",
    "americabarracks",
    "americasupplycenter",
    "americawarfactory",
    "americainfantryranger",
    "americainfantrymissiledefender",
    "americatankcrusader",
    "americavehiclehumvee",
];

/// Tournament Desert as the import writes it: its height samples, as columns and rows; its placed
/// units, once its road ends are dropped, and their types; its client objects, the rest of its
/// objects, and their looks; its markers; its walls, its cliff cells grown by one ring and merged
/// row by row (09-zero-hour.md, Cliffs are walls); and its grid's cells, as columns and rows, and
/// the unit types of a sight (09-zero-hour.md, Zero Hour sees by the vision capability); the unit
/// types on a track of veterancy, and the trainable objects that gain no level (09-zero-hour.md,
/// Veterancy is progression's data); and the mode's perks, those of a cost, and the perks the
/// factions start with, summed over the factions (04-capabilities/progression.md, A science is a
/// perk of a player).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MapCounts {
    pub(crate) heights: [u32; 2],
    pub(crate) units: usize,
    pub(crate) unit_types: usize,
    pub(crate) client_objects: usize,
    pub(crate) object_looks: usize,
    pub(crate) markers: usize,
    pub(crate) walls: usize,
    pub(crate) grid: [usize; 2],
    pub(crate) seers: usize,
    pub(crate) trainable: usize,
    pub(crate) untrainable: usize,
    pub(crate) perks: usize,
    pub(crate) learnable: usize,
    pub(crate) granted: usize,
}

/// A terrain file's overlays; its decals' triangles; a copy for each tile its classes' textures
/// load and for each road type's texture; and a border wrap for each class's block and each road
/// type's texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TerrainCounts {
    pub(crate) overlays: usize,
    pub(crate) decals: usize,
    pub(crate) copies: usize,
    pub(crate) wraps: usize,
}

/// Tournament Desert's road segments, curves, miters, junctions by kind and alpha joins the import
/// draws, and the segments it drops for each cause, in the order of `RoadDropCause::ALL`
/// (09-zero-hour.md, A road is a decal the import meshes).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display(
    "{segments} segments, {curves} curves, {miters} miters, {tees} tees, {four_ways} four-ways, \
     {ys} Ys, {hs} Hs, {joins} joins, dropped {:?}",
    dropped
)]
#[serde(deny_unknown_fields)]
pub(crate) struct RoadCounts {
    pub(crate) segments: usize,
    pub(crate) curves: usize,
    pub(crate) miters: usize,
    pub(crate) tees: usize,
    pub(crate) four_ways: usize,
    pub(crate) ys: usize,
    pub(crate) hs: usize,
    pub(crate) joins: usize,
    pub(crate) dropped: CauseCounts<{ RoadDropCause::ALL.len() }>,
}

/// How many maps of the import lay bridges, the decks their drawn bridges lay, the towers their
/// landmark bridges stand on, and the drawn bridges it drops for each cause, in the order of
/// `BridgeDropCause::ALL` (09-zero-hour.md, A drawn bridge is a map's deck and a map's model;
/// 09-zero-hour.md, A landmark bridge holds a deck and stands on its towers).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display(
    "{maps} maps of {decks} decks and {towers} towers, dropped {:?}",
    dropped
)]
#[serde(deny_unknown_fields)]
pub(crate) struct BridgeCounts {
    pub(crate) maps: usize,
    pub(crate) decks: usize,
    pub(crate) towers: usize,
    pub(crate) dropped: CauseCounts<{ BridgeDropCause::ALL.len() }>,
}

/// How many unit types' looks have a draw of more than one state, and client objects' looks night
/// or snow variants; how many unit types' looks have no draws, of objects that draw nothing; how
/// many states the unit types' looks hold, and how many of their sets count conditions no test says
/// (02-engine-core.md, A set counts the conditions no test says); how many maps are night maps and
/// snowy maps; how many animations the looks name the import converts, and drops for each cause, in
/// the order of `AnimationDropCause::ALL` (09-zero-hour.md, An animation is a glTF file of its
/// own); how many states it drops for each cause, in the order of `StateDropCause::ALL`; and how
/// many unit types' looks turn tires, their own or a variation's, and ride wheels of a suspension
/// (09-zero-hour.md, The import keeps the truck draw's tires); and how many a tread rides flat
/// and over (09-zero-hour.md, The import says how each type is ridden).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display(
    "{varied} varied looks, {empty} empty looks, {states} states, {untested} untested sets, \
     {night} night maps, {snowy} snowy maps, {animations} animations, dropped {:?}, dropped \
     states {:?}, {tired} tired looks, {suspended} suspended looks, ridden flat and over {:?}",
    dropped_animations,
    dropped_states,
    ridden
)]
#[serde(deny_unknown_fields)]
pub(crate) struct LookCounts {
    pub(crate) varied: usize,
    pub(crate) empty: usize,
    pub(crate) states: usize,
    pub(crate) untested: usize,
    pub(crate) night: usize,
    pub(crate) snowy: usize,
    pub(crate) animations: usize,
    pub(crate) dropped_animations: CauseCounts<{ AnimationDropCause::ALL.len() }>,
    pub(crate) dropped_states: CauseCounts<{ StateDropCause::ALL.len() }>,
    pub(crate) tired: usize,
    pub(crate) suspended: usize,
    pub(crate) ridden: [usize; 2],
}

/// The animations the Ranger's look plays, by their files' names: as it stands, holding no
/// condition; as it walks, `MOVING`; as it fires its rifle, `FIRING_A` and `USING_WEAPON_A`; and
/// as it dies, `DYING`; each the clips of the state its first draw draws then, as the client
/// picks it (02-engine-core.md, A look is states of conditions).
#[derive(Debug, Display, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[display("stands {stands:?}, walks {walks:?}, fires {fires:?}, dies {dies:?}")]
#[serde(deny_unknown_fields)]
pub(crate) struct RangerLook {
    pub(crate) stands: Vec<String>,
    pub(crate) walks: Vec<String>,
    pub(crate) fires: Vec<String>,
    pub(crate) dies: Vec<String>,
}

impl RangerLook {
    /// The animations the Ranger's look of `looks` plays as it stands, walks, fires and dies, as
    /// `SetMatch::best` picks each state.
    pub(crate) fn of(looks: &ClientUnits) -> Self {
        let ranger = DeclaredName::new("americainfantryranger").expect("a name");
        let draw = &looks.units()[&ranger].draws[0];
        let clips = |held: &[&str]| -> Vec<String> {
            let state = &draw.states()[draw.best_state(|name| held.contains(&name.as_str()))];
            let clips = state.animation.iter().flat_map(StateAnimation::clips);
            let files = clips.map(|clip| clip.animation.as_str());
            let names = files.map(|file| {
                let file = file.trim_start_matches("client/animations/");
                file.trim_end_matches(".glb").to_owned()
            });
            names.collect()
        };
        Self {
            stands: clips(&[]),
            walks: clips(&["moving"]),
            fires: clips(&["firing_a", "using_weapon_a"]),
            dies: clips(&["dying"]),
        }
    }
}

/// The production play's steps: each one's ticks, from the tick its order applies to the tick
/// its unit or building is whole, and player 1's money after each pays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ProductionSteps {
    pub(crate) dozer_ticks: u64,
    pub(crate) barracks_ticks: u64,
    pub(crate) ranger_ticks: u64,
    pub(crate) money: [i64; 3],
}

/// The factory's steps: the ticks of each building the dozer builds, from the tick its order
/// applies to the tick it is whole, and player 1's money after the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FactorySteps {
    pub(crate) ticks: [u64; 3],
    pub(crate) money: i64,
}

/// The upgrade step's measures (09-zero-hour.md, Zero Hour's upgrade flags are tags and stats): the
/// ticks from the researches' orders to the last one held; the money left; the crusaders' most
/// life, in whole points, before and after Composite Armor; whether the ranger holds the tags of
/// its armor set's and its weapon set's `PLAYER_UPGRADE` after Chemical Suits and the flash bang;
/// how many of its weapons it may use before and after them; and whether the power plant holds its
/// own control rods.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UpgradeSteps {
    pub(crate) research_ticks: u64,
    pub(crate) money: i64,
    pub(crate) crusader_life: [i64; 2],
    pub(crate) ranger_tags: [bool; 2],
    pub(crate) ranger_weapons: [usize; 2],
    pub(crate) rods: bool,
}

/// What the bot built: the living units of each of `BOT_TYPES` it owns as player 1's attack
/// starts, and the farthest any of its units stood from its command center over the play, in
/// whole meters (09-zero-hour.md, A bot that builds and does not fight).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BotBase {
    pub(crate) built: [usize; BOT_TYPES.len()],
    pub(crate) farthest_m: i64,
}

/// How a play's match of two bots stood as it ended or its limit passed: the tick it ended and its
/// result, if it did, the buildings each player slot held, each whole and alive, each player's rank
/// and the perks it held, its faction's among them (09-zero-hour.md, A bot buys its skill set), the
/// most operations one think of its bots ran, which the mode's call limit bounds, the times a
/// walker stood stuck 1 s, which crowds that yield keep few, its bots' drops, and the cells sent
/// each bot's player (09-zero-hour.md, A bots' match that ends; 09-zero-hour.md, The scripts'
/// limits are measured).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BotMatchEnd {
    pub(crate) ended: Option<u64>,
    pub(crate) result: Option<MatchResult>,
    pub(crate) standing: [usize; 2],
    pub(crate) ranks: [u32; 2],
    pub(crate) perks: [usize; 2],
    pub(crate) think_ops: u64,
    pub(crate) stalls: u64,
    pub(crate) drops: [BotDrops; 2],
    pub(crate) sight: SightSent,
}

/// What the server sent each bot's player of its team's cells over a play: the changes of those it
/// sees and of those it explored, each sent whole, and the words of one, of 8 bytes, which measure
/// what the kind `sight` costs (04-capabilities/vision.md, The server sends a team's cells to its
/// player).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SightSent {
    pub(crate) seen: [u64; 2],
    pub(crate) explored: [u64; 2],
    pub(crate) words: usize,
}

/// The orders of a player slot's bot that came to nothing over a play: those its search left
/// unsent, the inputs the session log refused, the commands nothing read (02-engine-core.md, A
/// command nothing reads is counted), the orders no one took, and each drop of an order to its
/// units, of production and of progression, by its cause, as an order that no unit takes shows
/// only as a count (09-zero-hour.md, What a play drops is counted).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BotDrops {
    pub(crate) unsent: UnsentCounts,
    pub(crate) refused: RefusedCounts,
    pub(crate) unread: u64,
    pub(crate) untaken: u64,
    pub(crate) dropped: DroppedCounts,
    pub(crate) production: ProductionDropCounts,
    pub(crate) progression: ProgressionDropCounts,
}

/// The orders a bot's search left unsent, by `OrderUnsent`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct UnsentCounts {
    pub(crate) no_avatar: u64,
    pub(crate) no_unit: u64,
    pub(crate) no_slot: u64,
    pub(crate) no_target: u64,
    pub(crate) no_place: u64,
    pub(crate) no_stack: u64,
}

/// The bot's inputs the session log refused, which the server drops, by `BotInputDrop`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RefusedCounts {
    pub(crate) ahead_of_time: u64,
    pub(crate) log_full: u64,
}

/// The drops of production's orders, by `ProductionDropCause`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProductionDropCounts {
    pub(crate) no_unit: u64,
    pub(crate) no_entry: u64,
    pub(crate) no_site: u64,
    pub(crate) no_room: u64,
    pub(crate) no_rally: u64,
    pub(crate) hidden: u64,
    pub(crate) no_sale: u64,
    pub(crate) barred: u64,
}

/// The drops of progression's orders, by `ProgressionDropCause`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProgressionDropCounts {
    pub(crate) no_unit: u64,
    pub(crate) not_learnable: u64,
    pub(crate) no_perk: u64,
    pub(crate) perk_refused: u64,
}

/// A cause a capability drops an order for, which a bot's drops count.
pub(crate) trait DropCause: Copy + Send + Sync + 'static {
    /// Counts one drop for it in `drops`.
    fn count(self, drops: &mut BotDrops);
}

/// The units' drops of orders, by `OrderDropCause`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DroppedCounts {
    pub(crate) no_unit: u64,
    pub(crate) no_walker: u64,
    pub(crate) no_weapon: u64,
    pub(crate) itself: u64,
    pub(crate) hidden: u64,
    pub(crate) slot_kind: u64,
    pub(crate) no_build: u64,
    pub(crate) unusable: u64,
    pub(crate) path_full: u64,
    pub(crate) no_rule: u64,
    pub(crate) no_scan: u64,
    pub(crate) no_region: u64,
    pub(crate) aim_only: u64,
    pub(crate) too_many_beacons: u64,
    pub(crate) no_beacon: u64,
    pub(crate) barred: u64,
}

impl UnsentCounts {
    /// Counts one order left unsent for `cause`.
    pub(crate) const fn count(&mut self, cause: OrderUnsent) {
        let counted = match cause {
            OrderUnsent::NoAvatar => &mut self.no_avatar,
            OrderUnsent::NoUnit => &mut self.no_unit,
            OrderUnsent::NoSlot => &mut self.no_slot,
            OrderUnsent::NoTarget => &mut self.no_target,
            OrderUnsent::NoPlace => &mut self.no_place,
            OrderUnsent::NoStack => &mut self.no_stack,
        };
        *counted += 1;
    }
}

impl RefusedCounts {
    /// Counts one input refused for `cause`.
    pub(crate) const fn count(&mut self, cause: BotInputDrop) {
        let counted = match cause {
            BotInputDrop::AheadOfTime => &mut self.ahead_of_time,
            BotInputDrop::LogFull => &mut self.log_full,
        };
        *counted += 1;
    }
}

impl DropCause for OrderDropCause {
    fn count(self, drops: &mut BotDrops) {
        let counts = &mut drops.dropped;
        let counted = match self {
            Self::NoUnit => &mut counts.no_unit,
            Self::NoWalker => &mut counts.no_walker,
            Self::NoWeapon => &mut counts.no_weapon,
            Self::Itself => &mut counts.itself,
            Self::Hidden => &mut counts.hidden,
            Self::SlotKind => &mut counts.slot_kind,
            Self::NoBuild => &mut counts.no_build,
            Self::Unusable => &mut counts.unusable,
            Self::PathFull => &mut counts.path_full,
            Self::NoRule => &mut counts.no_rule,
            Self::NoScan => &mut counts.no_scan,
            Self::NoRegion => &mut counts.no_region,
            Self::AimOnly => &mut counts.aim_only,
            Self::TooManyBeacons => &mut counts.too_many_beacons,
            Self::NoBeacon => &mut counts.no_beacon,
            Self::Barred => &mut counts.barred,
        };
        *counted += 1;
    }
}

impl DropCause for ProductionDropCause {
    fn count(self, drops: &mut BotDrops) {
        let counts = &mut drops.production;
        let counted = match self {
            Self::NoUnit => &mut counts.no_unit,
            Self::NoEntry => &mut counts.no_entry,
            Self::NoSite => &mut counts.no_site,
            Self::NoRoom => &mut counts.no_room,
            Self::NoRally => &mut counts.no_rally,
            Self::Hidden => &mut counts.hidden,
            Self::NoSale => &mut counts.no_sale,
            Self::Barred => &mut counts.barred,
        };
        *counted += 1;
    }
}

impl DropCause for ProgressionDropCause {
    fn count(self, drops: &mut BotDrops) {
        let counts = &mut drops.progression;
        let counted = match self {
            Self::NoUnit => &mut counts.no_unit,
            Self::NotLearnable => &mut counts.not_learnable,
            Self::NoPerk => &mut counts.no_perk,
            Self::PerkRefused => &mut counts.perk_refused,
        };
        *counted += 1;
    }
}

/// The sale step's measures: the ticks from the power plant's sale's order to the plant gone, the
/// order's own among them, and the money it gave back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SaleSteps {
    pub(crate) ticks: u64,
    pub(crate) refund: i64,
}

/// The fight's steps: the ticks from the first train to the last crusader trained, and from the
/// attack's order to the first shell's launch, to the first damage to the bot's command center,
/// and to its death; player 1's money as the attack is ordered; and how the match ended by then,
/// if it did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FightSteps {
    pub(crate) train_ticks: u64,
    pub(crate) shot_ticks: Option<u64>,
    pub(crate) hit_ticks: Option<u64>,
    pub(crate) fight_ticks: u64,
    pub(crate) money: i64,
    pub(crate) result: Option<MatchResult>,
}

/// How many deliveries of its free truck the supply play pins.
pub(crate) const DELIVERIES: usize = 3;

/// The money the supply play's player starts with, the 50,000 its host picks, less China's power
/// plant's 1,000 and supply center's 1,500.
const SUPPLY_MONEY: i64 = 50_000 - 1000 - 1500;

/// What a delivery of the free truck pays: its 4 boxes of `ValuePerSupplyBox`, 75 in the shipped
/// `GameData.ini` (09-zero-hour.md, A box is money).
const TRUCK_LOAD: i64 = 4 * 75;

/// What a delivery of a Chinook pays: its `MaxBoxes` of 8 boxes of `ValuePerSupplyBox`, 75.
const CHINOOK_LOAD: i64 = 8 * 75;

/// What a delivery of a Chinook pays beside its boxes once Supply Lines comes, its
/// `UpgradedSupplyBoost`.
const SUPPLY_LINES: i64 = 60;

/// The riders a Troop Crawler comes with, its `InitialPayload` of 8 Red Guards.
const CRAWLER_LOAD: usize = 8;

/// The places of a Helix of Red Guards, one each.
const HELIX_PLACES: usize = 5;

/// The helicopter play's steps: its ticks, what the Chinook's first load paid, and what its first
/// load once Supply Lines came paid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HelicopterSteps {
    pub(crate) ticks: HelicopterTicks,
    pub(crate) load: i64,
    pub(crate) lined: i64,
}

/// The ticks of the helicopter play's steps no closed form gives: the Comanche's from its start
/// to its height, the Chinook's from its gather's order to its first load home, and the
/// Comanche's from its flight's order to its fall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HelicopterTicks {
    pub(crate) climbed: u64,
    pub(crate) delivered: u64,
    pub(crate) shot_down: u64,
}

/// The combat play's steps (04-capabilities/combat.md, Combat chooses the weapon;
/// 04-capabilities/combat.md, A turret has its own target; 04-capabilities/control.md, A
/// retaliation's target is chased to its leash): its ticks; the slot of the weapon the Comanche
/// fired first at the Rebel and then at the Scorpion; how far each Crusader that answered the buggy
/// stood, back, from where it stood when called; whether the driving Crusader's first hit on the
/// Rebel came from its turret as it drove; and how far from its goal it stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CombatSteps {
    pub(crate) ticks: CombatTicks,
    pub(crate) weapons: [u8; 2],
    pub(crate) strays: [Num; 2],
    pub(crate) drove: bool,
    pub(crate) left: Num,
}

/// The ticks of the combat play's steps no closed form gives: the Comanche's first shot at the
/// Rebel and at the Scorpion, each from its order; the first Crusader's, from the buggy's walk;
/// each Crusader's walk back, from that hit until it stands with no target; and the driven
/// Crusader's first hit on the Rebel and its stop, each from the order of its drive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CombatTicks {
    pub(crate) cannon: u64,
    pub(crate) missiles: u64,
    pub(crate) rockets: u64,
    pub(crate) back: [u64; 2],
    pub(crate) turret: u64,
    pub(crate) arrived: u64,
}

/// The orders play's steps (04-capabilities/control.md, Scatter steps each unit away from the
/// group's center; 04-capabilities/control.md, A waypoint appends a move;
/// 04-capabilities/combat.md, An aim at the ground holds until another order;
/// 04-capabilities/control.md, A formation keeps its offsets at its slowest pace;
/// 04-capabilities/control.md, The guard's scan replaces the idle scan): its ticks; how much
/// farther apart the two Crusaders stood after their scatter, and the radius of a Crusader's body;
/// whether the first walked its move's and its waypoints' points in their order, and how far from
/// the last it stood; whether the second still aimed at the ground after its second shot, standing;
/// whether the formation's two units each took a place in it, each walked at the slower one's step,
/// kept their offset to the goal, and left it on its second order; and whether the first Crusader
/// still guarded its post, back at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OrdersSteps {
    pub(crate) ticks: OrdersTicks,
    pub(crate) spread: Num,
    pub(crate) radius: Num,
    pub(crate) walked: bool,
    pub(crate) left: Num,
    pub(crate) aimed: bool,
    pub(crate) formed: bool,
    pub(crate) paced: bool,
    pub(crate) kept: bool,
    pub(crate) broke: bool,
    pub(crate) guarding: bool,
    pub(crate) beacons: [usize; 4],
}

/// The ticks of the orders play's steps no closed form gives: the scatter's, from its order until
/// both Crusaders stand; the path's, from its move's order until its unit stands; each shot at the
/// ground's, from its order; each formation member's walk, from the move's order; and the guard's
/// target, the rush's death and its return to its post, from the rush's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OrdersTicks {
    pub(crate) scatter: u64,
    pub(crate) waypoints: u64,
    pub(crate) shots: [u64; 2],
    pub(crate) formation: [u64; 2],
    pub(crate) guard: [u64; 3],
}

/// The transport play's steps (04-capabilities/interaction.md, A container says who rides;
/// 04-capabilities/combat.md, A container may let its riders fire; 04-capabilities/interaction.md,
/// A container's fall hurts its riders; 04-capabilities/navigation.md, A flier lands for its
/// riders): its ticks; whether the rider that fired first fired from inside the Humvee; how many of
/// the Troop Crawler's riders stood out of it as it fell, and whether each lost its share of its
/// life; and whether the Chinook's riders stood alive within reach of its goal once out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TransportSteps {
    pub(crate) ticks: TransportTicks,
    pub(crate) fired_inside: bool,
    pub(crate) out: usize,
    pub(crate) hurt: bool,
    pub(crate) near: bool,
}

/// The ticks of the transport play's steps no closed form gives, each from its order: the
/// Chinook's boarding, its flight, and its riders' exit; the Humvee's boarding; a rider's first
/// shot from it, from the Humvee's drive; the Troop Crawler's fall, from the Crusaders' attack; and
/// the Humvee's evacuation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TransportTicks {
    pub(crate) loaded: u64,
    pub(crate) flown: u64,
    pub(crate) landed: u64,
    pub(crate) boarded: u64,
    pub(crate) fired: u64,
    pub(crate) fell: u64,
    pub(crate) evacuated: u64,
}

/// The entry play's steps (04-capabilities/navigation.md, A walk may go into a unit;
/// 04-capabilities/navigation.md, A walker passes through the unit it walks into): its ticks; how
/// many ride the Troop Crawler, the Helix and the Overlord's bunker once each boarding ends; and
/// whether the crawler and the Overlord stood, as their boardings ended, where they stood as their
/// riders were ordered in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EntrySteps {
    pub(crate) ticks: EntryTicks,
    pub(crate) riders: [usize; 3],
    pub(crate) still: [bool; 2],
}

/// The ticks of the entry play's steps no closed form gives, each from its order: the crawlers'
/// evacuation, the first crawler's boarding, the Helix's, and the bunker's, from the order once
/// bought.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EntryTicks {
    pub(crate) out: u64,
    pub(crate) crawler: u64,
    pub(crate) helix: u64,
    pub(crate) bunker: u64,
}

/// The repair play's steps (04-capabilities/production.md, Repair is a builder's own;
/// 04-capabilities/production.md, A dock mends one unit at a time; 04-capabilities/stats.md, A heal
/// over time is regen): its ticks; whether the dozer held its repair of the barracks, whether the
/// Crusader docked at the war factory, and whether the Ranger rode in the barracks as it came
/// whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RepairSteps {
    pub(crate) ticks: RepairTicks,
    pub(crate) held: bool,
    pub(crate) docked: bool,
    pub(crate) rode: bool,
}

/// The ticks of the repair play's heals no closed form gives, each to whole from its order or
/// from its stopped shot: the barracks' repair, the plant's regeneration, the Crusader's dock,
/// the Ranger's heal in the barracks and the other's beside the ambulance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RepairTicks {
    pub(crate) repaired: u64,
    pub(crate) regenerated: u64,
    pub(crate) docked: u64,
    pub(crate) healed_inside: u64,
    pub(crate) healed_beside: u64,
}

/// The sets play's steps (09-zero-hour.md, A horde is auras; 09-zero-hour.md, A lock is a tag of a
/// slot; 09-zero-hour.md, A button needs its upgrade by a tag): the ticks between two shots of a
/// Red Guard in its horde and of one alone; whether the Ranger's switch to its flash bang, ordered
/// before its upgrade, locked it; and the weapon the Ranger fired once upgraded, then after its
/// switch to its flash bang, then after its switch back, none for a slot of neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SetsSteps {
    pub(crate) periods: [u64; 2],
    pub(crate) early: bool,
    pub(crate) fired: [Option<RangerWeapon>; 3],
}

/// A weapon of the Ranger the sets play tells apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RangerWeapon {
    Rifle,
    FlashBang,
}

/// The salvage play's steps (09-zero-hour.md, A crate template is a death action; 09-zero-hour.md,
/// A crate object is a pickup; 09-zero-hour.md, The salvage crate is a list): whether each crate
/// stood where its ambulance died, of no player; and the weapon the Technical fired before any
/// crate, then after each, none for a slot of none of its weapons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SalvageSteps {
    pub(crate) dropped: [bool; 2],
    pub(crate) fired: [Option<TechnicalWeapon>; 3],
}

/// The line play's steps (04-capabilities/combat.md, A blocked target is out of reach): whether the
/// ground blocked the Crusader's line to the worker where it stood; whether it walked toward the
/// worker by more than a turn on its place moves it before it struck; whether its line was clear
/// where it struck; and whether it struck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LineSteps {
    pub(crate) blocked: bool,
    pub(crate) walked: bool,
    pub(crate) clear: bool,
    pub(crate) struck: bool,
}

/// The crush play's steps (04-capabilities/navigation.md, A crush is the crusher's action): for
/// each Rebel, whether it died with its center within the Crusader's body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CrushSteps {
    pub(crate) crushed: [bool; 2],
}

/// The fence play's steps (04-capabilities/navigation.md, A topple of a body starts at its touch;
/// 04-capabilities/navigation.md, A topple may fall to its sides): whether the fence stood as the
/// Crusader came beside it, fell as it crossed, to one of its sides, and whether the Crusader
/// reached the other side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FenceSteps {
    pub(crate) standing: bool,
    pub(crate) felled: bool,
    pub(crate) sideways: bool,
    pub(crate) crossed: bool,
}

/// The wall play's steps (campaign.md, A placed unit's state is its params): the life left of the
/// wall fired at, none once it is gone, and whether the arch beside it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WallSteps {
    pub(crate) wall_life: Option<i64>,
    pub(crate) arch_stands: bool,
}

/// The lightning play's steps (09-zero-hour.md, A map's scripts run as its mode's): each volume
/// the mode set after the match's first tick, by the sounds' place, of the mode's sounds of every
/// map; the ticks from the start to the first flash; its fade; and the flashes of its bout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LightningSteps {
    pub(crate) volumes: Vec<Num>,
    pub(crate) first_flash: u64,
    pub(crate) fade: Option<MatchFade>,
    pub(crate) flashes: u64,
}

/// The dock play's steps (09-zero-hour.md, A map's scripts run as its mode's): what each of the
/// docks the map's scripts set holds, in the play's order, none of a dock that is no node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DockSteps {
    pub(crate) amounts: [Option<u32>; 4],
}

/// The toxin play's steps (09-zero-hour.md, A poison is its hit's modifier;
/// 04-capabilities/combat.md, A weapon's end may run a list; 04-capabilities/combat.md, A type
/// may fire at its place): the Tractor's strike of the first Ranger; the fields the Scud's warhead
/// left; the second Ranger's life in the tick its field came; the field's strike of it; and the
/// ambulance's sweep of the fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ToxinSteps {
    pub(crate) stream: PoisonStrike,
    pub(crate) fields: usize,
    pub(crate) life: Option<i64>,
    pub(crate) field: PoisonStrike,
    pub(crate) sweep: SweepSteps,
}

/// An ambulance's sweep of the toxin fields (09-zero-hour.md, An ambulance cleans what its scan
/// finds): whether it took a field as its target, the fields it cleaned of those its sweep
/// started with, and the fields left as its sweep ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SweepSteps {
    pub(crate) taken: bool,
    pub(crate) cleaned: usize,
    pub(crate) left: usize,
}

/// A strike of poison at a Ranger: whether it held the poison's modifier, and whether it died.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PoisonStrike {
    pub(crate) poisoned: bool,
    pub(crate) killed: bool,
}

/// The stealth play's steps (09-zero-hour.md, A `StealthUpdate` is a stealth; 09-zero-hour.md, A
/// `StealthDetectorUpdate` detects): whether Kell hid from the Ranger beside him; whether the
/// Ranger struck him while he hid; whether America saw him once its drone stood near, as he still
/// hid; and whether the Ranger then struck him.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StealthSteps {
    pub(crate) hidden: bool,
    pub(crate) struck_hidden: bool,
    pub(crate) detected: bool,
    pub(crate) struck: bool,
}

/// The capture play's steps (09-zero-hour.md, A special ability is a cast;
/// 04-capabilities/interaction.md, A capture is an effect): whether the Ranger refused its capture
/// before its player held the research, the milliseconds from the research to the capture's
/// readiness, whether it took the derrick for America after, the money America gained in the
/// capture's tick and next, and the milliseconds from the capture to that next gain
/// (04-capabilities/games.md, Income over time).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CaptureSteps {
    pub(crate) refused: bool,
    pub(crate) recharge_ms: u64,
    pub(crate) captured: bool,
    pub(crate) bonus: i64,
    pub(crate) deposit: i64,
    pub(crate) deposit_ms: u64,
}

/// The hole play's steps (09-zero-hour.md, A hole is its building's death;
/// 04-capabilities/production.md, A hole rebuilds its building): whether a hole of GLA stood in its
/// barracks' place as it died, whether the rebuilt barracks' site stood there too, the milliseconds
/// from the death to the site and from the site to the barracks whole, the money GLA paid in the
/// site's tick, and whether the hole went as it completed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HoleSteps {
    pub(crate) hole: bool,
    pub(crate) site_in_place: bool,
    pub(crate) rebuild_ms: u64,
    pub(crate) build_ms: u64,
    pub(crate) paid: i64,
    pub(crate) gone: bool,
}

/// The pathfinder play's steps (04-capabilities/navigation.md, A walker's room may be whole cells;
/// 04-capabilities/00-overview.md, A building flattens the ground under it): the `x` of the sloped
/// point where the war factory stands, how many samples of the map its site lowered, the lowest and
/// the highest sample under its box before and after, in steps, and each tank's drive past the gap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PathSteps {
    pub(crate) factory_x: i64,
    pub(crate) lowered: usize,
    pub(crate) before: [u8; 2],
    pub(crate) after: [u8; 2],
    pub(crate) battlemaster: GapDrive,
    pub(crate) overlord: GapDrive,
}

/// A tank's drive past the gap: whether it stood in the gap on the way, and how far it stopped
/// from its goal, in whole meters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GapDrive {
    pub(crate) through: bool,
    pub(crate) off_m: i64,
}

/// A steal play's steps (04-capabilities/actions.md, A steal moves money between players): the
/// money the steal took from America and gave China.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StealSteps {
    pub(crate) lost: i64,
    pub(crate) stolen: i64,
}

/// The bounty play's steps (04-capabilities/games.md, A bounty is its center's upgrade): the money
/// GLA took for the Ranger's death.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BountySteps {
    pub(crate) paid: i64,
}

/// The spy play's steps (09-zero-hour.md, The CIA's intelligence is a timed spy): how many of
/// China's living units America saw before its intelligence, and as it began, and the ticks its
/// spy held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SpySteps {
    pub(crate) before: usize,
    pub(crate) spied: usize,
    pub(crate) held: u64,
}

/// The Avenger play's steps (09-zero-hour.md, A payload's portable structure is a part of its
/// carrier): whether a laser of the Avenger's turret fired by the time the Comanche it was ordered
/// to attack was hurt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AvengerSteps {
    pub(crate) lasers: bool,
}

/// The tunnel play's steps (04-capabilities/interaction.md, A container may share its riders with
/// its player's others): whether the worker that entered the first tunnel came out nearer the
/// second, which let it out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TunnelSteps {
    pub(crate) out_by_second: bool,
}

/// The worker play's steps (09-zero-hour.md, An upgraded locomotor is a modifier;
/// 04-capabilities/production.md, A gatherer's delivery may take a bonus; 09-zero-hour.md, An
/// upgrade's set builds what it shows; 04-capabilities/actions.md, A replace is an effect): the
/// worker's speed before and after its shoes, and its delivery's bonus after; whether it held its
/// fake set's tag after taking its fake set, its own and its fake again; and whether the one new
/// real barracks stood in the fake's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WorkerSteps {
    pub(crate) speeds: [Num; 2],
    pub(crate) bonus: Num,
    pub(crate) sets: [bool; 3],
    pub(crate) real: bool,
}

/// The combat cycle play's steps (04-capabilities/interaction.md, A rider may change its container;
/// 09-zero-hour.md, A death weapon is a death action): whether the first cycle fired its Rebel's
/// gun; whether Kell alone rode the second once he took its seat, its Rebel off; whether the
/// first's Rebel stood off it once the Terrorist took its seat; the ticks from the Terrorist's
/// suicide, which killed the cycle, to the death of that Rebel by the cycle's bomb, none for none,
/// one as the bomb's damage comes after the tick's deaths (04-capabilities/combat.md, Deaths at the
/// end of Resolve); and whether Kell stood off the second as it fell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BikeSteps {
    pub(crate) rebel_fired: bool,
    pub(crate) changed: bool,
    pub(crate) rebel_off: bool,
    pub(crate) bombed: Option<u64>,
    pub(crate) kell_off: bool,
}

/// The hijack play's steps (09-zero-hour.md, A hijack captures and spends its unit;
/// 04-capabilities/stats.md, An upgrade may stay): whether the Hijacker took the Crusader for GLA,
/// and whether it was gone after; and the Crusader's experience scale before America's Advanced
/// Training, after it, and once GLA's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HijackSteps {
    pub(crate) hijacked: bool,
    pub(crate) spent: bool,
    pub(crate) scales: [Num; 3],
}

/// The pilot play's steps (09-zero-hour.md, An ejection is a death action;
/// 09-zero-hour.md, A pilot's entry is a use): the Humvee's level once it killed both ambulances,
/// its ejected pilot's level, and the Crusader's once the pilot entered it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PilotSteps {
    pub(crate) humvee_level: u32,
    pub(crate) pilot_level: u32,
    pub(crate) crusader_level: u32,
}

/// The drone play's steps (04-capabilities/production.md, A tied unit may follow its maker;
/// 04-capabilities/production.md, A follower mends its maker; 09-zero-hour.md, A drone's death
/// frees its upgrade; 04-capabilities/actions.md, A tie may die with its maker): its ticks; whether
/// the drone held its repair of its Crusader, and whether it fired at the Ranger; the ticks the
/// next drone's launch took from its research's order; and those from the Crusader's death to that
/// drone's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DroneSteps {
    pub(crate) ticks: DroneTicks,
    pub(crate) welded: bool,
    pub(crate) fired: bool,
    pub(crate) relaunched: u64,
    pub(crate) fell: u64,
}

/// The ticks of the drone play's steps no closed form gives: the drone's launch from its
/// research's order, its guard once its Crusader stood in the middle, the weld that made the
/// Crusader whole, the Ranger's death from the Crusader's attack, and the Missile Defender's shot
/// that downed the drone from its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DroneTicks {
    pub(crate) launched: u64,
    pub(crate) followed: u64,
    pub(crate) mended: u64,
    pub(crate) fought: u64,
    pub(crate) downed: u64,
}

/// The drop zone play's steps (09-zero-hour.md, A drop zone's run is an interval;
/// 09-zero-hour.md, A crate object is a pickup): its ticks, the crates the first cargo plane
/// brought, the money the ticks the zone took them in paid, and the ticks from the first plane's
/// entry to the next's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DropZoneSteps {
    pub(crate) ticks: DropZoneTicks,
    pub(crate) crates: usize,
    pub(crate) paid: i64,
    pub(crate) again: u64,
}

/// The ticks of the drop zone play's steps no closed form gives: the cargo plane's entry from the
/// match's first tick, and, from its entry, the zone's take of
/// the last of its crates and its leaving past the map's bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DropZoneTicks {
    pub(crate) entered: u64,
    pub(crate) taken: u64,
    pub(crate) left: u64,
}

/// The deploy play's steps (04-capabilities/combat.md, A type may deploy to attack): the ticks the
/// Nuke Cannon took to stand deployed from its order to fire, then to fire, then to stand packed
/// from its order to walk, and whether it packed where it stood.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DeploySteps {
    pub(crate) unpacked: u64,
    pub(crate) fired: u64,
    pub(crate) packed: u64,
    pub(crate) packed_where_it_stood: bool,
}

/// The battle plan play's steps (09-zero-hour.md, A battle plan is a cast and a chain of
/// modifiers): the ticks from Bombardment's order until the Crusader carried its player modifier,
/// which of Bombardment's and Hold the Line's player modifiers it then carried, whether the change
/// paralyzed it in the change's tick, the ticks its paralysis and Hold the Line's player modifier
/// took from the change's order, and which of the two player modifiers it then carried.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlanSteps {
    pub(crate) bombardment: u64,
    pub(crate) bombarding: [bool; 2],
    pub(crate) paralyzed: bool,
    pub(crate) paralysis: u64,
    pub(crate) hold: u64,
    pub(crate) holding: [bool; 2],
}

/// The demolitions play's steps (04-capabilities/combat.md, A death action may test the kind;
/// 04-capabilities/actions.md, A timed charge is a spawn's life; 04-capabilities/vision.md, A
/// disguise is a look and a pass): whether the Terrorist was spent and the Ranger killed, whether
/// Burton's charge was planted and the Radar Van killed, and whether the Bomb Truck was disguised,
/// spared beside the Crusader, revealed as it neared it, and struck it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each of the play's steps holds or does not"
)]
pub(crate) struct DemolitionsSteps {
    pub(crate) terrorist_spent: bool,
    pub(crate) ranger_killed: bool,
    pub(crate) planted: bool,
    pub(crate) van_killed: bool,
    pub(crate) disguised: bool,
    pub(crate) spared: bool,
    pub(crate) revealed: bool,
    pub(crate) crusader_struck: bool,
}

/// The mines play's steps (09-zero-hour.md, A mine's weapon strikes at once): the mines the
/// command center's research laid, of every mine of its field, and whether the Crusader set one
/// off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MinesSteps {
    pub(crate) laid: u32,
    pub(crate) set_off: bool,
}

/// A superweapon play's steps (04-capabilities/actions.md, An action may start cooling;
/// 04-capabilities/actions.md, A cooldown may wait while its action is blocked): its measures; the
/// timer its slot held from the match's first tick, in which its base spawned it whole; and the
/// timer the slot held again from the tick it was ordered to fire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SuperweaponSteps {
    pub(crate) measures: SuperweaponMeasures,
    pub(crate) timer_ms: u64,
    pub(crate) again_ms: u64,
}

/// The measures of a superweapon play no closed form gives: the ticks its timer waited while its
/// player stood short of power, which its plants' builds give; the ticks from its order to fire
/// until player 2's command center lost life; the life the center lost, and player 2's units
/// killed, within the strike's watch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SuperweaponMeasures {
    pub(crate) waited: u64,
    pub(crate) struck: u64,
    pub(crate) dealt: Num,
    pub(crate) killed: u32,
}

/// The fire wall play's steps (09-zero-hour.md, A fire at a point is an attack its button orders):
/// the ticks from the order at a point within the Dragon Tank's range until a segment stood, the
/// nearest the segments then stood from it on the ground, and the widest two stood apart a second
/// later; the ticks from the order past its range until one stood, and how far it walked from
/// where it stood for the first.
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq)]
#[display(
    "a segment {near} ticks within range, {landed} m off, a wall {wide} m wide, {far} past it, \
     {walked} m walked"
)]
pub(crate) struct FireWallSteps {
    pub(crate) near: u64,
    pub(crate) landed: Num,
    pub(crate) wide: Num,
    pub(crate) far: u64,
    pub(crate) walked: Num,
}

/// The Frenzy play's steps (09-zero-hour.md, A frenzy is an area's timed modifier): what Frenzy
/// added to the Red Guard's damage and to the dozer's as it landed, and the ticks after it landed
/// that the Red Guard's held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FrenzySteps {
    pub(crate) raised: Num,
    pub(crate) spared: Num,
    pub(crate) held_ticks: u64,
}

/// The GPS Scrambler play's steps (09-zero-hour.md, A grant is a modifier of no end): whether the
/// Rebel hid before the cast, whether the command center within the grant's radius went without
/// it, and the ticks after the Rebel took the grant until it hid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ScramblerSteps {
    pub(crate) hid_before: bool,
    pub(crate) spared: bool,
    pub(crate) hid_ticks: u64,
}

/// A disabling power's play's steps (09-zero-hour.md, A leaflet's and a pulse's ends disable):
/// whether the unit of a kind it spares went without the disable, and the ticks after the struck
/// unit took it until it ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DisableSteps {
    pub(crate) spared: bool,
    pub(crate) held_ticks: u64,
}

/// The Spectre Gunship's play's steps (09-zero-hour.md, The Spectre Gunship is a run that orbits):
/// the gunships it sent, the ticks it circled for, whether it flew off on the tick its circle
/// ended, whether its first look fell on a tick its look's interval divides, its gun aimed the tick
/// after it, player 2's units it killed, and the whole life its shells took of player 2's command
/// center.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GunshipSteps {
    pub(crate) gunships: usize,
    pub(crate) circled_ticks: u64,
    pub(crate) departed_on_time: bool,
    pub(crate) first_look: bool,
    pub(crate) killed: usize,
    pub(crate) shelled_life: i64,
}

/// A unit power's play's steps (04-capabilities/actions.md, A spawn may count and scatter): the
/// units it spawned, whether each stood at least `GAP` from the others on the ground, whether each
/// stood on the ground as it spawned, and the whole meters on the ground from its aim to the
/// nearest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SpawnSteps {
    pub(crate) spawned: usize,
    pub(crate) apart: bool,
    pub(crate) grounded: bool,
    pub(crate) near_m: i64,
}

/// The Sneak Attack play's steps: whether its start stood at its aim, the milliseconds from the
/// tick its start stood to the tick its tunnel stood, and whether the tunnel stood where the start
/// did (04-capabilities/production.md, A start becomes its tunnel).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ConstructSteps {
    pub(crate) at_aim: bool,
    pub(crate) lived_ms: u64,
    pub(crate) in_place: bool,
}

/// A weapon of the Technical the salvage play tells apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TechnicalWeapon {
    MachineGun,
    Cannon,
    Rockets,
}

/// The garrison play's steps (04-capabilities/interaction.md, A building takes its riders'
/// side; 04-capabilities/combat.md, A container's modifier holds on its riders;
/// 04-capabilities/interaction.md, A container's fall hurts its riders): its ticks; whether the
/// building turned its Rebels' player's; whether the Ranger took their fire before it fired;
/// whether the Rebels left at the building's share of life of leaving or below, while it stood; and
/// whether it stood free once they left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GarrisonSteps {
    pub(crate) ticks: GarrisonTicks,
    pub(crate) turned: bool,
    pub(crate) first: bool,
    pub(crate) held: bool,
    pub(crate) freed: bool,
}

/// The ticks of the garrison play's steps no closed form gives, each from its order: the Rebels'
/// garrison, the Ranger's first hit, from its attack, and the Rebels' leave, from the Crusaders'
/// attack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GarrisonTicks {
    pub(crate) garrisoned: u64,
    pub(crate) outranged: u64,
    pub(crate) left: u64,
}

/// The science play's steps (04-capabilities/progression.md, A science is a perk of a player): how
/// many Paladins the war factory queued or made before the player held their science, the points
/// left once it is learned, and the ticks the Paladin took from its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ScienceSteps {
    pub(crate) queued_before: usize,
    pub(crate) points: u32,
    pub(crate) paladin: u64,
}

/// The ticks of the jet play's steps no closed form gives, each from the one before: the Raptor's
/// train, from its order; its takeoff, from its order to fly over the target; its flight there;
/// its first hit, from its attack's order; its way home;
/// its landing, at its place; and its reload; and the target's lowest life through them, as a
/// worker repairs it after the strikes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct JetTicks {
    pub(crate) trained: u64,
    pub(crate) took_off: u64,
    pub(crate) over: u64,
    pub(crate) hit: u64,
    pub(crate) home: u64,
    pub(crate) parked: u64,
    pub(crate) reloaded: u64,
    pub(crate) target_life: i64,
}

/// How the alliance play's 2v2 stood: of each ally's units as the match starts, how many the
/// allies' team saw and how many it held; the hits the allies dealt each other, and the enemies,
/// until it ended or its limit passed; and the tick it ended, its result and each player's score,
/// if it did (08-sessions.md, A player slot's team is the host's pick; 04-capabilities/games.md, A
/// player's tallies are the mode's).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AllianceEnd {
    pub(crate) seen: [[usize; 2]; 2],
    pub(crate) ally_hits: u64,
    pub(crate) enemy_hits: u64,
    pub(crate) ended: Option<u64>,
    pub(crate) result: Option<MatchResult>,
    pub(crate) scores: Vec<FinalScore>,
}

/// How the skirmish AI play's bots stood after its time: the ms each bot's first wave reached an
/// enemy, by player slot, none for a bot whose wave did not in the time; how many units of each
/// type each held,
/// each whole and alive, by the type's name; the most operations one think ran; what each bot's
/// orders dropped (09-zero-hour.md, Three levels); and the time from GLA's barracks' death until
/// it held one whole again, its hole's first site killed, and how many GLA held of each type a
/// minute later (09-zero-hour.md, A hole holds its entry).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SkirmishAiBases {
    pub(crate) first_waves: Vec<FirstWave>,
    pub(crate) held: Vec<BTreeMap<String, usize>>,
    pub(crate) think_ops: u64,
    pub(crate) drops: Vec<BotDrops>,
    pub(crate) rebuild_ms: u64,
    pub(crate) rebuilt: BTreeMap<String, usize>,
}

/// When a bot's first wave reached an enemy: its ms, none for a wave that did not in the play's
/// time, a table of its own as a TOML array holds no none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FirstWave {
    pub(crate) ms: Option<u64>,
}

/// What the sides play measured as its match started: how many units each side's player owns, by
/// its side's name, of the sides that own any, how many the neutral side holds, and how the
/// person's side regards each other side, by its name (campaign.md, A side is a player of its own
/// team).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SidesSteps {
    pub(crate) units: BTreeMap<String, usize>,
    pub(crate) neutral: usize,
    pub(crate) regards: BTreeMap<String, Relation>,
    pub(crate) opening: MissionOpening,
}

/// How a mission play went (campaign.md, A mission ends by its scripts): the time of each of its
/// steps in ms of the match, in its order, the first when the intro gave the person the input
/// and the last when the scripts gave the person the victory.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct MissionSteps(Vec<MissionStep>);

/// A step of a mission play, named by the play, and its time in ms of the match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MissionStep {
    pub(crate) step: String,
    pub(crate) ms: u64,
}

impl MissionSteps {
    /// Appends `step`, reached at `ms`.
    pub(crate) fn push(&mut self, step: &str, ms: u64) {
        self.0.push(MissionStep {
            step: step.to_owned(),
            ms,
        });
    }
}

/// What a mission's scripts play and show in its opening, in order: its speeches, its other sounds,
/// the pieces of music it sets, `silence` for none, the captions it shows, how many marks it makes
/// on the minimap (campaign.md, The campaign's cues are named by the mode once), how many times it
/// shakes the view (03-game-scripting.md, A script shakes the view), and how many changes it makes
/// to the camera (campaign.md, A scene's camera is converted to meters and degrees).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MissionOpening {
    pub(crate) speeches: Vec<String>,
    pub(crate) sounds: Vec<String>,
    pub(crate) music: Vec<String>,
    pub(crate) captions: Vec<String>,
    pub(crate) marks: usize,
    pub(crate) shakes: usize,
    pub(crate) camera: u64,
}

/// How GLA's tunnel guard played: how many rode its tunnels as America's army set out, the ms
/// until the first left, if one did, the fewest that rode while the army was about, how many
/// rode at the play's end, and what GLA's orders dropped (09-zero-hour.md, A tunnel guard waits
/// inside).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TunnelGuardSteps {
    pub(crate) inside: usize,
    pub(crate) first_out_ms: Option<u64>,
    pub(crate) least: usize,
    pub(crate) back: usize,
    pub(crate) drops: BotDrops,
}

/// A player's row of the score screen as its match ends: its units built, lost and destroyed, its
/// buildings built, lost and destroyed, and its money earned, as the rules package's tallies
/// name them, and the score they weigh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FinalScore {
    pub(crate) counts: [i64; 7],
    pub(crate) score: i64,
}

impl FinalScore {
    /// The names of the rules package's tallies, in the order of a row's counts.
    pub(crate) const TALLIES: [&str; 7] = [
        "units_built",
        "units_lost",
        "units_destroyed",
        "buildings_built",
        "buildings_lost",
        "buildings_destroyed",
        "money_earned",
    ];
}

/// The aircraft play's steps no closed form gives: the Aurora's, the Comanche's and the Helix's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AircraftTicks {
    pub(crate) aurora: AuroraTicks,
    pub(crate) comanche: ComancheTicks,
    pub(crate) helix: HelixTicks,
}

/// The Aurora's steps, each from the one before: its train, from its order; its flight until its
/// team sees its target; its first hit, from its attack's order; its way home; and its fall to
/// its target's guns; its speed at its fastest from its attack's order to its way home, at its
/// attack's drive, and as it turns home, at its home's; its life then, which the guns' shots
/// behind it spared; and its target's lowest life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AuroraTicks {
    pub(crate) trained: u64,
    pub(crate) seen: u64,
    pub(crate) hit: u64,
    pub(crate) home: u64,
    pub(crate) down: u64,
    pub(crate) run_speed: i64,
    pub(crate) home_speed: i64,
    pub(crate) run_life: i64,
    pub(crate) target_life: i64,
}

/// The Comanche's steps, each from the one before: its first wound, from the Avenger's order to
/// fire; its landing at its airfield, from its order to dock there; its heal; and its lift.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ComancheTicks {
    pub(crate) hurt: u64,
    pub(crate) landed: u64,
    pub(crate) healed: u64,
    pub(crate) lifted: u64,
}

/// The Helix's steps, each from the one before: its research of its bomb, from its order; the
/// bomb's recharge, which the research starts; the bomb's drop, from its cast's order; and its
/// burst; and the life the bombed Crusader keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HelixTicks {
    pub(crate) researched: u64,
    pub(crate) ready: u64,
    pub(crate) dropped: u64,
    pub(crate) burst: u64,
    pub(crate) crusader_life: i64,
}

/// The supply play's steps: the ticks of the power plant and the supply center, each from its
/// order to its whole building, and the money left; and each of the free truck's first
/// `DELIVERIES` deliveries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SupplySteps {
    pub(crate) built: [u64; 2],
    pub(crate) built_money: i64,
    pub(crate) deliveries: [SupplyDelivery; DELIVERIES],
}

/// A delivery: its tick, counted from the supply center's completion, and the money after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SupplyDelivery {
    pub(crate) ticks: u64,
    pub(crate) money: i64,
}

/// The ticks of the supply play's steps no closed form gives: each building's, and each
/// delivery's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SupplyTicks {
    pub(crate) built: [u64; 2],
    pub(crate) deliveries: [u64; DELIVERIES],
}

/// The ticks of the defense play's steps no closed form gives: the power plant's and the Gattling
/// Cannon's, and from the bot dozer's order to its first damage, which the cannon deals ordered
/// nothing, and to its death.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DefenseTicks {
    pub(crate) built: [u64; 2],
    pub(crate) hit: u64,
    pub(crate) death: u64,
}

/// The power play's steps (09-zero-hour.md, A disabled unit is the rules package's): the ticks each
/// of its four buildings took, and whether its first Patriot battery stood disabled after each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PowerSteps {
    pub(crate) built: [u64; 4],
    pub(crate) disabled: [bool; 4],
}

/// The shield play's steps (04-capabilities/combat.md, A type may defend with a weapon of
/// its own): the Tank Hunter's missiles the Avenger faced, and those the Paladin faced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ShieldSteps {
    pub(crate) avenger: ShotDown,
    pub(crate) paladin: ShotDown,
}

/// How many steered missiles a defender faced, and how many of them it shot down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ShotDown {
    pub(crate) launched: usize,
    pub(crate) downed: usize,
}

/// The ticks of the missile play's steps no closed form gives: the barracks' and the Tank
/// Hunter's, and from the bot dozer's order to the first steered missile, which the hunter fires
/// ordered nothing, to the dozer's first damage, and to its death.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MissileTicks {
    pub(crate) built: u64,
    pub(crate) trained: u64,
    pub(crate) shot: u64,
    pub(crate) hit: u64,
    pub(crate) death: u64,
}

/// The ticks of the skirmish's steps no closed form gives: the barracks', from its order to its
/// whole building, its dozer's drive round the command center's box to the site among them; each
/// of the factory's chain's; and the fight's, from the attack's order to the first shell's launch,
/// to the first damage to the bot's command center, and to its death.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SkirmishTicks {
    pub(crate) barracks: u64,
    pub(crate) factory: [u64; 3],
    pub(crate) strategy_center: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) shot: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) hit: Option<u64>,
    pub(crate) fight: u64,
}

/// How many weapons the import converts from every starting weapon set, how many it drops for each
/// cause, in the order of `WeaponDropCause::ALL`, how many armors and damage kinds it writes, and
/// how many unit types' objects it gives no life, or a life that starts below its most, how many
/// live twice (04-capabilities/combat.md, A type may live twice), how many weapons prefer a
/// target, how many lose the preference of a kind of no tag, how many unit
/// types answer an ally's call, how many fire pulses at their place and how many of those
/// pulses fire on while their object attacks, how many flame sets aflame and how many burn by no
/// number the engine holds, how many answer calls for help and how many lose their answer, and
/// how many throw decoys and how many countermeasures it drops for each cause, in the order of
/// `DecoyDropCause::ALL` (04-capabilities/combat.md, An attack may ask for help;
/// 04-capabilities/actions.md, A type may throw decoys; 04-capabilities/combat.md, A
/// type may fire at its place;
/// 04-capabilities/combat.md, A type answers the damage it takes; 09-zero-hour.md, The import
/// converts what the choice and the answer read; 09-zero-hour.md, Life is the original's;
/// 09-zero-hour.md, A weapon converts when it hits one target at once; 09-zero-hour.md, The import
/// converts shells, splash, scatter, pitch, turrets and slow weapons).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display(
    "{weapons} weapons, dropped {:?}, {armors} armors, {kinds} damage kinds, {unliving} unliving, {wounded} wounded, {second_lives} of a second life, {preferring} preferring, {unpreferred} unpreferred, {retaliating} retaliating, {pulsing} pulsing, {exclusive} exclusive, {flammable} flammable, {unflammable} unflammable, {assisting} assisting, {unassisting} unassisting, {decoying} decoying, undecoyed {:?}",
    dropped,
    undecoyed
)]
#[serde(deny_unknown_fields)]
pub(crate) struct FoughtCounts {
    pub(crate) weapons: usize,
    pub(crate) dropped: CauseCounts<{ WeaponDropCause::ALL.len() }>,
    pub(crate) armors: usize,
    pub(crate) kinds: usize,
    pub(crate) unliving: usize,
    pub(crate) wounded: usize,
    pub(crate) second_lives: usize,
    pub(crate) preferring: usize,
    pub(crate) unpreferred: usize,
    pub(crate) retaliating: usize,
    pub(crate) pulsing: usize,
    pub(crate) exclusive: usize,
    pub(crate) flammable: usize,
    pub(crate) unflammable: usize,
    pub(crate) assisting: usize,
    pub(crate) unassisting: usize,
    pub(crate) decoying: usize,
    pub(crate) undecoyed: CauseCounts<{ DecoyDropCause::ALL.len() }>,
}

/// How many unit types the import makes movers of each appearance, treads, two legs, four wheels, a
/// motorcycle, a hover and wings, how many of them a hurt slows, how many modifiers the hurts
/// share, how many wheels turn at the world's bound, of a locomotor of no `MinTurnSpeed`, how many
/// push themselves out of no cell, as a dozer and a flier do not, and how many drive by an attack's
/// or a way home's set (04-capabilities/navigation.md, Each appearance moves as its mover;
/// 04-capabilities/stats.md, A hurt type may hold a modifier; 04-capabilities/navigation.md, A
/// mover may drive by its sortie's locomotor).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display(
    "movers {:?}, {hurt} hurt, {modifiers} hurt modifiers, {unturning} wheels of no turning speed, {uncorrected} uncorrected, {sets} of drive sets",
    movers
)]
#[serde(deny_unknown_fields)]
pub(crate) struct DrivenCounts {
    pub(crate) movers: [usize; 6],
    pub(crate) hurt: usize,
    pub(crate) modifiers: usize,
    pub(crate) unturning: usize,
    pub(crate) uncorrected: usize,
    pub(crate) sets: usize,
}

/// How many docks become nodes, supply centers drop-offs, how many nodes and drop-offs drive their
/// gatherers through (09-zero-hour.md, The import gives a dock's drive), how many gatherers become
/// gathers and hackers hacks, and how many supply modules, or parts of one, the import drops for
/// each cause, in the order of `SupplyDropCause::ALL` (09-zero-hour.md, A box is money;
/// 09-zero-hour.md, A hack is a channel with no end).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display(
    "{nodes} nodes, {drop_offs} drop-offs, driven {:?}, {gathers} gathers, {hacks} hacks, dropped \
     {:?}",
    driven,
    dropped
)]
#[serde(deny_unknown_fields)]
pub(crate) struct SuppliedCounts {
    pub(crate) nodes: usize,
    pub(crate) drop_offs: usize,
    pub(crate) driven: [usize; 2],
    pub(crate) gathers: usize,
    pub(crate) hacks: usize,
    pub(crate) dropped: CauseCounts<{ SupplyDropCause::ALL.len() }>,
}

/// How many unit types the import makes transports, of an `enter` that counts its riders' sizes,
/// garrisons, of one that counts each rider one, and parachutes, of one that lands; how many
/// garrisons fire from their points; how many types ride; and how many contain modules, or parts
/// of one, it drops for each cause, in the order of `ContainDropCause::ALL`
/// (04-capabilities/interaction.md, A container says who rides).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display(
    "{transports} transports, {garrisons} garrisons, {parachutes} parachutes, {fire_points} of fire \
     points, {riders} riders, dropped {:?}",
    dropped
)]
#[serde(deny_unknown_fields)]
pub(crate) struct ContainedCounts {
    pub(crate) transports: usize,
    pub(crate) garrisons: usize,
    pub(crate) parachutes: usize,
    pub(crate) fire_points: usize,
    pub(crate) riders: usize,
    pub(crate) dropped: CauseCounts<{ ContainDropCause::ALL.len() }>,
}

/// How many unit types are pickups and how many run death actions; and how many crates, crate
/// templates or parts of one it drops for each cause, in the order of `CrateDropCause::ALL`
/// (09-zero-hour.md, A crate object is a pickup).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display("{pickups} pickups, {dying} dying, dropped {:?}", dropped)]
#[serde(deny_unknown_fields)]
pub(crate) struct CrateCounts {
    pub(crate) pickups: usize,
    pub(crate) dying: usize,
    pub(crate) dropped: CauseCounts<{ CrateDropCause::ALL.len() }>,
}

/// How many unit types hide, how many of those once camouflaged, how many detect, and how many of
/// those within a range of their own; and how many stealths or detectors it drops for each cause,
/// in the order of `StealthDropCause::ALL` (09-zero-hour.md, A `StealthUpdate` is a stealth).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display(
    "{stealthy} stealthy, {camouflaged} camouflaged, {detectors} detectors, {ranged} ranged, \
     dropped {:?}",
    dropped
)]
#[serde(deny_unknown_fields)]
pub(crate) struct StealthCounts {
    pub(crate) stealthy: usize,
    pub(crate) camouflaged: usize,
    pub(crate) detectors: usize,
    pub(crate) ranged: usize,
    pub(crate) dropped: CauseCounts<{ StealthDropCause::ALL.len() }>,
}

/// How many unit types regenerate as a base's building, while not struck, how many heal
/// themselves or the units round them by a heal of the life pool's regen, how many heal their
/// riders by a share of their most life, how many of those heal them whole, how many repair, how
/// many of those search as they stand idle, and how many dock units to mend them, and of those
/// how many at a point of their own; and how many heals it drops for each cause, in the order of
/// `HealDropCause::ALL` (09-zero-hour.md, The import converts every heal of a unit).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display(
    "{regenerating} regenerating, {healing} healing, {rider_healing} healing riders, \
     {whole_healing} whole, {repairing} repairing, {searching} searching, {docking} docking, \
     {pointed} at a point, dropped {:?}",
    dropped
)]
#[serde(deny_unknown_fields)]
pub(crate) struct HealCounts {
    pub(crate) regenerating: usize,
    pub(crate) healing: usize,
    pub(crate) rider_healing: usize,
    pub(crate) whole_healing: usize,
    pub(crate) repairing: usize,
    pub(crate) searching: usize,
    pub(crate) docking: usize,
    pub(crate) pointed: usize,
    pub(crate) dropped: CauseCounts<{ HealDropCause::ALL.len() }>,
}

/// How many particle systems and effect lists the import converts, how many textures the systems
/// draw; how many actions name a fire effect and a hit effect, how many unit looks a trail, an end
/// and a death effect, how many look states a weapon slot's fire bone, and how many unit looks
/// play effects by their damage's stages and how many spread systems over their nodes; and how many
/// systems and lists it drops one or more parts of for each cause, in the order of
/// `EffectDropCause::ALL` (09-zero-hour.md, Particles and effects; 02-engine-core.md, A look plays
/// effects by its unit's damage).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display(
    "{systems} systems, {lists} lists, {textures} textures, {fires} fires, {hits} hits, \
     {trails} trails, {ends} ends, {deaths} deaths, {bones} states of fire bones, {staged} \
     staged, {spreading} spreading, dropped {:?}",
    dropped
)]
#[serde(deny_unknown_fields)]
pub(crate) struct EffectCounts {
    pub(crate) systems: usize,
    pub(crate) lists: usize,
    pub(crate) textures: usize,
    pub(crate) fires: usize,
    pub(crate) hits: usize,
    pub(crate) trails: usize,
    pub(crate) ends: usize,
    pub(crate) deaths: usize,
    pub(crate) bones: usize,
    pub(crate) staged: usize,
    pub(crate) spreading: usize,
    pub(crate) dropped: CauseCounts<{ EffectDropCause::ALL.len() }>,
}

/// How many actions the import gives an icon, a key and a cursor's radius, how many unit looks
/// place buttons on their panels and how many buttons they place, how many commands the grid gives
/// an icon, and how many buttons it drops or shows in part for each cause, in the order of
/// `PanelDropCause::ALL` (02-engine-core.md, A look places its buttons; 02-engine-core.md, An aimed
/// action shows its radius).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display(
    "{icons} icons, {keys} keys, {cursors} cursors, {panels} panels, {places} places, \
     {commands} commands, dropped {:?}",
    dropped
)]
#[serde(deny_unknown_fields)]
pub(crate) struct PanelCounts {
    pub(crate) icons: usize,
    pub(crate) keys: usize,
    pub(crate) cursors: usize,
    pub(crate) panels: usize,
    pub(crate) places: usize,
    pub(crate) commands: usize,
    pub(crate) dropped: CauseCounts<{ PanelDropCause::ALL.len() }>,
}

/// How many layouts the end's screens draw, how many windows they hold, how many of them show a
/// text of the package's, how many rows the score screen fills, how many factions' icons its rows
/// show, how many sides it sums a mission's players by, and how many windows of every layout the
/// import drops or draws in part for each cause, in the order of `WindowDropCause::ALL`
/// (09-zero-hour.md, A layout converts what the client draws).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display(
    "{layouts} layouts, {windows} windows, {labels} labels, {rows} rows, {icons} icons, \
     {sides} sides, dropped {:?}",
    dropped
)]
#[serde(deny_unknown_fields)]
pub(crate) struct EndCounts {
    pub(crate) layouts: usize,
    pub(crate) windows: usize,
    pub(crate) labels: usize,
    pub(crate) rows: usize,
    pub(crate) icons: usize,
    pub(crate) sides: usize,
    pub(crate) dropped: CauseCounts<{ WindowDropCause::ALL.len() }>,
}

/// How many layouts the shell draws, how many windows they hold, how many of them show a text of
/// the package's, how many drop-downs its main menu shows one at a time, how many of its
/// buttons have an action, how many rows its skirmish's factions, its colors and its starting
/// money hold, how many maps its setup offers, how many of those have a picture, and how many
/// settings its options' sliders set (09-zero-hour.md, Zero Hour's main menu is its own;
/// 09-zero-hour.md, Zero Hour's skirmish setup is its own; 09-zero-hour.md, Zero Hour's options are
/// its own).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display(
    "{layouts} layouts, {windows} windows, {labels} labels, {menus} menus, {buttons} buttons, \
     {factions} factions, {colors} colors, {money} starting moneys, {maps} maps, \
     {pictures} pictures, {sliders} sliders, {lobby} lobby windows"
)]
#[serde(deny_unknown_fields)]
pub(crate) struct ShellCounts {
    pub(crate) layouts: usize,
    pub(crate) windows: usize,
    pub(crate) labels: usize,
    pub(crate) menus: usize,
    pub(crate) buttons: usize,
    pub(crate) factions: usize,
    pub(crate) colors: usize,
    pub(crate) money: usize,
    pub(crate) maps: usize,
    pub(crate) pictures: usize,
    pub(crate) sliders: usize,
    /// The windows the lobby binds, those of the chosen session's among them.
    pub(crate) lobby: usize,
}

/// How many sounds the import converts, how many effect lists, actions' fires and looks name
/// them, how many files the sounds and the music play, how many playlists the music holds, and how
/// many events it drops or plays in part for each cause, in the order of `SoundDropCause::ALL`
/// (02-engine-core.md, An event is the game's, as data).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display(
    "{sounds} sounds, {lists} lists, {fires} fires, {voiced} voiced looks, {files} files, \
     {tracks} tracks, {playlists} playlists, dropped {:?}",
    dropped
)]
#[serde(deny_unknown_fields)]
pub(crate) struct SoundCounts {
    pub(crate) sounds: usize,
    pub(crate) lists: usize,
    pub(crate) fires: usize,
    pub(crate) voiced: usize,
    pub(crate) files: usize,
    pub(crate) tracks: usize,
    pub(crate) playlists: usize,
    pub(crate) dropped: CauseCounts<{ SoundDropCause::ALL.len() }>,
}

/// How many factions the import gives a skirmish AI, how many structures their build lists hold,
/// how many scripts, of them in groups, and teams they hold, and how many names of the original's
/// it drops or keeps unconverted for each cause, in the order of `SkirmishDropCause::ALL`
/// (09-zero-hour.md, A script keeps its parts and its parameters by type).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display(
    "{factions} factions, {structures} structures, {scripts} scripts, {grouped} grouped, \
     {groups} groups, {teams} teams, dropped {:?}",
    dropped
)]
#[serde(deny_unknown_fields)]
pub(crate) struct SkirmishAiCounts {
    pub(crate) factions: usize,
    pub(crate) structures: usize,
    pub(crate) scripts: usize,
    pub(crate) grouped: usize,
    pub(crate) groups: usize,
    pub(crate) teams: usize,
    pub(crate) dropped: CauseCounts<{ SkirmishDropCause::ALL.len() }>,
}

/// How many maps the import writes a file of scripts for, how many scripts they hold, of them in
/// groups, how many groups, conditions and actions, and how many parts of the original's it drops
/// for each cause, in the order of `MapScriptDropCause::ALL` (09-zero-hour.md, A map's scripts run
/// as its mode's).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display(
    "{maps} maps, {scripts} scripts, {grouped} grouped, {groups} groups, {conditions} conditions, \
     {actions} actions, dropped {:?}",
    dropped
)]
#[serde(deny_unknown_fields)]
pub(crate) struct MapScriptCounts {
    pub(crate) maps: usize,
    pub(crate) scripts: usize,
    pub(crate) grouped: usize,
    pub(crate) groups: usize,
    pub(crate) conditions: usize,
    pub(crate) actions: usize,
    pub(crate) dropped: CauseCounts<{ MapScriptDropCause::ALL.len() }>,
}

/// How many trains and builds the import converts from every command set, how many unit types it
/// gives a sale, how many buttons it drops for each cause, in the order of `ButtonDropCause::ALL`
/// (09-zero-hour.md, Every command set's trains and builds are imported), how many powers it
/// converts to casts, how many power buttons it drops for each cause, in the order of
/// `PowerDropCause::ALL` (09-zero-hour.md, A power is a cast of its building), how many unit types
/// rebuild, and how many holes, or parts of one, it drops for each cause, in the order of
/// `HoleDropCause::ALL` (04-capabilities/production.md, A hole rebuilds its building).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display(
    "{trains} trains, {builds} builds, {sells} sales, dropped {:?}, {casts} casts, dropped {:?}, \
     {rebuilds} rebuilds, dropped {:?}",
    dropped,
    powers_dropped,
    holes_dropped
)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProducedCounts {
    pub(crate) trains: usize,
    pub(crate) builds: usize,
    pub(crate) sells: usize,
    pub(crate) dropped: CauseCounts<{ ButtonDropCause::ALL.len() }>,
    pub(crate) casts: usize,
    pub(crate) powers_dropped: CauseCounts<{ PowerDropCause::ALL.len() }>,
    pub(crate) rebuilds: usize,
    pub(crate) holes_dropped: CauseCounts<{ HoleDropCause::ALL.len() }>,
}

/// How many researches the import converts from every command set, how many upgrade entries its
/// unit types hold, and how many modules and objects of sets it drops for each cause, in the order
/// of `UpgradeDropCause::ALL` (09-zero-hour.md, Zero Hour's upgrade flags are tags and stats).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display("{researches} researches, {entries} entries, dropped {:?}", dropped)]
#[serde(deny_unknown_fields)]
pub(crate) struct UpgradedCounts {
    pub(crate) researches: usize,
    pub(crate) entries: usize,
    pub(crate) dropped: CauseCounts<{ UpgradeDropCause::ALL.len() }>,
}

/// How many ground quads, overlays, decal triangles, texture copies and border wraps a terrain
/// file holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TerrainDrawn {
    pub(crate) quads: usize,
    pub(crate) counts: TerrainCounts,
}

/// The fingerprints of an import: the imported package's and the rules package's, which a run
/// on Linux and a run on macOS give alike (09-zero-hour.md, One reproducible package;
/// 09-zero-hour.md, Fixtures in the tests, the install on request).
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[display("the fingerprints {game} and rules {rules}")]
#[serde(deny_unknown_fields)]
pub(crate) struct Fingerprints {
    pub(crate) game: PackageFingerprint,
    pub(crate) rules: PackageFingerprint,
}

impl ProductionSteps {
    /// The steps with the barracks' ticks `barracks_ticks`: the dozer's 5 s and its door's opening,
    /// and the ranger's 5 s, of a barracks of no door, the order's tick among them, each at half
    /// speed, as a player of no power and no use builds (04-capabilities/production.md, The speed
    /// by the ratio), and the money after each.
    pub(crate) const fn expected(barracks_ticks: u64) -> Self {
        Self {
            dozer_ticks: 2 * 5 * HZ + CENTER_OPENING,
            barracks_ticks,
            ranger_ticks: 2 * 5 * HZ,
            money: PRODUCTION_MONEY,
        }
    }
}

impl SupplySteps {
    /// The steps of `ticks`: the money after the buildings, and each delivery paying a truck's
    /// load.
    pub(crate) fn expected(ticks: SupplyTicks) -> Self {
        let mut paid = SUPPLY_MONEY;
        Self {
            built: ticks.built,
            built_money: SUPPLY_MONEY,
            deliveries: ticks.deliveries.map(|ticks| {
                paid += TRUCK_LOAD;
                SupplyDelivery { ticks, money: paid }
            }),
        }
    }

    /// Its ticks no closed form gives.
    pub(crate) fn ticks(&self) -> SupplyTicks {
        SupplyTicks {
            built: self.built,
            deliveries: self.deliveries.map(|delivery| delivery.ticks),
        }
    }
}

impl CombatSteps {
    /// The steps of `ticks` when the Comanche attacks the Rebel and the Scorpion with the weapons
    /// of the slots `weapons`, each Crusader walks back to the point it left, and the driven one
    /// fires as it drives and stops at its goal.
    pub(crate) const fn expected(ticks: CombatTicks, weapons: [u8; 2]) -> Self {
        Self {
            ticks,
            weapons,
            strays: [Num::ZERO; 2],
            drove: true,
            left: Num::ZERO,
        }
    }
}

impl OrdersSteps {
    /// The radii of its body each unit steps on a scatter, the rules package's `[scatter]`.
    const SCATTER_RADII: i64 = 4;

    /// The beacons a player holds at once, `MaxBeaconsPerPlayer` of the first playable template.
    const BEACONS_MOST: usize = 3;

    /// The steps of `ticks` when two Crusaders of bodies of `radius` scatter along their line, each
    /// by its radii, so they stand twice that farther apart; a path ends at its last point; a
    /// shot at the ground keeps its aim; a formation and a guard hold; and a player holds its most
    /// beacons of one more placed, which its team alone sees, until it removes them.
    pub(crate) fn expected(ticks: OrdersTicks, radius: Num) -> Self {
        Self {
            ticks,
            spread: radius * Num::int(2 * Self::SCATTER_RADII),
            radius,
            walked: true,
            left: Num::ZERO,
            aimed: true,
            formed: true,
            paced: true,
            kept: true,
            broke: true,
            guarding: true,
            beacons: [Self::BEACONS_MOST, Self::BEACONS_MOST, 0, 0],
        }
    }
}

impl TransportSteps {
    /// The steps of `ticks` when a rider fires from inside the Humvee, the Troop Crawler's 8
    /// riders stand out of it as it falls, each hurt by its share, and the Chinook's riders stand
    /// by its goal.
    pub(crate) const fn expected(ticks: TransportTicks) -> Self {
        Self {
            ticks,
            fired_inside: true,
            out: CRAWLER_LOAD,
            hurt: true,
            near: true,
        }
    }
}

impl EntrySteps {
    /// The steps of `ticks` when the first crawler takes its 8 Red Guards back, the Helix its 5
    /// places of the second's 8, and the bunker the 3 left, the crawler and the Overlord standing
    /// still.
    pub(crate) const fn expected(ticks: EntryTicks) -> Self {
        Self {
            ticks,
            riders: [CRAWLER_LOAD, HELIX_PLACES, CRAWLER_LOAD - HELIX_PLACES],
            still: [true; 2],
        }
    }
}

impl RepairSteps {
    /// The steps of `ticks` when the dozer repairs the barracks, the Crusader docks and the Ranger
    /// rides in the barracks.
    pub(crate) const fn expected(ticks: RepairTicks) -> Self {
        Self {
            ticks,
            held: true,
            docked: true,
            rode: true,
        }
    }
}

impl SetsSteps {
    /// The play's measures: a Red Guard's machine gun's 1000 ms between shots, 30 ticks alone and
    /// 30 / 1.5 = 20 in its horde, whose bonus is 150 % of its rate; no lock before the upgrade;
    /// and the rifle, the flash bang, then the rifle.
    pub(crate) const fn expected() -> Self {
        Self {
            periods: [20, 30],
            early: false,
            fired: [
                Some(RangerWeapon::Rifle),
                Some(RangerWeapon::FlashBang),
                Some(RangerWeapon::Rifle),
            ],
        }
    }
}

impl LineSteps {
    /// The play's measures: blocked where it stood, so walked on, and struck once its line
    /// cleared.
    pub(crate) const fn expected() -> Self {
        Self {
            blocked: true,
            walked: true,
            clear: true,
            struck: true,
        }
    }
}

impl CrushSteps {
    /// The play's measures: each Rebel crushed.
    pub(crate) const fn expected() -> Self {
        Self { crushed: [true; 2] }
    }
}

impl FenceSteps {
    /// The play's measures: the fence stood, fell to its side, and the Crusader crossed.
    pub(crate) const fn expected() -> Self {
        Self {
            standing: true,
            felled: true,
            sideways: true,
            crossed: true,
        }
    }
}

impl WallSteps {
    /// The play's measures: the wall keeps a fortress wall's 2000, and its arch stands.
    pub(crate) const fn expected() -> Self {
        Self {
            wall_life: Some(2000),
            arch_stands: true,
        }
    }
}

impl LightningSteps {
    /// The play's measures: each sound at 200 % of its own volume, as the rain's first script
    /// sets them in the first tick; the first flash in tick 396, as the script's stream draws 13
    /// s for the first lightning, 390 frames, which expire in tick 391 (09-zero-hour.md, A timer
    /// is a counter that counts down), and 5 frames to the bout's first flash; its fade, the
    /// original's `f32` of 0.6, 10066330 / 2²⁴, falling to 0 over a rise of 1 frame, a hold of 2
    /// and a fall of 2; and the 2 flashes the stream draws for the bout.
    pub(crate) fn expected() -> Self {
        Self {
            volumes: vec![Num::int(2); 3],
            first_flash: 396,
            fade: Some(MatchFade {
                blend: FadeBlend::Add,
                from: Num::from_bits(10_066_330),
                to: Num::ZERO,
                rise: 1,
                hold: 2,
                fall: 2,
                start: Tick::new(396),
            }),
            flashes: 2,
        }
    }
}

impl DockSteps {
    /// The play's measures: each set value as the money of whole boxes of 75, 20,000 as
    /// `ceil(20,000 / 75)` = 267 boxes, 20,025, and 40,000 as 534, 40,050.
    pub(crate) const fn expected() -> Self {
        Self {
            amounts: [Some(20_025), Some(20_025), Some(40_050), Some(40_050)],
        }
    }
}

impl ToxinSteps {
    /// The play's measures: each Ranger poisoned and killed, and one field, in whose tick the
    /// second Ranger, 70 from the warhead past its splash's outer ring of 60, took only the
    /// field's first pulse, 2 of its 180.
    pub(crate) const fn expected() -> Self {
        let struck = PoisonStrike {
            poisoned: true,
            killed: true,
        };
        Self {
            stream: struck,
            fields: 1,
            life: Some(178),
            field: struck,
            sweep: SweepSteps {
                taken: true,
                cleaned: 1,
                left: 0,
            },
        }
    }
}

impl StealthSteps {
    /// The play's measures: Kell hidden, and so not struck, until the drone detects him, then
    /// seen though he hides, and struck.
    pub(crate) const fn expected() -> Self {
        Self {
            hidden: true,
            struck_hidden: false,
            detected: true,
            struck: true,
        }
    }
}

impl PathSteps {
    /// The play's measures: the war factory on the first point of its line whose ground rises
    /// two steps under its box, at `x = 700`, from 62 to 64; its site lowers the samples under it
    /// above their mean, rounded half up, 63, and their neighbours, 53 in all, no closed form
    /// giving their count, so its ground runs from 62 to 63, as `flattenTerrain` lowers it; the
    /// Battlemaster, of a room three cells wide, through the gap of three cells, and the
    /// Overlord, of one five wide, round the plants, as `checkDestination` refuses it the gap;
    /// each at its goal.
    pub(crate) const fn expected() -> Self {
        Self {
            factory_x: 700,
            lowered: 53,
            before: [62, 64],
            after: [62, 63],
            battlemaster: GapDrive {
                through: true,
                off_m: 0,
            },
            overlord: GapDrive {
                through: false,
                off_m: 0,
            },
        }
    }
}

impl HoleSteps {
    /// The play's measures: the hole `GLAHoleBarracks` in the barracks' place, as
    /// `RebuildHoleExposeDie` puts it; the site there `WorkerRespawnDelay`'s 20000 ms after, as
    /// `RebuildHoleBehavior` places it the frame its worker spawns, for nothing, built in twice its
    /// `BuildTime` of 10 s, as `calcTimeToBuild` slows a player of no power to its
    /// `MinLowEnergyProductionSpeed` of half (04-capabilities/production.md, The speed by the
    /// ratio), and the hole gone with it.
    pub(crate) const fn expected() -> Self {
        Self {
            hole: true,
            site_in_place: true,
            rebuild_ms: 20_000,
            build_ms: 20_000,
            paid: 0,
            gone: true,
        }
    }
}

impl CaptureSteps {
    /// The play's measures: the capture refused until the research, ready its power's
    /// `ReloadTime` of 15000 ms after it, as the upgrade's start runs in the research's tick
    /// (04-capabilities/stats.md, A modifier's start may cast an action), then the derrick
    /// America's, paying its `InitialCaptureBonus` of 1000 at once and its `DepositAmount` of 200
    /// its `DepositTiming` of 12000 ms later, as `AutoDepositUpdate` starts its timer again on a
    /// capture.
    pub(crate) const fn expected() -> Self {
        Self {
            refused: true,
            recharge_ms: 15_000,
            captured: true,
            bonus: 1000,
            deposit: 200,
            deposit_ms: 12_000,
        }
    }
}

impl AvengerSteps {
    /// The play's measures: a laser fired.
    pub(crate) const fn expected() -> Self {
        Self { lasers: true }
    }
}

impl WorkerSteps {
    /// The play's measures: the worker's `FastHumanLocomotor` speed of 25, then its
    /// `WorkerShoesLocomotor`'s 30, and its `UpgradedSupplyBoost` of 8; its fake set's tag held,
    /// purged by its own set, and held again, as each set's `RemovesUpgrades` names the other; and
    /// the real barracks in the fake's place.
    pub(crate) const fn expected() -> Self {
        Self {
            speeds: [Num::int(25), Num::int(30)],
            bonus: Num::int(8),
            sets: [true, false, true],
            real: true,
        }
    }
}

impl TunnelSteps {
    /// The play's measures: the worker came out by the second.
    pub(crate) const fn expected() -> Self {
        Self {
            out_by_second: true,
        }
    }
}

impl BikeSteps {
    /// The play's measures: every step held.
    pub(crate) const fn expected() -> Self {
        Self {
            rebel_fired: true,
            changed: true,
            rebel_off: true,
            bombed: Some(1),
            kell_off: true,
        }
    }
}

impl StealSteps {
    /// The Black Lotus's measures: her steal's 1000, of the 50000 each player starts with, from
    /// America to China.
    pub(crate) const BLACK_LOTUS: Self = Self {
        lost: 1000,
        stolen: 1000,
    };

    /// The Cash Hack's measures: the 2000 of a player of its second science, first of its
    /// `UpgradeMoneyAmount`s whose science its player holds, from America to China.
    pub(crate) const CASH_HACK: Self = Self {
        lost: 2000,
        stolen: 2000,
    };
}

impl SpySteps {
    /// The CIA's intelligence's measures: the 3 of China's units its nuclear missile launcher
    /// shows, then each of China's 40 that sees itself, through the tick the spy began and the 900
    /// of its 30 s after, as a modifier holds through its tick and its ticks after.
    pub(crate) const CIA_INTELLIGENCE: Self = Self {
        before: 3,
        spied: 40,
        held: 30 * HZ + 1,
    };
}

impl BountySteps {
    /// The first Cash Bounty's measures: its 5 % of the Ranger's cost of 225, 11.25, rounded up.
    pub(crate) const CASH_BOUNTY: Self = Self { paid: 12 };
}

impl DemolitionsSteps {
    /// The play's measures: every step held.
    pub(crate) const fn expected() -> Self {
        Self {
            terrorist_spent: true,
            ranger_killed: true,
            planted: true,
            van_killed: true,
            disguised: true,
            spared: true,
            revealed: true,
            crusader_struck: true,
        }
    }
}

impl SuperweaponSteps {
    /// The steps of `measures` when the superweapon's slot holds `timer_ms`, its power's
    /// `ReloadTime`, from the tick its base spawns it, and again from its order to fire.
    pub(crate) const fn expected(measures: SuperweaponMeasures, timer_ms: u64) -> Self {
        Self {
            measures,
            timer_ms,
            again_ms: timer_ms,
        }
    }
}

impl FireWallSteps {
    /// The play's steps: a segment 11 ticks after the order within range, as the fire wall starts
    /// within its sweep of 60° of the point, 48.3 m from the Dragon Tank, past the point 20 m
    /// off, as its flames leave 13 m up at its least pitch of −15°; a wall 74.1 m wide a second
    /// later, within the 2 × 48.3 × sin 60° = 83.6 m chord of its whole sweep at that reach; one
    /// 35 ticks after the order past its range, as it
    /// walked 17.3 m of the 60 to its point less its range of 25 and its body's 18.
    pub(crate) const fn expected() -> Self {
        Self {
            near: 11,
            landed: Num::from_bits(809_877_152),
            wide: Num::from_bits(1_243_654_328),
            far: 35,
            walked: Num::from_bits(290_490_195),
        }
    }
}

impl FrenzySteps {
    /// The play's steps: the Red Guard's damage up by `FRENZY_ONE`'s 110%, the `f32` 1.1 less 1,
    /// 0.10000002384185791015625, which is 1,677,722 steps of 2⁻²⁴ exactly; the dozer's, which
    /// may not attack, by none; and the Red Guard's through the marker's `BonusDuration`, 10 s,
    /// 300 ticks, after the tick it landed, as a modifier holds through its tick and its ticks
    /// after.
    pub(crate) const fn expected() -> Self {
        Self {
            raised: Num::from_bits(1_677_722),
            spared: Num::ZERO,
            held_ticks: 10 * HZ,
        }
    }
}

impl ScramblerSteps {
    /// The play's steps: the Rebel, of no camouflage, hid not before; the command center, a
    /// structure, went without the grant; and the Rebel hid its `StealthDelay`, 2.5 s, 75 ticks,
    /// after its last tick without the grant, 74 after the tick it took it, where the original's
    /// grant hides it at once, written down as a loss.
    pub(crate) const fn expected() -> Self {
        Self {
            hid_before: false,
            spared: true,
            hid_ticks: 75 - 1,
        }
    }
}

impl SpawnSteps {
    /// The gap a scatter keeps between its units, `findPositionAround`'s rings' spacing.
    pub(crate) const GAP: Num = Num::int(5);

    /// The Rebel Ambush's steps at its first level: its 4 Rebels, apart, the nearest 23 m from
    /// its aim, on the ring of the radius the caster's stream draws between 20 and 30, as its
    /// first ring stands free on open ground.
    pub(crate) const AMBUSH: Self = Self {
        spawned: 4,
        apart: true,
        grounded: true,
        near_m: 23,
    };

    /// The Spy Drone's steps: its one drone, at its aim.
    pub(crate) const SPY_DRONE: Self = Self {
        spawned: 1,
        apart: true,
        grounded: true,
        near_m: 0,
    };

    /// The cluster mines' steps: the 8 mines `ClusterMinesBomb` lays where it dies, 60 m over
    /// the ground, one at its center and 7 ringing it 2 × 30 = 60 m out, as its
    /// `DistanceAroundObject` of 80 holds one ring of ⌈2π · 60 ÷ 60⌉ = 7, each on the ground under
    /// it, the nearest, at its center, 22 m from the aim, where its cargo plane dropped it and it
    /// fell straight (04-capabilities/actions.md, A minefield may ring a point).
    pub(crate) const CLUSTER_MINES: Self = Self {
        spawned: 8,
        apart: true,
        grounded: true,
        near_m: 22,
    };
}

impl GunshipSteps {
    /// The Spectre Gunship's steps: its one gunship, circling for
    /// `SpectreGunshipDeploymentUpdate`'s `OrbitTime` of 15 s, 450 ticks, then flying off, its
    /// first look on a frame its `HowitzerFiringRate` of 9 frames divides, as
    /// `SpectreGunshipUpdate` counts its frames, killing the dozer it was cast at, and 34 of its
    /// howitzer's shells taking 64 each of the command center beside it, 2176,
    /// `SpectreHowitzerGun`'s 80 at the 80 % `StructureArmorTough` takes of an explosion, as its
    /// wings circle by their locomotor.
    pub(crate) const SPECTRE_GUNSHIP: Self = Self {
        gunships: 1,
        circled_ticks: 15 * HZ,
        departed_on_time: true,
        first_look: true,
        killed: 1,
        shelled_life: 34 * 64,
    };
}

impl DisableSteps {
    /// The Leaflet Drop's steps: China's supply center, a structure, spared, and the Red Guard
    /// disabled through `LeafletContainer`'s `DisabledDuration`, 20 s, 600 ticks, after the tick
    /// it took it, as a modifier holds through its tick and its ticks after.
    pub(crate) const LEAFLET_DROP: Self = Self {
        spared: true,
        held_ticks: 20 * HZ,
    };

    /// The EMP Pulse's steps: America's Ranger, infantry, spared, and the Crusader disabled
    /// through `EMPPulseEffectSpheroid`'s `DisabledDuration`, 30 s, 900 ticks.
    pub(crate) const EMP_PULSE: Self = Self {
        spared: true,
        held_ticks: 30 * HZ,
    };
}

impl ConstructSteps {
    /// Sneak Attack's steps: its start at its aim, its tunnel where it stood after the start's
    /// `LifetimeUpdate` of 5000 ms, 150 ticks at 30 a second.
    pub(crate) const SNEAK_ATTACK: Self = Self {
        at_aim: true,
        lived_ms: 5000,
        in_place: true,
    };
}

impl MinesSteps {
    /// The play's measures: the mines laid, 8 in each of the 13 mine objects of the ring about
    /// the center's body, and one set off.
    pub(crate) const fn expected() -> Self {
        Self {
            laid: 104,
            set_off: true,
        }
    }
}

impl HijackSteps {
    /// The play's measures: the Crusader GLA's, and the Hijacker gone; its experience scale 0,
    /// then Advanced Training's `AddXPScalar` of 1, which it keeps under GLA, which lacks the
    /// research, as an upgrade's module runs once.
    pub(crate) const fn expected() -> Self {
        Self {
            hijacked: true,
            spent: true,
            scales: [Num::ZERO, Num::ONE, Num::ONE],
        }
    }
}

impl DropZoneSteps {
    /// The steps of `ticks` when the plane brings its 6 crates, one a drop, each the zone takes
    /// paying its `MoneyProvided` of 250, 6 × 250 = 1,500 in all, and the next plane enters an
    /// interval of 120 s after the first, as the drop zone's `MinDelay` and `MaxDelay` of
    /// 120,000 ms set it, its run alike.
    pub(crate) const fn expected(ticks: DropZoneTicks) -> Self {
        Self {
            ticks,
            crates: 6,
            paid: 6 * 250,
            again: 120 * HZ,
        }
    }
}

impl DroneSteps {
    /// The steps of `ticks` when the drone welds its Crusader and fires at the Ranger; its fall
    /// frees the research, so the next launches as long after its order as the first; and the next
    /// dies in the tick after its Crusader's death, as a tie that dies with its maker dies in the
    /// next tick's Resolve stage.
    pub(crate) const fn expected(ticks: DroneTicks) -> Self {
        Self {
            ticks,
            welded: true,
            fired: true,
            relaunched: ticks.launched,
            fell: 1,
        }
    }
}

impl PilotSteps {
    /// The play's measures: the Humvee veteran, level 2, as its 100 experience of the
    /// ambulances' 50 each reaches its threshold of 100; its pilot ejected at its level; and the
    /// Crusader raised from level 1 by the pilot's one level past the first.
    pub(crate) const fn expected() -> Self {
        Self {
            humvee_level: 2,
            pilot_level: 2,
            crusader_level: 2,
        }
    }
}

impl SalvageSteps {
    /// The play's measures: each crate where its ambulance died, on the neutral team; and the
    /// machine gun, then the cannon of the first crate level, then the rockets of the second, as
    /// the salvage crate's weapon case draws at its `WeaponChance` of 100 %.
    pub(crate) const fn expected() -> Self {
        Self {
            dropped: [true; 2],
            fired: [
                Some(TechnicalWeapon::MachineGun),
                Some(TechnicalWeapon::Cannon),
                Some(TechnicalWeapon::Rockets),
            ],
        }
    }
}

impl GarrisonSteps {
    /// The steps of `ticks` when the building turns its Rebels' player's, they outrange the
    /// Ranger, and they leave it at its share of leaving, free again.
    pub(crate) const fn expected(ticks: GarrisonTicks) -> Self {
        Self {
            ticks,
            turned: true,
            first: true,
            held: true,
            freed: true,
        }
    }
}

impl HelicopterSteps {
    /// The steps of `ticks`, a full load paying a Chinook's boxes, and one once Supply Lines came
    /// its boost beside.
    pub(crate) const fn expected(ticks: HelicopterTicks) -> Self {
        Self {
            ticks,
            load: CHINOOK_LOAD,
            lined: CHINOOK_LOAD + SUPPLY_LINES,
        }
    }
}

impl FactorySteps {
    /// The steps of the buildings' ticks `ticks`, and the money after the last.
    pub(crate) const fn expected(ticks: [u64; 3]) -> Self {
        Self {
            ticks,
            money: FACTORY_MONEY,
        }
    }
}

impl SaleSteps {
    /// The sale's measures: its 6 s, which start in its order's tick and end as the tick at their
    /// end runs, so the plant goes a tick past them; and `SALE_REFUND`, paid as it goes.
    pub(crate) const fn expected() -> Self {
        Self {
            ticks: 6 * HZ + 1,
            refund: SALE_REFUND,
        }
    }
}

impl FightSteps {
    /// The fight of `ticks`: `CRUSADERS` trains of 10 s one after another, each with its door's
    /// opening; the money after the
    /// upgrades and the sale; and no end of the match, as the bot's other buildings count for its
    /// victory (09-zero-hour.md, Defeat by the last building that counts).
    pub(crate) fn expected(ticks: SkirmishTicks) -> Self {
        Self {
            train_ticks: u64::from(CRUSADERS) * (10 * HZ + FACTORY_OPENING),
            shot_ticks: ticks.shot,
            hit_ticks: ticks.hit,
            fight_ticks: ticks.fight,
            money: UPGRADES_MONEY + SALE_REFUND,
            result: None,
        }
    }
}

impl UpgradeSteps {
    /// The step's measures: the strategy center's two researches of 60 s one after the other in its
    /// queue, the second ordered a tick after the first, and the barracks' and the power plant's of
    /// 30 s beside them, so the last ends in 120 s, the first order's tick among them; the money
    /// after them; the crusader's 480 life and 680 after Composite Armor's two modules of 100, a
    /// tick after the last; the ranger's tags of neither flag and then of both; its rifle alone
    /// before and after, as its flash bang fires only after its switch (09-zero-hour.md, A lock is
    /// a tag of a slot); and the rods held.
    pub(crate) const fn expected() -> Self {
        Self {
            research_ticks: 120 * HZ,
            money: UPGRADES_MONEY,
            crusader_life: [480, 680],
            ranger_tags: [false, true],
            ranger_weapons: [1, 1],
            rods: true,
        }
    }
}

impl TerrainDrawn {
    /// A terrain file of `counts` on a map of `heights` samples: a ground quad for each cell the
    /// samples bound.
    pub(crate) fn expected(heights: [u32; 2], counts: TerrainCounts) -> Self {
        let cells = heights.map(|samples| {
            usize::try_from(samples.saturating_sub(1)).expect("a map's cells fit a usize")
        });
        Self {
            quads: cells[0] * cells[1],
            counts,
        }
    }
}
