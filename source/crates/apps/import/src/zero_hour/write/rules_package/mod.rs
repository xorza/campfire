use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::num::{NonZeroU8, NonZeroU32, NonZeroU64};

use campfire_actions::ActionsData;
use campfire_codec::{Toml, TomlTable, TomlValue};
use campfire_combat::{ModeCombatData, ModeCombatPatch};
use campfire_common::{DeclaredName, Version};
use campfire_declarations::SectionWriter;
use campfire_math::Distance;
use campfire_mode::{
    ChoiceData, ListEntry, ModeData, ModeParam, ModePatch, Offers, OptionData, RelationData,
    TeamData, TeamManifest,
};
use campfire_orders::{
    ModeBeaconData, ModeBeaconPatch, ModeGuardData, ModeGuardPatch, ModePriorityData,
    ModePriorityPatch, ModeRetaliationData, ModeRetaliationPatch,
};
use campfire_package::{
    BotData, BotList, Dependency, Language, ModeManifest, PackageHeader, ScriptOrder, TickRange,
};
use campfire_package_format::DependencyPath;
use campfire_production::{ModeLimitsData, ModePowerData, ModePowerPatch};
use campfire_progression::{ModeExperienceData, ModePerksData, ModeTracksData};
use campfire_script::{ApiVersion, ScriptLimits, ScriptLimitsData};
use campfire_sim::Capability;
use campfire_stats::{ModeStatsData, ModifiersData};
use campfire_values::{PackageName, PackagePath, Relation, Scalar, ScriptSource, Speed, TextId};

use crate::zero_hour::client::cue_import::CueImport;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::ai_data_ini::HumanAi;
use crate::zero_hour::format::ini::multiplayer_ini::MoneyChoices;
use crate::zero_hour::map::map_import::MapImport;
use crate::zero_hour::map::map_scripts::MapScripts;
use crate::zero_hour::modifiers::mode_modifiers::ModeModifiers;
use crate::zero_hour::rules::rules_names::{self, RulesNames};
use crate::zero_hour::stages::color_choice::ColorChoice;
use crate::zero_hour::stages::combat_import::CombatImport;
use crate::zero_hour::stages::contain_import::ContainImport;
use crate::zero_hour::stages::crate_import::CrateImport;
use crate::zero_hour::stages::drone_import::DroneImport;
use crate::zero_hour::stages::energy_import::EnergyImport;
use crate::zero_hour::stages::heal_import::HealImport;
use crate::zero_hour::stages::limit_import::LimitImport;
use crate::zero_hour::stages::production_import::ProductionImport;
use crate::zero_hour::stages::production_import::faction_base::BaseSources;
use crate::zero_hour::stages::production_import::faction_base::FactionBase;
use crate::zero_hour::stages::science_import::ScienceImport;
use crate::zero_hour::stages::skirmish_ai_file::SkirmishAiFile;
use crate::zero_hour::stages::skirmish_start::{FactionStart, SkirmishStart, StartPlaces};
use crate::zero_hour::stages::upgrade_import::UpgradeImport;
use crate::zero_hour::stages::veterancy_import::VeterancyImport;
use crate::zero_hour::types::additions::Additions;
use crate::zero_hour::types::crush_import::CrushImport;
use crate::zero_hour::types::import_team::ImportTeam;
use crate::zero_hour::types::text_pattern::TextPattern;

/// The operations of a script call, and of each pool's calls of a tick: twice the most one think
/// of the Zero Hour check's bots or one frame of its missions' scripts runs, rounded up, as a
/// longer match's bases and teams grow (09-zero-hour.md, The scripts' limits are measured).
const SCRIPT_LIMIT: u64 = 410_000;

/// How many of each unit type a player slot that starts with a base gets (09-zero-hour.md, A base
/// start).
const BASE_COUNT: i64 = 2;

/// The name of the rules package, and of its directory in an import.
pub(crate) const RULES: &str = "zero-hour";

