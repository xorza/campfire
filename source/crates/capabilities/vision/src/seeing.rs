use bevy_ecs::change_detection::{DetectChanges, DetectChangesMut};
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Has, With, Without};
use bevy_ecs::system::{Commands, Local, Query, Res, ResMut};
use campfire_common::Tick;
use campfire_declarations::ById;
use campfire_geometry::{Bounds, Shape};
use campfire_names::Filter;
use campfire_players::{OnMatch, Player};
use campfire_sim::{Position, SimTick};
use campfire_units::{Body, Dead, Disguise, MoveStep, PlayArea, SeenBy, Sighted};
use campfire_values::{Relation, Relations, TagSet, Team, TeamSet, UnitTags, UnitType};

use crate::detect_range::DetectRange;
use crate::detected_tag::DetectedTag;
use crate::explored_cells::ExploredCells;
use crate::fog::{Fog, Looked, SeenAt, Seer, SeerDetection};
use crate::refused_reveals::RefusedReveals;
use crate::reveals::Reveals;
use crate::seen_cells::SeenCells;
use crate::shown_range::ShownRange;
use crate::sight::Sight;
use crate::spies::Spies;
use crate::vision_book::VisionBook;
use crate::vision_grid::VisionGrid;

/// What each vision group sees, and the teams that see each unit.
#[derive(Debug)]
pub struct Seeing;

/// The living units with a sight, which reveal the cells round them, and the riders that see
/// from their containers (04-capabilities/interaction.md, A garrison's riders see from it).
type Seers<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Position,
        &'static Team,
        &'static Sight,
        Option<&'static UnitTags>,
        Option<&'static DetectRange>,
        Option<&'static UnitType>,
    ),
    (Without<Dead>, Sighted),
>;

/// The living units, of which those of a type that spies spy (04-capabilities/vision.md, A type
/// may spy).
type Spiers<'w, 's> =
    Query<'w, 's, (&'static Team, &'static UnitType, Option<&'static UnitTags>), Without<Dead>>;

/// What each spy of a stage spies on: its unit's team, and the units it selects, as that team
/// regards theirs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Spying {
    team: Team,
    on: Filter,
}

/// What a stage's seers look by: the look of each type every other group sees, the tag of the
/// hidden each type detects alone, and the spies under way.
#[derive(Debug, Clone, Copy)]
struct LookBooks<'a> {
    shown: &'a ById<UnitType, ShownRange>,
    detected: &'a ById<UnitType, DetectedTag>,
    spying: &'a [Spying],
}

