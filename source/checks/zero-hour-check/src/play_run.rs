use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::panic::{self, AssertUnwindSafe};
use std::time::Instant;

use campfire_common::{ErrorReport, MapName};
use campfire_package::{ModePackages, ModeRead};
use campfire_package_disk::PackageDir;
use campfire_threads::{Job, Parallel};
use clap::ValueEnum;
use tracing::{info, info_span};

use crate::aircraft_play::AircraftPlay;
use crate::alliance_play::AlliancePlay;
use crate::attack_play::AttackPlay;
use crate::avenger_play::AvengerPlay;
use crate::base_play::BasePlay;
use crate::bike_play::BikePlay;
use crate::bounty_play::BountyPlay;
use crate::capture_play::CapturePlay;
use crate::combat_play::CombatPlay;
use crate::construct_play::ConstructPlay;
use crate::crush_play::CrushPlay;
use crate::defense_play::DefensePlay;
use crate::demolitions_play::DemolitionsPlay;
use crate::deploy_play::DeployPlay;
use crate::disable_play::DisablePlay;
use crate::dock_play::DockPlay;
use crate::drone_play::DronePlay;
use crate::drop_zone_play::DropZonePlay;
use crate::entry_play::EntryPlay;
use crate::error::CheckError;
use crate::failure::CheckFailure;
use crate::fence_play::FencePlay;
use crate::fire_wall_play::FireWallPlay;
use crate::frenzy_play::FrenzyPlay;
use crate::garrison_play::GarrisonPlay;
use crate::gunship_play::GunshipPlay;
use crate::helicopter_play::HelicopterPlay;
use crate::hijack_play::HijackPlay;
use crate::hole_play::HolePlay;
use crate::jet_play::JetPlay;
use crate::lightning_play::LightningPlay;
use crate::line_play::LinePlay;
use crate::match_play::PlayTools;
use crate::mines_play::MinesPlay;
use crate::missile_play::MissilePlay;
use crate::mission_play::MissionPlay;
use crate::orders_play::OrdersPlay;
use crate::path_play::PathPlay;
use crate::pilot_play::PilotPlay;
use crate::pins::{
    AircraftTicks, AllianceEnd, AvengerSteps, BikeSteps, BotMatchEnd, BountySteps, CaptureSteps,
    CombatSteps, ConstructSteps, CrushSteps, DefenseTicks, DemolitionsSteps, DeploySteps,
    DisableSteps, DockSteps, DroneSteps, DropZoneSteps, EntrySteps, FenceSteps, FireWallSteps,
    FrenzySteps, GarrisonSteps, GunshipSteps, HelicopterSteps, HijackSteps, HoleSteps, JetTicks,
    LightningSteps, LineSteps, MinesSteps, MissileTicks, MissionSteps, OrdersSteps, PathSteps,
    PilotSteps, PlanSteps, PowerSteps, RepairSteps, SalvageSteps, ScienceSteps, ScramblerSteps,
    SetsSteps, ShieldSteps, SidesSteps, SkirmishAiBases, SpawnSteps, SpySteps, StealSteps,
    StealthSteps, SuperweaponSteps, SupplySteps, ToxinSteps, TransportSteps, TunnelGuardSteps,
    TunnelSteps, WallSteps, WorkerSteps,
};
use crate::plan_play::PlanPlay;
use crate::play::Play;
use crate::play_selection::PlaySelection;
use crate::play_work::{PlayWork, WorkSlot};
use crate::power_play::PowerPlay;
use crate::repair_play::RepairPlay;
use crate::salvage_play::SalvagePlay;
use crate::science_play::SciencePlay;
use crate::scrambler_play::ScramblerPlay;
use crate::sets_play::SetsPlay;
use crate::shield_play::ShieldPlay;
use crate::sides_play::SidesPlay;
use crate::skirmish_ai_play::SkirmishAiPlay;
use crate::skirmish_play::{SkirmishPlay, SkirmishSteps};
use crate::spawn_play::SpawnPlay;
use crate::spy_play::SpyPlay;
use crate::start_drive::StartDrive;
use crate::steal_play::StealPlay;
use crate::stealth_play::StealthPlay;
use crate::superweapon_play::SuperweaponPlay;
use crate::supply_play::SupplyPlay;
use crate::toxin_play::ToxinPlay;
use crate::transport_play::TransportPlay;
use crate::tunnel_guard_play::TunnelGuardPlay;
use crate::tunnel_play::TunnelPlay;
use crate::usa02_play::Usa02Play;
use crate::usa03_play::Usa03Play;
use crate::wall_play::WallPlay;
use crate::worker_play::WorkerPlay;

