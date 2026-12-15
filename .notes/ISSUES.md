# Issues

The issue log: every open problem of the project, under the step it waits for. The rules are in [AGENTS.md](../AGENTS.md#issue-log).

## Decide

- **Rules package.** A base start leaves 10 m, one pathfind cell, between the bodies it places, where a walker stands only in a cell whose center lies its radius from every blocked cell's square, so no walker of a radius past 5 m passes between two buildings: America's start dozer on Tournament Desert, of radius 18, ordered to the map's middle, stops at (1005, −495) by its command center, its trained dozers take no goal, and China's Nuke Cannon leaving its war factory takes a step and stops. The question is which of two rules lets them out: a base start whose gap is the width the widest walker of its faction's start and base units needs, as Age of Empires II's Empire Wars keeps lanes in its fixed layouts, with bases that spread wider; or a clearance by whole cells for every game, as Zero Hour's `Pathfinder::getRadiusAndCenter` gives a unit of diameter 36 three cells and none more than five, letting a body overlap a blocked cell's edge.

## Research

- **Client.** The client's bench target panics as it builds its cases, whatever case criterion's filter selects: `look_states::bench::pick_play`'s play fails with `FrameClocks`' resource `shown` missing, so `cargo benches` stops at the client's target and runs no target after it.
- **Combat.** An object of a `HighlanderBody` or an `ImmortalBody` imports with no life, so Zero Hour's trees take no damage and flame never sets them aflame, and their `FireSpreadUpdate` and `FireWeaponCollide` do not import.
- **Host.** The checkpoint thread's queue of deltas made while one is on the thread has no bound: a disk slower than the boundaries come grows it, each delta a copy of the state changed since the last, with no limit and no handling at one.
- **Import.** A model state's `ParticleSysBone` systems, 21,064 lines of the install's, do not import, so a damaged building does not smoke and the Dragon Tank's fire wall's `FireWallSegment`, whose draw is a system at its origin alone, draws nothing.
- **Import.** An `OCLSpecialPower`'s `OCLAdjustPositionToPassable`, which moves its aim to passable ground, is not read, so a paradrop or a Rebel Ambush cast on water or a cliff lands its units there, where no unit of them may walk.
- **Navigation.** Two Crusaders ordered in one tick from America's base start on Tournament Desert to points 40 m or 100 m apart west of the map's middle: the second stops at a cell's center 32 m short of its goal, while ordered alone it stands at its goal.
- **Navigation.** Riders that leave a container to one end part as any crowd at one goal parts, up to about 20 m from it: the Red Guards a Troop Crawler lets out by its three exit paths on Tournament Desert stand over some 60 m by 70 m, so the first is in no horde, where Zero Hour's pathfinder gives each the free cell nearest the end and all eight stand in a horde.
- **Navigation.** A Red Guard ordered into a Helix that relocates to land as the Guards come, on Tournament Desert by China's command center, walks a route asked to the Helix in flight, arrives at (1035, −1995), 43.6 m from where it landed, and its entry drops, while a route asked from there to the landed Helix ends 8.6 m from it; it came with each rider given a place of its own by its crawler's exit ends.
- **Orders.** A type that builds or gathers takes no idle scan, as its loops stand its unit idle between their steps, so Zero Hour's dozers and workers clear no mine while idle and their `Command_DisarmMinesAtPosition` drops.

## Ready

