use campfire_geometry::internals::KernelScene;
use campfire_geometry::{Grid, Polygon};

use campfire_common::Ticks;
use campfire_values::{NameId, Relation, VisionShare};

use super::*;
use crate::brush_map::BrushMap;
use crate::grid_looks::GridLooks;
use crate::reveals::{Reveal, RevealArea, RevealLasts};

/// A grid of 1 m cells over ±40 m, three teams and two brushes:
/// a square from (−6, −6) to (4, 5) and a triangle by (8, 8).
fn vision() -> VisionGrid {
    let edge = Num::int(40);
    let grid = Grid::new(Num::ONE, Bounds::new([-edge; 2], [edge; 2]).unwrap()).unwrap();
    let corner = |x: i64, z: i64| [Num::int(x), Num::int(z)];
    let brushes = [
        Polygon::new([corner(-6, -6), corner(4, -6), corner(4, 5), corner(-6, 5)]).unwrap(),
        Polygon::new([corner(8, 8), corner(16, 8), corner(16, 12)]).unwrap(),
    ];
    VisionGrid {
        looks: GridLooks::Exact,
        brush: BrushMap::new(&grid, &brushes),
        grid,
        teams: 3,
        shroud: false,
        neutral_in_fog: false,
    }
}

/// Teams 0 and 2 share their vision, so a group, and team 1 is one of its own.
fn allied() -> Relations {
    let mut relations = Relations::default();
    for (of, other) in [(0, 2), (2, 0)] {
        let (of, other) = (Team::new(of), Team::new(other));
        relations.set(of, other, Relation::Friendly, VisionShare::Shared);
    }
    relations
}

/// Whether each team sees each cell, and sees a hidden unit there, as a fog built afresh from
/// `seers` and `reveals` sees them: a seer reveals the cells its range does as the grid looks,
/// and detects those within its detection range, and when shown, reveals to every other group the
/// cells its shown range does, and to the group of each team that spies on it the cells its range
/// does, but those of every brush other than its own, a reveal every cell its radius reveals, or
/// every one, to its group, or, held, to its team alone; none a cell outside `area`; a team sees a
/// hidden unit where it both sees and its group detects. `within` holds whether each cell's center
/// lies in the play area.
fn afresh(
    fog: &Fog,
    vision: &VisionGrid,
    within: &[bool],
    seers: &[Seer],
    reveals: &[Reveal],
) -> Vec<[bool; 2]> {
    let cells = vision.grid.cells();
    let mut seen = vec![false; cells * fog.groups.count()];
    let mut alone = vec![false; cells * vision.teams];
    let mut detected = vec![false; cells * fog.groups.count()];
    for seer in seers {
        let group = fog.groups.of(seer.team);
        let stands = vision.grid.cell_of(seer.position).unwrap();
        let hidden = vision.brush.hidden_in(vision.brush.brush_of(stands));
        let open = |cell: usize| {
            hidden.is_none_or(|hidden| (hidden.word(cell / 64) >> (cell % 64)) & 1 == 0)
        };
        let from = vision.look_from(seer.position);
        let spies: Vec<usize> = seer.spied.iter().map(|team| fog.groups.of(team)).collect();
        vision.sight_runs(from, seer.range, &mut Vec::new(), |run| {
            for cell in run.filter(|&cell| open(cell)) {
                for &seeing in spies.iter().chain([&group]) {
                    seen[seeing * cells + cell] = true;
                }
            }
        });
        if let Some(range) = seer.shown {
            vision.sight_runs(from, range, &mut Vec::new(), |run| {
                for cell in run.filter(|&cell| open(cell)) {
                    for other in (0..fog.groups.count()).filter(|&other| other != group) {
                        seen[other * cells + cell] = true;
                    }
                }
            });
        }
        if let Some(SeerDetection { range, .. }) = seer.detect {
            vision.grid.spans_within(seer.position, range, |run| {
                for cell in run.filter(|&cell| open(cell)) {
                    detected[group * cells + cell] = true;
                }
            });
        }
    }
    for reveal in reveals {
        let (seen, of) = match reveal.lasts {
            RevealLasts::To(_) => (&mut seen, fog.groups.of(reveal.team)),
            RevealLasts::Held | RevealLasts::Ended => (&mut alone, reveal.team.index()),
        };
        match reveal.area {
            RevealArea::Disc { position, radius } => {
                let from = vision.look_from(position);
                vision.sight_runs(from, radius, &mut Vec::new(), |run| {
                    for cell in run {
                        seen[of * cells + cell] = true;
                    }
                });
            }
            RevealArea::All => {
                for cell in 0..cells {
                    seen[of * cells + cell] = true;
                }
            }
        }
    }
    (0..cells * vision.teams)
        .map(|at| {
            let (team, cell) = (at / cells, at % cells);
            let shared = fog.groups.of(teamed(team)) * cells + cell;
            let sees = within[cell] && (seen[shared] || alone[at]);
            [sees, sees && detected[shared]]
        })
        .collect()
}