/// Zero Hour's rules package as the importer ships it, `source/packages/zero-hour/`: each file but
/// its index, by its path, which the import writes beside the imported package.
pub(crate) const RULES_FILES: [(&str, &[u8]); 4] = [
    (
        "manifest.toml",
        include_bytes!("../../../../../../../packages/zero-hour/manifest.toml"),
    ),
    (
        "data/rules.toml",
        include_bytes!("../../../../../../../packages/zero-hour/data/rules.toml"),
    ),
    (
        "scripts/mode.rhai",
        include_bytes!("../../../../../../../packages/zero-hour/scripts/mode.rhai"),
    ),
    (
        "scripts/bot.rhai",
        include_bytes!("../../../../../../../packages/zero-hour/scripts/bot.rhai"),
    ),
];

/// The mode's bots, all of the rules package's bot script, each searching its builds' places on a
/// grid of the pathfind cell, 10, within 64 cells, as the mode's script finds a start's room: the
/// skirmish AI at each level, `easy`, `medium` and `hard`, which runs the skirmish data's scripts
/// and thinks each second, as its scripts' delays and timers count seconds (09-zero-hour.md, Three
/// levels); and two the Zero Hour check plays, each thinking every 10 s, as a move each second
/// restarts the army's paths before it gets far, and each keeping 3 gatherers for each drop-off:
/// the `builder`, which builds its base and trains no army, and the `attacker`, which also sends
/// an army of 30 at the enemy, as 12 die against a base's defenses, guarding 400 round its start
/// while it gathers, going at the nearest enemy it sees within 5,000, all of a map with no vision,
/// and attacking within 300 of it (09-zero-hour.md, A builder and an attacker;
/// 04-capabilities/control.md, A bot gathers).
fn bots() -> BotList {
    let declared = |name: &str| DeclaredName::new(name).expect("a name the import gives");
    let script = ScriptSource::Rules {
        package: PackageName::new(RULES).expect("the rules package's name"),
        path: PackagePath::parse("scripts/bot.rhai").expect("the rules' bot script's path"),
    };
    let bot = |think_ms: u32, params: &[(&str, i64)], data: Option<PackagePath>| BotData {
        script: script.clone(),
        think_ms: NonZeroU32::new(think_ms).expect("a think's time is no zero"),
        params: params
            .iter()
            .map(|&(name, value)| (declared(name), ModeParam::Value(Scalar::Int(value))))
            .collect(),
        data,
    };
    let skirmish = SkirmishAiFile::path();
    let levels = (rules_names::LEVELS.iter().zip(0..)).map(|(&name, level)| {
        let params = [("level", level), ("place_gap", 10), ("place_steps", 64)];
        (declared(name), bot(1000, &params, Some(skirmish.clone())))
    });
    let builder = [
        ("army", 0),
        ("gatherers", 3),
        ("place_gap", 10),
        ("place_steps", 64),
    ];
    let attacker = [
        ("army", 30),
        ("gatherers", 3),
        ("guard", 400),
        ("sight", 5000),
        ("reach", 300),
        ("place_gap", 10),
        ("place_steps", 64),
    ];
    let checked = [
        (declared(rules_names::BUILDER), bot(10_000, &builder, None)),
        (
            declared(rules_names::ATTACKER),
            bot(10_000, &attacker, None),
        ),
    ];
    BotList::new(levels.chain(checked).collect())
}