impl Seeing {
    /// Reveals the cells each living unit with a sight sees to its vision group and to those of
    /// the teams whose spies select it, but the cells of every brush other than the one it stands
    /// in, and those within its detection range each such unit whose tags detect detects to its
    /// group's detection, and each reveal under way its cells, brush included, to its team's group,
    /// then gives each unit the teams that see it: its own group's, and those of each group whose
    /// cells hold it, or, for a unit its tags hide, whose sight and detection both hold a cell of
    /// it; and, on a grid that says so, a unit that does not walk, of a team another regards as
    /// neutral, that team too where it explored its cell, as Zero Hour draws a neutral immobile
    /// object in the fog (04-capabilities/vision.md, A neutral building stands in the fog); but a
    /// unit its tags keep secret its own team and the teams friendly to it alone, wherever it
    /// stands (04-capabilities/control.md, Beacons). A disguise that a team hostile to its unit's
    /// detects ends. The groups follow the relations as they change.
    pub(super) fn see(
        (vision, relations, play, tick): (
            Res<'_, VisionBook>,
            OnMatch<'_, '_, Relations>,
            OnMatch<'_, '_, PlayArea>,
            Res<'_, SimTick>,
        ),
        (mut reveals, mut refused): (ResMut<'_, Reveals>, ResMut<'_, RefusedReveals>),
        (seers, shown, detected, spies, spiers): (
            Seers<'_, '_>,
            Res<'_, ById<UnitType, ShownRange>>,
            Res<'_, ById<UnitType, DetectedTag>>,
            Res<'_, ById<UnitType, Spies>>,
            Spiers<'_, '_>,
        ),
        mut units: Query<
            '_,
            '_,
            (
                Entity,
                &Position,
                &Team,
                (Option<&Body>, Option<&UnitTags>, Has<MoveStep>),
                (&mut SeenBy, Has<Disguise>),
            ),
        >,
        (mut fog, explored): (
            ResMut<'_, Fog>,
            Query<'_, '_, (&Team, &ExploredCells), With<Player>>,
        ),
        (mut neutral, mut hostile, mut friendly, mut spying): (
            Local<'_, Vec<TeamSet>>,
            Local<'_, Vec<TeamSet>>,
            Local<'_, Vec<TeamSet>>,
            Local<'_, Vec<Spying>>,
        ),
        mut commands: Commands<'_, '_>,
    ) {
        let grid = vision.grid().expect("a map with a grid is seen");
        let (relations, play) = (relations.get(), play.get());
        // The count is of the reveals refused since this stage last began.
        if refused.get() != 0 {
            refused.set(0);
        }
        let changed = relations.is_changed() || play.is_changed() || vision.is_changed();
        let now = tick.start();
        Self::spying(&spies, &spiers, &mut spying);
        let looks = LookBooks {
            shown: &shown,
            detected: &detected,
            spying: &spying,
        };
        Self::fill(
            &mut fog,
            (grid, &relations, play.bounds()),
            changed,
            (&seers, looks),
            |fog| {
                // A write marks the reveals changed, so a tick in which none ends writes nothing.
                if reveals.any_ended(now) {
                    fog.expire(&mut reveals, now);
                }
                fog.count_new(grid, &reveals);
            },
        );
        let teams_of = |at: usize| Team::new(u8::try_from(at).expect("a grid's teams fit u8"));
        let regarding = |relation: Relation, of: usize| {
            let viewers = (0..grid.teams).map(teams_of);
            let regarding =
                viewers.filter(|&viewer| relations.between(viewer, teams_of(of)) == relation);
            regarding.fold(TeamSet::NONE, TeamSet::with)
        };
        neutral.clear();
        neutral.extend((0..grid.teams).map(|of| regarding(Relation::Neutral, of)));
        hostile.clear();
        hostile.extend((0..grid.teams).map(|of| regarding(Relation::Hostile, of)));
        friendly.clear();
        friendly
            .extend((0..grid.teams).map(|of| regarding(Relation::Friendly, of).with(teams_of(of))));
        for (entity, &position, &team, (body, tags, walks), (mut seen, disguised)) in &mut units {
            let tags = tags.copied().unwrap_or_default();
            let hidden = tags.properties.is_hidden().then_some(tags.tags);
            let boxed = match Body::shape_of(body) {
                Shape::Box(body) => Some(body),
                Shape::Circle(_) => None,
            };
            let looked = Looked {
                slot: entity.index_u32() as usize,
                position: position.get(),
                body: boxed,
                team,
                hidden,
                disguised: disguised.then_some(tags.tags),
            };
            let SeenAt {
                mut teams,
                cell,
                detected,
            } = fog.seen_by(grid, looked);
            // A detection by a team hostile to its own ends a disguise for good, as Zero Hour's
            // `markAsDetected` takes it (04-capabilities/vision.md, A disguise is a look and a
            // pass).
            if detected.common(hostile[usize::from(team.get())]) != TeamSet::NONE {
                commands.entity(entity).remove::<Disguise>();
            }
            let viewers = neutral[usize::from(team.get())];
            let stands = grid.neutral_in_fog && !walks && hidden.is_none();
            if stands && viewers != TeamSet::NONE && fog.area().holds(cell) {
                // One pass of the players a unit: the teams one of whose players explored its
                // cell, on a map that starts unknown.
                let holding = |teams: TeamSet, (&of, cells): (&Team, &ExploredCells)| {
                    if cells.cells().holds(cell) {
                        teams.with(of)
                    } else {
                        teams
                    }
                };
                let known = if grid.shroud {
                    viewers.common(explored.iter().fold(TeamSet::NONE, holding))
                } else {
                    viewers
                };
                teams = teams.union(known);
            }
            if tags.properties.is_secret() {
                teams = friendly[usize::from(team.get())];
            }
            seen.set_if_neq(SeenBy::new(teams));
        }
    }

    /// Writes each player's cells, after the stage's sight: those its team sees, and, of
    /// a shrouded map, those it explored, each only where a cell changed, so its client receives
    /// each change once (04-capabilities/vision.md, The server sends a team's cells to its player).
    pub(super) fn share(
        (vision, fog): (Res<'_, VisionBook>, Res<'_, Fog>),
        mut both: Local<'_, Vec<u64>>,
        mut players: Query<'_, '_, (&Team, &mut SeenCells, &mut ExploredCells), With<Player>>,
    ) {
        let grid = vision.grid().expect("a map with a grid is seen");
        for (&team, mut seen, mut explored) in &mut players {
            let words = fog.seen_words(team, &mut both);
            if seen.bypass_change_detection().0.set(words) {
                seen.set_changed();
            }
            if grid.shroud && explored.bypass_change_detection().0.add(words) {
                explored.set_changed();
            }
        }
    }