/// What each play's match is made of: the mode in `dir`, read again, on the play's map, at `rate`
/// ticks a second, with the tools the run's selection gives the play.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PlayRunner<'a> {
    pub(crate) dir: &'a PackageDir,
    pub(crate) selection: &'a PlaySelection,
    pub(crate) rate: NonZeroU32,
    /// Each play's cost, which orders their start; one of none starts last.
    pub(crate) costs: &'a BTreeMap<Play, u64>,
}

/// A play's run: the failures it found as it played, each as it displays, what it measured, none
/// when it did not end, or its packages or its probe failed, and the work its match did, none
/// when its match did not end.
#[derive(Debug)]
pub(crate) struct PlayRun {
    pub(crate) play: Play,
    pub(crate) failures: Vec<String>,
    pub(crate) outcome: Option<PlayOutcome>,
    pub(crate) work: Option<PlayWork>,
}

/// What a play measured, which the check judges against what it expects.
#[derive(Debug)]
pub(crate) enum PlayOutcome {
    Skirmish(SkirmishSteps),
    Supply(SupplySteps),
    Helicopter(HelicopterSteps),
    Jet(JetTicks),
    Aircraft(AircraftTicks),
    Science(ScienceSteps),
    Gattling(DefenseTicks),
    Patriot(DefenseTicks),
    Stinger(DefenseTicks),
    Power(PowerSteps),
    Missile(MissileTicks),
    Shield(ShieldSteps),
    /// The weapons the Comanche holds, read from the mode before it plays, and its steps.
    Combat {
        weapons: [u8; 2],
        combat: CombatSteps,
    },
    Orders(OrdersSteps),
    Transport(TransportSteps),
    Entry(EntrySteps),
    Repair(RepairSteps),
    Garrison(GarrisonSteps),
    Sets(SetsSteps),
    Salvage(SalvageSteps),
    Stealth(StealthSteps),
    Capture(CaptureSteps),
    Hole(HoleSteps),
    Pathfinder(PathSteps),
    Steal(StealSteps),
    CashHack(StealSteps),
    CashBounty(BountySteps),
    Spy(SpySteps),
    Avenger(AvengerSteps),
    Tunnel(TunnelSteps),
    Worker(WorkerSteps),
    Bike(BikeSteps),
    Hijack(HijackSteps),
    Pilot(PilotSteps),
    Deploy(DeploySteps),
    Plan(PlanSteps),
    DropZone(DropZoneSteps),
    Drone(DroneSteps),
    Demolitions(DemolitionsSteps),
    Mines(MinesSteps),
    Line(LineSteps),
    Crush(CrushSteps),
    Fence(FenceSteps),
    Wall(WallSteps),
    Docks(DockSteps),
    Lightning(LightningSteps),
    FireWall(FireWallSteps),
    Toxin(ToxinSteps),
    Cannon(SuperweaponSteps),
    Nuke(SuperweaponSteps),
    ScudStorm(SuperweaponSteps),
    Frenzy(FrenzySteps),
    Scrambler(ScramblerSteps),
    Ambush(SpawnSteps),
    SpyDrone(SpawnSteps),
    SneakAttack(ConstructSteps),
    ClusterMines(SpawnSteps),
    LeafletDrop(DisableSteps),
    EmpPulse(DisableSteps),
    SpectreGunship(GunshipSteps),
    Base(BotMatchEnd),
    Attack(BotMatchEnd),
    Alliance(AllianceEnd),
    SkirmishAi(SkirmishAiBases),
    TunnelGuard(TunnelGuardSteps),
    Sides(SidesSteps),
    Mission(MissionSteps),
    Drive(StartDrive),
}