/// The imported package's manifest: a mode of eight players, each on a team of its own unless its
/// host puts up to all eight on one, as a lobby's team makes allies (09-zero-hour.md, Eight teams,
/// one player each by default), beside a team for each further side a map no skirmish plays holds
/// (campaign.md, A side is a player of its own team), the `neutral` team and the teams apart
/// (campaign.md, A map's team that regards apart is a team of its own), whose units drive, are made
/// and fight with shells and missiles: of `stats`, `orders`, `navigation`, `abilities`,
/// `production`, `combat` and `projectiles`, no unit faster than `max_move_speed`, at the game's 30
/// logic frames a second, depending on the rules package beside it (03-game-scripting.md, The
/// manifest writes as it reads).
pub(crate) fn mode_manifest(max_move_speed: Speed) -> ModeManifest<Vec<Capability>> {
    let teams = ImportTeam::all()
        .map(|team| TeamManifest {
            name: team.name(),
            player_slots: team.player_slots(),
            most: Some(team.most()).filter(|&most| most > 0),
        })
        .collect();
    let package = |name| PackageName::new(name).expect("a package's name");
    let logic_frames = NonZeroU32::new(30).expect("30 is no zero");
    let dependency = Dependency {
        path: DependencyPath::parse("../zero-hour").expect("a path beside the package"),
    };
    ModeManifest {
        header: PackageHeader {
            name: package("zero-hour-game"),
            version: Version::new(0, 1, 0),
            api: ApiVersion::RELEASE,
            language: Language::parse("en").expect("English is a language"),
        },
        capabilities: vec![
            Capability::Stats,
            Capability::Orders,
            Capability::Navigation,
            Capability::Abilities,
            Capability::Production,
            Capability::Combat,
            Capability::Projectiles,
            Capability::Airfields,
            Capability::Vision,
            Capability::Progression,
            Capability::Areas,
            Capability::Interaction,
        ],
        tick_hz: TickRange::new(logic_frames, logic_frames, logic_frames)
            .expect("a range of one rate holds it"),
        teams,
        max_move_speed,
        // Each pool holds a whole call (09-zero-hour.md, The scripts' limits are measured).
        script_limits: ScriptLimits::new(ScriptLimitsData {
            per_call: NonZeroU64::new(SCRIPT_LIMIT).expect("a limit is no zero"),
            player: SCRIPT_LIMIT,
            think: SCRIPT_LIMIT,
            mode: SCRIPT_LIMIT,
        })
        .unwrap(),
        dependencies: BTreeMap::from([(package("zero-hour"), dependency)]),
    }
}

/// What the mode's data is made of: the skirmish's start, the players' colors, the trains, builds and researches, the
/// weapons and armors, the starting money, and what the stages gave each type and the mode's
/// modifiers.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ModeImport<'a> {
    pub(crate) start: &'a SkirmishStart,
    pub(crate) colors: &'a ColorChoice,
    pub(crate) additions: &'a Additions,
    pub(crate) production: &'a ProductionImport,
    pub(crate) combat: &'a CombatImport,
    pub(crate) veterancy: &'a VeterancyImport,
    pub(crate) sciences: &'a ScienceImport,
    pub(crate) contains: &'a ContainImport,
    pub(crate) start_money: &'a MoneyChoices,
    pub(crate) retaliation: Option<&'a ModeRetaliationPatch>,
    pub(crate) guard: &'a ModeGuardPatch,
    pub(crate) priority: Option<&'a ModePriorityPatch>,
    pub(crate) beacons: Option<&'a ModeBeaconPatch>,
    pub(crate) heals: &'a HealImport,
    pub(crate) modifiers: &'a ModeModifiers,
    pub(crate) energy: &'a EnergyImport,
    pub(crate) limits: &'a LimitImport,
    pub(crate) crates: &'a CrateImport,
    pub(crate) crush: &'a CrushImport,
    pub(crate) upgrades: &'a UpgradeImport,
    pub(crate) drones: &'a DroneImport,
    pub(crate) cues: &'a CueImport,
}