    /// Fills a fog that holds no Vision stage's sight, as a new or a restored match's, as the
    /// tick starts: with what the last Vision stage saw, from the units and the reveals as that
    /// stage left them, so a placement in this tick reads the sight the original match's did.
    pub(super) fn refill(
        (vision, relations, play, tick): (
            Res<'_, VisionBook>,
            OnMatch<'_, '_, Relations>,
            OnMatch<'_, '_, PlayArea>,
            Res<'_, SimTick>,
        ),
        reveals: Res<'_, Reveals>,
        (seers, shown, detected): (
            Seers<'_, '_>,
            Res<'_, ById<UnitType, ShownRange>>,
            Res<'_, ById<UnitType, DetectedTag>>,
        ),
        (spies, spiers, mut spying): (
            Res<'_, ById<UnitType, Spies>>,
            Spiers<'_, '_>,
            Local<'_, Vec<Spying>>,
        ),
        mut fog: ResMut<'_, Fog>,
    ) {
        let grid = vision.grid().expect("a map with a grid is seen");
        let relations = relations.get();
        // The last stage left the reveals under way in it, or made or ended since.
        debug_assert!(
            tick.start().get() == 0 || !reveals.any_past(Tick::new(tick.start().get() - 1)),
            "the reveals the last Vision stage kept"
        );
        Self::spying(&spies, &spiers, &mut spying);
        let looks = LookBooks {
            shown: &shown,
            detected: &detected,
            spying: &spying,
        };
        let sides = (grid, &*relations, play.get().bounds());
        Self::fill(&mut fog, sides, true, (&seers, looks), |fog| {
            fog.count_new(grid, &reveals);
        });
    }

    /// Whether the fog holds no Vision stage's sight, as a new or a restored match's does.
    pub(super) fn is_unfilled(fog: Res<'_, Fog>) -> bool {
        !fog.is_filled()
    }

    /// Fills `spying` with what each living unit of a type of `spies` spies on, of `spiers`, while
    /// its tags pass its spy's.
    fn spying(spies: &ById<UnitType, Spies>, spiers: &Spiers<'_, '_>, spying: &mut Vec<Spying>) {
        spying.clear();
        if spies.is_empty() {
            return;
        }
        for (&team, &unit_type, tags) in spiers {
            let Some(spies) = spies.get(unit_type) else {
                continue;
            };
            let tags = tags.map_or(TagSet::NONE, |tags| tags.tags);
            spying.extend(spies.on(tags).map(|on| Spying { team, on }));
        }
    }

    /// Fills `fog` with what `seers` see on `grid`, each shown as its type's look in `looks` says,
    /// detecting the hidden of its type's tag there alone and seeing for each team whose spy there
    /// selects it, its groups built again from `relations`, for the cells of `play`, first when they
    /// `changed`, then with what `reveals` adds.
    fn fill(
        fog: &mut Fog,
        (grid, relations, play): (&VisionGrid, &Relations, Bounds),
        changed: bool,
        (seers, looks): (&Seers<'_, '_>, LookBooks<'_>),
        reveals: impl FnOnce(&mut Fog),
    ) {
        if changed || !fog.is_filled() {
            fog.rebuild(grid, relations, play);
        }
        let LookBooks {
            shown,
            detected,
            spying,
        } = looks;
        let seers = seers.iter().map(
            |(entity, position, &team, sight, tags, detect, unit_type)| {
                let detects = tags.is_some_and(|tags| tags.properties.detects());
                let range = sight.range();
                let holds = tags.map_or(TagSet::NONE, |tags| tags.tags);
                let spied = (spying.iter())
                    .filter(|spy| spy.on.selects(relations.between(spy.team, team), holds))
                    .fold(TeamSet::NONE, |teams, spy| teams.with(spy.team));
                Seer {
                    slot: entity.index_u32() as usize,
                    position: position.get(),
                    team,
                    range,
                    detect: detects.then(|| SeerDetection {
                        range: detect.map_or(range, |detect| detect.get().get()),
                        of: unit_type
                            .and_then(|&unit_type| detected.get(unit_type))
                            .map(|&DetectedTag(tag)| tag),
                    }),
                    shown: unit_type.and_then(|&unit_type| shown.get(unit_type)?.range_for(holds)),
                    spied,
                }
            },
        );
        fog.see(grid, seers);
        reveals(fog);
    }
}
