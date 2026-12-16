# Zero Hour's pathfinder

What the original's pathfinder takes a unit's room to be, which objects it routes round, how a building changes the ground under it, and how a skirmish's start places its objects. Read from GeneralsX's sources (`AIPathfind.cpp`, `TerrainLogic.cpp`, `GameLogic.cpp`, `DozerAIUpdate.cpp`, `ObjectCreationList.cpp`) on 2026-12-16.

## Cells

- **A cell is 10 units square.** `PATHFIND_CELL_SIZE` is 10, the map's `MAP_XY_FACTOR`; a cell holds one type, `CELL_CLEAR`, `CELL_WATER`, `CELL_CLIFF`, `CELL_RUBBLE`, `CELL_OBSTACLE`, `CELL_BRIDGE_IMPASSABLE` or `CELL_IMPASSABLE`, and a locomotor's surfaces say which it may enter (`validMovementPosition`).
- **A unit's room is a square of cells.** `getRadiusAndCenter` takes the diameter of the unit's bounding circle, raises one between 10 and 20 to 20, and takes `k = ⌊d / 10 + 0.3⌋`, at least 1; an odd `k` is centered on a cell, an even one on a cell's corner, and the half `⌊k / 2⌋` is capped at 2, which centers it, so the room is 1 to 5 cells wide.
- **Every cell of the room must be open.** `checkDestination` and `checkForMovement` test the cells from `x − r` to `x + r − 1`, and to `x + r` for a centered room, `r` the half; a cell off the map refuses the room.
- **An even room stands on a corner.** `findPath` moves the goal half a cell up each axis before it takes its cell when the room is not centered, and `adjustCoordToCell` puts a waypoint of such a room at the cell's low corner, `(x + 0.05) × 10`, where a centered room's waypoint is the cell's center.
- **A diagonal step needs a side open.** `examineNeighboringCells` takes a diagonal neighbour only when one of the two cells beside it along the axes was taken.

## Obstacles

- **Only standing structures are obstacles.** `classifyObjectFootprint` passes over mines, projectiles and bridge towers, then over every object that is not a `STRUCTURE`, is mobile, has small geometry or stands more than a cell above the ground.
- **A footprint is sampled by half cells.** `internal_classifyObjectFootprint` walks a box from its corner in steps of 5 along each side, `⌈2h / 5⌉` steps for a half side `h`, and marks the cell `⌊(p + 0.5) / 10⌋` of each sample `CELL_OBSTACLE`; a cylinder marks each cell whose center lies within its radius.
- **A fence is a line.** An object of a `FenceWidth` above 0 that is not a `DEFENSIVE_WALL` marks, by `classifyFence`, the cells of a line `FenceWidth` long, from `FenceXOffset` behind its position along its facing `(cos, sin)`, sampled every 5 a tenth of a cell, 1, to one side, whatever its kind, its geometry or its size; `classifyObjectFootprint` takes it before its tests of a structure.
- **A fence's model starts at its position.** Of the 45 objects of the 1.04 install's INI with a `FenceWidth` above 0, 33 are no `DEFENSIVE_WALL`: 32 give a `FenceXOffset` of 0, their geometry's box, centered on the position, about their width long, and `Hedge1` 8.5, half its 17, which centers its line on its position; the chain link fence's model, `PMWallChn1`, runs from −0.31 to 28.04 along its `x` and its `FenceWidth` is 27.35, so its line lies along its model and its geometry half off it. Measured on the import's glTF on 2026-12-16.
- **A crusher passes a fence.** `examineNeighboringCells` lets a unit of a `CrusherLevel` above 0 into a cell whose obstacle is a fence, and `clearCellForDiameter` counts such a cell clear for it; `ToppleUpdate::onCollide` fells its object under a crusher of a level above 1.
- **A build clears a fence.** The 1.04 install's chain link, picket, stone, brick, wood and concrete fences are `CLEARED_BY_BUILD`.

## Flattening

- **A building flattens its footprint.** `DozerAIUpdate::construct`, a worker's construct and a structure an object creation list makes call `TerrainLogic::flattenTerrain` before the object goes into the pathfinder: of a box, it averages the heights of the height map's points inside it, takes the lower of the average, rounded to the map's height step, and the height at its center, and sets each point inside and its 8 neighbours to it; of a cylinder, the points within its radius, to their average alone. A point is inside a box when `Point_In_Triangle_2D` holds it in either triangle of the box's corners, which counts its edges; a cylinder's when it lies closer than its radius. The set only lowers: `W3DTerrainVisual::setRawMapHeight` writes the logic height map's point only when its height is above the new one. A small geometry flattens nothing. A map's own objects are not flattened as the match starts.

## The start

- **The command center faces its template's angle.** `placeNetworkBuildingsForPlayer` makes the starting building at `Player_<n>_Start`, turned to its template's `PlacementViewAngle`.
- **The starting units ring the rally.** Each starting unit stands at a point `findPositionAround` finds between 0.7 and 1.3 of the building's bounding sphere's radius from `Player_<n>_Rally`, or from half that radius below the building's center on the map's `y` when the map has no rally.
