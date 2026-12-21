// A float's rounding and its NaNs differ by target and by a thread's flags, so the sim computes
// in none (07-determinism-core.md, One step: an `i128`, rounded once).
#![warn(clippy::float_arithmetic)]
#![expect(
    clippy::type_complexity,
    reason = "a Bevy query names its data and its filters in one type"
)]

use bevy_ecs::schedule::common_conditions::any_with_component;
use bevy_ecs::schedule::{IntoScheduleConfigs, SystemSet};
use campfire_common::EnumAll;
use campfire_declarations::{ById, Declarations, InstallCx, Module, ModuleSystems, SetPlace};
use campfire_players::Player;
use campfire_sim::{Capability, SimSystems, SimTick};
use campfire_stats::StatBook;
use campfire_units::{BreakTicks, Disguise, SeenBy, StealthRider, UnitEntity, UnitsSystems};
use campfire_values::{EngineTag, TagProperties, UnitType};

use crate::sight_scales::SightScales;
use crate::vision_column::RowReads;

#[cfg(feature = "internals")]
pub mod bench;
mod breaks;
mod brush_map;
mod cell_bits;
mod detect_range;
mod detected_tag;
mod disguise_effect_data;
mod disguises;
mod error;
mod explored_cells;
mod fog;
mod grid_data;
mod grid_looks;
mod own_sight;
mod own_watch;
mod refused_reveals;
mod reveals;
mod run_cache;
mod seeing;
mod seen_cells;
mod seen_targets;
mod shown_range;
mod shown_range_data;
mod sight;
mod sight_maps;
mod sight_scales;
mod spies;
mod spy_data;
mod stealth;
mod stealth_clock;
mod stealth_data;
mod stealths;
mod team_sight;
mod vision_api;
mod vision_book;
mod vision_books;
mod vision_column;
mod vision_data;
mod vision_effect;
mod vision_grid;
mod vision_groups;
mod watch;

pub use crate::breaks::Breaks;
pub use crate::brush_map::BrushMap;
pub use crate::cell_bits::CellBits;
pub use crate::detect_range::DetectRange;
pub use crate::detected_tag::DetectedTag;
pub use crate::disguise_effect_data::DisguiseEffectData;
pub use crate::disguises::Disguises;
pub use crate::error::{StealthDataError, TooManyReveals, VisionDataError};
pub use crate::explored_cells::ExploredCells;
pub use crate::fog::Fog;
pub use crate::grid_data::{BrushData, GridData};
pub use crate::grid_looks::GridLooks;
pub use crate::own_sight::OwnSight;
pub use crate::own_watch::OwnWatch;
pub use crate::refused_reveals::RefusedReveals;
pub use crate::reveals::{Reveal, RevealArea, Reveals};
pub use crate::seeing::Seeing;
pub use crate::seen_cells::SeenCells;
pub use crate::seen_targets::SeenTargets;
pub use crate::shown_range::ShownRange;
pub use crate::shown_range_data::ShownRangeData;
pub use crate::sight::Sight;
pub use crate::spies::{Spies, Spy};
pub use crate::spy_data::SpyData;
pub use crate::stealth::Stealth;
pub use crate::stealth_clock::StealthClock;
pub use crate::stealth_data::{StealthBreak, StealthData};
pub use crate::stealths::Stealths;
pub use crate::team_sight::{PointSight, TeamSight};
pub use crate::vision_api::VisionApi;
pub use crate::vision_book::VisionBook;
pub use crate::vision_column::VisionColumn;
pub use crate::vision_data::VisionData;
pub use crate::vision_grid::VisionGrid;
pub use crate::watch::Watch;

/// The `vision` capability, for now its grid fog of war: what each vision group sees, which
/// decides what its teams' clients receive and what `find_visible`, `nearest_visible` and
/// `unit.can_see` return.
#[derive(Debug)]
pub struct Vision;

