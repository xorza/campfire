//! What the check measured, which `golden.toml` beside it pins and a bless writes again.

use std::collections::BTreeMap;
use std::path::Path;

use campfire_codec::Toml;
use campfire_store::InputFile;
use campfire_store::internals::PinnedFile;
use serde::{Deserialize, Serialize};

use clap::ValueEnum;

use crate::error::CheckError;
use crate::pins::{
    AircraftTicks, AllianceEnd, BotBase, BotMatchEnd, BridgeCounts, CombatTicks, ContainedCounts,
    CrateCounts, DefenseTicks, DeploySteps, DrivenCounts, DroneTicks, DropZoneTicks, EffectCounts,
    EndCounts, EntryTicks, Fingerprints, FoughtCounts, GarrisonTicks, HealCounts, HelicopterTicks,
    JetTicks, LookCounts, MapCounts, MapScriptCounts, MissileTicks, MissionSteps, OrdersTicks,
    PanelCounts, PlanSteps, PowerSteps, ProducedCounts, RangerLook, RepairTicks, RoadCounts,
    ScienceSteps, ShellCounts, ShieldSteps, SidesSteps, SkirmishAiBases, SkirmishAiCounts,
    SkirmishTicks, SoundCounts, StealthCounts, SuperweaponMeasures, SuppliedCounts, SupplyTicks,
    TerrainCounts, TransportTicks, TunnelGuardSteps, UpgradedCounts,
};
use crate::play::Play;
use crate::play_work::PlayWork;

/// What the check measured of the known version and this importer, each a value no closed form
/// gives: the fingerprints, a run on Linux and a run on macOS alike; Tournament Desert's counts and
/// roads; the maps' bridges; the import's looks, trains, builds, researches, upgrades, supply,
/// containers, crates, weapons and movers; the plays' ticks, the supply play's deliveries, the
/// helicopter play's climb, load and fall, the jet play's sortie, the aircraft play's Aurora,
/// Comanche and Helix, the science play's Paladin, the combat play's hits and returns, the orders
/// play's walks, shots and guard, the transport play's boardings, shot, fall and flight, the entry
/// play's boardings, the repair play's heals, the garrison play's garrison, hit and leave, the
/// defense plays' hits and kills, the missile play's shot, hit and kill, the shield play's missiles
/// shot down among them, the deploy play's unpack, shot and pack, the battle plan play's plans and
/// paralysis, the drop zone play's build, plane, landing and leaving, and the drone play's launch,
/// guard, weld, fight and fall; the superweapon plays' waits and strikes; the bot's base; and how
/// the base play's, the attack play's and the alliance play's matches stood; and each play's work.
/// A run pins them, and a run that blesses writes them again (09-zero-hour.md, The check's measures
/// are a golden file; 09-zero-hour.md, The Zero Hour check pins work).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Golden {
    /// The ticks player 1's dozer takes from its start to player 2's.
    pub(crate) drive_ticks: u64,
    pub(crate) fingerprints: Fingerprints,
    pub(crate) map: MapCounts,
    pub(crate) terrain: TerrainCounts,
    pub(crate) roads: RoadCounts,
    pub(crate) bridges: BridgeCounts,
    pub(crate) looks: LookCounts,
    pub(crate) ranger: RangerLook,
    pub(crate) produced: ProducedCounts,
    pub(crate) upgraded: UpgradedCounts,
    pub(crate) supplied: SuppliedCounts,
    pub(crate) contained: ContainedCounts,
    pub(crate) crates: CrateCounts,
    pub(crate) stealth: StealthCounts,
    pub(crate) heals: HealCounts,
    pub(crate) effects: EffectCounts,
    pub(crate) panel: PanelCounts,
    pub(crate) end: EndCounts,
    pub(crate) shell: ShellCounts,
    pub(crate) sounds: SoundCounts,
    pub(crate) skirmish_ai: SkirmishAiCounts,
    pub(crate) map_scripts: MapScriptCounts,
    pub(crate) fought: FoughtCounts,
    pub(crate) driven: DrivenCounts,
    pub(crate) skirmish: SkirmishTicks,
    pub(crate) supply: SupplyTicks,
    pub(crate) helicopter: HelicopterTicks,
    pub(crate) jet: JetTicks,
    pub(crate) aircraft: AircraftTicks,
    pub(crate) science: ScienceSteps,
    pub(crate) combat: CombatTicks,
    pub(crate) orders: OrdersTicks,
    pub(crate) transport: TransportTicks,
    pub(crate) entry: EntryTicks,
    pub(crate) repair: RepairTicks,
    pub(crate) garrison: GarrisonTicks,
    pub(crate) defense: DefenseTicks,
    pub(crate) patriot: DefenseTicks,
    pub(crate) stinger: DefenseTicks,
    pub(crate) power: PowerSteps,
    pub(crate) missile: MissileTicks,
    pub(crate) shield: ShieldSteps,
    pub(crate) deploy: DeploySteps,
    pub(crate) plan: PlanSteps,
    pub(crate) drop_zone: DropZoneTicks,
    pub(crate) drone: DroneTicks,
    pub(crate) cannon: SuperweaponMeasures,
    pub(crate) nuke: SuperweaponMeasures,
    pub(crate) scud_storm: SuperweaponMeasures,
    pub(crate) bot: BotBase,
    pub(crate) base: BotMatchEnd,
    pub(crate) attack: BotMatchEnd,
    pub(crate) alliance: AllianceEnd,
    pub(crate) skirmish_ai_bases: SkirmishAiBases,
    pub(crate) tunnel_guard: TunnelGuardSteps,
    pub(crate) sides: SidesSteps,
    pub(crate) missions: BTreeMap<Play, MissionSteps>,
    pub(crate) work: BTreeMap<Play, PlayWork>,
}