fn teamed(at: usize) -> Team {
    Team::new(u8::try_from(at).unwrap())
}

/// Each team's sight and detection, cell by cell, as `fog` holds them: its sight by the words it
/// saw, and its detection asked of each cell it sees alone, as a detection shows only what its
/// group sees; and its sight of each cell asked as well where `each_cell`.
fn held(fog: &Fog, vision: &VisionGrid, each_cell: bool) -> Vec<[bool; 2]> {
    let cells = vision.grid.cells();
    let mut both = Vec::new();
    let mut held = Vec::with_capacity(vision.teams * cells);
    for team in (0..vision.teams).map(teamed) {
        let words = fog.seen_words(team, &mut both);
        for cell in 0..cells {
            let sees = (words[cell / 64] >> (cell % 64)) & 1 == 1;
            if each_cell {
                assert_eq!(fog.sees(team, cell..cell + 1, None), sees, "cell {cell}");
            }
            let detects = sees && fog.sees(team, cell..cell + 1, Some(TagSet::NONE));
            held.push([sees, detects]);
        }
    }
    held
}

#[test]
fn a_counted_fog_sees_what_a_fog_built_afresh_each_tick_sees() {
    // The play area whole, then one the sights cross each edge of.
    let part = Bounds::new([Num::int(-10), Num::int(-7)], [Num::int(12), Num::int(15)]);
    for looks in [GridLooks::Exact, GridLooks::Cells] {
        for area in [Bounds::WORLD, part.unwrap()] {
            counts_as_built_afresh(&VisionGrid { looks, ..vision() }, area);
        }
    }
}

/// 40 slots over 200 ticks on `vision`, played in `area`, teams 0 and 2 of one group: each tick a
/// slot's seer may leave, come, change team, change or lose its detection, its show or its spies, or
/// move up to half a meter either way, and every seventh tick reveals 3 m to team 1 or 2 for 10
/// ticks, so two reveals overlap at times and each ends by itself, while team 2 alone sees the whole
/// area from tick 50 until a script ends that at 60. A detector's range lies from 1 m to 10 m, below
/// and past its sight's 2 m to 9 m, and a shown seer's from 1 m to 4 m; each team spies on a seer one
/// time in four, its own team among them, which sees as it does.
fn counts_as_built_afresh(vision: &VisionGrid, area: Bounds) {
    let mut scene = KernelScene::new(5);
    let detect = |scene: &mut KernelScene| {
        let range = Num::int(1 + i64::try_from(scene.below(10)).unwrap());
        (scene.below(3) == 0).then_some(SeerDetection { range, of: None })
    };
    let shown = |scene: &mut KernelScene| {
        let range = Num::int(1 + i64::try_from(scene.below(4)).unwrap());
        (scene.below(3) == 0).then_some(range)
    };
    let spied = |scene: &mut KernelScene| {
        let mut teams = TeamSet::NONE;
        for team in 0..3 {
            if scene.below(4) == 0 {
                teams = teams.with(Team::new(team));
            }
        }
        teams
    };
    let seer = |scene: &mut KernelScene, slot: usize| Seer {
        slot,
        position: scene.point(20),
        team: Team::new(u8::try_from(scene.below(3)).unwrap()),
        range: Num::int(2 + i64::try_from(scene.below(8)).unwrap()),
        detect: detect(scene),
        shown: shown(scene),
        spied: spied(scene),
    };
    let mut slots: Vec<Option<Seer>> = (0..40).map(|slot| Some(seer(&mut scene, slot))).collect();
    let mut fog = Fog::default();
    fog.rebuild(vision, &allied(), area);
    assert_eq!(fog.groups.count(), 2);
    let mut held_reveals = Reveals::default();
    let within: Vec<bool> = (0..vision.grid.cells())
        .map(|cell| area.contains(vision.grid.center(cell, Num::ZERO)))
        .collect();
    for tick in 0..200 {
        for (slot, unit) in slots.iter_mut().enumerate() {
            match scene.below(12) {
                0 => *unit = None,
                1 => *unit = Some(seer(&mut scene, slot)),
                2 => {
                    if let Some(unit) = unit {
                        unit.team = Team::new(u8::try_from(scene.below(3)).unwrap());
                    }
                }
                8 => {
                    if let Some(unit) = unit {
                        unit.detect = detect(&mut scene);
                    }
                }
                9 => {
                    if let Some(unit) = unit {
                        unit.shown = shown(&mut scene);
                    }
                }
                10 => {
                    if let Some(unit) = unit {
                        unit.spied = spied(&mut scene);
                    }
                }
                3..=7 => {
                    if let Some(unit) = unit {
                        let step = |scene: &mut KernelScene| {
                            Num::from_bits(i64::try_from(scene.below(1 << 23)).unwrap() - (1 << 22))
                        };
                        let moved = unit.position
                            + Vec3::new(step(&mut scene), Num::ZERO, step(&mut scene));
                        let within = |axis: Num| axis.to_bits().abs() < Num::int(30).to_bits();
                        if within(moved.x) && within(moved.z) {
                            unit.position = moved;
                        }
                    }
                }
                _ => {}
            }
        }
        let seers: Vec<Seer> = slots.iter().flatten().copied().collect();
        let now = Tick::new(tick);
        if tick % 7 == 0 {
            let reveal = Reveal {
                team: Team::new(if tick % 2 == 0 { 1 } else { 2 }),
                area: RevealArea::Disc {
                    position: scene.point(20),
                    radius: Num::int(3),
                },
                lasts: RevealLasts::To(now.after(Ticks::new(9))),
            };
            held_reveals.push(reveal).unwrap();
        }
        let whole = Reveal {
            team: Team::new(2),
            area: RevealArea::All,
            lasts: RevealLasts::Held,
        };
        if tick == 50 {
            held_reveals.push(whole).unwrap();
        }
        if tick == 60 {
            held_reveals.end(whole.team, whole.area);
        }
        fog.see(vision, seers.iter().copied());
        fog.expire(&mut held_reveals, now);
        fog.count_new(vision, &held_reveals);
        let reveals = held_reveals.since(0);
        assert_eq!(reveals.contains(&whole), (50..60).contains(&tick));
        // Each cell's sight is asked of the fog as a unit's is on the ticks a whole reveal starts,
        // holds and ends, and on the first and the last.
        let each_cell = [0, 49, 50, 51, 59, 60, 61, 199].contains(&tick);
        assert!(
            held(&fog, vision, each_cell) == afresh(&fog, vision, &within, &seers, reveals),
            "tick {tick}"
        );
    }
}

