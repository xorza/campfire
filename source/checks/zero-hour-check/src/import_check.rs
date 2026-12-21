use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use campfire_actions::ActionKind;
use campfire_client_files::{
    ActionLook, Chassis, ChassisRide, ClientFile, ClientObjects, ClientUnit, ClientUnits,
    EffectsFile, EndFile, HudFile, LayoutFile, LayoutWindow, LobbyMenu, LookDraw, MapConditions,
    MapPreview, OptionValues, OptionsMenu, ParticleDraw, Ridden, SetupMenu, ShellFile, SoundFile,
    TerrainFile,
};
use campfire_combat::{AttackData, CombatData, ModeCombatData, SecondLifeData};
use campfire_common::{DeclaredName, MapName};
use campfire_geometry::Grid;
use campfire_import::{
    AnimationDropCause, BridgeDropCause, ButtonDropCause, ContainDropCause, CrateDropCause,
    DecoyDropCause, EffectDropCause, HealDropCause, HoleDropCause, ImportLoss, Imported,
    MapScriptDropCause, PanelDropCause, PowerDropCause, RoadDropCause, SkirmishAiFile,
    SkirmishDropCause, SoundDropCause, StateDropCause, StealthDropCause, SupplyDropCause,
    UpgradeDropCause, WeaponDropCause, WindowDropCause,
};
use campfire_interaction::{EnterData, FireData, PickupData, RiderCount, RidesData};
use campfire_math::{Num, Vec3};
use campfire_mode::ModeParam;
use campfire_navigation::{LocomotorAppearance, LocomotorData, MapNavigationData};
use campfire_orders::RetaliateData;
use campfire_package::ModePackages;
use campfire_package_disk::PackageDir;
use campfire_package_format::PackageReader;
use campfire_production::{
    DockData, DropOffData, GatherDock, NodeData, RebuildData, RepairData, SellData,
};
use campfire_progression::{ModePerksData, TypeTracksData};
use campfire_projectiles::DecoysData;
use campfire_stats::{ModePoolsData, ModifiersData, UpgradeData, UpgradesData};
use campfire_units::{BoundsData, TypeTagsData};
use campfire_values::{PackagePath, Stat};
use campfire_vision::{GridData, StealthData, VisionData};
use tracing::info;

use crate::ai_counted::AiCounted;
use crate::cause_counts::CauseCounts;
use crate::decal_ground::DecalGround;
use crate::error::CheckError;
use crate::failure::{CheckFailure, Differs};
use crate::golden::{Golden, Measured};
use crate::map_scripts_counted::MapScriptsCounted;
use crate::pins::{
    AvengerSteps, BikeSteps, BountySteps, BridgeCounts, CaptureSteps, CombatSteps, ConstructSteps,
    ContainedCounts, CrateCounts, CrushSteps, DemolitionsSteps, DisableSteps, DockSteps,
    DrivenCounts, DroneSteps, DropZoneSteps, EffectCounts, EndCounts, EntrySteps, FactorySteps,
    FenceSteps, FightSteps, Fingerprints, FireWallSteps, FoughtCounts, FrenzySteps, GarrisonSteps,
    GunshipSteps, HZ, HealCounts, HelicopterSteps, HijackSteps, HoleSteps, LightningSteps,
    LineSteps, LookCounts, MapCounts, MapScriptCounts, MinesSteps, OrdersSteps, PanelCounts,
    PathSteps, PilotSteps, ProducedCounts, ProductionSteps, RangerLook, RepairSteps, RoadCounts,
    SaleSteps, SalvageSteps, ScramblerSteps, SetsSteps, ShellCounts, SkirmishAiCounts,
    SkirmishTicks, SoundCounts, SpawnSteps, SpySteps, StealSteps, StealthCounts, StealthSteps,
    SuperweaponMeasures, SuperweaponSteps, SuppliedCounts, SupplySteps, TerrainCounts,
    TerrainDrawn, ToxinSteps, TransportSteps, TunnelSteps, UpgradeSteps, UpgradedCounts, WallSteps,
    WorkerSteps,
};
use crate::play::Play;
use crate::play_run::{PlayOutcome, PlayRun, PlayRunner};
use crate::play_selection::PlaySelection;
use crate::play_work::PlayWork;
use crate::skirmish_play::SkirmishSteps;

/// The checks of an import, a group at a time, each failure it finds kept: the import's report,
/// its game package, the mode of `MAP` loaded from it, the values the golden file pins, none in
/// a run that blesses, and what the checks measured of them.
#[derive(Debug)]
pub(crate) struct ImportCheck<'a> {
    pub(crate) imported: &'a Imported,
    /// The mode's directory, which each play reads again.
    pub(crate) dir: &'a PackageDir,
    pub(crate) map: &'a MapName,
    pub(crate) packages: ModePackages,
    pub(crate) golden: Option<Golden>,
    pub(crate) measured: Measured,
    pub(crate) failures: Vec<CheckFailure>,
    pub(crate) selection: &'a PlaySelection,
    /// Each play's cost, as the golden file pins its work, which orders the plays' start.
    pub(crate) costs: &'a BTreeMap<Play, u64>,
}

