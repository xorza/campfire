# Zero Hour's world drawn

What Zero Hour draws of its world past its terrain and its objects, read on 17 December 2026 from [GeneralsX](https://github.com/fbraz3/GeneralsX) (`PolygonTrigger.cpp`, `TerrainLogic.cpp`, `AIPathfind.cpp`, `W3DWater.cpp`, `BaseHeightMap.cpp`, `W3DPostProcess.cpp`) and the install's `INIZH.big` (`Data\INI\Water.ini`, `Data\INI\Weather.ini`, `Data\INI\Locomotor.ini`, `Data\INI\Object\*.ini`) and `MapsZH.big`.

## Water

- **A water area is a polygon trigger.** The map's `PolygonTriggers` chunk lists polygons, each of a name, a layer from version 4, an id, from version 2 whether it is water, from version 3 whether it is a river and the index of its river's start, then its points, three 32-bit integers each; a polygon of fewer than 2 points is dropped. Every retail map is of version 4.
- **Its height is its first point's.** `TerrainLogic::getWaterHandle` takes, of the water polygons that hold a point, the one whose first point's `z` is highest, and `isUnderwater` tells the point under water when the ground there is below that height; a river's whole polygon has its first point's height there too.
- **Water walls the ground.** `Pathfinder::classifyMapCell` makes a cell water when any of its four corners is under water, cliff or clear else, and an obstacle over all; a locomotor moves on water only of `Surfaces` with `WATER`. Retail's locomotors with water are `BasicAmphibiousLocomotor` and `SpyDroneLocomtor` of ground and water, `BasicBoatLocomotor` of water alone and `AvalancheLocomotor`.
- **Standing water is drawn in quads from its first point.** `renderWater` draws each water polygon not a river as quads of its first point and each next pair of points, each split into at most 50 by 50 rectangles of 8 cells, flat at the points' heights; its texture is `WaterTransparency`'s `StandingWaterTexture`, one repeat each 150 units of the world, its coordinates wobbled by a sine of the time, and its color `StandingWaterColor`, or, of white, the terrain's ambient plus each terrain light's diffuse times its downward share, times the time of day's `WaterSet` `DiffuseColor`, its alpha the set's.
- **A river is a strip.** `drawRiverWater` draws half its points' count of rows, row `i` of the point `i` past the start's next, its `u` 0.5 (`HEIGHT_TO_USE`), and the point `i` before the start, its `u` 0, round the polygon; its `v` is `i` times the river's length, half its sides' but the closing one's less its first row's width, over that width and the rows' rectangles, plus a wobble of a twenty-second of a sine; it draws none for a start at or past its last point. Its texture is the standing water's, with `TWAlphaEdge.tga` as a second stage, its vertices of the water's color and of the set's alpha.
- **The water moves with the logic's time.** `WaterRenderObjClass::update` adds 0.002 a frame to the river's origin, which `v` runs back by, at 30 frames a second 0.06 a second; standing water's texture wobbles by `0.02 · cos(11 o)` of it and its point.
- **Standing water is a fan.** `renderWater` draws an area of more than two points as quads of its first point and each next two, which together are the fan of its first point; `m_featherWater`, which layers it, is 0 unless a debug key sets it.
- **The game crosses red and blue.** `WaterRenderObjClass` packs `DiffuseColor` as alpha, red, green, blue from the high byte, and the shading reads its low byte as red.
- **The shore fades by depth.** `updateShorelineTile` gives each terrain vertex under water within the fade a share of its depth over `TransparentWaterDepth` times `TransparentWaterMinOpacity`, which a texture clamps at the least opacity, and the frame is cleared to the least opacity elsewhere; the water blends by that destination alpha, so its opacity is the least of its depth over `TransparentWaterDepth` times the least opacity, and the least opacity.
- **Retail's settings.** `Water.ini`: `StandingWaterTexture = TWWater01.tga`, `StandingWaterColor` white, `TransparentWaterDepth = 3.0`, `TransparentWaterMinOpacity = 1.0`, `RadarWaterColor = R:140 G:140 B:255`, `DiffuseColor` of 175, 185, 225 and 100 grey by time of day, alpha 255. The maps' `map.ini` override it on 21 maps, as Barren Badlands' least opacity 0.6, depth 2 and color 85, 85, 100.
- **Retail's water areas.** Of 116 maps, most hold one four-point water area at height 7, under their ground; 24 hold rivers, Homeland Alliance 12, and the general challenges up to 11 areas of heights to 114.

## Objects of the world

- **Retail's modules.** `WaveGuideUpdate` on 2 objects, `WaveGuide` and `WaveGuideGLA01`; `FloatUpdate` on 5 civilian boats; `SwayClientUpdate` on `GenericTree`, `TreeFir01B` and two cherry blossoms, whose reskins inherit it; `RadiusDecalUpdate` on the 7 Scud Storms.

## Weather

- **Snow is the map's.** `Weather.ini` turns snow off; 11 maps' `map.ini` turn it on, as Bitter Winter's of `ExSnowFlake1.tga`, a box of 100, a velocity of 3 and points of 0.16.
