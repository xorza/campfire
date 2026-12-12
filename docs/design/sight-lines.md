# Line of sight and reveals

A slice's proposal, R6 of [the roadmap](../../.notes/ROADMAP.md). At its end, a player of a Zero Hour skirmish sees:

- a Crusader or a Ranger ordered at a unit behind a ridge walk on until the ground no longer stands between them, and only then fire;
- the shroud lift round each unit by the cells the original lifts, from the cell the unit stands in;
- a superweapon seen by its enemies within 60 of it once it stands built;
- the Radar Van's scan and America's Spy Satellite lift the shroud of the area they aim at, for their time.

Its plan is `.notes/PLAN.md`'s R6; its facts are [Zero Hour's line of sight and reveals](../research/zero-hour-line-of-sight.md). When the slice ends, its lasting decisions fold into `04-capabilities/combat.md`, `04-capabilities/vision.md`, `04-capabilities/world.md` and `09-zero-hour.md`, and this document goes.

What the roadmap's R6 named and this slice leaves: `SpyVisionUpdate`, the CIA's intelligence and China's satellite hacks, comes with the powers of R18, as one is a power and the others upgrades of a building's power; the Spy Drone and `VisionObject`, objects a power's or a weapon's list creates, with the plan's shared mechanism *Objects a list creates*; `ActiveShroudUpgrade` is on no object.

## Decisions

### A clear line

- **An attack may need a clear line.** An action's `clear_line`, the most the ground may stand above the line, makes a target within its range out of reach while the ground stands higher between its unit and the target, as Zero Hour's `isAttackViewBlockedByObstacle` holds an attacker of `ATTACK_NEEDS_LINE_OF_SIGHT` short of firing; an action and not a type, so a contact weapon or a mortar's lob of one unit may go without it. Refused: a type's flag, which Zero Hour's exceptions for a contact weapon and an immobile attacker would split again by weapon.
- **A blocked target is out of reach.** The test is part of `Targets::reach`, which then answers `far`: the chase walks on toward the target, as Zero Hour's approach state keeps moving, the idle scan passes the target over, as its `AI::CAN_SEE`, and the attack does not start. Refused: a test at the attack's start alone, under which a unit would stand in range and never fire.
- **The line is the ground's.** It runs from the attacker's top to the target's center, and fails at a cell of the map's height grid, crossed by Bresenham's walk from the attacker's cell, whose highest corner passes the line's height there by more than the action's `clear_line`, as `BaseHeightMap::isClearLineOfSight` walks the 10 m cells with a slack of 0.5; the heights are the world's, as GeneralsX's fix compares them, not the raw bytes the line's heights never meet. Refused: the ground's exact height along the line, which no original sample matches; OpenRA's `BlocksProjectiles` actors, a game's walls and not its ground.

### Sight

- **A grid may look by cells.** A grid's `looks = "cells"` takes each seer's sight from the center of the cell it stands in, its range rounded up to whole cells, over Bresenham's disc of that radius, as Zero Hour's `doShroudReveal` and `DiscreteCircle` do; `"exact"`, the default, keeps the sight of the seer's place (04-capabilities/vision.md, A stage that costs what changed); a grid's `corner` anchors its cells' edges. Refused: the exact sight for Zero Hour, which lifts up to half a 40 m cell more or less than the original round each unit.
- **A type may show itself.** A type's `vision.shown = { range, requires }` lets every other group see the cells within `range` of its unit while its tags pass `requires`, as Zero Hour's `ShroudRevealToAllRange` looks for the enemies and the neutrals of a built superweapon. Refused: the unit alone shown, where the original lifts the shroud round it.

### Scans

- **An area may see.** An area whose type has a `vision` section sees as a unit of its caster's team while it lasts, and detects where its type's tags detect, as Dota 2's Scan and StarCraft II's Scanner Sweep reveal a circle for a time and Zero Hour's ping is an object that looks; the engine held it already, as a delivery is a unit that takes every unit's parts. Refused: an area's own `sight` key, a second route to what a type's `vision` says; a script's reveal for each scan, which detects nothing.

### Zero Hour

- **`ATTACK_NEEDS_LINE_OF_SIGHT` needs a clear line.** Each action of a weapon of an object of the kind, the carrier or the structure that fires it, needs a clear line of 0.5, the original's `LOS_FUDGE`, but a contact weapon's and one's that strikes no ground, and every action of an `IMMOBILE` object's, as `isAttackViewBlockedByObstacle` and the attack states skip them; its id holds the need (09-zero-hour.md, A weapon action's id holds all that decides it). Refused: the need on weapons that strike no ground, whose longer ids dropped the Overlord's anti-air gattling past a name's 64 bytes, for a line the original never tests.
- **The grid looks by cells.** The imported mode's grid looks by its 40 m cells, a reveal's as a sight's, their edges through the world's origin by its `corner`, as `W3DTerrainLogic` starts the partition's extent at 0; refused: the cells from the bounds' min, which sit off the original's by the map's border.
- **`ShroudRevealToAllRange` shows its object.** A type of a range above 0 is shown within it while not hiding and not under construction.
- **A ping is a scan.** An `OCLSpecialPower` of `CREATE_AT_LOCATION` whose list creates one object of a `DynamicShroudClearingRangeUpdate` and a clearing range converts to a cast of an area of that object's type, which sees and detects by its own sight, the Radar Van's 150 and the Spy Satellite's 300; its button's `NEED_UPGRADE` is a tag as a switch's (09-zero-hour.md, A button needs its upgrade by a tag), and its cooldown is its player's under `SharedSyncedTimer`, else its caster's. The area lasts as long as an area of the whole range reveals the cells the original's growing and shrinking range does, summed over the disc, cut at the object's deletion: 8.3 s for the Radar Van's ping, 10.9 s for the satellite's. Refused: the time to the end of the shrink, which reveals the disc's edge 2.5 to 3 s longer than the original; the time to its start, which hides the center as long too early.

## Losses

- **The structures' line.** A structure between an attacker and its target does not hold the attack, where the original's pathfinder cells do.
- **A flier's line.** A line to or from a unit in the air is tested as any other, where the original tests none for a victim above the ground or an attacker that does not move on it.
- **A detected superweapon.** A shown type that hides is not shown while it hides, though a detector sees it, where the original shows a stealthed object once detected.
- **A growing scan.** A scan's area sees its whole range for its time, where the original's grows to it over `GrowTime` and shrinks from it over `ShrinkTime`: a cell near its edge is seen longer, one near its center shorter.

## Checks

Each check states exact values, hand-computed in its test.

- **Clear line.** Over a ridge of a height grid, the walk of a line fails at the ridge's cell and not over a line that clears it by the slack; a target behind the ridge is far, one beside it within, and the chase walks on to it.
- **Cells.** A seer in a cell sees the rows of Bresenham's disc of radius 2 round it, wherever in the cell it stands, and a range of 41 m on 40 m cells is 2 cells.
- **Shown.** A type shown within 10 m is seen, with the cells round it, by every other group, and not while it lacks a required tag.
- **Area sight.** An area of a type that sees shows its cells to its caster's team for its time and no longer, and detects nothing of a type that does not detect.
- **Import.** A Ranger's rifle and a Crusader's gun need a clear line, a Terrorist's and a Patriot's do not; a superweapon is shown within 60 unless constructing or hiding; the Radar Van's scan is an area of sight of 8333 ms, cast on the van's own timer while the van holds its upgrade's tag, and a ping that shrinks to above 0 drops.
- **Zero Hour's check.** A play on Tournament Desert: a Crusader ordered at a target behind the ridge walks until its line is clear before its first shot.