/// The steps of `vision`.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash, EnumAll)]
pub enum VisionSystems {
    /// A fog that holds no Vision stage's sight, a new or a restored match's, is filled.
    Refill,
    /// Each unit of a stealth hides or shows itself, after the tick's damage, so its tags derive
    /// before the units are seen (04-capabilities/vision.md, The pass runs in Mode), and a disguise
    /// near its target ends.
    Hide,
    /// Each team marks what it may see.
    See,
}

impl ModuleSystems for VisionSystems {
    const ALL: &'static [Self] = &Self::ALL;

    fn place(self) -> SetPlace {
        match self {
            Self::Refill => SetPlace::at(UnitsSystems::Begin),
            Self::Hide => SetPlace::stage(SimSystems::Mode),
            Self::See => SetPlace::at(UnitsSystems::End),
        }
    }
}

impl Module for Vision {
    const CAPABILITY: Option<Capability> = Some(Capability::Vision);
    const NEEDS: &'static [Capability] = &[];
    const USES: &'static [Capability] = &[Capability::Stats];
    type Systems = VisionSystems;

    fn declare<D: Declarations>(d: &mut D) {
        d.section::<VisionData>();
        d.section::<StealthData>();
        d.section::<GridData>();
        d.listed::<DisguiseEffectData>();
        d.engine_tags(&[Self::HIDING]);
        d.resource::<Reveals>();
        d.report::<RefusedReveals>();
        d.cache::<Fog>();
        d.component::<SeenBy>();
        d.component::<Sight>();
        d.book::<ById<UnitType, Sight>>(Sight::book);
        d.book::<VisionBook>(VisionBook::build);
        d.rule(VisionBook::grid_rule);
        d.column::<VisionColumn, RowReads>(VisionColumn::fill_row);
        d.api(VisionApi::register);
        d.part::<UnitEntity, Sight>(|at| at.of_type::<Sight>().copied());
        d.component::<OwnSight>();
        d.component::<Watch>();
        d.book::<ById<UnitType, Watch>>(Watch::book);
        d.part::<UnitEntity, Watch>(|at| at.of_type::<Watch>().copied());
        d.component::<OwnWatch>();
        d.component::<DetectRange>();
        d.book::<ById<UnitType, DetectRange>>(DetectRange::book);
        d.part::<UnitEntity, DetectRange>(|at| at.of_type::<DetectRange>().copied());
        d.book::<ById<UnitType, ShownRange>>(ShownRange::book);
        d.book::<ById<UnitType, Spies>>(Spies::book);
        d.book::<ById<UnitType, DetectedTag>>(DetectedTag::book);
        d.book::<ById<UnitType, Stealth>>(Stealth::book);
        d.component::<StealthClock>();
        d.part::<UnitEntity, StealthClock>(|at| {
            at.of_type::<Stealth>()?;
            let now = at.world().resource::<SimTick>().start();
            Some(StealthClock::spawned(now, at.position()?))
        });
        d.component::<BreakTicks>();
        d.part::<UnitEntity, BreakTicks>(|at| {
            at.of_type::<Stealth>().map(|_| BreakTicks::default())
        });
        d.component::<StealthRider>();
        d.part::<UnitEntity, StealthRider>(|at| {
            let stealth = at.of_type::<Stealth>()?;
            stealth.rider.then(StealthRider::default)
        });
        // What each team sees is the server's (10-replication-audiences.md, Prediction reads only
        // what its client holds): a predicting client holds none.
        d.server_part::<UnitEntity, SeenBy>();
        // A team's cells are its player's alone (04-capabilities/vision.md, The server sends a
        // team's cells to its player): those it explored state, those it sees derived each stage.
        d.component::<ExploredCells>();
        d.part::<Player, ExploredCells>(|at| {
            Some(ExploredCells::start(at.world().resource::<VisionBook>()))
        });
        d.derived_sent::<SeenCells>();
        d.server_part::<Player, SeenCells>();
    }