#[test]
fn each_caches_key_holds_only_what_its_look_reads() {
    // A sight's key: a place of 3 × 8 bytes, a range of 8, a group of 8 and a brush of 4, padded
    // to 8: 48. A detection's adds an optional tag of 4, padded: 56; a spied look's, 64 groups in
    // 8: 56; where one key of every field held 80, its 256 groups in 32.
    let sizes = [
        size_of::<SightKey>(),
        size_of::<DetectKey>(),
        size_of::<SpiedKey>(),
    ];
    assert_eq!(sizes, [48, 56, 56]);
}

#[test]
fn a_cell_stays_seen_while_a_sight_of_its_group_counts_on_it() {
    // Two seers of team 0 at (20.5, 20.5) and (22.5, 20.5) with 1 m of sight: cell (21, 20)'s
    // center lies 1 m from the first and 1 m from the second, so both count on it; (20, 20) is
    // the first's alone and (22, 20) the second's.
    let vision = vision();
    let mut fog = Fog::default();
    fog.rebuild(&vision, &Relations::default(), Bounds::WORLD);
    let at = |x: i64| Vec3::new(Num::int(x) + Num::HALF, Num::ZERO, Num::int(20) + Num::HALF);
    let seer = |slot: usize, x: i64| Seer {
        slot,
        position: at(x),
        team: Team::new(0),
        range: Num::ONE,
        detect: None,
        shown: None,
        spied: TeamSet::NONE,
    };
    let seen = |fog: &Fog| [20, 21, 22].map(|x| fog.sees_point(&vision, at(x), Team::new(0)));
    fog.see(&vision, [seer(0, 20), seer(1, 22)]);
    assert_eq!(seen(&fog), [true, true, true]);
    // The first leaves: its own cell goes dark, the shared one stays seen by the second.
    fog.see(&vision, [seer(1, 22)]);
    assert_eq!(seen(&fog), [false, true, true]);
    // The second leaves too: none is seen, and team 1 never saw any.
    fog.see(&vision, []);
    assert_eq!(seen(&fog), [false, false, false]);
    assert!(fog.maps.is_clear());
}