/// What a run measured so far of `Golden`'s values, each none until its check or its play
/// measured it.
#[derive(Debug, Default)]
pub(crate) struct Measured {
    pub(crate) drive_ticks: Option<u64>,
    pub(crate) fingerprints: Option<Fingerprints>,
    pub(crate) map: Option<MapCounts>,
    pub(crate) terrain: Option<TerrainCounts>,
    pub(crate) roads: Option<RoadCounts>,
    pub(crate) bridges: Option<BridgeCounts>,
    pub(crate) looks: Option<LookCounts>,
    pub(crate) ranger: Option<RangerLook>,
    pub(crate) produced: Option<ProducedCounts>,
    pub(crate) upgraded: Option<UpgradedCounts>,
    pub(crate) supplied: Option<SuppliedCounts>,
    pub(crate) contained: Option<ContainedCounts>,
    pub(crate) crates: Option<CrateCounts>,
    pub(crate) stealth: Option<StealthCounts>,
    pub(crate) heals: Option<HealCounts>,
    pub(crate) effects: Option<EffectCounts>,
    pub(crate) panel: Option<PanelCounts>,
    pub(crate) end: Option<EndCounts>,
    pub(crate) shell: Option<ShellCounts>,
    pub(crate) sounds: Option<SoundCounts>,
    pub(crate) skirmish_ai: Option<SkirmishAiCounts>,
    pub(crate) map_scripts: Option<MapScriptCounts>,
    pub(crate) fought: Option<FoughtCounts>,
    pub(crate) driven: Option<DrivenCounts>,
    pub(crate) skirmish: Option<SkirmishTicks>,
    pub(crate) supply: Option<SupplyTicks>,
    pub(crate) helicopter: Option<HelicopterTicks>,
    pub(crate) jet: Option<JetTicks>,
    pub(crate) aircraft: Option<AircraftTicks>,
    pub(crate) science: Option<ScienceSteps>,
    pub(crate) combat: Option<CombatTicks>,
    pub(crate) orders: Option<OrdersTicks>,
    pub(crate) transport: Option<TransportTicks>,
    pub(crate) entry: Option<EntryTicks>,
    pub(crate) repair: Option<RepairTicks>,
    pub(crate) garrison: Option<GarrisonTicks>,
    pub(crate) defense: Option<DefenseTicks>,
    pub(crate) patriot: Option<DefenseTicks>,
    pub(crate) stinger: Option<DefenseTicks>,
    pub(crate) power: Option<PowerSteps>,
    pub(crate) missile: Option<MissileTicks>,
    pub(crate) shield: Option<ShieldSteps>,
    pub(crate) deploy: Option<DeploySteps>,
    pub(crate) plan: Option<PlanSteps>,
    pub(crate) drop_zone: Option<DropZoneTicks>,
    pub(crate) drone: Option<DroneTicks>,
    pub(crate) cannon: Option<SuperweaponMeasures>,
    pub(crate) nuke: Option<SuperweaponMeasures>,
    pub(crate) scud_storm: Option<SuperweaponMeasures>,
    pub(crate) bot: Option<BotBase>,
    pub(crate) base: Option<BotMatchEnd>,
    pub(crate) attack: Option<BotMatchEnd>,
    pub(crate) alliance: Option<AllianceEnd>,
    pub(crate) skirmish_ai_bases: Option<SkirmishAiBases>,
    pub(crate) tunnel_guard: Option<TunnelGuardSteps>,
    pub(crate) sides: Option<SidesSteps>,
    pub(crate) missions: BTreeMap<Play, MissionSteps>,
    pub(crate) work: BTreeMap<Play, PlayWork>,
}