    /// Hides the units of a stealth, in a match with one, in Mode, on the server; and adds vision
    /// to a match when its map has a grid: in Vision, the last stage of a
    /// tick, each living unit with a sight reveals the grid cells around it to its vision group,
    /// and each unit learns the teams that see it, with the reveals under way. A match of no grid
    /// sees nothing. What a team sees is the server's: a predicting client holds the units its
    /// team sees, as the server sends them, and reveals nothing.
    fn install(cx: &mut InstallCx<'_, Self::Systems>) {
        let stealths = cx
            .book::<ById<UnitType, Stealth>>()
            .is_some_and(|stealths| !stealths.is_empty());
        if stealths {
            cx.server(VisionSystems::Hide, Stealths::hide);
        }
        cx.server(
            VisionSystems::Hide,
            Disguises::reveal.run_if(any_with_component::<Disguise>),
        );
        // A unit's sight follows its stats wherever the mode scales it, as the orders read it
        // with no grid too.
        if cx.book::<StatBook>().is_some_and(StatBook::scales_sight) {
            cx.server(
                VisionSystems::See,
                (SightScales::scale, SightScales::scale_watches).before(Seeing::see),
            );
        }
        if !cx.book::<VisionBook>().is_some_and(VisionBook::has_grid) {
            return;
        }
        cx.server(
            VisionSystems::Refill,
            Seeing::refill.run_if(Seeing::is_unfilled),
        );
        cx.server(VisionSystems::See, (Seeing::see, Seeing::share).chain());
    }
}

impl Vision {
    /// The engine tag of a unit its stealth hides: hidden, so only its own group and a group that
    /// detects it see it (04-capabilities/vision.md, A hiding unit holds an engine tag).
    pub const HIDING: EngineTag = EngineTag::new(5, "hiding", TagProperties::NONE.with_hidden());
}

#[cfg(feature = "internals")]
pub mod internals {
    use bevy_ecs::world::World;

    use campfire_declarations::internals::BookLoad;
    use campfire_geometry::{Bounds, Grid, Polygon};
    use campfire_math::Num;
    use campfire_script::FailureKind;
    use campfire_script::{
        ActionCast, Budget, CallError, CallStart, CastCall, Ctx, ModeScriptCall, ScriptHost,
    };
    use campfire_sim::internals::SimWorldInternals;
    use campfire_sim::{SimTick, StableId};
    use campfire_units::UnitsWorld;
    use campfire_values::{ActionId, PackageIndex, Rank, TeamSet};

    use crate::Vision;
    use crate::brush_map::BrushMap;
    use crate::grid_looks::GridLooks;
    use crate::vision_book::VisionBook;
    use crate::vision_column::VisionColumn;
    use crate::vision_grid::VisionGrid;

    impl Vision {
        /// Gives the match the map's `grid`, with the brush of `brush`'s areas, in the map's
        /// order, and the number of its teams, as the book builder gives a mode's.
        pub fn load_grid(world: &mut World, grid: Grid, brush: &[Polygon], teams: usize) {
            assert!(
                teams <= VisionGrid::MAX_TEAMS,
                "the mode's check limits the teams of a map with vision"
            );
            let brush = BrushMap::new(&grid, brush);
            let shroud = false;
            let vision = VisionGrid {
                looks: GridLooks::Exact,
                grid,
                brush,
                teams,
                shroud,
                neutral_in_fog: false,
            };
            (VisionBook(Some(vision))).load_into(world);
        }

        /// Shows each team the units that do not walk of a team it regards as neutral where it
        /// explored, on the grid `load_grid` gave.
        pub fn neutral_in_fog(world: &mut World) {
            VisionBook::amend(world, |_, book| {
                book.0
                    .as_mut()
                    .expect("a grid the match loaded")
                    .neutral_in_fog = true;
            });
        }

        /// Starts the map of the grid `load_grid` gave shrouded, so each team keeps the cells it
        /// explored.
        pub fn shroud_grid(world: &mut World) {
            VisionBook::amend(world, |_, book| {
                book.0.as_mut().expect("a grid the match loaded").shroud = true;
            });
        }
    }