impl ModeImport<'_> {
    /// The imported package's mode data: what the install gives, over the rules package's fixed
    /// data (03-game-scripting.md, Overrides by load order): its name and its teams' names, as its
    /// manifest names the teams, the rules package's mode script, its params of what each faction
    /// starts with and its choice of a faction, `start` (09-zero-hour.md, A skirmish starts with
    /// the faction's start objects; 09-zero-hour.md, Each player picks a faction), each faction's
    /// base and its choice of a start, standard or a base (09-zero-hour.md, A player slot picks its
    /// start; 09-zero-hour.md, A base start), and the option of the money it starts with, of
    /// `start_money`'s values (09-zero-hour.md, The import writes Zero Hour's money as an option);
    /// the armors, the weapons and the stats of their damage bonuses of `combat` (09-zero-hour.md),
    /// the trains, builds and researches of `production` (04-capabilities/production.md), the
    /// modifiers the stages gave, `modifiers`, each under its name, and the sounds, the
    /// music and the captions of the maps' scripts, `cues` (03-game-scripting.md, A mode's sounds
    /// are its declared ones).
    pub(crate) fn data(self) -> String {
        let Self {
            start,
            colors,
            additions,
            production,
            combat,
            veterancy,
            sciences,
            contains,
            start_money,
            retaliation,
            guard,
            priority,
            beacons,
            heals,
            modifiers,
            energy,
            limits,
            crates,
            crush,
            upgrades,
            drones,
            cues,
        } = self;
        let declared = |name: &str| DeclaredName::new(name).expect("a name the import gives");
        let text = |id: &str| TextId::new(id).expect("a message id the import gives");
        let teams = ImportTeam::all()
            .map(|team| {
                let name = team.text_id();
                (team.name(), TeamData { name })
            })
            .collect();
        let param = |name: &str, faction: &FactionStart| {
            declared(&format!("{name}_{}", faction.name.as_str()))
        };
        let list = |names: &[DeclaredName]| {
            ModeParam::List(names.iter().cloned().map(ListEntry::Name).collect())
        };
        let params = start.factions.iter().flat_map(|faction| {
            let perks = sciences
                .intrinsic
                .get(&faction.name)
                .map_or(&[][..], Vec::as_slice);
            let sources = BaseSources {
                production,
                combat,
                additions,
            };
            let base = FactionBase::of(sources, faction, perks);
            let plants: Vec<DeclaredName> = (base.buildings.iter())
                .filter(|building| energy.plants.contains(*building))
                .cloned()
                .collect();
            let fixed = [
                (
                    param("start_building", faction),
                    ModeParam::Name(faction.building.clone()),
                ),
                (param("start_units", faction), list(&faction.units)),
                (
                    param("start_angle", faction),
                    ModeParam::Value(Scalar::Decimal(faction.angle)),
                ),
                (
                    param("start_offset", faction),
                    ModeParam::Value(Scalar::Decimal(faction.offset)),
                ),
                (
                    param("start_inner", faction),
                    ModeParam::Value(Scalar::Decimal(faction.inner)),
                ),
                (
                    param("start_outer", faction),
                    ModeParam::Value(Scalar::Decimal(faction.outer)),
                ),
                (param("base_buildings", faction), list(&base.buildings)),
                (param("base_units", faction), list(&base.units)),
                (param("army_units", faction), list(&base.army)),
                (param("gatherers", faction), list(&base.gatherers)),
                (param("drop_offs", faction), list(&base.drop_offs)),
                (param("power_plants", faction), list(&plants)),
                (param("perks", faction), list(perks)),
            ];
            // Each skill set its own list, `skill_set_<n>_<faction>` from 1, as a param holds no
            // list of lists, and their names in order (09-zero-hour.md, A bot buys its skill set).
            let sets = sciences
                .skill_sets
                .get(&faction.name)
                .map_or(&[][..], Vec::as_slice);
            let set_name = |at: usize| param(&format!("skill_set_{}", at + 1), faction);
            let named = (0..sets.len()).map(set_name).collect::<Vec<_>>();
            let sets = sets
                .iter()
                .enumerate()
                .map(move |(at, set)| (set_name(at), list(set)));
            fixed
                .into_iter()
                .chain([(param("skill_sets", faction), list(&named))])
                .chain(sets)
        });
        let base_count = (
            declared("base_count"),
            ModeParam::Value(Scalar::Int(BASE_COUNT)),
        );
        let open = start.open().map(|faction| faction.name.clone());
        let drawn = (declared("drawn_factions"), list(&open.collect::<Vec<_>>()));
        // The teams a map's script gives the map's teams that regard apart.
        let apart: Vec<DeclaredName> = ImportTeam::apart().map(ImportTeam::name).collect();
        let apart = (declared("apart_teams"), list(&apart));
        let params = params.chain([base_count, drawn, apart]).collect();
        let start_choice = ChoiceData {
            name: text("choice-start"),
            offers: Offers::Values,
            unique: false,
            count: NonZeroU8::MIN,
            slot: None,
            values: ["standard", "base"].map(declared).into(),
        };
        // A start at each rank of the player track, `rank_<n>` from 1, the first alone of a game
        // of no ranks (09-zero-hour.md, A player slot picks its rank).
        let ranks = (sciences.track.as_ref()).map_or(1, |(_, track)| track.levels.get().len() + 1);
        let rank_choice = ChoiceData {
            name: text("choice-rank"),
            offers: Offers::Values,
            unique: false,
            count: NonZeroU8::MIN,
            slot: None,
            values: (1..=ranks)
                .map(|rank| declared(&format!("rank_{rank}")))
                .collect(),
        };
        let place_choice = ChoiceData {
            name: text("choice-start-place"),
            offers: Offers::Values,
            unique: true,
            count: NonZeroU8::MIN,
            slot: None,
            values: StartPlaces::values(),
        };
        let faction = ChoiceData {
            name: text("choice-faction"),
            offers: Offers::Values,
            unique: false,
            count: NonZeroU8::MIN,
            slot: None,
            values: start
                .factions
                .iter()
                .map(|faction| faction.name.clone())
                .collect(),
        };
        let money = start_money
            .values
            .iter()
            .map(|&value| Scalar::Int(i64::from(value)));
        let money = OptionData::new(money.collect(), Scalar::Int(i64::from(start_money.default)))
            .expect("the multiplayer settings' read checks that their choices make an option");
        // The level of difficulty a map's scripts run at, easy, normal or hard by its place, of
        // normal by default, as `ScriptEngine` starts at `DIFFICULTY_NORMAL` and a campaign's menu
        // sets it (campaign.md, The difficulty is the mode's option).
        let levels = (0..3).map(Scalar::Int).collect();
        let difficulty = OptionData::new(levels, Scalar::Int(1));
        let difficulty = difficulty.expect("three levels make an option of the second");
        let mut options = BTreeMap::from([
            (declared(rules_names::START_MONEY), money),
            (declared(rules_names::DIFFICULTY), difficulty),
        ]);
        // The skirmish's restriction of no limit, or of one (04-capabilities/production.md, A type
        // may be limited).
        if limits.optioned() {
            let none = Scalar::Int(0);
            let restricted = OptionData::new(vec![none, Scalar::Int(1)], none);
            let restricted = restricted.expect("0 and 1 make an option of 0");
            options.insert(declared(LimitImport::SUPERWEAPONS), restricted);
        }
        let rules = ScriptSource::Rules {
            package: PackageName::new(RULES).expect("the rules package's name"),
            path: PackagePath::parse("scripts/mode.rhai").expect("the rules' mode script's path"),
        };
        // Each player regards the neutral team as neutral, as `PlayerList::newGame` sets every
        // player's relation to the neutral player (09-zero-hour.md, Players regard the
        // neutral team as neutral). A team apart sees as one with the neutral team until a script
        // gives it units, so it costs no sight of its own.
        let neutral = |team: ImportTeam, relation, vision| RelationData {
            teams: [team.name(), ImportTeam::Neutral.name()],
            relation,
            back: None,
            vision,
        };
        let players = ImportTeam::players();
        let relations = players
            .map(|player| neutral(player, Relation::Neutral, false))
            .chain(ImportTeam::apart().map(|team| neutral(team, Relation::Friendly, true)));
        let mut writer = SectionWriter::default();
        writer.key(ScriptOrder::KEY, &ScriptOrder::one(rules));
        writer.key(BotList::KEY, &bots());
        writer.own::<ModeData>(&ModePatch {
            name: Some(text("mode-name")),
            teams: Some(teams),
            relations: Some(relations.collect()),
            params: Some(params),
            options: Some(options),
            timers: Some(BTreeSet::from([
                declared(MapScripts::TIMER),
                declared(MapImport::LIVES_TIMER),
            ])),
            state: Some(MapScripts::state()),
            sounds: Some(cues.sounds()),
            music: Some(cues.music()),
            captions: Some(cues.captions()),
            choices: Some(BTreeMap::from([
                (FactionStart::choice(), faction),
                (declared("start"), start_choice),
                (declared("rank"), rank_choice),
                (StartPlaces::choice(), place_choice),
                (ColorChoice::choice(), colors.data()),
            ])),
            ..ModePatch::default()
        });
        if let Some(retaliation) = retaliation {
            writer.patch::<ModeRetaliationData>(retaliation);
        }
        if *guard != ModeGuardPatch::default() {
            writer.patch::<ModeGuardData>(guard);
        }
        if let Some(priority) = priority {
            writer.patch::<ModePriorityData>(priority);
        }
        if let Some(beacons) = beacons {
            writer.patch::<ModeBeaconData>(beacons);
        }
        if energy.power != ModePowerPatch::default() {
            writer.patch::<ModePowerData>(&energy.power);
        }
        if !limits.limits.is_empty() {
            writer.section(&ModeLimitsData(limits.limits.clone()));
        }
        let combat_patch = ModeCombatPatch {
            armors: (!combat.armors.is_empty()).then(|| combat.armors.clone()),
            struck: heals.struck.clone(),
            target_modifiers: (!combat.target_modifiers.is_empty())
                .then(|| combat.target_modifiers.clone()),
            ..ModeCombatPatch::default()
        };
        if combat_patch != ModeCombatPatch::default() {
            writer.patch::<ModeCombatData>(&combat_patch);
        }
        let weapons = combat
            .actions
            .iter()
            .map(|(id, weapon)| (id, weapon.table()));
        let trains = production
            .actions
            .iter()
            .map(|(id, train)| (id, train.table()));
        let gathers = production
            .supply
            .gathers
            .iter()
            .map(|(id, gather)| (id, gather.table()));
        let hacks = production.supply.hacks.iter().map(|(id, hack)| {
            (
                id,
                TomlValue::of(hack).read().expect("the keys write a table"),
            )
        });
        let entries = contains.entry_tables();
        let crates = crates.actions.iter().map(|(id, table)| (id, table.clone()));
        let crush = crush.actions.iter().map(|(id, table)| (id, table.clone()));
        let modifier_actions =
            (combat.modifier_actions.iter()).map(|(id, table)| (id, table.clone()));
        let deaths = (combat.deaths.iter()).map(|(id, table)| (id, table.clone()));
        let starts = (upgrades.starts.iter()).map(|(id, table)| (id, table.clone()));
        let releases = (drones.deaths.iter()).map(|(id, table)| (id, table.clone()));
        let actions = merged_actions(
            weapons
                .chain(trains)
                .chain(gathers)
                .chain(hacks)
                .chain(entries)
                .chain(crates)
                .chain(crush)
                .chain(modifier_actions)
                .chain(deaths)
                .chain(starts)
                .chain(releases),
        );
        if !actions.is_empty() {
            writer.value::<ActionsData>(TomlValue::of(&actions));
        }
        if !combat.bonuses.is_empty() || !production.powers.stats.is_empty() {
            let none = TomlTable::default();
            let bonuses = combat.bonuses.keys().chain(&production.powers.stats);
            let stats: BTreeMap<_, _> = bonuses.map(|stat| (stat, &none)).collect();
            writer.value::<ModeStatsData>(TomlValue::of(&stats));
        }
        let tracks: BTreeMap<_, _> = veterancy
            .track
            .iter()
            .chain(&sciences.track)
            .cloned()
            .collect();
        if !tracks.is_empty() {
            writer.section(&ModeTracksData(tracks));
        }
        let shares: Vec<_> = veterancy
            .share
            .iter()
            .chain(&sciences.share)
            .cloned()
            .collect();
        if !shares.is_empty() {
            writer.section(&ModeExperienceData(shares));
        }
        if !sciences.perks.is_empty() {
            writer.section(&ModePerksData(sciences.perks.clone()));
        }
        if !modifiers.is_empty() {
            let modifiers: BTreeMap<_, _> = modifiers.iter().collect();
            writer.value::<ModifiersData>(TomlValue::of(&modifiers));
        }
        Toml::write(&writer.into_table())
    }
}