impl PlayRunner<'_> {
    /// The run of each play the selection runs, in `Play`'s order: the plays share nothing, so
    /// they run at once, one on each core, each log line under its play's span, the costliest
    /// started first (02-engine-core.md, The Zero Hour check plays on every core;
    /// 02-engine-core.md, The costliest play starts first).
    pub(crate) fn run_all(&self) -> Vec<PlayRun> {
        let mut plays: Vec<Play> = (Play::value_variants().iter().copied())
            .filter(|&play| self.selection.runs(play))
            .collect();
        plays.sort_by_key(|play| Reverse(self.costs.get(play).copied().unwrap_or(0)));
        let mut runs = Parallel::map_job(Job::CheckPlay, plays.len(), |index| {
            let play = plays[index];
            let _span = info_span!("play", %play).entered();
            let started = Instant::now();
            let run = self.run(play);
            info!(seconds = started.elapsed().as_secs(), "the play ended");
            run
        });
        runs.sort_by_key(|run| run.play);
        runs
    }

    /// `play` in a match of the mode read again on its map; with no outcome when its packages do
    /// not load or it panics, each its failure, so a play's panic fails it alone
    /// (02-engine-core.md, A play's panic fails its play). Its failures leave its thread as they
    /// display, as a script's values in them stay on it.
    fn run(&self, play: Play) -> PlayRun {
        let map = MapName::parse(play.map()).expect("a map's name");
        let read = ModeRead::at(self.dir).and_then(|read| read.on(Some(&map)));
        let packages = match read {
            Ok(packages) => packages,
            Err(error) => {
                return PlayRun {
                    play,
                    failures: vec![ErrorReport::of(&CheckError::Load(error)).to_string()],
                    outcome: None,
                    work: None,
                };
            }
        };
        let mut failures = Vec::new();
        let work = WorkSlot::default();
        let played = panic::catch_unwind(AssertUnwindSafe(|| {
            self.outcome(play, packages, &work, &mut failures)
        }));
        let outcome = played.unwrap_or_else(|payload| {
            failures.push(CheckFailure::panicked(&*payload));
            None
        });
        PlayRun {
            play,
            failures: failures.iter().map(ToString::to_string).collect(),
            outcome,
            work: work.take(),
        }
    }

    /// The tools the selection gives `play` in a match of `packages`: its probe, if it asks one,
    /// resolved before the play runs, its record, and `work`, where its match leaves its work; or
    /// why its probe fails.
    fn tools(
        &self,
        play: Play,
        packages: &ModePackages,
        work: &WorkSlot,
    ) -> Result<PlayTools, CheckFailure> {
        let probe = self.selection.probe(play);
        let probe = probe.map(|probe| probe.resolve(packages.load_books(), self.rate));
        Ok(PlayTools {
            probe: probe.transpose()?,
            record: self.selection.record(),
            work: work.clone(),
        })
    }

    /// What `play` measured in a match of `packages`, with the tools the selection gives it, its
    /// match's work left in `work`; the failures it finds, its probe's among them, go to
    /// `failures`.
    fn outcome(
        &self,
        play: Play,
        packages: ModePackages,
        work: &WorkSlot,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<PlayOutcome> {
        let tools = self.tools(play, &packages, work);
        let tools = tools.map_err(|failure| failures.push(failure)).ok()?;
        let rate = self.rate;
        Some(match play {
            Play::Skirmish => {
                PlayOutcome::Skirmish(SkirmishPlay::run(packages, rate, tools, failures)?)
            }
            Play::Supply => PlayOutcome::Supply(SupplyPlay::run(packages, rate, tools, failures)?),
            Play::Helicopter => {
                PlayOutcome::Helicopter(HelicopterPlay::run(packages, rate, tools, failures)?)
            }
            Play::Jet => PlayOutcome::Jet(JetPlay::run(packages, rate, tools, failures)?),
            Play::Aircraft => {
                PlayOutcome::Aircraft(AircraftPlay::run(packages, rate, tools, failures)?)
            }
            Play::Science => {
                PlayOutcome::Science(SciencePlay::run(packages, rate, tools, failures)?)
            }
            Play::Gattling => {
                PlayOutcome::Gattling(DefensePlay::GATTLING.run(packages, rate, tools, failures)?)
            }
            Play::Patriot => {
                PlayOutcome::Patriot(DefensePlay::PATRIOT.run(packages, rate, tools, failures)?)
            }
            Play::Stinger => {
                PlayOutcome::Stinger(DefensePlay::STINGER.run(packages, rate, tools, failures)?)
            }
            Play::Power => PlayOutcome::Power(PowerPlay::run(packages, rate, tools, failures)?),
            Play::Missile => {
                PlayOutcome::Missile(MissilePlay::run(packages, rate, tools, failures)?)
            }
            Play::Shield => PlayOutcome::Shield(ShieldPlay::run(packages, rate, tools, failures)?),
            Play::Combat => {
                let weapons = CombatPlay::weapons(&packages);
                let weapons = weapons.map_err(|failure| failures.push(failure)).ok()?;
                let combat = CombatPlay::run(packages, rate, tools, failures)?;
                PlayOutcome::Combat { weapons, combat }
            }
            Play::Orders => PlayOutcome::Orders(OrdersPlay::run(packages, rate, tools, failures)?),
            Play::Transport => {
                PlayOutcome::Transport(TransportPlay::run(packages, rate, tools, failures)?)
            }
            Play::Entry => PlayOutcome::Entry(EntryPlay::run(packages, rate, tools, failures)?),
            Play::Repair => PlayOutcome::Repair(RepairPlay::run(packages, rate, tools, failures)?),
            Play::Garrison => {
                PlayOutcome::Garrison(GarrisonPlay::run(packages, rate, tools, failures)?)
            }
            Play::Sets => PlayOutcome::Sets(SetsPlay::run(packages, rate, tools, failures)?),
            Play::Salvage => {
                PlayOutcome::Salvage(SalvagePlay::run(packages, rate, tools, failures)?)
            }
            Play::Stealth => {
                PlayOutcome::Stealth(StealthPlay::run(packages, rate, tools, failures)?)
            }
            Play::Hole => PlayOutcome::Hole(HolePlay::run(packages, rate, tools, failures)?),
            Play::Pathfinder => {
                PlayOutcome::Pathfinder(PathPlay::run(packages, rate, tools, failures)?)
            }
            Play::Capture => {
                PlayOutcome::Capture(CapturePlay::run(packages, rate, tools, failures)?)
            }
            Play::Steal => {
                PlayOutcome::Steal(StealPlay::BLACK_LOTUS.run(packages, rate, tools, failures)?)
            }
            Play::CashHack => {
                PlayOutcome::CashHack(StealPlay::CASH_HACK.run(packages, rate, tools, failures)?)
            }
            Play::CashBounty => {
                PlayOutcome::CashBounty(BountyPlay::run(packages, rate, tools, failures)?)
            }
            Play::Spy => PlayOutcome::Spy(SpyPlay::run(packages, rate, tools, failures)?),
            Play::Avenger => {
                PlayOutcome::Avenger(AvengerPlay::run(packages, rate, tools, failures)?)
            }
            Play::Tunnel => PlayOutcome::Tunnel(TunnelPlay::run(packages, rate, tools, failures)?),
            Play::Worker => PlayOutcome::Worker(WorkerPlay::run(packages, rate, tools, failures)?),
            Play::Bike => PlayOutcome::Bike(BikePlay::run(packages, rate, tools, failures)?),
            Play::Hijack => PlayOutcome::Hijack(HijackPlay::run(packages, rate, tools, failures)?),
            Play::Pilot => PlayOutcome::Pilot(PilotPlay::run(packages, rate, tools, failures)?),
            Play::Deploy => PlayOutcome::Deploy(DeployPlay::run(packages, rate, tools, failures)?),
            Play::Plan => PlayOutcome::Plan(PlanPlay::run(packages, rate, tools, failures)?),
            Play::DropZone => {
                PlayOutcome::DropZone(DropZonePlay::run(packages, rate, tools, failures)?)
            }
            Play::Drone => PlayOutcome::Drone(DronePlay::run(packages, rate, tools, failures)?),
            Play::Demolitions => {
                PlayOutcome::Demolitions(DemolitionsPlay::run(packages, rate, tools, failures)?)
            }
            Play::Mines => PlayOutcome::Mines(MinesPlay::run(packages, rate, tools, failures)?),
            Play::Line => PlayOutcome::Line(LinePlay::run(packages, rate, tools, failures)?),
            Play::Crush => PlayOutcome::Crush(CrushPlay::run(packages, rate, tools, failures)?),
            Play::Fence => PlayOutcome::Fence(FencePlay::run(packages, rate, tools, failures)?),
            Play::Wall => PlayOutcome::Wall(WallPlay::run(packages, rate, tools, failures)?),
            Play::Docks => PlayOutcome::Docks(DockPlay::run(packages, rate, tools, failures)?),
            Play::Lightning => {
                PlayOutcome::Lightning(LightningPlay::run(packages, rate, tools, failures)?)
            }
            Play::FireWall => {
                PlayOutcome::FireWall(FireWallPlay::run(packages, rate, tools, failures)?)
            }
            Play::Toxin => PlayOutcome::Toxin(ToxinPlay::run(packages, rate, tools, failures)?),
            Play::Cannon => {
                PlayOutcome::Cannon(SuperweaponPlay::CANNON.run(packages, rate, tools, failures)?)
            }
            Play::Nuke => {
                PlayOutcome::Nuke(SuperweaponPlay::NUKE.run(packages, rate, tools, failures)?)
            }
            Play::ScudStorm => PlayOutcome::ScudStorm(
                SuperweaponPlay::SCUD_STORM.run(packages, rate, tools, failures)?,
            ),
            Play::Frenzy => PlayOutcome::Frenzy(FrenzyPlay::run(packages, rate, tools, failures)?),
            Play::Scrambler => {
                PlayOutcome::Scrambler(ScramblerPlay::run(packages, rate, tools, failures)?)
            }
            Play::Ambush => {
                PlayOutcome::Ambush(SpawnPlay::AMBUSH.run(packages, rate, tools, failures)?)
            }
            Play::SpyDrone => {
                PlayOutcome::SpyDrone(SpawnPlay::SPY_DRONE.run(packages, rate, tools, failures)?)
            }
            Play::SneakAttack => {
                PlayOutcome::SneakAttack(ConstructPlay::run(packages, rate, tools, failures)?)
            }
            Play::ClusterMines => PlayOutcome::ClusterMines(
                SpawnPlay::CLUSTER_MINES.run(packages, rate, tools, failures)?,
            ),
            Play::LeafletDrop => PlayOutcome::LeafletDrop(
                DisablePlay::LEAFLET_DROP.run(packages, rate, tools, failures)?,
            ),
            Play::EmpPulse => {
                PlayOutcome::EmpPulse(DisablePlay::EMP_PULSE.run(packages, rate, tools, failures)?)
            }
            Play::SpectreGunship => {
                PlayOutcome::SpectreGunship(GunshipPlay::run(packages, rate, tools, failures)?)
            }
            Play::Base => PlayOutcome::Base(BasePlay::run(packages, rate, tools, failures)?),
            Play::Attack => PlayOutcome::Attack(AttackPlay::run(packages, rate, tools, failures)?),
            Play::Alliance => {
                PlayOutcome::Alliance(AlliancePlay::run(packages, rate, tools, failures)?)
            }
            Play::SkirmishAi => {
                PlayOutcome::SkirmishAi(SkirmishAiPlay::run(packages, rate, tools, failures)?)
            }
            Play::Sides => PlayOutcome::Sides(SidesPlay::run(packages, rate, tools, failures)?),
            Play::Usa01 => PlayOutcome::Mission(MissionPlay::run(packages, rate, tools, failures)?),
            Play::Usa02 => PlayOutcome::Mission(Usa02Play::run(packages, rate, tools, failures)?),
            Play::Usa03 => PlayOutcome::Mission(Usa03Play::run(packages, rate, tools, failures)?),
            Play::TunnelGuard => {
                PlayOutcome::TunnelGuard(TunnelGuardPlay::run(packages, rate, tools, failures)?)
            }
            Play::Drive => PlayOutcome::Drive(StartDrive::run(packages, rate, tools, failures)?),
        })
    }
}
