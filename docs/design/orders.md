# Orders

A slice's proposal, R1b of [the roadmap](../../.notes/ROADMAP.md). At its end, a player of a Zero Hour skirmish gives the original's queued and special orders:

- a waypoint path: each click with Alt held adds a move, and the path shows while Alt is held;
- guard of a point by the panel's Guard button, and of air targets only by the Raptor's and the MiG's;
- force-fire with Ctrl held, at the ground or at an ally or a neutral unit;
- scatter (X);
- a formation (Ctrl+F), which keeps its shape on every move at its slowest member's pace.

Its plan is `.notes/PLAN.md`'s R1b; its facts are [Zero Hour's orders](../research/zero-hour-orders.md). It builds two of the plan's shared mechanisms for every slice that names them: the order queue and standing orders, and the attack at a point or at a unit of no enemy. When the slice ends, its lasting decisions fold into `04-capabilities/control.md`, `04-capabilities/combat.md`, `02-engine-core.md` and `09-zero-hour.md`, and this document goes.

## Decisions

### An attack's aim

- **An attack aims at a unit or at the ground.** An attack target's aim is an enemy unit, a forced unit or a point of the ground, and every capability that reads an attack, its weapon's choice, its start, its strike, its chase and its turret, reads the aim, as OpenRA's `Target` is an actor or a terrain position and Zero Hour's `aiAttackPosition` takes a location. Refused: a ground attack as a target unit the attack spawns, a second kind of unit every query would have to pass over.
- **A forced attack regards its target as an enemy.** A forced aim is any living unit that may be a target other than the attacker, chosen and checked as an enemy of its tags would be, and the ground a target of no tags regarded as an enemy: so a weapon whose filter takes the ground, as no anti-air weapon does, attacks it, as Zero Hour's `canAnyForceAttack` asks of each weapon. Only an order forces an aim; a scan, a retaliation and a guard take enemies alone.
- **An aim at the ground holds until another order.** It is chased into range as an ordered unit is and never ends by itself, as Zero Hour's force-attack takes no limit of shots (`NO_MAX_SHOTS_LIMIT`).
- **A shot at the ground lands at its point.** A weapon of a projectile fires it at the point, where its splash deals its damage; a weapon of no projectile strikes no unit, as one attack hits one unit (04-capabilities/combat.md, One attack hits one unit) and a Zero Hour weapon of no damage radius hits nothing at a location. Its `on_attack` event names no target.

### The order queue

- **A waypoint appends a move.** The orders gain `waypoint`: a unit on a move or a waypoint path appends the point to its path, and any other starts a move to the point and ends what it did, as Zero Hour's `privateFollowPathAppend`; it walks to each point in turn, and its move ends once it stands at the last. The walk on to the next point runs with the orders, on every role, so a predicting client ends a path in the tick the server does. Only a move is queued, as in the original, whose waypoint mode changes only a click on the ground. Refused: OpenRA's queue of any order, which Zero Hour does not give a player.
- **A path holds 64 points.** A unit's waypoints are part of it, with a bound, as every queue has one; a waypoint past it is dropped with its cause. Zero Hour's goal path has no bound, and no player of it clicks 64 points into one path.
- **A group's waypoint keeps each unit's offset** from the group's center as it stands when the order comes, as `groupMoveToPosition` with its waypoint flag gives each member its own place by the group's offset, and no party shares its route.
- **Any order other than a waypoint drops the path**, as each other order of the original leaves its path state, but an exit, an evacuation and a formation, which keep what their unit does.

### Guard

- **A guard is a standing order at a point.** The orders gain `guard`, whose unit keeps the point as part of it until another order: it scans round the point, attacks, chases and returns, as Zero Hour's `AIGuardMachine` of its inner, outer and return states. A guard of a unit, which the original's buttons never give, waits for the slice that needs it.
- **The mode's `[guard]` gives its numbers.** The inner and outer ranges as ratios of the unit's sight, the chase's time and the scans' periods at the point and on the way back; a mode of no `[guard]` refuses a guard, and so does a unit of no sight or of no idle scan, whose filter of targets the guard's scan takes. Refused: the engine's own numbers, a game's constants.
- **A guard takes every target or air targets only.** Its order names which: every target its type's scan takes, or those of them that hold the engine's `air_target` tag, as `GUARD_FLYING_UNITS_ONLY` adds `PartitionFilterIsFlying`. Refused: a filter named by the mode, a name to resolve for one case the engine's tag holds.
- **The guard's scan replaces the idle scan.** A unit that guards scans at the guard's period for the nearest enemy to the point within the inner range that a weapon of it selects, reached or not, and chases it while it lies within the outer range and the chase's time lasts, a time that starts again each time the target is back within the inner range; then it walks back to the point, scanning at the return's period.
- **The guard is the server's, as the idle scan is.** Its part is not sent, and a client sees what it does through the target and the walk it sets; it scans at once on its order, then at the return's period while the unit walks and the guard's while it stands, and a chase is due in each tick, so a restore finds it there. The nearest target is by the ground distance between centers, as the partition manager's `getClosestObject` measures `FROM_CENTER_2D`, the lower stable id at one distance; an exit, an evacuation and a formation keep the guard, as they keep a path. Refused: the original's random first scan, which spreads its frames' cost where an index of dues already does.

### Scatter and formation