/// The mode's actions of every stage that makes any, by their ids, each id once: a weapon, a
/// train or a build, a gather, a hack and an entry are named by their own kinds' prefixes, so
/// two of one id are a stage's fault, which no build lets one replace the other by
/// (09-zero-hour.md, Actions merge by one checked insert).
fn merged_actions<'a>(
    sources: impl IntoIterator<Item = (&'a DeclaredName, TomlTable)>,
) -> BTreeMap<&'a DeclaredName, TomlTable> {
    let mut actions = BTreeMap::new();
    for (id, table) in sources {
        let taken = actions.insert(id, table);
        assert!(taken.is_none(), "an action id is one kind's: {id}");
    }
    actions
}

/// The mode's `[retaliation]` of `ai`'s values, its aggressors `names`' enemies on the ground, as
/// `shouldRetaliateAgainstAggressor` refuses an airborne one (09-zero-hour.md, The import
/// converts what the choice and the answer read); none when `AIData` gives none of them, and an
/// error for a value the engine holds no number of.
pub(crate) fn retaliation(
    ai: HumanAi,
    names: &RulesNames,
) -> Result<Option<ModeRetaliationPatch>, ZeroHourError> {
    let (Some(distance), Some(radius), Some(chase_ms)) = (ai.distance, ai.radius, ai.chase_ms)
    else {
        return Ok(None);
    };
    // A length below 0 is no length the engine holds, as a number past its bound is none.
    let length = |value: f32| {
        let meters = game_float::to_num(value).ok();
        meters
            .and_then(Distance::new)
            .ok_or(ZeroHourError::Retaliation)
    };
    Ok(Some(ModeRetaliationPatch {
        aggressors: Some(names.enemies_on_ground.clone()),
        distance: Some(length(distance)?),
        radius: Some(length(radius)?),
        chase_ms: Some(u64::try_from(chase_ms).map_err(|_| ZeroHourError::Retaliation)?),
    }))
}