impl ImportCheck<'_> {
    /// The value the golden file pins of `got`, which `of` reads; `got` itself in a run that
    /// blesses, which pins what it measures.
    fn pinned<T>(&self, of: impl FnOnce(&Golden) -> T, got: T) -> T {
        self.golden.as_ref().map_or(got, of)
    }

    /// The import's fingerprints, `got`.
    pub(crate) fn fingerprints(&mut self, got: Fingerprints) {
        let expected = self.pinned(|golden| golden.fingerprints, got);
        self.failures
            .extend(Differs::of(got, expected).map(CheckFailure::Fingerprints));
        self.measured.fingerprints = Some(got);
    }

    /// Tournament Desert's heights, units, client objects, markers, terrain, roads and walls.
    pub(crate) fn map(&mut self) -> Result<(), CheckError> {
        let files = &self.packages.mode().package.files;
        let heights = self
            .packages
            .heights()
            .map_or([0, 0], |grid| [grid.columns(), grid.rows()]);
        let placed = &self.packages.map().units;
        let by_type = tally(placed.iter().map(|unit| unit.unit_type.as_str()));
        let client: ClientObjects = client_file(files, &ClientObjects::path(self.map))?;
        let by_look = tally(client.objects.iter().map(|object| object.look.as_str()));
        info!(units = %listed(&by_type), "Tournament Desert's units by type");
        info!(objects = %listed(&by_look), "Tournament Desert's client objects by look");
        let navigation = self.packages.map().section::<MapNavigationData>();
        let bounds = self.packages.map().section::<BoundsData>();
        let cell = self
            .packages
            .map()
            .section::<GridData>()
            .map(|grid| grid.cell);
        let grid = bounds
            .zip(cell)
            .and_then(|(bounds, cell)| Grid::new(cell, bounds.0));
        let types = self.packages.content().units.values();
        let data = self.packages.data();
        let perks = data.section::<ModePerksData>().map(|perks| &perks.0);
        let granted = data.params.iter().filter_map(|(name, param)| match param {
            ModeParam::List(perks) if name.as_str().starts_with("perks_") => Some(perks.len()),
            _ => None,
        });
        let counts = MapCounts {
            heights,
            units: placed.len(),
            unit_types: by_type.len(),
            client_objects: client.objects.len(),
            object_looks: by_look.len(),
            markers: self.packages.map().markers.len(),
            walls: navigation.map_or(0, |navigation| navigation.walls.len()),
            grid: grid.map_or([0, 0], |grid| [grid.columns(), grid.rows()]),
            seers: types
                .clone()
                .filter(|unit| unit.section::<VisionData>().is_some())
                .count(),
            trainable: types
                .filter(|unit| unit.section::<TypeTracksData>().is_some())
                .count(),
            untrainable: self
                .imported
                .losses
                .iter()
                .filter(|loss| matches!(loss, ImportLoss::Untrainable(_)))
                .count(),
            perks: perks.map_or(0, BTreeMap::len),
            learnable: perks.map_or(0, |perks| {
                perks.values().filter(|perk| perk.cost.is_some()).count()
            }),
            granted: granted.sum(),
        };
        let terrain: TerrainFile = client_file(files, &TerrainFile::path(self.map))?;
        let drawn = TerrainDrawn {
            quads: terrain.quads().ground.len(),
            counts: TerrainCounts {
                overlays: terrain.quads().overlays.len(),
                decals: terrain.decals().triangles.len(),
                copies: terrain.texture().copies.len(),
                wraps: terrain.texture().wraps.len(),
            },
        };
        let untextured = self.imported.losses.iter().find_map(|loss| match loss {
            ImportLoss::UntexturedCells { map, cells } if map == self.map => Some(*cells),
            _ => None,
        });
        let untextured = untextured.unwrap_or(0);
        if untextured > 0 {
            self.failures.push(CheckFailure::Untextured(untextured));
        }
        if let Some(grid) = self.packages.heights() {
            let decals = DecalGround::of(grid, &terrain);
            info!(
                off = decals.off,
                most = decals.most,
                "Tournament Desert's decals on the ground"
            );
            if decals.off > 0 {
                self.failures.push(CheckFailure::OffGround(decals));
            }
        }
        let pinned = self.pinned(|golden| golden.map, counts);
        self.failures
            .extend(Differs::of(counts, pinned).map(CheckFailure::Map));
        let layers = self.pinned(|golden| golden.terrain, drawn.counts);
        let expected = TerrainDrawn::expected(pinned.heights, layers);
        self.failures
            .extend(Differs::of(drawn, expected).map(CheckFailure::Terrain));
        self.measured.map = Some(counts);
        self.measured.terrain = Some(drawn.counts);
        let pieces = self
            .imported
            .roads
            .get(self.map)
            .copied()
            .unwrap_or_default();
        let mut dropped = [0; RoadDropCause::ALL.len()];
        for loss in &self.imported.losses {
            if let ImportLoss::Road { map, dropped: road } = loss
                && map == self.map
            {
                info!("{loss}");
                let at = RoadDropCause::ALL
                    .iter()
                    .position(|&cause| cause == road.cause);
                dropped[at.expect("`ALL` holds every cause")] += road.count;
            }
        }
        let roads = RoadCounts {
            segments: pieces.segments,
            curves: pieces.curves,
            miters: pieces.miters,
            tees: pieces.tees,
            four_ways: pieces.four_ways,
            ys: pieces.ys,
            hs: pieces.hs,
            joins: pieces.joins,
            dropped: dropped.into(),
        };
        let expected = self.pinned(|golden| golden.roads, roads);
        self.failures
            .extend(Differs::of(roads, expected).map(CheckFailure::Roads));
        self.measured.roads = Some(roads);
        info!(%roads, "Tournament Desert's roads");
        info!(
            samples = %format!("{} × {}", heights[0], heights[1]),
            units = counts.units,
            types = counts.unit_types,
            objects = counts.client_objects,
            looks = counts.object_looks,
            markers = counts.markers,
            quads = drawn.quads,
            overlays = drawn.counts.overlays,
            decals = drawn.counts.decals,
            copies = drawn.counts.copies,
            wraps = drawn.counts.wraps,
            untextured,
            walls = counts.walls,
            "Tournament Desert loaded"
        );
        Ok(())
    }

    /// The looks of more than one state, and the client objects' of variants, the unit looks that
    /// draw nothing, the states of every unit look, the conditions of no test, the maps of night
    /// and of snow among those the import wrote, the animations the looks name converted and
    /// dropped, by cause, the looks of tires and of a suspension, and those a tread rides flat and
    /// over.
    pub(crate) fn looks(&mut self) -> Result<(), CheckError> {
        let files = &self.packages.mode().package.files;
        let unit_looks: ClientUnits = client_file(files, &ClientUnits::path())?;
        let states_of = |look: &ClientUnit| {
            let draws = look.every_draw();
            draws.map(|draw| draw.states().len()).sum::<usize>()
        };
        let varied_units = unit_looks
            .units()
            .values()
            .filter(|look| look.every_draw().any(|draw| draw.states().len() > 1))
            .count();
        let varied_objects = unit_looks.objects().values();
        let varied = varied_units
            + varied_objects
                .filter(|look| !look.variants.is_empty())
                .count();
        let empty = unit_looks
            .units()
            .values()
            .filter(|look| look.draws.is_empty())
            .count();
        let states = unit_looks.units().values().map(states_of).sum();
        let untested = unit_looks
            .units()
            .values()
            .flat_map(ClientUnit::every_draw)
            .flat_map(|draw| draw.states().iter().flat_map(|state| &state.sets))
            .filter(|set| set.untested() > 0)
            .count();
        let tired = unit_looks
            .units()
            .values()
            .filter(|look| {
                let mut variations = look.variations.iter();
                look.tires.is_some() || variations.any(|variation| variation.tires.is_some())
            })
            .count();
        let suspended = unit_looks
            .units()
            .values()
            .filter(|look| match &look.chassis {
                Some(Chassis::Sprung(sprung)) => match &sprung.ride {
                    ChassisRide::Wheels(ride) | ChassisRide::Motorcycle(ride) => {
                        ride.suspension.is_some()
                    }
                    ChassisRide::Treads | ChassisRide::Air(_) => false,
                },
                Some(Chassis::Thrust(_)) | None => false,
            })
            .count();
        let ridden = [
            |ridden: Ridden| matches!(ridden, Ridden::Flat(_)),
            |ridden: Ridden| ridden == Ridden::Over,
        ]
        .map(|of| {
            let looks = unit_looks.units().values();
            looks.filter(|look| look.ridden.is_some_and(of)).count()
        });
        let [night, snow] = ["night", "snow"].map(|name| DeclaredName::new(name).expect("a name"));
        let mut drawn = LookCounts {
            varied,
            empty,
            states,
            untested,
            night: 0,
            snowy: 0,
            animations: files.files_under("client/animations").count(),
            dropped_animations: self.dropped(AnimationDropCause::ALL, |loss| match loss {
                ImportLoss::Animation(animation) => Some(animation.cause),
                _ => None,
            }),
            dropped_states: StateDropCause::ALL
                .map(|cause| {
                    let losses = self.imported.losses.iter();
                    let states = losses.filter_map(|loss| match loss {
                        ImportLoss::States(dropped) if dropped.cause == cause => {
                            Some(dropped.states)
                        }
                        _ => None,
                    });
                    states.sum()
                })
                .into(),
            tired,
            suspended,
            ridden,
        };
        for other in &self.imported.maps {
            let held: MapConditions = client_file(files, &MapConditions::path(other))?;
            drawn.night += usize::from(held.conditions.contains(&night));
            drawn.snowy += usize::from(held.conditions.contains(&snow));
        }
        let expected = self.pinned(|golden| golden.looks, drawn);
        self.failures
            .extend(Differs::of(drawn, expected).map(CheckFailure::Looks));
        self.measured.looks = Some(drawn);
        info!(%drawn, "the looks of night and snow, and their animations");
        let ranger = RangerLook::of(&unit_looks);
        let expected = self.pinned(|golden| golden.ranger.clone(), ranger.clone());
        self.failures
            .extend(Differs::of(ranger.clone(), expected).map(CheckFailure::Ranger));
        info!(%ranger, "the Ranger's animations");
        self.measured.ranger = Some(ranger);
        Ok(())
    }

    /// The waypoints the import dropped of every map it wrote, which loads in the imported
    /// mode, as the import's own load checks; its road segments of no type, which the install's
    /// road of id 1 takes (09-zero-hour.md, A road's type is `Roads.ini`'s); and its maps'
    /// bridges.
    pub(crate) fn other_maps(&mut self) {
        let mut untyped = 0;
        for loss in &self.imported.losses {
            match loss {
                ImportLoss::Waypoint { .. }
                | ImportLoss::Area { .. }
                | ImportLoss::Label { .. }
                | ImportLoss::Placed { .. } => {
                    info!("{loss}");
                }
                ImportLoss::Road { dropped, .. } if dropped.cause == RoadDropCause::NoType => {
                    info!("{loss}");
                    untyped += dropped.count;
                }
                _ => {}
            }
        }
        if untyped > 0 {
            self.failures.push(CheckFailure::UntypedRoads(untyped));
        }
        info!(maps = self.imported.maps.len(), "the imported maps loaded");
        let laid = self.imported.bridges.values();
        let bridges = BridgeCounts {
            maps: laid
                .clone()
                .filter(|map| map.decks + map.towers > 0)
                .count(),
            decks: laid.clone().map(|map| map.decks).sum(),
            towers: laid.map(|map| map.towers).sum(),
            dropped: self.dropped(BridgeDropCause::ALL, |loss| match loss {
                ImportLoss::Bridge { dropped, .. } => Some(dropped.cause),
                _ => None,
            }),
        };
        let expected = self.pinned(|golden| golden.bridges, bridges);
        self.failures
            .extend(Differs::of(bridges, expected).map(CheckFailure::Bridges));
        self.measured.bridges = Some(bridges);
        info!(%bridges, "the maps' bridges");
    }

    /// The trains and builds of every command set, the unit types that sell, the buttons
    /// dropped, by cause, the unit types that rebuild, and the holes dropped, by cause.
    pub(crate) fn production(&mut self) {
        let units = self.packages.content().units.values();
        let sells = units.filter(|unit| unit.section::<SellData>().is_some());
        let units = self.packages.content().units.values();
        let rebuilds = units.filter(|unit| unit.section::<RebuildData>().is_some());
        let produced = ProducedCounts {
            trains: self.kind_count(ActionKind::Train),
            builds: self.kind_count(ActionKind::Build),
            sells: sells.count(),
            dropped: self.dropped(ButtonDropCause::ALL, |loss| match loss {
                ImportLoss::Button(button) => Some(button.cause),
                _ => None,
            }),
            casts: self.kind_count(ActionKind::Cast),
            powers_dropped: self.dropped(PowerDropCause::ALL, |loss| match loss {
                ImportLoss::Power(button) => Some(button.cause),
                _ => None,
            }),
            rebuilds: rebuilds.count(),
            holes_dropped: self.dropped(HoleDropCause::ALL, |loss| match loss {
                ImportLoss::Hole(dropped) => Some(dropped.cause),
                _ => None,
            }),
        };
        let expected = self.pinned(|golden| golden.produced, produced);
        self.failures
            .extend(Differs::of(produced, expected).map(CheckFailure::Produced));
        self.measured.produced = Some(produced);
        info!(
            trains = produced.trains,
            builds = produced.builds,
            sells = produced.sells,
            dropped = ?produced.dropped,
            casts = produced.casts,
            powers_dropped = ?produced.powers_dropped,
            rebuilds = produced.rebuilds,
            holes_dropped = ?produced.holes_dropped,
            "the command sets' trains, builds, sales and powers, and the holes"
        );
    }

    /// The researches of every command set, the upgrade entries the unit types hold, and the
    /// modules and objects of sets dropped, by cause.
    pub(crate) fn upgrades(&mut self) {
        let units = self.packages.content().units.values();
        let entries = units
            .filter_map(|unit| unit.section::<UpgradesData>())
            .map(|upgrades| upgrades.0.len())
            .sum();
        let upgraded = UpgradedCounts {
            researches: self.kind_count(ActionKind::Research),
            entries,
            dropped: self.dropped(UpgradeDropCause::ALL, |loss| match loss {
                ImportLoss::Upgrade(object) => Some(object.cause),
                ImportLoss::UpgradeModule { cause, .. } => Some(*cause),
                _ => None,
            }),
        };
        let expected = self.pinned(|golden| golden.upgraded, upgraded);
        self.failures
            .extend(Differs::of(upgraded, expected).map(CheckFailure::Upgraded));
        self.measured.upgraded = Some(upgraded);
        info!(%upgraded, "the researches and the upgrade entries");
    }

    /// The docks' nodes, the supply centers' drop-offs, those of each a drive, the gatherers'
    /// gathers, the hackers' hacks, each action whose channel pays, and the supply dropped, by
    /// cause.
    pub(crate) fn supply(&mut self) {
        let units = self.packages.content().units.values();
        let drives = |dock: Option<GatherDock>| dock.is_some_and(|dock| dock.drive.is_some());
        let mut counts = [[0; 2]; 2];
        for unit in units {
            let node = unit.section::<NodeData>().map(|node| node.dock);
            let drop_off = unit.section::<DropOffData>().map(|drop_off| drop_off.dock);
            for (count, dock) in counts.iter_mut().zip([node, drop_off]) {
                count[0] += usize::from(dock.is_some());
                count[1] += usize::from(dock.is_some_and(drives));
            }
        }
        let [[nodes, driven_nodes], [drop_offs, driven_drop_offs]] = counts;
        let supplied = SuppliedCounts {
            nodes,
            drop_offs,
            driven: [driven_nodes, driven_drop_offs],
            gathers: self.kind_count(ActionKind::Gather),
            hacks: self
                .packages
                .content()
                .actions()
                .values()
                .filter(|action| {
                    let channel = action.keys.channel.as_ref();
                    channel.is_some_and(|channel| channel.pays.is_some())
                })
                .count(),
            dropped: self.dropped(SupplyDropCause::ALL, |loss| match loss {
                ImportLoss::Supply(supply) => Some(supply.cause),
                _ => None,
            }),
        };
        let expected = self.pinned(|golden| golden.supplied, supplied);
        self.failures
            .extend(Differs::of(supplied, expected).map(CheckFailure::Supplied));
        self.measured.supplied = Some(supplied);
        info!(
            nodes = supplied.nodes,
            drop_offs = supplied.drop_offs,
            driven = ?supplied.driven,
            gathers = supplied.gathers,
            hacks = supplied.hacks,
            dropped = ?supplied.dropped,
            "the docks, supply centers, gatherers and hackers"
        );
    }

    /// The transports, the garrisons and the parachutes, the garrisons of fire points, the riders,
    /// and the contain modules dropped, by cause.
    pub(crate) fn contains(&mut self) {
        let mut contained = ContainedCounts {
            transports: 0,
            garrisons: 0,
            parachutes: 0,
            fire_points: 0,
            riders: 0,
            dropped: self.dropped(ContainDropCause::ALL, |loss| match loss {
                ImportLoss::Contain(contain) => Some(contain.cause),
                _ => None,
            }),
        };
        for unit in self.packages.content().units.values() {
            contained.riders += usize::from(unit.section::<RidesData>().is_some());
            let Some(enter) = unit.section::<EnterData>() else {
                continue;
            };
            // A heal container is none of them, and the heals count it; a container that lands
            // is a parachute.
            match (enter.counts, enter.heals, enter.lands) {
                (_, true, _) => {}
                (_, false, true) => contained.parachutes += 1,
                (RiderCount::Size, false, false) => contained.transports += 1,
                (RiderCount::One, false, false) => contained.garrisons += 1,
            }
            contained.fire_points += usize::from(matches!(enter.fire, FireData::Points(_)));
        }
        let expected = self.pinned(|golden| golden.contained, contained);
        self.failures
            .extend(Differs::of(contained, expected).map(CheckFailure::Contained));
        self.measured.contained = Some(contained);
        info!(%contained, "the transports, garrisons, parachutes and riders");
    }

    /// The pickups, the types of death actions, and the crates dropped, by cause.
    pub(crate) fn crates(&mut self) {
        let mut crates = CrateCounts {
            pickups: 0,
            dying: 0,
            dropped: self.dropped(CrateDropCause::ALL, |loss| match loss {
                ImportLoss::Crate(dropped) => Some(dropped.cause),
                _ => None,
            }),
        };
        for unit in self.packages.content().units.values() {
            crates.pickups += usize::from(unit.section::<PickupData>().is_some());
            let combat = unit.section::<CombatData>();
            crates.dying += usize::from(combat.is_some_and(|combat| !combat.deaths.is_empty()));
        }
        let expected = self.pinned(|golden| golden.crates, crates);
        self.failures
            .extend(Differs::of(crates, expected).map(CheckFailure::Crates));
        self.measured.crates = Some(crates);
        info!(%crates, "the pickups and the types of death actions");
    }

    /// The types that hide, those of them once camouflaged, the detectors, those of them of a
    /// range of their own, and the stealths and detectors dropped, by cause.
    pub(crate) fn stealth(&mut self) {
        let mut stealth = StealthCounts {
            stealthy: 0,
            camouflaged: 0,
            detectors: 0,
            ranged: 0,
            dropped: self.dropped(StealthDropCause::ALL, |loss| match loss {
                ImportLoss::Stealth(dropped) => Some(dropped.cause),
                _ => None,
            }),
        };
        let detector = DeclaredName::new("detector").expect("a declared name");
        for unit in self.packages.content().units.values() {
            if let Some(hides) = unit.section::<StealthData>() {
                stealth.stealthy += 1;
                let tagged = (hides.requires.iter())
                    .any(|filter| filter.filter().tags.iter().any(|tag| !tag.negated));
                stealth.camouflaged += usize::from(tagged);
            }
            let tags = unit.section::<TypeTagsData>();
            if tags.is_some_and(|tags| tags.0.contains(&detector)) {
                stealth.detectors += 1;
                let vision = unit.section::<VisionData>();
                stealth.ranged += usize::from(vision.is_some_and(|vision| vision.detect.is_some()));
            }
        }
        let expected = self.pinned(|golden| golden.stealth, stealth);
        self.failures
            .extend(Differs::of(stealth, expected).map(CheckFailure::Stealth));
        self.measured.stealth = Some(stealth);
        info!(%stealth, "the stealths and the detectors");
    }

    /// The types that regenerate, that heal by regen, that heal their riders and that heal them
    /// whole, and the heal modules dropped, by cause.
    pub(crate) fn heals(&mut self) {
        let data = self.packages.data();
        let combat = data.section_or_default::<ModeCombatData>();
        let pools = data.section_or_default::<ModePoolsData>();
        let life = combat.life.as_ref().and_then(|life| pools.0.get(life));
        let content = self.packages.content();
        let none = ModifiersData::default();
        let modifiers = &content.sections.get::<ModifiersData>().unwrap_or(&none).0;
        let changes = |name: &DeclaredName, stat: Option<&Stat>| {
            let modifier = modifiers.get(name);
            stat.zip(modifier)
                .is_some_and(|(stat, modifier)| modifier.stats.contains_key(stat))
        };
        let regen = life.and_then(|life| life.regen.as_ref());
        let share = life.and_then(|life| life.regen_share.as_ref());
        let heals = |name: &DeclaredName| {
            let aura = modifiers
                .get(name)
                .and_then(|modifier| modifier.aura.as_ref());
            changes(name, regen) || aura.is_some_and(|aura| changes(&aura.modifier, regen))
        };
        let mut healed = HealCounts {
            regenerating: 0,
            healing: 0,
            rider_healing: 0,
            whole_healing: 0,
            repairing: 0,
            searching: 0,
            docking: 0,
            pointed: 0,
            dropped: self.dropped(HealDropCause::ALL, |loss| match loss {
                ImportLoss::Heal(heal) => Some(heal.cause),
                _ => None,
            }),
        };
        for unit in content.units.values() {
            let entries = unit.section::<UpgradesData>().into_iter();
            let entries: Vec<&UpgradeData> = entries.flat_map(|upgrades| &upgrades.0).collect();
            let struck = |entry: &&UpgradeData| {
                combat
                    .struck
                    .as_ref()
                    .is_some_and(|struck| entry.conflicts.contains(struck))
            };
            healed.regenerating += usize::from(entries.iter().any(struck));
            healed.healing += usize::from(entries.iter().any(|entry| heals(&entry.modifier)));
            let enter = unit.section::<EnterData>();
            let riders = enter.and_then(|enter| enter.modifier.as_ref());
            healed.rider_healing += usize::from(riders.is_some_and(|name| changes(name, share)));
            healed.whole_healing += usize::from(enter.is_some_and(|enter| enter.heals));
            let repair = unit.section::<RepairData>();
            healed.repairing += usize::from(repair.is_some());
            healed.searching += usize::from(repair.is_some_and(|repair| repair.idle.is_some()));
            let dock = unit.section::<DockData>();
            healed.docking += usize::from(dock.is_some());
            healed.pointed += usize::from(dock.is_some_and(|dock| dock.point.is_some()));
        }
        let expected = self.pinned(|golden| golden.heals, healed);
        self.failures
            .extend(Differs::of(healed, expected).map(CheckFailure::Heals));
        self.measured.heals = Some(healed);
        info!(%healed, "the regenerating and healing types");
    }

    /// The panel: the actions' icons, keys and cursors, the looks' places, the grid's
    /// commands of an icon, and the buttons dropped or shown in part, by cause.
    pub(crate) fn panel(&mut self) -> Result<(), CheckError> {
        let files = &self.packages.mode().package.files;
        let units: ClientUnits = client_file(files, &ClientUnits::path())?;
        let hud: HudFile = client_file(files, &HudFile::path())?;
        let actions = units.actions().values();
        let looks = units.units().values().filter(|look| !look.panel.is_empty());
        let panel = PanelCounts {
            icons: actions.clone().filter(|look| look.icon.is_some()).count(),
            keys: actions.clone().filter(|look| look.key.is_some()).count(),
            cursors: actions.filter(|look| look.cursor.is_some()).count(),
            panels: looks.clone().count(),
            places: looks.map(|look| look.panel.iter().count()).sum(),
            commands: (hud.panel.commands.values())
                .filter(|look| look.icon.is_some())
                .count(),
            dropped: self.dropped(PanelDropCause::ALL, |loss| match loss {
                ImportLoss::Panel(button) => Some(button.cause),
                _ => None,
            }),
        };
        let expected = self.pinned(|golden| golden.panel, panel);
        self.failures
            .extend(Differs::of(panel, expected).map(CheckFailure::Panel));
        self.measured.panel = Some(panel);
        info!(%panel, "the command panel");
        Ok(())
    }

    /// The end's screens: the layouts the end's file names, their windows and labels, the score
    /// screen's rows and icons, and the windows dropped or drawn in part, by cause.
    pub(crate) fn end(&mut self) -> Result<(), CheckError> {
        let files = &self.packages.mode().package.files;
        let file: EndFile = client_file(files, &EndFile::path())?;
        let names = [
            &file.banners.victory,
            &file.banners.defeat,
            file.score.layout(),
        ];
        let mut layouts = Vec::with_capacity(names.len());
        for name in names {
            layouts.push(client_file::<LayoutFile>(files, &LayoutFile::path(name))?);
        }
        let windows = layouts.iter().flat_map(LayoutFile::windows);
        let picks = file.score.picks();
        let sides = picks.and_then(|picks| picks.sides.as_ref());
        let end = EndCounts {
            layouts: layouts.len(),
            windows: windows.clone().count(),
            labels: windows
                .filter(|window| window.text.as_ref().is_some_and(|text| text.id.is_some()))
                .count(),
            rows: file.score.rows().len(),
            icons: picks.map_or(0, |picks| picks.icons.len()),
            sides: sides.map_or(0, |sides| sides.groups().len()),
            dropped: self.dropped(WindowDropCause::ALL, |loss| match loss {
                ImportLoss::Window(window) => Some(window.cause),
                _ => None,
            }),
        };
        let expected = self.pinned(|golden| golden.end, end);
        self.failures
            .extend(Differs::of(end, expected).map(CheckFailure::End));
        self.measured.end = Some(end);
        info!(%end, "the end's screens");
        Ok(())
    }

    /// The shell's layouts, their windows and labels, its main menu's drop-downs and buttons, the
    /// rows of its skirmish's setup, the maps it offers, and its options' sliders.
    pub(crate) fn shell(&mut self) -> Result<(), CheckError> {
        let files = &self.packages.mode().package.files;
        let file: ShellFile = client_file(files, &ShellFile::path())?;
        let menu = file.main_menu();
        let setup = file.setup().map(SetupMenu::fields);
        let options = file.options().map(OptionsMenu::fields);
        let lobby = file.lobby().map(LobbyMenu::fields);
        let layouts = [menu.layout()]
            .into_iter()
            .chain(
                setup
                    .iter()
                    .flat_map(|setup| [&setup.layout, &setup.map_list.layout]),
            )
            .chain(options.map(|options| &options.layout))
            .chain(lobby.map(|lobby| &lobby.layout));
        let layouts = layouts
            .map(|name| client_file::<LayoutFile>(files, &LayoutFile::path(name)))
            .collect::<Result<Vec<_>, _>>()?;
        let windows: Vec<&LayoutWindow> = layouts.iter().flat_map(LayoutFile::windows).collect();
        let previews = files
            .files_under("client/maps")
            .filter(|path| path.as_str().ends_with("/preview.toml"))
            .map(|path| client_file::<MapPreview>(files, path))
            .collect::<Result<Vec<_>, _>>()?;
        let money =
            setup
                .iter()
                .flat_map(|setup| &setup.options)
                .map(|option| match &option.values {
                    OptionValues::Rows(rows) => rows.len(),
                    OptionValues::Check { .. } => 0,
                });
        let picked = |choice: &str| {
            let picks = setup.iter().flat_map(|setup| &setup.picks);
            let pick = picks.filter(|pick| pick.choice.as_str() == choice);
            pick.map(|pick| pick.values.len()).sum()
        };
        let shell = ShellCounts {
            layouts: layouts.len(),
            windows: windows.len(),
            labels: (windows.iter())
                .filter(|window| window.text.as_ref().is_some_and(|text| text.id.is_some()))
                .count(),
            menus: menu.menus().len(),
            buttons: menu.buttons().len(),
            factions: picked("faction"),
            colors: picked("color"),
            money: money.sum(),
            maps: previews.len(),
            pictures: (previews.iter())
                .filter(|preview| preview.picture().is_some())
                .count(),
            sliders: options.map_or(0, |options| options.sliders.len()),
            lobby: lobby.map_or(0, |lobby| lobby.windows().count()),
        };
        let expected = self.pinned(|golden| golden.shell, shell);
        self.failures
            .extend(Differs::of(shell, expected).map(CheckFailure::Shell));
        self.measured.shell = Some(shell);
        info!(%shell, "the shell");
        Ok(())
    }

    /// The sounds, the lists, the fires and the looks that name them, the files of the sounds and
    /// of the music, the playlists, and the sounds dropped, by cause.
    pub(crate) fn sounds(&mut self) -> Result<(), CheckError> {
        let files = &self.packages.mode().package.files;
        let effects: EffectsFile = client_file(files, &EffectsFile::path())?;
        let units: ClientUnits = client_file(files, &ClientUnits::path())?;
        let sound: SoundFile = client_file(files, &SoundFile::path())?;
        let lists = effects.lists().values();
        let sounds = SoundCounts {
            sounds: effects.sounds().len(),
            lists: lists.filter(|list| !list.sounds.is_empty()).count(),
            fires: (units.actions().values())
                .filter(|look| look.fire_sound.is_some())
                .count(),
            voiced: (units.units().values())
                .filter(|look| !look.voices.is_empty())
                .count(),
            files: files.files_under("client/sounds").count(),
            tracks: files.files_under("client/music").count(),
            playlists: sound.music.map_or(0, |music| music.playlists.len()),
            dropped: self.dropped(SoundDropCause::ALL, |loss| match loss {
                ImportLoss::Sound(event) => Some(event.cause),
                _ => None,
            }),
        };
        let expected = self.pinned(|golden| golden.sounds, sounds);
        self.failures
            .extend(Differs::of(sounds, expected).map(CheckFailure::Sounds));
        self.measured.sounds = Some(sounds);
        info!(%sounds, "the sounds");
        Ok(())
    }

    /// The maps of a file of scripts, their scripts, those of a group, their groups, conditions
    /// and actions, and the parts dropped, by cause.
    pub(crate) fn map_scripts(&mut self) -> Result<(), CheckError> {
        let mut counts = MapScriptCounts {
            maps: 0,
            scripts: 0,
            grouped: 0,
            groups: 0,
            conditions: 0,
            actions: 0,
            dropped: self.dropped(MapScriptDropCause::ALL, |loss| match loss {
                ImportLoss::MapScript { dropped, .. } => Some(dropped.cause),
                _ => None,
            }),
        };
        for package in self.packages.packages() {
            let files = &package.package.files;
            let paths = files.files_under("map");
            for path in paths.filter(|path| path.as_str().ends_with("/data.toml")) {
                let file: MapScriptsCounted = files.read_data(path)?;
                counts.maps += 1;
                counts.scripts += file.scripts.len();
                counts.groups += file.groups.len();
                for script in &file.scripts {
                    counts.grouped += usize::from(script.group.is_some());
                    counts.conditions += script.conditions.iter().map(Vec::len).sum::<usize>();
                    counts.actions += script.actions.len() + script.actions_false.len();
                }
            }
        }
        let expected = self.pinned(|golden| golden.map_scripts, counts);
        self.failures
            .extend(Differs::of(counts, expected).map(CheckFailure::MapScripts));
        self.measured.map_scripts = Some(counts);
        info!(%counts, "the maps' scripts");
        Ok(())
    }

    /// The factions of a skirmish AI, their structures, scripts, groups and teams, and the names
    /// dropped or kept unconverted, by cause.
    pub(crate) fn skirmish_ai(&mut self) -> Result<(), CheckError> {
        let files = &self.packages.mode().package.files;
        let file: AiCounted = files.read_data(&SkirmishAiFile::path())?;
        let factions = file.factions.values();
        let grouped = factions.clone().flat_map(|faction| &faction.groups);
        let ai = SkirmishAiCounts {
            factions: file.factions.len(),
            structures: factions
                .clone()
                .map(|faction| faction.build_list.len())
                .sum(),
            scripts: factions.clone().map(|faction| faction.scripts.len()).sum(),
            grouped: grouped.clone().map(|group| group.scripts.len()).sum(),
            groups: grouped.count(),
            teams: factions.map(|faction| faction.teams.len()).sum(),
            dropped: self.dropped(SkirmishDropCause::ALL, |loss| match loss {
                ImportLoss::Skirmish(name) => Some(name.cause),
                _ => None,
            }),
        };
        let expected = self.pinned(|golden| golden.skirmish_ai, ai);
        self.failures
            .extend(Differs::of(ai, expected).map(CheckFailure::SkirmishAi));
        self.measured.skirmish_ai = Some(ai);
        info!(%ai, "the skirmish AI");
        Ok(())
    }

    /// The particle systems and effect lists, the textures they draw, the effects the actions, the
    /// looks and their states name, and the effects dropped, by cause.
    pub(crate) fn effects(&mut self) -> Result<(), CheckError> {
        let files = &self.packages.mode().package.files;
        let file: EffectsFile = client_file(files, &EffectsFile::path())?;
        let textures: BTreeSet<_> = (file.systems().values())
            .filter_map(|system| match &system.draw {
                ParticleDraw::Painted { texture, .. } => Some(texture),
                ParticleDraw::Smudge { .. } => None,
            })
            .collect();
        let units: ClientUnits = client_file(files, &ClientUnits::path())?;
        let actions = units.actions().values();
        let named = |of: fn(&ActionLook) -> bool| actions.clone().filter(|look| of(look)).count();
        let looks = units.units().values();
        let states = looks
            .clone()
            .flat_map(ClientUnit::every_draw)
            .flat_map(LookDraw::states);
        let damages = looks.clone().filter_map(|look| look.damage.as_ref());
        let effects = EffectCounts {
            systems: file.systems().len(),
            lists: file.lists().len(),
            textures: textures.len(),
            fires: named(|look| look.fire.is_some()),
            hits: named(|look| look.hit.is_some()),
            trails: looks.clone().filter(|look| look.trail.is_some()).count(),
            ends: looks.clone().filter(|look| look.end.is_some()).count(),
            deaths: looks.clone().filter(|look| !look.death.is_empty()).count(),
            bones: states.filter(|state| !state.fire_bones.is_empty()).count(),
            staged: damages
                .clone()
                .filter(|damage| !damage.stages().iter().all(|stage| stage.effects.is_empty()))
                .count(),
            spreading: damages
                .filter(|damage| !damage.spreads().is_empty())
                .count(),
            dropped: self.dropped(EffectDropCause::ALL, |loss| match loss {
                ImportLoss::Effect(effect) => Some(effect.cause),
                _ => None,
            }),
        };
        let expected = self.pinned(|golden| golden.effects, effects);
        self.failures
            .extend(Differs::of(effects, expected).map(CheckFailure::Effects));
        self.measured.effects = Some(effects);
        info!(%effects, "the particle systems and effect lists");
        Ok(())
    }

    /// The weapons, the armors, the damage kinds, the bodies of no life or a wounded start, and
    /// the weapons' preferences.
    pub(crate) fn combat(&mut self) {
        let combat = self.packages.data().section_or_default::<ModeCombatData>();
        let losses = &self.imported.losses;
        let count = |kind: fn(&ImportLoss) -> bool| losses.iter().filter(|loss| kind(loss)).count();
        let fought = FoughtCounts {
            weapons: self.kind_count(ActionKind::Attack),
            dropped: self.dropped(WeaponDropCause::ALL, |loss| match loss {
                ImportLoss::Weapon(weapon) => Some(weapon.cause),
                _ => None,
            }),
            armors: combat.armors.len(),
            kinds: combat.damage_kinds.len(),
            unliving: count(|loss| matches!(loss, ImportLoss::Unliving(_))),
            wounded: count(|loss| matches!(loss, ImportLoss::Wounded(_))),
            second_lives: (self.packages.content().units.values())
                .filter(|unit| unit.section::<SecondLifeData>().is_some())
                .count(),
            preferring: self.preferring(),
            unpreferred: count(|loss| matches!(loss, ImportLoss::Unpreferred(_))),
            retaliating: (self.packages.content().units.values())
                .filter(|unit| unit.section::<RetaliateData>().is_some())
                .count(),
            pulsing: (self.packages.content().units.values())
                .filter_map(|unit| unit.section::<CombatData>())
                .filter(|combat| !combat.pulses.is_empty())
                .count(),
            exclusive: count(|loss| matches!(loss, ImportLoss::Exclusive(_))),
            flammable: (self.packages.content().units.values())
                .filter_map(|unit| unit.section::<CombatData>())
                .filter(|combat| !combat.responses.is_empty())
                .count(),
            unflammable: count(|loss| matches!(loss, ImportLoss::Unflammable(_))),
            assisting: (self.packages.content().units.values())
                .filter_map(|unit| unit.section::<CombatData>())
                .filter(|combat| combat.assists.is_some())
                .count(),
            unassisting: count(|loss| matches!(loss, ImportLoss::Unassisting(_))),
            decoying: (self.packages.content().units.values())
                .filter(|unit| unit.section::<DecoysData>().is_some())
                .count(),
            undecoyed: self.dropped(DecoyDropCause::ALL, |loss| match loss {
                ImportLoss::Decoys(dropped) => Some(dropped.cause),
                _ => None,
            }),
        };
        let expected = self.pinned(|golden| golden.fought, fought);
        self.failures
            .extend(Differs::of(fought, expected).map(CheckFailure::Fought));
        self.measured.fought = Some(fought);
        info!(%fought, "the weapons, armors and bodies");
    }

    /// The movers, by appearance, their hurts and their modifiers.
    pub(crate) fn movers(&mut self) {
        let units = self.packages.content().units.values();
        let movers =
            units.filter_map(|unit| unit.section::<LocomotorData>().map(|data| (unit, data)));
        let mut driven = DrivenCounts {
            movers: [0; 6],
            hurt: 0,
            modifiers: 0,
            unturning: 0,
            uncorrected: 0,
            sets: 0,
        };
        let mut modifiers = BTreeSet::new();
        for (unit, LocomotorData::ZeroHour(locomotor)) in movers {
            let appearance = locomotor.appearance;
            let at = match appearance {
                LocomotorAppearance::Treads => 0,
                LocomotorAppearance::TwoLegs => 1,
                LocomotorAppearance::FourWheels => 2,
                LocomotorAppearance::Motorcycle => 3,
                LocomotorAppearance::Hover => 4,
                LocomotorAppearance::Wings => 5,
            };
            driven.movers[at] += 1;
            let wheels = matches!(
                appearance,
                LocomotorAppearance::FourWheels | LocomotorAppearance::Motorcycle
            );
            if wheels && locomotor.min_turn_speed == Vec3::BOUND {
                driven.unturning += 1;
            }
            if !locomotor.corrects {
                driven.uncorrected += 1;
            }
            if locomotor.attack.is_some() || locomotor.home.is_some() {
                driven.sets += 1;
            }
            let upgrades = unit
                .section::<UpgradesData>()
                .into_iter()
                .flat_map(|data| &data.0);
            // A drive set's hurt holds by its set's tag (04-capabilities/navigation.md, A mover may
            // drive by its sortie's locomotor).
            let hurts = upgrades.filter(|entry| {
                entry.below.is_some() && entry.triggers.is_empty() && entry.when.is_none()
            });
            for hurt in hurts {
                driven.hurt += 1;
                modifiers.insert(hurt.modifier.clone());
            }
        }
        driven.modifiers = modifiers.len();
        let expected = self.pinned(|golden| golden.driven, driven);
        self.failures
            .extend(Differs::of(driven, expected).map(CheckFailure::Driven));
        self.measured.driven = Some(driven);
        info!(%driven, "the movers");
    }

    /// Every play the run selects, each in a match of its own of the packages loaded again, at
    /// `HZ` ticks a second, played at once, then judged in `Play`'s order; then, in a run that
    /// blesses, the golden file written of what the checks measured: every failure the checks
    /// found.
    pub(crate) fn plays(mut self) -> Result<Vec<CheckFailure>, CheckError> {
        let rate = u32::try_from(HZ).ok().and_then(NonZeroU32::new);
        let runner = PlayRunner {
            dir: self.dir,
            selection: self.selection,
            rate: rate.expect("a rate"),
            costs: self.costs,
        };
        for PlayRun {
            play,
            failures,
            outcome,
            work,
        } in runner.run_all()
        {
            let played = failures
                .into_iter()
                .map(|report| CheckFailure::Played { play, report });
            self.failures.extend(played);
            if let Some(work) = work {
                self.work(play, work);
            }
            if let Some(outcome) = outcome {
                self.judge(play, outcome);
            }
        }
        if self.golden.is_none() {
            match self.measured.into_golden() {
                Some(golden) => golden.bless()?,
                None => self.failures.push(CheckFailure::Unmeasured),
            }
        }
        Ok(self.failures)
    }

    /// The work of `play`'s match, against what the golden file pins of it.
    fn work(&mut self, play: Play, work: PlayWork) {
        if let Some(golden) = &self.golden {
            match golden.work.get(&play) {
                Some(&pinned) => self.failures.extend(
                    Differs::of(work, pinned).map(|work| CheckFailure::Work { play, work }),
                ),
                None => self.failures.push(CheckFailure::WorkUnpinned { play }),
            }
        }
        let held = self.measured.work.insert(play, work);
        debug_assert!(held.is_none(), "a play runs once");
    }

    /// A superweapon play's `steps`, against the measures the golden file pins, `measures`, and
    /// the timer of its power's `ReloadTime`, `timer_ms`.
    fn superweapon(
        &mut self,
        steps: SuperweaponSteps,
        measures: SuperweaponMeasures,
        timer_ms: u64,
    ) {
        let expected = SuperweaponSteps::expected(measures, timer_ms);
        self.failures
            .extend(Differs::of(steps, expected).map(CheckFailure::SuperweaponPlay));
    }

    /// What `play` measured, against what the golden file pins of it or the play expects.
    fn judge(&mut self, play: Play, outcome: PlayOutcome) {
        match outcome {
            PlayOutcome::Skirmish(SkirmishSteps {
                production,
                factory,
                strategy_center,
                upgrades,
                sale,
                fight,
                bot,
            }) => {
                let ticks = SkirmishTicks {
                    barracks: production.barracks_ticks,
                    factory: factory.ticks,
                    strategy_center,
                    shot: fight.shot_ticks,
                    hit: fight.hit_ticks,
                    fight: fight.fight_ticks,
                };
                let pinned = self.pinned(|golden| golden.skirmish, ticks);
                let expected = ProductionSteps::expected(pinned.barracks);
                self.failures
                    .extend(Differs::of(production, expected).map(CheckFailure::Production));
                info!(
                    dozer = production.dozer_ticks,
                    barracks = production.barracks_ticks,
                    ranger = production.ranger_ticks,
                    money = ?production.money,
                    "player 1 trained a dozer, built a barracks and trained a ranger"
                );
                let expected = FactorySteps::expected(pinned.factory);
                self.failures
                    .extend(Differs::of(factory, expected).map(CheckFailure::Factory));
                info!(
                    ticks = ?factory.ticks,
                    money = factory.money,
                    "player 1 built a power plant, a supply center and a war factory"
                );
                let expected = UpgradeSteps::expected();
                self.failures
                    .extend(Differs::of(upgrades, expected).map(CheckFailure::Upgrades));
                info!(
                    strategy_center,
                    research = upgrades.research_ticks,
                    money = upgrades.money,
                    crusader_life = ?upgrades.crusader_life,
                    ranger_tags = ?upgrades.ranger_tags,
                    ranger_weapons = ?upgrades.ranger_weapons,
                    rods = upgrades.rods,
                    "player 1 built a strategy center and researched its upgrades"
                );
                self.failures
                    .extend(Differs::of(sale, SaleSteps::expected()).map(CheckFailure::Sale));
                info!(
                    ticks = sale.ticks,
                    refund = sale.refund,
                    "player 1 sold its power plant"
                );
                let expected = FightSteps::expected(pinned);
                self.failures
                    .extend(Differs::of(fight, expected).map(CheckFailure::Fight));
                self.measured.skirmish = Some(ticks);
                info!(
                    train = fight.train_ticks,
                    shot = ?fight.shot_ticks,
                    hit = ?fight.hit_ticks,
                    fight = fight.fight_ticks,
                    money = fight.money,
                    result = ?fight.result,
                    "player 1's crusaders' shells destroyed the bot's command center"
                );
                let expected = self.pinned(|golden| golden.bot, bot);
                self.failures
                    .extend(Differs::of(bot, expected).map(CheckFailure::Bot));
                self.measured.bot = Some(bot);
                info!(
                    built = ?bot.built,
                    farthest = bot.farthest_m,
                    "the builder bot built its base and trained its units"
                );
            }
            PlayOutcome::Supply(supply) => {
                let ticks = supply.ticks();
                let expected = SupplySteps::expected(self.pinned(|golden| golden.supply, ticks));
                self.failures
                    .extend(Differs::of(supply, expected).map(CheckFailure::Supply));
                self.measured.supply = Some(ticks);
                info!(
                    built = ?supply.built,
                    money = supply.built_money,
                    deliveries = ?supply.deliveries,
                    "player 1 built a supply center as China, and its free truck delivered its loads"
                );
            }
            PlayOutcome::Helicopter(helicopter) => {
                let ticks = helicopter.ticks;
                let expected =
                    HelicopterSteps::expected(self.pinned(|golden| golden.helicopter, ticks));
                self.failures
                    .extend(Differs::of(helicopter, expected).map(CheckFailure::Helicopters));
                self.measured.helicopter = Some(ticks);
                info!(
                    ticks = ?helicopter.ticks,
                    load = helicopter.load,
                    lined = helicopter.lined,
                    "player 1's Comanche climbed, its Chinook delivered a load, and GLA's base shot the \
                     Comanche down"
                );
            }
            PlayOutcome::Jet(jet) => {
                let expected = self.pinned(|golden| golden.jet, jet);
                self.failures
                    .extend(Differs::of(jet, expected).map(CheckFailure::Jet));
                self.measured.jet = Some(jet);
                info!(
                    ticks = ?jet,
                    "player 1's Raptor took off, struck GLA's command center, landed and reloaded"
                );
            }
            PlayOutcome::Aircraft(aircraft) => {
                let expected = self.pinned(|golden| golden.aircraft, aircraft);
                self.failures
                    .extend(Differs::of(aircraft, expected).map(CheckFailure::Aircraft));
                self.measured.aircraft = Some(aircraft);
                info!(
                    steps = ?aircraft,
                    "player 1's Aurora struck China's command center unhurt and fell on its way home, its \
                     Comanche landed to heal, and China's Helix dropped its napalm bomb"
                );
            }
            PlayOutcome::Science(science) => {
                let expected = self.pinned(|golden| golden.science, science);
                self.failures
                    .extend(Differs::of(science, expected).map(CheckFailure::Science));
                self.measured.science = Some(science);
                info!(
                    queued_before = science.queued_before,
                    points = science.points,
                    paladin = science.paladin,
                    "player 1 learned the Paladin's science, and its war factory trained one"
                );
            }
            PlayOutcome::Gattling(defense) => {
                let expected = self.pinned(|golden| golden.defense, defense);
                self.failures
                    .extend(Differs::of(defense, expected).map(CheckFailure::Defense));
                self.measured.defense = Some(defense);
                info!(
                    built = ?defense.built,
                    hit = defense.hit,
                    death = defense.death,
                    "player 1's Gattling Cannon, ordered nothing, spun up and killed the bot's dozer"
                );
            }
            PlayOutcome::Patriot(patriot) => {
                let expected = self.pinned(|golden| golden.patriot, patriot);
                self.failures
                    .extend(Differs::of(patriot, expected).map(CheckFailure::Patriot));
                self.measured.patriot = Some(patriot);
                info!(
                    built = ?patriot.built,
                    hit = patriot.hit,
                    death = patriot.death,
                    "player 1's Patriot battery, ordered nothing, killed the bot's dozer"
                );
            }
            PlayOutcome::Stinger(stinger) => {
                let expected = self.pinned(|golden| golden.stinger, stinger);
                self.failures
                    .extend(Differs::of(stinger, expected).map(CheckFailure::Stinger));
                self.measured.stinger = Some(stinger);
                info!(
                    built = ?stinger.built,
                    hit = stinger.hit,
                    death = stinger.death,
                    "player 1's Stinger site's soldiers, ordered nothing, killed the bot's dozer"
                );
            }
            PlayOutcome::Power(power) => {
                let expected = self.pinned(|golden| golden.power, power);
                self.failures
                    .extend(Differs::of(power, expected).map(CheckFailure::Power));
                self.measured.power = Some(power);
                info!(
                    built = ?power.built,
                    disabled = ?power.disabled,
                    "player 1's Patriot batteries stood disabled while it was short of power, and \
                     again under a second power plant"
                );
            }
            PlayOutcome::Missile(missile) => {
                let expected = self.pinned(|golden| golden.missile, missile);
                self.failures
                    .extend(Differs::of(missile, expected).map(CheckFailure::Missile));
                self.measured.missile = Some(missile);
                info!(
                    built = missile.built,
                    trained = missile.trained,
                    shot = missile.shot,
                    hit = missile.hit,
                    death = missile.death,
                    "player 1's Tank Hunter, ordered nothing, killed the bot's dozer with its missiles"
                );
            }
            PlayOutcome::Shield(shield) => {
                let expected = self.pinned(|golden| golden.shield, shield);
                self.failures
                    .extend(Differs::of(shield, expected).map(CheckFailure::Shield));
                self.measured.shield = Some(shield);
                info!(
                    avenger = ?shield.avenger,
                    paladin = ?shield.paladin,
                    "player 1's Avenger, then its Paladin, shot down player 2's Tank Hunter's missiles"
                );
            }
            PlayOutcome::Combat { weapons, combat } => {
                let ticks = combat.ticks;
                let expected =
                    CombatSteps::expected(self.pinned(|golden| golden.combat, ticks), weapons);
                self.failures
                    .extend(Differs::of(combat, expected).map(CheckFailure::Combat));
                self.measured.combat = Some(ticks);
                info!(
                    ticks = ?combat.ticks,
                    weapons = ?combat.weapons,
                    strays = ?combat.strays,
                    drove = combat.drove,
                    left = %combat.left,
                    "player 1's Comanche fired its cannon at a Rebel and its missiles at a Scorpion, its \
                     Crusaders answered a rocket buggy and walked back, and a Crusader fired from its \
                     turret as it drove"
                );
            }
            PlayOutcome::Orders(orders) => {
                let ticks = orders.ticks;
                let pinned = self.pinned(|golden| golden.orders, ticks);
                let expected = OrdersSteps::expected(pinned, orders.radius);
                self.failures
                    .extend(Differs::of(orders, expected).map(CheckFailure::Orders));
                self.measured.orders = Some(ticks);
                info!(
                    ticks = ?orders.ticks,
                    spread = %orders.spread,
                    walked = orders.walked,
                    aimed = orders.aimed,
                    formed = orders.formed,
                    paced = orders.paced,
                    guarding = orders.guarding,
                    beacons = ?orders.beacons,
                    "player 1's Crusaders scattered, walked a path, fired at the ground, moved in \
                     formation with a Humvee and guarded a point against a rush of Rebels, and \
                     player 1 placed beacons its team alone saw and removed them"
                );
            }
            PlayOutcome::Transport(transport) => {
                let ticks = transport.ticks;
                let expected =
                    TransportSteps::expected(self.pinned(|golden| golden.transport, ticks));
                self.failures
                    .extend(Differs::of(transport, expected).map(CheckFailure::Transport));
                self.measured.transport = Some(ticks);
                info!(
                    ticks = ?transport.ticks,
                    fired_inside = transport.fired_inside,
                    out = transport.out,
                    hurt = transport.hurt,
                    near = transport.near,
                    "player 1's Chinook flew a Ranger and a Crusader across the map, its Ranger and \
                     Missile Defender fired from a Humvee, and its Crusaders destroyed a Troop Crawler \
                     whose Red Guards left it hurt"
                );
            }
            PlayOutcome::Entry(entry) => {
                let ticks = entry.ticks;
                let expected = EntrySteps::expected(self.pinned(|golden| golden.entry, ticks));
                self.failures
                    .extend(Differs::of(entry, expected).map(CheckFailure::Entry));
                self.measured.entry = Some(ticks);
                info!(
                    ticks = ?entry.ticks,
                    riders = ?entry.riders,
                    still = ?entry.still,
                    "player 2's Red Guards left their Troop Crawlers and walked into one, a Helix and \
                     an Overlord's bunker"
                );
            }
            PlayOutcome::Repair(repair) => {
                let ticks = repair.ticks;
                let expected = RepairSteps::expected(self.pinned(|golden| golden.repair, ticks));
                self.failures
                    .extend(Differs::of(repair, expected).map(CheckFailure::Repair));
                self.measured.repair = Some(ticks);
                info!(
                    ticks = ?repair.ticks,
                    held = repair.held,
                    docked = repair.docked,
                    rode = repair.rode,
                    "player 1's dozer repaired its barracks, its power plant regenerated, a Crusader \
                     docked at its war factory, and its barracks and an ambulance healed a Ranger each"
                );
            }
            PlayOutcome::Garrison(garrison) => {
                let ticks = garrison.ticks;
                let expected =
                    GarrisonSteps::expected(self.pinned(|golden| golden.garrison, ticks));
                self.failures
                    .extend(Differs::of(garrison, expected).map(CheckFailure::Garrison));
                self.measured.garrison = Some(ticks);
                info!(
                    ticks = ?garrison.ticks,
                    turned = garrison.turned,
                    first = garrison.first,
                    held = garrison.held,
                    freed = garrison.freed,
                    "player 2's Rebels garrisoned a free building and turned it theirs, outranged a \
                     Ranger, and left it as player 1's Crusaders shelled it"
                );
            }
            PlayOutcome::Sets(sets) => {
                self.failures
                    .extend(Differs::of(sets, SetsSteps::expected()).map(CheckFailure::Sets));
                info!(
                    periods = ?sets.periods,
                    early = sets.early,
                    fired = ?sets.fired,
                    "player 2's Red Guards fired at their horde's rate, and player 1's Ranger switched \
                     to its flash bang once upgraded and back"
                );
            }
            PlayOutcome::Salvage(salvage) => {
                self.failures.extend(
                    Differs::of(salvage, SalvageSteps::expected()).map(CheckFailure::Salvage),
                );
                info!(
                    dropped = ?salvage.dropped,
                    fired = ?salvage.fired,
                    "player 2's Technical killed two ambulances, took their salvage crates, and fired its \
                     cannon, then its rockets"
                );
            }
            PlayOutcome::Stealth(stealth) => {
                self.failures.extend(
                    Differs::of(stealth, StealthSteps::expected()).map(CheckFailure::StealthPlay),
                );
                info!(
                    hidden = stealth.hidden,
                    struck_hidden = stealth.struck_hidden,
                    detected = stealth.detected,
                    struck = stealth.struck,
                    "player 2's Jarmen Kell hid from player 1's Ranger until its Sentry Drone detected \
                     him"
                );
            }
            PlayOutcome::Pathfinder(path) => {
                self.failures
                    .extend(Differs::of(path, PathSteps::expected()).map(CheckFailure::PathPlay));
                info!(
                    steps = ?path,
                    "player 1's war factory flattened the slope it stands on, and its Battlemaster \
                     passed the gap its Overlord drove round"
                );
            }
            PlayOutcome::Hole(hole) => {
                self.failures
                    .extend(Differs::of(hole, HoleSteps::expected()).map(CheckFailure::HolePlay));
                info!(
                    steps = ?hole,
                    "player 1's barracks died and left a hole, whose worker rebuilt it"
                );
            }
            PlayOutcome::Capture(capture) => {
                self.failures.extend(
                    Differs::of(capture, CaptureSteps::expected()).map(CheckFailure::CapturePlay),
                );
                info!(
                    refused = capture.refused,
                    captured = capture.captured,
                    bonus = capture.bonus,
                    deposit = capture.deposit,
                    deposit_ms = capture.deposit_ms,
                    "player 1's Ranger captured an oil derrick once it researched the capture, \
                     and the derrick paid its bonus and then its deposit"
                );
            }
            PlayOutcome::Avenger(avenger) => {
                self.failures.extend(
                    Differs::of(avenger, AvengerSteps::expected()).map(CheckFailure::AvengerPlay),
                );
                info!(
                    lasers = avenger.lasers,
                    "player 1's Avenger shot player 2's Comanche with its turret's lasers"
                );
            }
            PlayOutcome::Tunnel(tunnel) => {
                self.failures.extend(
                    Differs::of(tunnel, TunnelSteps::expected()).map(CheckFailure::TunnelPlay),
                );
                info!(
                    out_by_second = tunnel.out_by_second,
                    "player 1's worker walked into one tunnel network and out of another"
                );
            }
            PlayOutcome::Worker(worker) => {
                self.failures.extend(
                    Differs::of(worker, WorkerSteps::expected()).map(CheckFailure::WorkerPlay),
                );
                info!(
                    speeds = ?worker.speeds,
                    bonus = %worker.bonus,
                    sets = ?worker.sets,
                    real = worker.real,
                    "player 1's worker got its shoes, toggled its sets, and made a fake barracks real"
                );
            }
            PlayOutcome::Bike(bike) => {
                self.failures
                    .extend(Differs::of(bike, BikeSteps::expected()).map(CheckFailure::BikePlay));
                info!(
                    rebel_fired = bike.rebel_fired,
                    changed = bike.changed,
                    rebel_off = bike.rebel_off,
                    bombed = ?bike.bombed,
                    kell_off = bike.kell_off,
                    "player 2's combat cycle fired its Rebel's gun, Kell took another's seat, the \
                     Terrorist took the first's and blew it up at its Rebel, and the second fell once \
                     Kell got off"
                );
            }
            PlayOutcome::Steal(steal) => {
                self.failures.extend(
                    Differs::of(steal, StealSteps::BLACK_LOTUS).map(CheckFailure::StealPlay),
                );
                info!(
                    lost = steal.lost,
                    stolen = steal.stolen,
                    "player 2's Black Lotus stole player 1's money"
                );
            }
            PlayOutcome::CashHack(hack) => {
                self.failures
                    .extend(Differs::of(hack, StealSteps::CASH_HACK).map(CheckFailure::StealPlay));
                info!(
                    lost = hack.lost,
                    stolen = hack.stolen,
                    "player 2 learned the Cash Hack at rank 3 and hacked player 1's supply center"
                );
            }
            PlayOutcome::CashBounty(bounty) => {
                self.failures.extend(
                    Differs::of(bounty, BountySteps::CASH_BOUNTY).map(CheckFailure::BountyPlay),
                );
                info!(
                    paid = bounty.paid,
                    "player 1 learned its Cash Bounty at rank 3 and took its share of a kill"
                );
            }
            PlayOutcome::Spy(spy) => {
                self.failures.extend(
                    Differs::of(spy, SpySteps::CIA_INTELLIGENCE).map(CheckFailure::SpyPlay),
                );
                info!(
                    before = spy.before,
                    spied = spy.spied,
                    held = spy.held,
                    "player 1 cast the CIA's intelligence and saw what player 2's units see"
                );
            }
            PlayOutcome::Hijack(hijack) => {
                self.failures.extend(
                    Differs::of(hijack, HijackSteps::expected()).map(CheckFailure::HijackPlay),
                );
                info!(
                    hijacked = hijack.hijacked,
                    spent = hijack.spent,
                    scales = ?hijack.scales,
                    "player 2's Hijacker took player 1's Crusader"
                );
            }
            PlayOutcome::Pilot(pilot) => {
                self.failures.extend(
                    Differs::of(pilot, PilotSteps::expected()).map(CheckFailure::PilotPlay),
                );
                info!(
                    steps = ?pilot,
                    "player 1's Humvee turned veteran on player 2's ambulances, and its pilot ejected and \
                     entered player 1's Crusader"
                );
            }
            PlayOutcome::Deploy(deploy) => {
                let expected = self.pinned(|golden| golden.deploy, deploy);
                self.failures
                    .extend(Differs::of(deploy, expected).map(CheckFailure::DeployPlay));
                self.measured.deploy = Some(deploy);
                info!(
                    steps = ?deploy,
                    "player 2's Nuke Cannon unpacked, fired and packed"
                );
            }
            PlayOutcome::Plan(plan) => {
                let expected = self.pinned(|golden| golden.plan, plan);
                self.failures
                    .extend(Differs::of(plan, expected).map(CheckFailure::PlanPlay));
                self.measured.plan = Some(plan);
                info!(
                    steps = ?plan,
                    "player 1's strategy center unpacked Bombardment, then changed to Hold the Line"
                );
            }
            PlayOutcome::DropZone(zone) => {
                let ticks = zone.ticks;
                let expected =
                    DropZoneSteps::expected(self.pinned(|golden| golden.drop_zone, ticks));
                self.failures
                    .extend(Differs::of(zone, expected).map(CheckFailure::DropZonePlay));
                self.measured.drop_zone = Some(ticks);
                info!(
                    steps = ?zone,
                    "player 1's supply drop zone took a cargo plane's crates, and another plane an \
                     interval later"
                );
            }
            PlayOutcome::Drone(drone) => {
                let ticks = drone.ticks;
                let expected = DroneSteps::expected(self.pinned(|golden| golden.drone, ticks));
                self.failures
                    .extend(Differs::of(drone, expected).map(CheckFailure::DronePlay));
                self.measured.drone = Some(ticks);
                info!(
                    steps = ?drone,
                    "player 1's Crusader bought a Battle drone, which followed it, welded it, fought \
                     beside it against player 2's Ranger, freed it to buy another as player 2's Missile \
                     Defender shot it down, and fell with it"
                );
            }
            PlayOutcome::Demolitions(demolitions) => {
                let expected = DemolitionsSteps::expected();
                let differs = Differs::of(demolitions, expected).map(CheckFailure::DemolitionsPlay);
                self.failures.extend(differs);
                info!(
                    steps = ?demolitions,
                    "player 2's Terrorist blew up player 1's Ranger, player 1's Burton charged its Radar \
                     Van, and its Bomb Truck, disguised, struck player 1's Crusader"
                );
            }
            PlayOutcome::Mines(mines) => {
                self.failures.extend(
                    Differs::of(mines, MinesSteps::expected()).map(CheckFailure::MinesPlay),
                );
                info!(
                    laid = mines.laid,
                    set_off = mines.set_off,
                    "player 2's command center laid its mines, and player 1's Crusader set one off"
                );
            }
            PlayOutcome::Line(line) => {
                self.failures
                    .extend(Differs::of(line, LineSteps::expected()).map(CheckFailure::LinePlay));
                info!(
                    blocked = line.blocked,
                    walked = line.walked,
                    clear = line.clear,
                    struck = line.struck,
                    "player 1's Crusader walked on toward player 2's worker behind a ridge until its \
                     line cleared, and fired"
                );
            }
            PlayOutcome::Crush(crush) => {
                self.failures.extend(
                    Differs::of(crush, CrushSteps::expected()).map(CheckFailure::CrushPlay),
                );
                info!(
                    crushed = ?crush.crushed,
                    "player 1's Crusader drove over player 2's Rebels, crushing each"
                );
            }
            PlayOutcome::Fence(fence) => {
                self.failures.extend(
                    Differs::of(fence, FenceSteps::expected()).map(CheckFailure::FencePlay),
                );
                info!(
                    standing = fence.standing,
                    felled = fence.felled,
                    sideways = fence.sideways,
                    crossed = fence.crossed,
                    "player 1's Crusader drove across a chain-link fence, felling it to its side"
                );
            }
            PlayOutcome::Docks(docks) => {
                self.failures
                    .extend(Differs::of(docks, DockSteps::expected()).map(CheckFailure::DockPlay));
                info!(?docks, "the map's scripts set its docks' values");
            }
            PlayOutcome::Lightning(lightning) => {
                let differs = Differs::of(lightning.clone(), LightningSteps::expected());
                self.failures
                    .extend(differs.map(CheckFailure::LightningPlay));
                info!(?lightning, "the map's scripts flashed and thundered");
            }
            PlayOutcome::Wall(wall) => {
                self.failures
                    .extend(Differs::of(wall, WallSteps::expected()).map(CheckFailure::WallPlay));
                info!(
                    ?wall,
                    "player 1's Crusader felled a wall, and the map's scripts the rest"
                );
            }
            PlayOutcome::FireWall(fire_wall) => {
                self.failures.extend(
                    Differs::of(fire_wall, FireWallSteps::expected())
                        .map(CheckFailure::FireWallPlay),
                );
                info!(
                    near = fire_wall.near,
                    far = fire_wall.far,
                    "player 1's Dragon Tank laid its fire wall within its range and past it"
                );
            }
            PlayOutcome::Toxin(toxin) => {
                self.failures.extend(
                    Differs::of(toxin, ToxinSteps::expected()).map(CheckFailure::ToxinPlay),
                );
                info!(
                    stream = ?toxin.stream,
                    fields = toxin.fields,
                    life = ?toxin.life,
                    field = ?toxin.field,
                    "player 2's Toxin Tractor sprayed player 1's Ranger, and its Scud's toxin warhead \
                     left a field beside another"
                );
            }
            PlayOutcome::Cannon(steps) => {
                let expected = self.pinned(|golden| golden.cannon, steps.measures);
                self.measured.cannon = Some(steps.measures);
                self.superweapon(steps, expected, 240_000);
                info!(steps = ?steps, "player 1's Particle Cannon waited its timer and fired");
            }
            PlayOutcome::Nuke(steps) => {
                let expected = self.pinned(|golden| golden.nuke, steps.measures);
                self.measured.nuke = Some(steps.measures);
                self.superweapon(steps, expected, 360_000);
                info!(steps = ?steps, "player 1's Nuclear Missile waited its timer and fired");
            }
            PlayOutcome::ScudStorm(steps) => {
                let expected = self.pinned(|golden| golden.scud_storm, steps.measures);
                self.measured.scud_storm = Some(steps.measures);
                self.superweapon(steps, expected, 300_000);
                info!(steps = ?steps, "player 1's Scud Storm waited its timer and fired");
            }
            PlayOutcome::Frenzy(frenzy) => {
                self.failures.extend(
                    Differs::of(frenzy, FrenzySteps::expected()).map(CheckFailure::FrenzyPlay),
                );
                info!(
                    steps = ?frenzy,
                    "player 1 learned Frenzy at rank 3 and cast it at its Red Guard"
                );
            }
            PlayOutcome::Scrambler(scrambler) => {
                self.failures.extend(
                    Differs::of(scrambler, ScramblerSteps::expected())
                        .map(CheckFailure::ScramblerPlay),
                );
                info!(
                    steps = ?scrambler,
                    "player 1 learned the GPS Scrambler at rank 5 and cast it at its Rebel"
                );
            }
            PlayOutcome::Ambush(ambush) => {
                self.failures
                    .extend(Differs::of(ambush, SpawnSteps::AMBUSH).map(CheckFailure::SpawnPlay));
                info!(steps = ?ambush, "player 1 learned the Rebel Ambush at rank 5 and cast it");
            }
            PlayOutcome::SpyDrone(drone) => {
                self.failures
                    .extend(Differs::of(drone, SpawnSteps::SPY_DRONE).map(CheckFailure::SpawnPlay));
                info!(steps = ?drone, "player 1 learned the Spy Drone and cast it");
            }
            PlayOutcome::ClusterMines(mines) => {
                (self.failures).extend(
                    Differs::of(mines, SpawnSteps::CLUSTER_MINES).map(CheckFailure::SpawnPlay),
                );
                info!(steps = ?mines, "player 1 learned the cluster mines at rank 3 and cast them");
            }
            PlayOutcome::LeafletDrop(leaflets) => {
                (self.failures).extend(
                    Differs::of(leaflets, DisableSteps::LEAFLET_DROP)
                        .map(CheckFailure::DisablePlay),
                );
                info!(
                    steps = ?leaflets,
                    "player 1 learned the Leaflet Drop at rank 5 and cast it at a Red Guard"
                );
            }
            PlayOutcome::EmpPulse(pulse) => {
                (self.failures).extend(
                    Differs::of(pulse, DisableSteps::EMP_PULSE).map(CheckFailure::DisablePlay),
                );
                info!(
                    steps = ?pulse,
                    "player 1 learned the EMP Pulse at rank 5 and cast it at a Crusader"
                );
            }
            PlayOutcome::SpectreGunship(gunship) => {
                (self.failures).extend(
                    Differs::of(gunship, GunshipSteps::SPECTRE_GUNSHIP)
                        .map(CheckFailure::GunshipPlay),
                );
                info!(
                    steps = ?gunship,
                    "player 1 learned the Spectre Gunship at rank 5 and cast it at a dozer"
                );
            }
            PlayOutcome::SneakAttack(sneak) => {
                self.failures.extend(
                    Differs::of(sneak, ConstructSteps::SNEAK_ATTACK)
                        .map(CheckFailure::ConstructPlay),
                );
                info!(steps = ?sneak, "player 1 learned Sneak Attack at rank 5 and placed it");
            }
            PlayOutcome::Base(base) => {
                let expected = self.pinned(|golden| golden.base, base);
                self.failures
                    .extend(Differs::of(base, expected).map(CheckFailure::Base));
                self.measured.base = Some(base);
                info!(
                    ended = ?base.ended,
                    result = ?base.result,
                    standing = ?base.standing,
                    drops = ?base.drops,
                    "two bots started with their bases, and fought"
                );
            }
            PlayOutcome::Attack(attack) => {
                let expected = self.pinned(|golden| golden.attack, attack);
                self.failures
                    .extend(Differs::of(attack, expected).map(CheckFailure::Attack));
                self.measured.attack = Some(attack);
                info!(
                    ended = ?attack.ended,
                    result = ?attack.result,
                    standing = ?attack.standing,
                    drops = ?attack.drops,
                    "the attacker bot built its base and fought the builder bot"
                );
            }
            PlayOutcome::Alliance(alliance) => {
                info!(
                    seen = ?alliance.seen,
                    ally_hits = alliance.ally_hits,
                    enemy_hits = alliance.enemy_hits,
                    ended = ?alliance.ended,
                    result = ?alliance.result,
                    scores = ?alliance.scores,
                    "two allied attackers fought two GLA players"
                );
                let expected = self.pinned(|golden| golden.alliance.clone(), alliance.clone());
                self.failures
                    .extend(Differs::of(alliance.clone(), expected).map(CheckFailure::Alliance));
                self.measured.alliance = Some(alliance);
            }
            PlayOutcome::SkirmishAi(end) => {
                info!(
                    held = ?end.held,
                    think_ops = end.think_ops,
                    drops = ?end.drops,
                    "the skirmish AI built its bases"
                );
                let expected = self.pinned(|golden| golden.skirmish_ai_bases.clone(), end.clone());
                self.failures
                    .extend(Differs::of(end.clone(), expected).map(CheckFailure::SkirmishAiBases));
                self.measured.skirmish_ai_bases = Some(end);
            }
            PlayOutcome::Sides(sides) => {
                info!(units = ?sides.units, regards = ?sides.regards, "the sides started");
                let expected = self.pinned(|golden| golden.sides.clone(), sides.clone());
                self.failures
                    .extend(Differs::of(sides.clone(), expected).map(CheckFailure::Sides));
                self.measured.sides = Some(sides);
            }
            PlayOutcome::Mission(steps) => {
                info!(%play, ?steps, "the mission ended");
                if let Some(golden) = &self.golden {
                    match golden.missions.get(&play) {
                        Some(pinned) => self.failures.extend(
                            Differs::of(steps.clone(), pinned.clone())
                                .map(|steps| CheckFailure::Mission { play, steps }),
                        ),
                        None => self.failures.push(CheckFailure::MissionUnpinned { play }),
                    }
                }
                let held = self.measured.missions.insert(play, steps);
                debug_assert!(held.is_none(), "a play runs once");
            }
            PlayOutcome::TunnelGuard(steps) => {
                info!(?steps, "the tunnel guard played");
                let expected = self.pinned(|golden| golden.tunnel_guard, steps);
                self.failures
                    .extend(Differs::of(steps, expected).map(CheckFailure::TunnelGuard));
                self.measured.tunnel_guard = Some(steps);
            }
            PlayOutcome::Drive(drive) => {
                let golden = self.golden.as_ref();
                let expected = golden.map_or(drive.ticks, |golden| golden.drive_ticks);
                self.failures
                    .extend(Differs::of(drive.ticks, expected).map(CheckFailure::DriveTicks));
                self.measured.drive_ticks = Some(drive.ticks);
                if drive.left != Num::ZERO {
                    self.failures.push(CheckFailure::DriveShort(drive.left));
                }
                info!(
                    ticks = drive.ticks,
                    end = %format!("({}, {})", drive.end.x, drive.end.z),
                    left = %drive.left,
                    "the dozer drove from player 1's start to player 2's"
                );
            }
        }
    }

    /// How many of the losses `kind` picks hold each cause of `all`, in its order, each loss
    /// logged.
    fn dropped<C: Copy + PartialEq, const N: usize>(
        &self,
        all: [C; N],
        kind: fn(&ImportLoss) -> Option<C>,
    ) -> CauseCounts<N> {
        let mut counts = [0; N];
        for loss in &self.imported.losses {
            if let Some(cause) = kind(loss) {
                info!("{loss}");
                let at = all.iter().position(|&each| each == cause);
                counts[at.expect("a cause's `ALL` holds it")] += 1;
            }
        }
        counts.into()
    }

    /// How many actions of `kind` the mode holds.
    fn kind_count(&self, kind: ActionKind) -> usize {
        let actions = self.packages.content().actions().values();
        actions.filter(|action| action.kind() == kind).count()
    }

    /// How many weapons prefer a target.
    fn preferring(&self) -> usize {
        let actions = self.packages.content().actions().values();
        let attacks = actions.filter_map(|action| action.section::<AttackData>());
        attacks.filter(|attack| attack.prefers.is_some()).count()
    }
}

/// How many of `names` there are of each name.
fn tally<'a>(names: impl IntoIterator<Item = &'a str>) -> BTreeMap<&'a str, usize> {
    let mut counts = BTreeMap::new();
    for name in names {
        *counts.entry(name).or_default() += 1;
    }
    counts
}

/// `counts` for a log: `name × count`, in the order of the names.
fn listed(counts: &BTreeMap<&str, usize>) -> String {
    let entries: Vec<String> = counts
        .iter()
        .map(|(name, count)| format!("{name} × {count}"))
        .collect();
    entries.join(", ")
}

/// The client file `F` at `path` of `files`, read and decoded in the format its type declares, as
/// the client reads it (12-client.md, A client file declares its format).
fn client_file<F: ClientFile>(files: &PackageReader, path: &PackagePath) -> Result<F, CheckError> {
    F::decode(&files.read_file(path)?).map_err(CheckError::ClientFile)
}