impl Golden {
    /// The most bytes the file may hold.
    const MAX_LEN: usize = 1 << 16;

    /// What the file says first: what it is, and how it is written again.
    const HEADER: &'static str = "# What the Zero Hour check measured, which it pins: \
                                  `CAMPFIRE_BLESS=1 cargo zero-hour` writes it \
                                  again.\n\n";

    /// The file beside the check's manifest.
    fn path() -> &'static Path {
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/golden.toml"))
    }

    /// The pinned values, as the file holds them.
    pub(crate) fn read() -> Result<Self, CheckError> {
        let bytes = InputFile::read(Self::path(), Self::MAX_LEN).map_err(CheckError::GoldenRead)?;
        let text = String::from_utf8(bytes).map_err(|_| CheckError::GoldenText)?;
        Toml::parse(&text).map_err(CheckError::GoldenParse)
    }

    /// Writes the values into the file, in place of what it held.
    pub(crate) fn bless(&self) -> Result<(), CheckError> {
        let text = format!("{}{}", Self::HEADER, Toml::write(self));
        let file = PinnedFile::new(Self::path());
        let blessed = file
            .bless(text.as_bytes())
            .map_err(CheckError::GoldenWrite)?;
        debug_assert!(blessed, "the check blesses only in a run that blesses");
        Ok(())
    }

    /// Each play's cost, as its pinned work sums it.
    pub(crate) fn costs(&self) -> BTreeMap<Play, u64> {
        (self.work.iter())
            .map(|(&play, work)| (play, work.cost()))
            .collect()
    }

    /// Whether the run writes the file again, in place of pinning its values.
    pub(crate) fn is_blessing() -> bool {
        PinnedFile::is_blessing()
    }
}

impl Measured {
    /// The values every check and play measured; none when one of them did not.
    pub(crate) fn into_golden(self) -> Option<Golden> {
        if self.work.len() != Play::value_variants().len() {
            return None;
        }
        Some(Golden {
            drive_ticks: self.drive_ticks?,
            fingerprints: self.fingerprints?,
            map: self.map?,
            terrain: self.terrain?,
            roads: self.roads?,
            bridges: self.bridges?,
            looks: self.looks?,
            ranger: self.ranger?,
            produced: self.produced?,
            upgraded: self.upgraded?,
            supplied: self.supplied?,
            contained: self.contained?,
            crates: self.crates?,
            stealth: self.stealth?,
            heals: self.heals?,
            effects: self.effects?,
            panel: self.panel?,
            end: self.end?,
            shell: self.shell?,
            sounds: self.sounds?,
            skirmish_ai: self.skirmish_ai?,
            map_scripts: self.map_scripts?,
            fought: self.fought?,
            driven: self.driven?,
            skirmish: self.skirmish?,
            supply: self.supply?,
            helicopter: self.helicopter?,
            jet: self.jet?,
            aircraft: self.aircraft?,
            science: self.science?,
            combat: self.combat?,
            orders: self.orders?,
            transport: self.transport?,
            entry: self.entry?,
            repair: self.repair?,
            garrison: self.garrison?,
            defense: self.defense?,
            patriot: self.patriot?,
            stinger: self.stinger?,
            power: self.power?,
            missile: self.missile?,
            shield: self.shield?,
            deploy: self.deploy?,
            plan: self.plan?,
            drop_zone: self.drop_zone?,
            drone: self.drone?,
            cannon: self.cannon?,
            nuke: self.nuke?,
            scud_storm: self.scud_storm?,
            bot: self.bot?,
            base: self.base?,
            attack: self.attack?,
            alliance: self.alliance?,
            skirmish_ai_bases: self.skirmish_ai_bases?,
            tunnel_guard: self.tunnel_guard?,
            sides: self.sides?,
            missions: self.missions,
            work: self.work,
        })
    }
}