/// The mode's `[guard]` of `ai`'s values, over the rules package's, which holds the game's own
/// where `AIData` gives none (09-zero-hour.md, The import writes the guard's numbers); an error for
/// a value the engine holds no number of, as a time below 0; the mode's load checks the rest.
pub(crate) fn guard(ai: HumanAi) -> Result<ModeGuardPatch, ZeroHourError> {
    let ratio = |value: Option<f32>| {
        value
            .map(|value| game_float::to_num(value).map_err(|_| ZeroHourError::Guard))
            .transpose()
    };
    let ms = |value: Option<i32>| {
        value
            .map(|value| u64::try_from(value).map_err(|_| ZeroHourError::Guard))
            .transpose()
    };
    Ok(ModeGuardPatch {
        inner: ratio(ai.inner)?,
        outer: ratio(ai.outer)?,
        chase_ms: ms(ai.chase_ms)?,
        scan_ms: ms(ai.scan_ms)?,
        return_scan_ms: ms(ai.return_scan_ms)?,
    })
}

/// The mode's `[target_priority]` of `AIData`'s `AttackPriorityDistanceModifier`, `step`; none for
/// none or one not above 0, whose priorities stand at every distance, as `AI::findClosestEnemy`
/// takes no point off for a modifier of 0 (04-capabilities/control.md, A unit may rank its targets
/// by a set of priorities); an error for one the engine holds no number of.
pub(crate) fn priority(step: Option<f32>) -> Result<Option<ModePriorityPatch>, ZeroHourError> {
    let Some(step) = step.filter(|&step| step > 0.0) else {
        return Ok(None);
    };
    let step = game_float::to_num(step).map_err(|_| ZeroHourError::Priority)?;
    Ok(Some(ModePriorityPatch { step: Some(step) }))
}

/// The imported package's text in its own language: the names its mode data gives, and each text
/// of each map of `texts`, an action's name or a window's label by its message.
pub(crate) fn mode_text(texts: &[&BTreeMap<String, TextPattern>]) -> String {
    let mut text = String::from(
        "mode-name = Zero Hour\nchoice-faction = Faction\nchoice-start = Start\nchoice-rank = Rank\n\
         choice-start-place = Start place\nchoice-color = Color\n",
    );
    for team in ImportTeam::all() {
        writeln!(text, "{} = {}", team.text_id(), team.text()).expect("text writes into a string");
    }
    for (id, value) in texts.iter().copied().flatten() {
        writeln!(text, "{id} = {}", value.fluent()).expect("text writes into a string");
    }
    text
}

#[cfg(test)]
mod tests;