#[test]
fn a_shown_seer_reveals_the_cells_of_its_shown_range_to_every_other_group() {
    // A seer of team 0 at (20.5, 20.5) with 1 m of sight, shown within 2 m: the cell 2 m off,
    // (22, 20), is seen by teams 1 and 2, each a group of its own, and not by team 0, whose sight
    // stops at 1 m; once no longer shown, none sees it.
    let vision = vision();
    let mut fog = Fog::default();
    fog.rebuild(&vision, &Relations::default(), Bounds::WORLD);
    let at = |x: i64| Vec3::new(Num::int(x) + Num::HALF, Num::ZERO, Num::int(20) + Num::HALF);
    let seer = |shown| Seer {
        slot: 0,
        position: at(20),
        team: Team::new(0),
        range: Num::ONE,
        detect: None,
        shown,
        spied: TeamSet::NONE,
    };
    let seen = |fog: &Fog, x| [0, 1, 2].map(|team| fog.sees_point(&vision, at(x), Team::new(team)));
    fog.see(&vision, [seer(Some(Num::int(2)))]);
    assert_eq!(seen(&fog, 21), [true, true, true]);
    assert_eq!(seen(&fog, 22), [false, true, true]);
    assert_eq!(seen(&fog, 23), [false, false, false]);
    fog.see(&vision, [seer(None)]);
    assert_eq!(seen(&fog, 21), [true, false, false]);
    assert_eq!(seen(&fog, 22), [false, false, false]);
    fog.see(&vision, []);
    assert!(fog.maps.is_clear());
}

#[test]
fn a_spied_seer_reveals_its_sight_to_the_groups_of_its_spies_alone() {
    // A seer of team 0 at (20.5, 20.5) with 1 m of sight, spied on by team 1: (21, 20) is seen by
    // teams 0 and 1, not by teams 2 and 63, and (22, 20) by none; spied on by its own team and
    // teams 2 and 63, whose group is the last of the most a grid holds, those two see it, team 1
    // no longer; once spied on by none, its own team alone.
    let vision = VisionGrid {
        teams: VisionGrid::MAX_TEAMS,
        ..vision()
    };
    let mut fog = Fog::default();
    fog.rebuild(&vision, &Relations::default(), Bounds::WORLD);
    let at = |x: i64| Vec3::new(Num::int(x) + Num::HALF, Num::ZERO, Num::int(20) + Num::HALF);
    let seer = |spied| Seer {
        slot: 0,
        position: at(20),
        team: Team::new(0),
        range: Num::ONE,
        detect: None,
        shown: None,
        spied,
    };
    let teams = |teams: &[u8]| (teams.iter()).fold(TeamSet::NONE, |set, &t| set.with(Team::new(t)));
    let seen =
        |fog: &Fog, x| [0, 1, 2, 63].map(|team| fog.sees_point(&vision, at(x), Team::new(team)));
    fog.see(&vision, [seer(teams(&[1]))]);
    assert_eq!(seen(&fog, 21), [true, true, false, false]);
    assert_eq!(seen(&fog, 22), [false, false, false, false]);
    fog.see(&vision, [seer(teams(&[0, 2, 63]))]);
    assert_eq!(seen(&fog, 21), [true, false, true, true]);
    fog.see(&vision, [seer(TeamSet::NONE)]);
    assert_eq!(seen(&fog, 21), [true, false, false, false]);
    fog.see(&vision, []);
    assert!(fog.maps.is_clear());
}

#[test]
fn a_seer_that_steps_into_a_brush_stops_revealing_the_others() {
    // A seer of team 0 with 20 m of sight, at (6.5, 6.5) outside both brushes, then at
    // (10.5, 8.5) inside the triangle, then back: (0.5, 0.5) lies in the square, (12.5, 9.5) in
    // the triangle; from outside it sees neither brush's cells, from the triangle its own.
    let vision = vision();
    let mut fog = Fog::default();
    fog.rebuild(&vision, &Relations::default(), Bounds::WORLD);
    let at =
        |x: i64, z: i64| Vec3::new(Num::int(x) + Num::HALF, Num::ZERO, Num::int(z) + Num::HALF);
    let seer = |position| Seer {
        slot: 3,
        position,
        team: Team::new(0),
        range: Num::int(20),
        detect: None,
        shown: None,
        spied: TeamSet::NONE,
    };
    let seen = |fog: &Fog| {
        [at(0, 0), at(12, 9), at(20, 20)].map(|point| fog.sees_point(&vision, point, Team::new(0)))
    };
    fog.see(&vision, [seer(at(6, 6))]);
    assert_eq!(seen(&fog), [false, false, true]);
    fog.see(&vision, [seer(at(10, 8))]);
    assert_eq!(seen(&fog), [false, true, true]);
    fog.see(&vision, [seer(at(6, 6))]);
    assert_eq!(seen(&fog), [false, false, true]);
}
