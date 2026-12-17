# Crowd movement

How established engines move units through crowds, out of factories and round each other, and how
this engine does it today, read on 2026-10-24. Facts only; [Crowds](../design/04-capabilities/navigation.md#crowds)
decides from them.

## This engine, 2026-10-24

- **Three layers.** A long route on the pathing grid round static bodies, which ignores units; a
  short route, A* in a window of 17 × 17 cells round the walker, round the units that stand, and,
  for a walker stuck 150 ms, round the walkers it touches, each counted half its reach to the
  walker's left; and collision, which parts each overlapping pair along the line between their
  centers (`steering/mod.rs`, `collider/mod.rs`).
- **Who takes an overlap.** A walker that runs into a unit that stands takes the whole overlap; two
  walkers share it. A walker beside another is so pushed sideways, whatever way it faces, as a
  vehicle is.
- **Who yields.** Only an idle friend that a walker stuck 150 ms touches ahead of it steps aside,
  by a destination of its own; a walker that has not stalled yet moves none, and a unit near the
  route but not touching stays.
- **Every cell costs the same.** The planner prices a straight step 10 and a diagonal 14
  (`route_planner/mod.rs`), so no route goes round a crowd: the crowd is not on the grid.
- **A trained unit's exit.** It spawns at the free cell nearest its producer's exit and walks to
  its rally point (04-capabilities/production.md, A producer may name its exit and rally); the units
  that stand at the rally point are blockers to its short route, and none of them moves for it
  until it stalls against one.
- **No kind of motion.** A unit type has a `MoveStep` and a `TurnStep`; nothing says whether a
  unit may be moved sideways.

## A friend with no room to yield, 2026-10-24

A replay of a client match on `tournament_desert`, China's dozer #143 sent north behind two idle
dozers, each of radius 19.72 m, the circle round its 34 × 20 m box.

- **The route goes through the friends.** The long route runs along x = 1015 through the idle
  dozers #155 and #156, each priced as a friend the walker may move.
- **The first step aside is measured against the first stretch.** At tick 1,242, #155 steps
  10 m off the walker's diagonal first stretch, to (996.4, −433.2); the route then turns north
  and #155 is on it again.
- **No room at the side.** Its next step aside, to (975.6, −435.0), has no place it may stand:
  the nearest is where it stands, (995, −435), so it stays.
- **The detour aims inside a unit.** The short route's target, the last waypoint in its window,
  (1015, −405) or (1025, −395), lies within the reach of #156 or of the Tank Hunter #159, so no
  short route reaches it, and 311 of the walker's 313 short routes are dropped.
- **The new route is the old one.** Each new route the stuck walker asks prices #155 as before
  and runs through it again, until the player orders another goal.
- **No place clear of the way.** With friends that search outward for a place clear of the
  walker's route ahead within their window of ±8 cells, #155 finds none: of the 289 cells of its
  window, 81 can hold its body past the base's buildings, 23 of those can be reached from it past
  the units that stand, and no center of those is 39.4 m off #143's route; a window three times
  as wide finds none either. #155 is hemmed in, #143's new route walls it, and #143 arrives short
  at (1015, −485).

## Friends that yield, measured, 2026-10-24

- **The Zero Hour check.** With friends that yield to a place clear of the walker's route and
  routes of stuck walkers that wall those that cannot, the bases play ends in tick 9,096 with 332
  stalls, against 10,839 and 445 before; the attack play in tick 22,650 with 121 stalls, against
  25,163 and 163 with the step aside to a unit's own place refused alone.
- **A detour as near as it can.** A short route that cannot reach its waypoint, taken when it ends
  nearer the waypoint than the walker, held a walker pressed against a busy friend at a
  corridor's mouth moving back and forth each tick: never stuck, it never planned again nor
  stopped in 240 ticks; refused to a stuck walker, the waypoints it passed cleared its count of
  stuck asks, so it never stopped either.
- **Walls for every firm unit.** A stuck walker's route that walls every firm friend, not those
  hemmed in alone, left a hero of the 3v3 match at level 5, below the 6 every hero reaches.
- **A search over the cells of other units.** A search that took cells other standing units hold
  sent a trained unit 1 m through its rally's crowd onto a member's place, and left a pair of
  bodies overlapping past the slack.

## Walkers that stand with a destination, 2026-10-24

The Zero Hour check's bases play, traced each tick.

- **A truck shut in by its base.** China's supply truck #225, of radius 18.38 m, spawns by
  `room_near` at (1131.45, −529.02) in a pocket of the base's buildings 39 m deep, whose ways out
  are 10, 13 and 18 m wide: it never moves. No cell of the pocket is open to its clearance, so
  its route leaves from the open cell nearest it, (1175, −495), past a building's corner; it
  asks its route 5 times, stops, and is sent to the same goal again at once, each 186 ticks.
- **A goal another unit holds.** Red Guard #158, of radius 7 m, is bound for (1138.85, −541.45),
  12.5 m from the truck, within their two radii. It stands in an 18 m gap between two
  buildings that holds no cell open to its clearance; each 5 ticks it is stuck, its short route
  ends on its own cell's center, which it cannot reach, and the detour starts its stuck count
  again, so it never asks a new route.
- **A goal within another's personal space.** Hacker #162, of radius 10 m, is bound for
  (1115, −395), 39.43 m from the idle troop crawler #172, of radius 23.77 m, within their
  personal space of 5/4 of their radii, 42.21 m. Each tick it steps 0.67 m toward the goal and
  the crawler's push takes it back; it stands 0.77 m short for 6,240 ticks, never stuck by the
  count, as each detour it takes once stuck starts the count again.

## Command & Conquer: Generals Zero Hour

From the released source, as [GeneralsX](https://github.com/fbraz3/GeneralsX) builds it.

- **Units are priced in the search, not hidden from it.** A cell an ally that stands holds costs
  `3 × COST_DIAGONAL` more, a cell near a moving ally the same, and an ally's goal cell
  `3 × COST_ORTHOGONAL` more for a vehicle and `COST_ORTHOGONAL` for infantry; a route marks
  itself blocked by an ally when it crosses one (`AIPathfind.cpp:6363-6407`).
- **A route moves the allies on it.** After a route that allies block, `Pathfinder::moveAllies`
  tells each ally that holds a cell of it to move away, with `aiMoveAwayFromUnit`; a dozer and a
  harvester clear their route always. It moves no ally that moves, attacks, uses an ability or is
  busy, and recurses at most 2 deep (`AIPathfind.cpp:10217-10300`).
- **Infantry passes infantry.** `moveAllies` leaves infantry in the way of infantry, as "infantry
  can walk through other infantry"; infantry moves a vehicle only when the vehicle blocks it
  (`AIPathfind.cpp:10276-10285`).
- **Moving away is a move.** `aiMoveAwayFromUnit` puts the unit in a temporary state,
  `AI_MOVE_OUT_OF_THE_WAY`, which plans a path off both the pusher's path and the last pusher's,
  and drives it, so a vehicle turns and drives aside; asked again by the same unit while blocked,
  it ignores collisions for 2 s (`AIUpdate.cpp:3214-3260`).
- **A factory's exit.** A unit leaving a factory follows its exit path, may path through units,
  and moves the allies that stand at its destination away, with
  `moveAlliesAwayFromDestination`, which walks the cells on the line to the destination
  (`AIUpdate.cpp:1693-1700`, `AIPathfind.cpp:6962-7008`).
- **A blocked and stuck unit plans again** (`AIUpdate.cpp:430, 509-513`).
- **A mover is not bounced by another mover.** `PhysicsBehavior::onCollide` lets an object with an AI decide by `AIUpdateInterface::processCollision`, which applies no force between two units that move on the ground, as "AI objects move under their own initiative, not by getting bounced" (`PhysicsUpdate.cpp:1270-1280`, `AIUpdate.cpp`, `processCollision`). Read 29 October 2026.
- **Blocked is a cone ahead.** `AIUpdateInterface::blockedBy` holds a mover blocked by a unit within 45° of its facing, 33.75° for a unit that stands, and by none behind it past 90°, none it can crush, and none while it is within a cell of its goal; two that cross off that cone are blocked only when they close on each other, and then only the one of lower path priority (`AIUpdate.cpp`, `blockedBy`).
- **A blocked mover brakes to the speed of the one ahead.** `calculateMaxBlockedSpeed` caps the mover's speed at the blocker's speed away from it along the line between them, over the share of its own facing along that line; zero for a blocker that comes toward it; 55 % of that for two of one formation (`AIUpdate.cpp`, `calculateMaxBlockedSpeed`).
- **A deadlock steps the lower priority aside.** A mover blocked by one that is blocked by it in turn, both facing their ways, moves away from it by `aiMoveAwayFromUnit` when it has the lower path priority: a dozer over all, a vehicle over infantry, then the one ahead along their two facings, then the lower id; a mover blocked by one that stands, facing its way, is blocked and stuck, and plans again; a vehicle that a soldier blocks tells the soldier to move away (`AIUpdate.cpp`, `processCollision`, `hasHigherPathPriority`).
- **A blocked mover turns where it stands.** A mover that `doLocomotor` holds blocked, and that is no slower than its brake, has `locoUpdate_moveTowardsPosition` cut its velocity to the brake and turn it toward its goal by its locomotor's whole turn rate, about its pivot, then return before the code of its wheels, treads or legs, so a wheel braked to 0 turns as it stands; a mover that wanders does not turn. `doLocomotor` caps a blocked mover's speed at its brake, then at a bump limit that falls 5 % each frame it stays blocked and, once free, rises 5 % each frame from a fifth of its speed or more (`Locomotor.cpp:1038-1061`, `AIUpdate.cpp:2219-2238`). Read 3 November 2026.
- **A blocked move plans again after 2 s.** `AIInternalMoveToState::update` plans a new path when the unit is blocked and stuck, or blocked more than `2 × LOGICFRAMES_PER_SECOND` frames (`AIStates.cpp:1834-1840`).
- **An ally moves away anywhere clear of the path.** `Pathfinder::getMoveAwayFromPath` searches
  outward from the ally's cell over the cells it may stand in, and takes the first whose box,
  the ally's radius plus the mover's, crosses no segment of the mover's path nor of the last
  pusher's (`AIPathfind.cpp:10318-10490`).
- **The ally's flood crosses its allies.** `getMoveAwayFromPath` floods by
  `examineNeighboringCells`, the long search's own step: a cell `checkForMovement` finds an ally
  stands fixed on costs `3 × COST_DIAGONAL` more and stays open, busy or idle in Zero Hour, idle
  only in retail Generals, and only a fixed enemy it cannot crush closes it; `checkDestination`
  then refuses to end on a cell a unit stands fixed on that it cannot crush or an ally's goal
  holds (`AIPathfind.cpp:5098-5208`, `6213-6400`, `10405-10470`). Read 17 December 2026.

## 0 A.D.

From `CCmpUnitMotion_System.cpp` of [0 A.D.](https://github.com/0ad/0ad), and
[rP26245](https://code.wildfiregames.com/rP26245).

- **Pushing is a displacement, in fixed point.** Each turn, pairs of units within a push distance
  each take a positional push, summed per unit, then damped and applied; all of it in
  `entity_pos_t` fixed point, in a lockstep game.
- **Units part before they touch.** The push distance is the pair's clearances, scaled by 5/7 to
  circles, times 8/5, plus 5/2 for two that move and 2 for one that stands; within 5/8 of it the
  push is the strongest, at most 5/2.
- **Lighter units move more.** Each side's push is the other's weight over its own, capped at 4 ×
  half the turn.
- **Pressure.** Each push adds pressure to both units, kept at 0.6 of itself a turn; a pushed unit
  moves slower and is pushed less, damped by at most 160 of its pressure, so a crowd settles.
- **Moving and stopped units apart.** `Push` returns at once for a pair of one unit that moves and
  one that stands: "moving entities will push moving entities, but not stopped ones, and
  vice-versa"; the members of one formation push idle units. A push under `MinimalPushing`, 0.2 by
  default, is dropped, and one that turns a unit well off its move marks it obstructed
  ([CCmpUnitMotion_System.cpp](https://github.com/0ad/0ad/blob/master/source/simulation2/components/CCmpUnitMotion_System.cpp),
  read 29 October 2026).
- **The push is along the centers.** The push runs along the line between the two units' centers,
  averaged over the turn's start and end; only two that crossed paths take a nudge across it.
- **Pushes do not cross walls.** A push into a blocked place is dropped and the unit marked
  obstructed.
- **What it bought.** "It makes movement of groups of units much smoother overall"; a player's
  test found it does away with about 90 % of overlaps, not all
  ([forum](https://wildfiregames.com/forum/topic/64466-why-can-units-overlap/)).
- **Units that fail to move.** A long path after 3 failed short paths; the two pathfinders
  alternate every 6 failures, report "very obstructed" after 10, and stop at 35
  ([UnitMotion](https://docs.wildfiregames.com/pyrogenesis/namespaceanonymous__namespace_02CCmpUnitMotion_8h_03.html)).

## Others

- **0 A.D.'s failed moves.** `CCmpUnitMotion` counts a failed movement each turn its move is
  obstructed, and only an unobstructed move resets the count; a new path keeps it. It backs up
  on the 10th, informs at the 35th that the move failed, and switches between its short and long
  pathfinders on the way. A unit a push takes away from where it moves, by the dot product of
  its intended and its net move, counts as obstructed; moving units push only moving ones, and
  stopped units only stopped ones ([CCmpUnitMotion.h](https://github.com/0ad/0ad/blob/main/source/simulation2/components/CCmpUnitMotion.h),
  [CCmpUnitMotion_System.cpp](https://github.com/0ad/0ad/blob/main/source/simulation2/components/CCmpUnitMotion_System.cpp)).
- **An end close enough.** The A* Pathfinding Project's agents reach the end of their path
  within `endReachedDistance`, and get as close as they can to a destination they cannot reach
  ([AIPath](https://arongranberg.com/astar/documentation/stable/aipath.html)).
- **Zero Hour keeps a destination in reach.** `Pathfinder::adjustToPossibleDestination` takes a
  goal cell in the unit's own zone, its connected region, that `checkDestination` passes, else
  the nearest such cell (`AIPathfind.cpp:5655`); a spawn spread takes only clear cells
  ([GeneralsGameCode #1882](https://github.com/TheSuperHackers/GeneralsGameCode/pull/1882)).

- **OpenRA.** A blocked move waits `WaitAverage` ticks, tells the blocker, then plans again with
  `BlockedByActor.All`, under which every actor blocks; with no route it ends the move with
  `CompleteDestinationBlocked` ([Move.cs](https://github.com/OpenRA/OpenRA/blob/bleed/OpenRA.Mods.Common/Activities/Move/Move.cs)).
  An idle friendly actor told it blocks queues a `Nudge` to a random free adjacent cell, and with
  none moves an idle neighbour; a busy one only marks itself blocking
  ([Mobile.cs](https://github.com/OpenRA/OpenRA/blob/bleed/OpenRA.Mods.Common/Traits/Mobile.cs)).
- **Ask, then plan again.** Practitioners ask a blocking idle unit to move and plan a new route
  only when it cannot, and price standing units, busy ones more, so a route goes round them
  first ([GameDev.net](https://gamedev.net/forums/topic/567708-practical-path-finding-for-rts/),
  [The Fertile Crescent](https://lincread.itch.io/the-fertile-crescent/devlog/53276/improving-pathfinding)).
- **0 A.D.'s short routes reach only so far.** Units fail to go round large obstacles, as the
  short pathfinder's range is the limit ([ticket 5624](https://trac.wildfiregames.com/ticket/5624)).

- **ORCA.** Each neighbour gives a half-plane of safe velocities, and the agent takes the
  velocity nearest the one it wants, by a small linear program; motion stays smooth, thousands of
  agents in milliseconds; no global planning, and the reference library is floating point
  ([ORCA](https://gamma.cs.unc.edu/ORCA/), [RVO2](https://gamma.cs.unc.edu/RVO2/documentation/2.0/whatsnew.html)).
  It assumes agents that may take any velocity; a unit that turns at a rate needs an extension.
- **DetourCrowd.** Recast's crowd samples candidate velocities in rings round the wanted one and
  scores each by the wanted direction, the current velocity, a side bias and the time to impact
  with circles of position, velocity and radius ([Recast](https://recastnav.com/group__crowd.html)).
  After the moves, it parts overlapping agents by position in 4 passes, each agent taking half of
  each overlap times 0.7, so the velocity planning keeps overlaps rare and the positional pass
  small ([DetourCrowd.cpp](https://github.com/recastnavigation/recastnavigation/blob/main/DetourCrowd/Source/DetourCrowd.cpp),
  `dtCrowd::update`, read 29 October 2026).
- **OpenRA's entry.** `Enter` takes the target's place again each tick, walks by
  `MoveToTarget`, and enters by `MoveIntoTarget` once `CanEnterTargetNow` holds, with
  `RetryIfDestinationBlocked`
  ([Enter.cs](https://github.com/OpenRA/OpenRA/blob/bleed/OpenRA.Mods.Common/Activities/Enter.cs),
  read 29 October 2026).
- **Supreme Commander 2.** A flow field over sectors of tiles, with local steering
  ([Game AI Pro 360, ch. 7](https://www.taylorfrancis.com/books/9780429100277/chapters/10.1201/b16725-29));
  a community reading finds no dynamic density field in it
  ([forum](https://wildfiregames.com/forum/topic/16018-supreme-commander-2-pathfinding/)).
- **StarCraft II.** Blizzard's talk on its navigation, "AI Navigation: It's Not a Solved Problem,
  Yet" (GDC 2011), is not public; second-hand accounts give a constrained Delaunay navmesh, one
  route for a group, separation steering, and units that push through their own rather than go
  round ([GameDev.net](https://gamedev.net/forums/topic/648438-how-to-do-starcraft-2-pathfinding/)).
  Hold position keeps a unit where it stands
  ([Liquipedia](https://liquipedia.net/starcraft2/Micro_(StarCraft))).
- **A crowded goal.** The A* Pathfinding Project stops a unit whose goal's surroundings pass a
  density, as 50 %, rather than push on, as units sent to one point otherwise circle it
  ([forum](https://forum.arongranberg.com/t/how-to-improve-units-pathfinding-when-running-to-the-same-point/11269)).
- **Spring.** A unit whose 2D position stays the same for a while cancels its move
  ([Mantis 2188](https://springrts.com/mantis/view.php?id=2188)).
- **Dota 2.** This engine's avoidance takes Dota 2's three kinds, a long route, a short route and
  collision ([Navigation](../design/04-capabilities/navigation.md#movement)), under which units
  block units and none moves another.

## Walkers that cross, measured, 2026-10-29

A probe of the navigation capability: walkers of a half meter that step a quarter meter a tick, on
half-meter cells, of one team, each column's walkers 1.1 m apart; each walker's offset across the
line from its start to its goal, read each tick.

- **Two columns of three that cross at right angles.** The east column's leader slides 2.89 m
  across its line while its facing never changes, and ends 0.52 m off it; the north column's
  second walker slides 3.27 m, reverses across its line 8 times and turns 10 times in a few ticks
  as it is stuck; the walkers move across their lines 2.8 m to 8.6 m in all, against
  0.81 m net at most. With walkers that drive, a walker turns up to 14 times, and two overlap by 0.054 m.
- **Three abreast, 1.1 m apart, the same way.** Pushed apart to their personal space of 1.25 m,
  the outer two move 0.27 m across their lines and back.
- **A slower walker ahead.** A walker of a quarter meter behind one of an eighth on the same line
  follows it at the gap collision leaves, never passing it, and arrives a tick after it.
- **A column through a gap of 1.6 m, and six through a corridor of 2.4 m.** No overlap; walkers
  reverse across their lines up to 3 times, and step back along them up to 3 times.
- **The cause.** `Collider::push` pushes each pair within their personal space of which one walks
  along the line between their centers, a quarter of the intrusion a tick, whatever way each
  walks, and `Collider::resolve` shares an overlap of two walkers between them; a walker's step
  then goes on along its leg, so a walker beside another slides across its way.

## The Zero Hour check with entries and blocking, measured, 2026-10-29

The check's plays on the import of 29 October 2026, run four times: as the golden holds them,
before the walk into a unit; with the walk into a unit alone; with the brake in place of the
push; and with the gait's rule, a soldier that moves no vehicle aside but on a route through its
team's units or once stuck, and a mover braked to a stop counted stuck, on the import of
30 October 2026, which hides a carried model's flashes.

| Play | Golden | Walk into a unit | And the brake | And the gait |
| --- | --- | --- | --- | --- |
| Bases: ended, stalls | tick 13,906, 531 | tick 11,407, 512 | tick 9,607, 208 | tick 9,681, 737 |
| Attack: ended, stalls | tick 14,101, 101 | tick 14,101, 101 | tick 13,947, 79 | tick 14,272, 69 |
| Transports: boarded, fired, fell | 884, 10, 128 | 866, 24, 89 | 866, 24, 89 | 866, 24, 89 |
| Garrison: garrisoned, outranged | 824, 1,351 | 824, 1,351 | 975, 1,320 | 985, 1,310 |
| Fight: shot, hit, fight | 905, 915, 2,621 | 905, 915, 2,621 | 913, 923, 2,637 | 946, 956, 2,662 |

- **The gait's rule, by its exceptions, 30 October 2026.** A soldier that never moves a vehicle:
  the transport, combat and garrison plays never end, the bases play ends in tick 13,671 with
  1,611 stalls. With the stuck exception alone: every play ends, the bases play in tick 10,352
  with 860 stalls, the attack play in 14,040 with 82, the garrison in 909. With the route's
  exception alone: the combat and garrison plays never end, the bases play ends in tick 9,953
  with 734 stalls. With both: the table's last column.
- **The entry play, 30 October 2026.** China's two Troop Crawlers let their 16 Red Guards out in
  57 ticks; the first crawler's 8 walk back into it in 60, the crawler standing where it stood;
  then the second's 8 into a Helix, which flies 245 m to a place it lands on and takes 5, the
  other 3 refused, in 837; the 3 into the Overlord's bunker once bought in 75, the Overlord
  standing still. Before the gait's rule, an Overlord and the second crawler were moved aside by
  the Red Guards that walked past them; with neither exception, a Red Guard stood braked to a stop
  behind the second crawler, which the Helix had moved, for the rest of the play, as a mover
  braked to a stop counted no stuck tick.
- **The bases play's stalls, by cause, 30 October 2026.** Four runs, each of a 1 s probe of the
  stuck units: as the golden holds it, tick 9,681 and 737 stalls; with the gait's rule turned off,
  tick 15,093 and 849; with a mover braked to a stop counted as no stuck walker, as before, tick
  11,243 and 394; with both, Batch 2's tick 9,607 and 208. In the first, 282 of the samples are
  China's supply trucks, of which two, 167 and 168, stand within 9 m of each other by the supply
  center at (1,033, −401) for 96 and 126 samples, each walking to its own goal; with the mover
  counted as before, no supply truck is among the samples. GLA's Angry Mob members are the most of
  the rest: 555 samples with the gait's rule, 333 without.
- **What holds the supply trucks, traced 30 October 2026.** Truck 168, of radius 18.4, stands at
  (1,032.9, −400.8) from tick 1,650 to about 6,450, facing west, touching the unit 156, of radius
  19.7, which stands at (995, −405), 38.1 m off, dead ahead; its next waypoint is (1,035, −375),
  north. Each tick the brake lets it 0, as 156 stands within its cone along its facing, and its
  driver takes that 0 as its speed (`ZeroHourDriver::speed`), so it neither drives on, nor backs,
  nor turns toward the waypoint; stuck, it plans again and again to routes whose first waypoint
  stays north. Truck 167 stands so behind the units 162 and 181. Zero Hour's `blockedBy` takes no
  unit as blocked while it moves backwards, and a blocked unit that must still turn toward its
  path is not stuck (`AIUpdateInterface::processCollision`, `needToRotate`).
- **What brakes the Angry Mob, traced 30 October 2026.** Of two mob members stuck the most, 313
  and 341, 3,389 of 3,433 brakes are by a unit that walks, nearly all members of their own mob
  and a Rebel, each letting them 0. Zero Hour's `blockedBy` takes infantry as blocked by
  infantry only while both face the same way, the dot of their directions over 0.25, and lets
  the rest walk through each other; the engine refused soldiers that pass through each other
  (04-capabilities/navigation.md, Who may move whom is the game's).
- **The garrison's slower Rebel.** Of the two Rebels, the one that starts among the base's units
  walks east 90 m round them before it turns for the building, and arrives in tick 985 against
  the other's 750; the golden's 824 was measured before the brake, with no probe of its way.

## The Zero Hour check with a blocked mover's turn, measured, 2026-11-03

The check before and after a mover that a brake holds below its top speed, and that drives no
slower than the brake, turns toward its waypoint by its whole turn rate with its velocity cut to
the brake, and a wheel's turning speed reads its top speed (04-capabilities/navigation.md, A blocked
mover turns where it stands).

| Play | Before | After |
| --- | --- | --- |
| Bases: end, stalls | tick 9,681, 737 | tick 10,910, 278 |
| Attack: end, stalls | tick 14,272, 69 | tick 14,342, 105 |
| Entry: Helix, bunker | 767, 743 | 402, 781 |
| Garrison: garrisoned, outranged, left | 985, 1,310, 940 | 994, 1,361, 880 |
| Fight: shot, hit, fight | 946, 956, 2,662 | 947, 957, 2,674 |
| Combat: rockets, walks back | 2, 113 and 118 | 31, 133 and 138 |

- **The supply trucks drive on.** In the bases play, probed each second, no China supply truck
  is stuck more than 26 ticks in a row; trucks 167 and 168, which stood 96 and 126 s by their
  supply center, are stuck in 5 and 4 samples, at most 24 and 6 ticks.
- **The combat play's buggy comes another way.** The rocket buggy's walk turns aside at tick
  3,282, as a brake holds it, and its first hit on the Crusader comes 31 ticks after it arrives,
  where it came in 2.

## The Zero Hour check with soldiers that cross, measured, 2026-11-03

The check before and after Zero Hour's mode lets two walkers that step pass each other while
both walk and their facings' dot is a quarter or less, the brake leaving such a pair be and
collision parting none (04-capabilities/navigation.md, Walkers that step pass those that step
another way), over a blocked mover that turns where it stands.

| Play | Before | After |
| --- | --- | --- |
| Bases: end, stalls | tick 10,910, 278 | tick 9,113, 188 |
| Attack: end, stalls | tick 14,342, 105 | tick 14,103, 59 |
| Entry: Helix, bunker | 402, 781 | 412, 789 |
| Garrison: garrisoned, outranged, left | 994, 1,361, 880 | 946, 1,349, 880 |
| Combat: rockets | 31 | 20 |

- **The Angry Mob is stuck as often either way.** Probed each second, the bases play holds 255
  samples of a stuck Angry Mob member with the rule and without it, of 531 and 545 stuck samples
  in all; the 555 of the first measure came before a blocked mover turned where it stands.
- **A walker and a soldier that stands left in each other stall the entry play.** With collision
  parting no crossing pair of which one walks, Red Guards 237 and 242, walking into the
  Overlord's bunker, stood about 330 m short of it from tick 810 to the play's limit, with their
  walk and a stuck count of 0, and the bunker's boarding never came.

## Zero Hour's bump limit and a still mover's count, measured, 2026-11-03

The check over a blocked mover that turns where it stands and soldiers that cross, with each
change tried alone.

- **Zero Hour's bump limit on this brake slows its followers.** With a mover's speed capped as
  `doLocomotor` caps it, at a bump limit that falls by a twentieth each tick its brake holds it
  and grows by a twentieth each tick once free, the Helix of the entry play was never boarded
  within the play's limit; with a mover of a speed of 0 counted stuck once it comes no nearer
  too, the boarding took 918 ticks, from 412, and the bases play stalled 401 times, from 188. This brake holds a walker
  whose step would reach a unit, where Zero Hour's `blocked` flag comes of a collision alone.
- **The bump limit on a touch stalls the check too.** With the limit, and the turn where a mover
  stands, taken only while a unit that brakes the mover touches it, within the bit a touch
  rounds to, the combat play's drive and the garrison never ended within the plays' limits; with
  a mover's speed of a bit at such a touch taken as a stop, the entry play's bunker was never
  boarded. Measured 3 November 2026.
- **A mover that stands counted stuck stalls the bases play.** Counting a stuck tick for each
  tick a mover of a speed of 0 comes no nearer its waypoint, as one that turns where it stands
  does, the bases play stalled 953 times, from 188.

## What Zero Hour counts stuck, read 3 November 2026

From the released source, as [GeneralsX](https://github.com/fbraz3/GeneralsX) builds it.

- **A mover is stuck by its block alone.** No move state of `AIStates.cpp` measures a mover's
  progress toward its path: `AIInternalMoveToState::update` plans its path again only when its
  AI is blocked and stuck, or blocked more than `2 × LOGICFRAMES_PER_SECOND` frames
  (`AIStates.cpp:1834-1840`), and the approach, tighten and attack states only when it is
  blocked and stuck (`AIStates.cpp:2182`, `2281`, `2435`, `2872`).
- **Blocked and stuck is a block by a unit that stands, the mover facing its path.**
  `processCollision` sets `m_isBlockedAndStuck` when a mover that `blockedBy` holds blocked needs
  no rotation, `needToRotate` finding its path's point within `PI / 30` of its facing, and the
  unit that blocks it does not move (`AIUpdate.cpp:1505-1516`, `needToRotate`).
- **A turn keeps the block's count at one.** A blocked mover that needs to rotate sets
  `m_blockedFrames` to 1, so it never counts the 2 s; a blocked mover facing its path counts on,
  one frame each `doLocomotor` its collision held it blocked; a frame it drives free of its
  brake, its locomotor clearing `blocked` as its speed is below the brake's, sets the count to 1,
  and a frame no collision blocks it sets it to 0 (`AIUpdate.cpp:1541`, `2138-2149`, `2292-2295`).
- **A new path ends the block.** A path planned for a blocked and stuck mover sets its count to 0
  and clears its flags (`AIUpdate.cpp:509-513`, `1752-1766`).

## Why the bump limit stalls this engine, 2026-11-03

- **The stalls end once a mover that stands counts stuck.** With the bump limit alone, the entry
  play's Helix was never boarded; with the limit and a mover of a speed of 0 counted stuck once
  it comes no nearer, every play ended, the boarding in 918 ticks (2026-11-03). This engine
  counts a Zero Hour mover stuck by its progress at its speed, so one the limit slows to 0 counts
  no stuck tick, where Zero Hour counts it stuck by its block.
- **Counting a mover of a speed of 0 stuck counts its turns too.** The run that counted such a
  mover stuck, its bases play stalling 953 times, counted each turn where a mover stands, which
  Zero Hour's `needToRotate` exempts.

## The Zero Hour check with a mover stuck by its block, measured, 2026-11-03

The check before and after a Zero Hour mover asks its route again once a unit it touches that
stands holds it as it faces its waypoint, or once a unit holds it more than 2 s, a turn or a
tick slower than its brake counting as its first; a mover whose route waits for the planner faces no waypoint, as
`needToRotate` holds it to rotate then.

| Play | Before | After |
| --- | --- | --- |
| Bases: end, stalls | tick 9,113, 188 | tick 10,257, 640 |
| Attack: end, stalls | tick 14,103, 59 | tick 14,750, 78 |
| Entry: Helix, bunker | 412, 789 | 456, 975 |

- **Stuck samples.** Probed each second, the bases play holds 759 samples of a stuck unit, from
  531, over its 10,257 ticks, from 9,113.
- **Its asks count toward the walker's last.** Measured before a waiting route faced no
  waypoint: with an ask of a block left out of the asks a
  walker makes before it stops, as Zero Hour's mover never stops asking, the bases play stalled
  9,257 times.
- **The bump limit still stalls.** Measured before a waiting route faced no waypoint: with the
  bump limit on a touch over this rule, the combat
  play's first attack and the garrison never came within the plays' limits, and the bases play
  ended in tick 14,533 with 613 stalls.
- **A touch holds the bump limit at 0.** With the bump limit on a touch over this rule, a mover's
  route waiting facing no waypoint, the combat play's first attack and the garrison never came
  within the plays' limits, and the bases play ended in tick 16,905. Probed each 500 ms, the
  garrison play's Rebel 194 stood at (1,138.1, −2,003.5) from tick 6,975 to the play's limit, its
  stuck count rising and starting again as it asked its route, by Jarmen Kell, who stood idle
  24 m ahead on its way to the building: each tick the Rebel touches him, its limit falls by a
  twentieth of 0 and grows no more (measured 2026-11-03).

## The Zero Hour check with the block rule and a stuck count at a speed of 0, measured, 2026-11-03

With a tick that comes no nearer at all counted toward stuck at any step, a mover braked to a
speed of 0 among them, and riders that walk out of their container's body, the check with the
rule of a Zero Hour mover stuck by its block and with the rule turned off:

| Play | Rule kept | Rule off |
| --- | --- | --- |
| Bases: end, stalls | tick 15,731, 1,058 | tick 10,057, 496 |
| Attack: end, stalls | tick 14,101, 68 | tick 13,990, 68 |

- **Every other play passes either way.** Team 1 wins the bases play in both, with 9 units
  standing.
- **The rule misses a mover that must turn.** Before the stuck count at a speed of 0, an entry
  play's Red Guard braked behind a firm rider stood from tick 402 to the play's limit with its
  destination: its brake let it 0.00026 m, its drive's speed was 0, and each tick it had to turn
  counted as the first of its block.

## Two Crusaders ordered in one tick, measured, 2026-12-15

The orders play's two Crusaders, walked from America's base start on Tournament Desert to their
places 100 m apart, `[-400, 0]` and `[-300, 0]` from the middle of the two starts, by one order
each in one tick, probed every 2 s:

- **The second arrives first.** It reaches its place, (707.8, −1343.2), and stands idle while
  the first, whose route was planned as the second still moved, so its search priced no unit
  there, drives on toward its own.
- **The first's route passes through it.** Its last stretch runs west along z ≈ −1335 through
  the second's place; the second yields, takes a destination of (710.3, −1370.0), and stands idle
  at (715, −1375), the center of its cell, 32.6 m from its place.
- **The original moves it alike.** `AI_MOVE_OUT_OF_THE_WAY` is a temporary state of an idle unit,
  which goes back to idle where its move ends; nothing takes it back to its place
  (`AIUpdate.cpp:3214`). Walked one after the other, the first stands on its place before the
  second's route is planned, which prices it, so neither moves the other.

## A Red Guard that drops its entry into a Helix, measured, 2026-12-15

The entry play's second Troop Crawler's 8 Red Guards, ordered into a Helix of 5 places that
landed at (1014.8, −2033.6) on Tournament Desert, probed every tick:

- **They board from about 41 m.** Each Guard boards from the corridor's end by (1035, −1995),
  about 41 m from the Helix; the long route to it ends 8.6 m short of its center, at
  (1015, −2025), the open cell nearest it.
- **A Guard about to board stands one tick.** In the tick it comes within reach, a Guard's walk
  ends and its order still approaches the Helix, with no destination; it boards the next.
- **The Guard behind it ends its walk.** In that tick, Guard 239, 13 m behind it, takes a short
  route to its route's end, the Guard that stands its blocker, which reaches no nearer than
  (1025, −1985); the walker arrives short of the Helix there, 49.5 m from it, and drops its
  entry with 3 Guards aboard, then steps aside to (1015, −1975). Five board in all, as 5 places
  allow, the last in tick 354, and the play's boarding ends in tick 351 of its own.
- **Three rules tried, each refused.**
  - A short route kept, its walker waiting, whenever units that stand and are not idle alone keep
    it from its end: Guard 239 boards in tick 264, but every play's work moves, and the bases
    play's stalls rise from 273 to 1,446, the attack play's from 68 to 162.
  - A short route ends a walk only once its walker is stuck: the entry play never ends the
    bunker's boarding, and the skirmish play's fight ends with no result.
  - A walker queues behind the units bound into its own unit, by their walk or their order's aim:
    the Guards ordered into the Overlord's bunker, stalled far from it with their order under
    way, queue behind one another, and the play never ends; held to those within the two bounds
    and a step of the unit's body, the rule never takes, as the Guard that stands is 42 m from
    the Helix's center.
- **The original's rider never stands.** `AIEnterState::onEnter` turns its move's
  `setAdjustsDestination` off, so the move removes the rider's goal from the pathfinder
  (`removeGoal`), and a cell's unit is `UNIT_PRESENT_FIXED`, which another's path goes round,
  only where the unit stands on its own goal (`PathfindCell::setPosUnit`, `setGoalUnit`): a
  rider moves on, a passable mover to every route, until its collision with the container puts
  it inside.
- **A rider kept walking boards, and the bunker's Guards stall.** With an entry that, once its
  rider comes within reach, keeps the rider walking into its container until the entry
  resolves, and stops it then whether it boards or not, Guard 239 boards, and the Helix takes
  235, 236, 239, 241 and 242. The three it leaves, 237, 238 and 240, ordered into the
  Overlord's bunker at (800.8, −2118.3), take the way north round China's base that the three
  left in the committed run take, by x ≈ 1020 to 1040, where China's dozers 183 and 195 stand,
  moved there by the Guards' steps round the Helix. From tick 513 the two step aside for them
  into each other's places: 183, from (995.8, −1962.8) to (1025, −1945), stands stuck from tick
  528 and then takes (1022.9, −1982.9), which it reaches no nearer than (993.5, −1970.1); the
  Guards stand stuck behind it. Guard 237 arrives short at (1039.0, −1947.8) in tick 660 and
  drops its entry; 240 walks north to (1007.0, −1891.6), stuck behind dozer 196, then back south
  and arrives short at (985, −2025) by tick 1200; 238 boards in tick 1452. The play never ends
  the bunker's boarding. In the committed run the dozers stand idle at (995.0, −1995.0) and
  (1005, −1945) and the Guards pass them north of z = −1930; the transport, tunnel and bike plays
  hold, their route work within 0.1 %.
- **A rider walked on to its container's place stands inside it.** With a windup longer than its
  walk, a rider arrives at the container's center, its walk ends, and collision parts the two:
  in the riding tests, a rider of 0.5 m that winds up 3 ticks from 1 m off a humvee of 0.5 m
  reaches the humvee's center in tick 3, and the humvee moves from x = 2 to x = 1.8.

## A Troop Crawler's riders that part, measured, 2026-12-15

The entry play's second Troop Crawler, 214, at (1060.8, −1838.3) on Tournament Desert, lets its
8 Red Guards out by its three exit paths, ends 27.7 m behind it and 12.5 m to each side, probed
every 3 ticks:

- **The crawler moves as they come out.** It stands 3.6 m east by tick 54, at (1064.4, −1838.6):
  1.1 m by tick 9 with no destination, as Guard 235 stands by the end of the path behind it; a
  step aside toward (1062.6, −1838.6) from tick 27, as Guard 238 comes out at that path's start,
  inside the crawler's body; and 2.0 m more by tick 33. The first crawler, 213, moves alike.
- **So the riders of one path walk to different ends.** Each end is placed in the crawler's frame
  as its rider comes out: the path to the crawler's right ends at (1060.3, −1850.8) for Guard
  236, at (1062.8, −1851.1) for 239 and at (1062.8, −1851.1) for 242, 2.5 m apart, and a walker
  stops against the crowd at its goal only where an idle unit arrived at the same goal.
- **Each later rider steps the earlier aside.** Guard 239 walks through 236, which steps to
  (1064.9, −1873.4), then to (1065.2, −1882.9) as 242 comes; 240 moves 237 from (1065, −1825) to
  (1065.5, −1807.9); 238 moves 235 from (1031.8, −1832.0) to (1020.4, −1831.3). By tick 60 the 8
  stand over x 1020 to 1068 and z −1883 to −1808.
- **The original keeps its transport still and its riders apart.** `OpenContain::exitObjectViaDoor`
  takes an idle vehicle container off the pathfind map as it puts a rider out
  (`removeUnitFromPathfindMap`), gives the rider a second with no collision
  (`setIgnoreCollisionTime`), and moves the path's end to a free cell for the rider
  (`adjustToPossibleDestination`), which it holds as the rider's goal (`updateGoal`), so no two
  riders share an end and the next rider's route goes round the cells the earlier hold.
- **A container its riders pass through stands still.** With each rider and the crawler passing
  through each other until their bodies part, crawler 214 stands at (1060.8, −1838.3) through
  tick 90, and by tick 54 the 7 riders out stand or walk within x 1030 to 1064 and z −1854 to
  −1824, Guards 237 and 240 to one end, (1059.1, −1825.6), not over x 1020 to 1068 and z −1883
  to −1808. The entry play's first crawler boards in 1 tick, not 9, the Helix in tick 373, not 285,
  and the bunker in tick 759, not 794.

## Friends that step aside into each other's places, measured, 2026-12-15

The entry play on Tournament Desert with a rider that walks on into its container
([A Red Guard that drops its entry into a Helix](#a-red-guard-that-drops-its-entry-into-a-helix-measured-2026-12-15)),
China's dozers of 19.7 m on the way of the three Red Guards bound for the Overlord's bunker,
logged at each step aside:

- **Two dozers step aside into each other in one tick.** In tick 512, Guard 238 moves dozer 183
  from (995, −1965), whose search takes (1025, −1945), and Guard 240 moves dozer 195 from
  (1025, −1935) to (1005, −1925): the two places are 28.3 m apart, under the two radii of 39.4 m.
  Each brakes the other on its way there, and the Guards stand stuck behind them.
- **The original keeps an ally off a goal.** `Pathfinder::checkDestination`, which
  `getMoveAwayFromPath` asks of each cell it floods, refuses a cell whose goal unit is an ally
  ("Don't usurp your allies goals"), and one a unit stands fixed on that it cannot crush; a cell
  a unit only moves through holds no goal, and passes.
- **The walkers' bodies kept clear.** A place that overlaps no walker's body where it stands
  ends the jam, the Helix's boarding in tick 484 and the bunker's in tick 779, but the first
  Troop Crawler steps 33.1 m, from (961.9, −1838.3) to (995, −1845), for Guard 227, as the
  riders coming out through its body hold every place near it; its boarding takes 21 ticks, not 9.
- **Only the places taken in the tick kept clear.** The play never ends the bunker's boarding;
  its route work rises from 3.7 to 5.5 million. With a rider walked on only until it touches its
  container, the bunker's boarding ends in tick 1,198: dozers 183 and 195 brake each other from
  tick 540 and stand idle apart, at (998.4, −1945.3) and (1065, −1905), from tick 900. The
  walled pass of the test of a route through a block of idle friends keeps its walker's tick 69.
- **Every goal of the team kept clear.** The entry play ends, the Helix's boarding in tick 554 and
  the bunker's in tick 842. The sets play's Red Guards, walked to one point for their horde,
  stand apart and fire every 30 ticks, not the horde's 20. In the bases play, dozer 155, moved
  by supply truck 167, steps toward (1005, −405), and dozer 143, at (990.3, −425.0) inside that
  place, finds none clear of it when 155 moves it, each time 155 asks; trucks 167, 168 and 227
  stall 1,694 of the play's 1,817 times. With the goal of the walker a friend steps aside for
  left to that walker's passage, the bases play still stalls 694 times, 603 of them the three
  trucks', which stand from tick 1,950 by (1022.9, −399.0).
- **Every place friends step aside to kept clear.** With the place of the friend that asks
  left to its passage, and a rider walked on only until it touches its container, the entry
  play ends the Helix's boarding in tick 285, not 351, with 5 riders, and the bunker's in tick
  794, not 765, with 3; the sets play's horde fires every 20 ticks. In the walled pass, friend
  4, braked behind friend 5, which finds no place, holds the place friend 3 needs, which finds
  none either, and the walker arrives in its tick 126, not 69. The bases play ends in tick
  24,822, not 18,699, team 1 the winner, with 1,302 stalls, not 263.
- **The places friends step aside to kept clear until their bodies reach over them.** The
  Helix's boarding ends in tick 349 and the bunker's in tick 989; the walled pass keeps tick 69;
  the bases play ends in tick 17,420, team 0 the winner, with 680 stalls.
- **The places friends walk to unbraked kept clear.** The entry play ends the Helix's boarding
  in tick 285 and the bunker's in tick 794, as with every place; the sets play's horde fires
  every 20 ticks; the walled pass's walker arrives in its tick 72, and in its tick 68 with no
  limit on the steps aside. The bases play ends in tick 8,898, not 18,699, team 0 the winner,
  with 548 stalls, not 263, 448 of them supply trucks 167, 227 and 168's: from tick 5,091 truck
  168 stands at (1018.8, −403.6) and asks dozer 143, at (987.6, −425.5), to step aside, which
  finds no place clear of its way, no friend's place held near it. The attack play ends in tick
  14,749, not 14,740, with 57 stalls, not 68; the turret's turn ends in tick 247, not 233, and
  the garrison's in tick 875, not 946.

## A supply truck braked by an idle hacker, measured, 2026-12-15

The Zero Hour check's bases play with a container its riders pass through, its trucks' stalls and
brakes logged:

- **A truck faces an idle hacker as it turns.** Supply truck 168, bound for (711.0, −119.5),
  drives from (934.7, −304.6) in tick 4,500 to (922.4, −289.4) in tick 4,530 and to
  (927.8, −283.1) by tick 4,560, on its arc round toward the waypoint (867.7, −230.3). Hacker 162
  stands idle at (955, −275), 28.3 m off, in the 33.69° cone of the truck's way, and brakes it to
  a step of 6·10⁻⁸ m each tick, to the match's end in tick 14,365.
- **No step aside moves the hacker.** It stands off the stretch of the truck's route, so the
  truck asks it no step aside, and asks the same route again every 31 ticks; supply truck 227
  stalls by the same place from tick 4,826, braked by the hacker to 0.86 m. The two stall 547 of
  the play's 794 times.
- **The original moves the soldier.** `AIUpdateInterface::processCollision` has a moving unit
  that `blockedBy` another tell it to move away (`aiMoveAwayFromUnit`) when the other is a soldier
  and it is none, unless the soldier is busy; of two of one kind, it moves none, as its
  `MOVE_AROUND` is turned off ("It just causes more problems than it fixes"), and one that need
  not rotate and is blocked by one that stands is blocked and stuck.
- **Every idle friend the stuck walker faces, moved.** A stuck walker that asks aside each idle
  friend on the stretch its facing points along, as far as its reach, moves 208 friends in the
  orders play, from tick 6, when crusader 166 moves 170, 161 and 177 of its own squad; the
  crusader on guard then stands among the rebels it fights at (914, −1465), its life falls from
  480 to 138 by tick 6,600, and it dies before the guard's return.
- **The friend that brakes it to any step, moved.** A stuck walker that asks aside the friend that
  stands and holds it to the shortest step, whatever its length, lets the bases play's trucks
  through, but the entry play's bunker Red Guards board in tick 842, not 759.
- **The friend that brakes it to a stop, moved.** A stuck walker that asks aside only the friend
  that stands and brakes it to a stop, touching, its step at most a bit, moves hacker 162 from
  (965, −335) to (965, −345) by tick 4,500; truck 227 docks at the supply by tick 4,680 and 168 by
  4,770, and the two shuttle on. The bases play ends in tick 15,694, won by team 0, with 326
  stalls, not 794; the entry play's ticks hold, and the repair play's repair ends in tick 1,278,
  not 1,465. In a test, a car of 2 m whose pivot stands 0.4 m behind its center, turning toward a
  goal 135° off its facing, braked to a stop by an idle friend 26.57° to that side, arrives in
  tick 75 with the friend moved, and in tick 161 without.