    /// The sights of the tests' seers, in meters: none, then each range one sees.
    pub const SIGHTS: [Option<i64>; 8] = [
        None,
        Some(0),
        Some(1),
        Some(2),
        Some(3),
        Some(4),
        Some(6),
        Some(20),
    ];

    impl Vision {
        /// Gives the match a grid of one cell, for `teams` teams, that no Vision stage reads: the
        /// `SeenBy` a test sets on its units alone tells what each team sees.
        pub fn fog_grid(world: &mut World, teams: usize) {
            let bounds = Bounds::new([-Num::HALF; 2], [Num::HALF; 2]).unwrap();
            let grid = Grid::new(Num::ONE, bounds).unwrap();
            let brush = BrushMap::new(&grid, &[]);
            // A match with no vision declares no vision book: the grid makes its orders read
            // the sight a test sets, as a match with vision does.
            let shroud = false;
            let vision = VisionGrid {
                looks: GridLooks::Exact,
                grid,
                brush,
                teams,
                shroud,
                neutral_in_fog: false,
            };
            world.insert_resource(VisionBook(Some(vision)));
        }

        /// The name of the seer of `sight`, one of `SIGHTS`.
        pub fn seer(sight: Option<i64>) -> String {
            debug_assert!(SIGHTS.contains(&sight), "a sight of the seers");
            sight.map_or_else(|| "blind".to_owned(), |range| format!("seer of {range}"))
        }

        /// Runs `ctx.reveal(at.position, radius, ms)` as `actor` casts, or as the mode with no
        /// actor, then applies what it queued; why it failed, when it did.
        pub fn reveal(
            world: &mut World,
            actor: Option<StableId>,
            at: StableId,
            radius: &str,
            ms: i64,
        ) -> Result<(), FailureKind> {
            let call = format!("ctx.reveal(at.position, {radius}, {ms})");
            Self::run(world, actor, at, &call)
        }

        /// Runs `ctx.reveal(at.position, 1, 100)` `times` times in one call of `actor`'s, then
        /// applies what it queued; why it failed, when it did.
        pub fn reveal_times(
            world: &mut World,
            actor: StableId,
            at: StableId,
            times: u32,
        ) -> Result<(), FailureKind> {
            let call = format!("for nth in 0..{times} {{ ctx.reveal(at.position, 1, 100); }}");
            Self::run(world, Some(actor), at, &call)
        }

        /// Runs `body`, a script's statements over `ctx` and the unit `at`, as `reveal` runs its
        /// call.
        pub fn run(
            world: &mut World,
            actor: Option<StableId>,
            at: StableId,
            body: &str,
        ) -> Result<(), FailureKind> {
            let ctx = world.non_send::<Ctx>().clone();
            ctx.view().read(world);
            let now = world.resource::<SimTick>().start();
            let start = match actor {
                Some(actor) => {
                    let cast = ActionCast {
                        action: ActionId::new(0),
                        rank: Rank::FIRST,
                        caster: actor,
                        allegiance: world.allegiance_of(actor).unwrap(),
                        package: PackageIndex::MODE,
                    };
                    CallStart::cast(CastCall::of(cast), now)
                }
                None => CallStart::mode(ModeScriptCall::UNLISTED, now),
            };
            let source = format!("fn probe(ctx, at) {{ {body} }}");
            let ran = ctx.run_alone(world, start, |world| {
                let at = ctx.view().unit(at).unwrap();
                let returned = {
                    let mut host = world.non_send_mut::<ScriptHost>();
                    let script = host.compile(&source).unwrap();
                    let mut budget = Budget::new(u64::MAX);
                    host.call(&mut budget, script, "probe", (ctx.clone(), at))
                };
                let returned = returned.map_err(CallError::from_script)?;
                assert!(returned.is_unit());
                ctx.apply(world);
                Ok(())
            });
            ran.map_err(|error| error.kind())
        }

        pub fn seen_by(world: &World, id: StableId) -> TeamSet {
            let relations = world.relations();
            let (seen, team) = (world.try_part(id), world.try_part(id));
            VisionColumn::seen_by(seen, team, relations)
        }
    }
}