- **Scatter steps each unit away from the group's center.** The orders gain `scatter`: each walking unit of the order, far ones first, moves away from the center of their places, their mean as `getMinMaxAndCenter` takes it, by the mode's `[scatter]` whole number of its body's radii, as `groupScatter` moves each by 4 times its bounding radius; a mode of no `[scatter]` refuses it; a unit at the center steps along the first axis, as the engine's step away from a body does. Refused: the original's shift of the center by 0.01 before each unit, which only gives a unit at the center a way.
- **A formation is a part of its units.** The orders gain `formation`: when the order's walking units hold one formation, it breaks; else each takes a new one, named by the order that made it, and its offset from the mean of their places, as `groupCreateFormation`. Fewer than two walking units make none. Refused: a name of the least stable id among them, which a member left in an older formation of that id would share.
- **A formation keeps its offsets at its slowest pace.** A move of units that all hold one formation sends each to the goal by its own offset, inside the group's box too, as one party, each at most at the least of their current steps, as `AIGroup::recompute` sets the group's speed; a flier moves as a member of no formation, as a helicopter breaks it for that move. The pace is a part of the walker that `navigation` reads while the walker walks to the pace's point, as the destination is `units`' contract; a walk any capability sets drops it, and any other move sets none, but a break leaves the walk it shaped at its pace.

### The client

- **Two held modifiers change a click's order.** The keys file gains `force_attack` and `waypoints`: a right click with the first held force-attacks the unit under the cursor, or the ground, and with the second sends a waypoint to the ground; the engine gives them Ctrl and Shift, as OpenRA and StarCraft II, and the import Zero Hour's Ctrl and Alt. A modified click is taken before any module's, so a click with the force held attacks a mine a worker would gather, as Zero Hour's force-attack mode overrides each other click, and the first wins where both are held; a keys file that gives both one set of modifiers fails to read, as a chord that does two acts does.
- **Scatter and formation are acts of the keys file**, as the selection's are, of no key of the engine's own.
- **The guard buttons aim at a point.** The panel's command `guard`, of every target or of air targets, puts the client in its aim mode, as attack-move does, and sends the guard at the clicked ground.
- **A path shows while its modifier is held.** Each selected unit of the player's that holds waypoints draws a line from itself through its destination and each point, with a marker at each, as `W3DWaypointBuffer::drawWaypoints`.

### The import

- **The import writes the keys of the new events.** `SCATTER` and `CREATE_FORMATION` become their acts' chords, and `BEGIN_FORCEATTACK` and `BEGIN_WAYPOINTS` their modifiers.
- **The import writes the guard's numbers.** `[guard]` takes `AIData.ini`'s `GuardInnerModifierHuman`, `GuardOuterModifierHuman`, `GuardChaseUnitsDuration`, `GuardEnemyScanRate` and `GuardEnemyReturnScanRate`, for every player (09-zero-hour.md, Every player's units take the human player's rule), and `[scatter]` the 4 of `AIGroup::groupScatter`.
- **The guard buttons convert.** `GUARD` becomes the panel's guard of every target and `GUARD_FLYING_UNITS_ONLY` its guard of air targets, at their places.

## Losses

- **A formation's marker.** No member of a formation draws the group marker the original draws; R26 takes the control bar's and the HUD's marks.
- **Braking behind a member.** A member of a formation brakes as any walker does, not harder behind a member of its own formation (`calculateMaxBlockedSpeed`).
- **The force-attack cursor.** The cursor does not change over a unit or the ground while the modifier is held; R26 takes the cursors.
- **A figure's lean at the ground.** An infantry figure leans toward a unit it attacks, not toward the ground it fires at, and a weapon of no projectile plays no hit there, as the original plays its hit by the victim's armor.
- **A jet's guard.** A parked jet does not take off to guard, and a guard does not resume after a reload; R23 takes the jets.

## Checks

Each check states exact values, hand-computed in its test.

- **Aim.** A unit ordered to attack the ground at a point 30 m away with a weapon of 20 m walks to 20 m from it and fires; a shell lands at the point and its splash damages a unit there; a rifle strikes no unit. A forced attack on an ally kills it; an attack order on the same ally is refused; a forced attack on the attacker itself is refused; an anti-air weapon's forced attack at the ground is refused.
- **Waypoints.** A unit on a move to A given waypoints B and C walks A, B, C and stands; one attacking given a waypoint drops the attack and walks; the 65th point is dropped; a group's waypoint keeps each unit's offset; a move drops the path.
- **Guard.** A unit guarding a point attacks an enemy entering the inner range, chases one that leaves it within the outer range, gives up past the outer range or at the chase's end, walks back and scans at the return's period; a guard of air targets passes over a tank and takes a helicopter; a mode of no `[guard]` refuses the order.
- **Scatter.** Three units in a line, of bounds 1 m, scatter by 4 bounds: each end steps 4 m outward and the middle one 4 m along the first axis.
- **Formation.** Two units of steps 0.5 and 0.25 make a formation; a move sends each to the goal by its offset, inside the box too, both at 0.25 a tick; a second Ctrl+F breaks it, and a move then takes their own steps.
- **Client.** A right click with each modifier sends its directive; the guard button's aim sends a guard; the path's lines are the unit's destination and points.
- **Import.** The keys file holds X, Ctrl+F, Ctrl and Alt; `[guard]` holds 1.8, 2.2, 10 000, 500 and 1 000; the panels hold the guard buttons.
- **Zero Hour's check.** A play of America's units on Tournament Desert follows a waypoint path, guards a point against a rush, force-fires a Crusader at the ground, scatters and moves in formation, each held.
