# Zero Hour's bridges

What the original does with a bridge: where its maps hold one, how it lays its deck and draws it, how a unit crosses it, passes under it and falls with it, and who repairs it. Read from GeneralsX's sources and the install's `INIZH.big` and `MapsZH.big` on 2026-12-15.

## Two kinds

- **A drawn bridge is a pair of map objects.** An object flagged `FLAG_BRIDGE_POINT1` (`0x10`) starts it and the object after it, flagged `FLAG_BRIDGE_POINT2` (`0x20`), ends it; the start's template names a `Bridge` of `Roads.ini` (`W3DBridgeBuffer::loadBridges`). Its ends stand at the terrain's height plus `BRIDGE_FLOAT_AMT`, 0.25. The terrain logic makes it a `Bridge` and a `GenericBridge` object at its center, turned from its start to its end (`Bridge::Bridge(BridgeInfo&, Dict*, AsciiString)`).
- **A landmark bridge is an object of `IsBridge = Yes`.** `GameLogic::startNewGame` spawns the map's bridge-like objects in a pass of their own, raises each by the ground's height at its point, and hands each of `IsBridge` to `TerrainLogic::addLandmarkBridgeToLogic`. Its deck is its `BOX` geometry: `GeometryMajorRadius` half its length along its angle, `GeometryMinorRadius` half its width, flat at its height (`Bridge::Bridge(Object*)`). Five objects of `CivilianBuilding.ini` are landmark bridges: `EuropeanLandmarkBridge`, `TsingMaLandmarkBridge`, `MonumentTrainBridge`, `MonumentTrainBridgeHigh` and `AsianFloodBridge`.
- **Census.** The 150 maps hold 199 drawn bridges on 71 maps, as the import pairs a map's objects as `loadBridges` does (2026-12-16; a read of the archives on 2026-12-15 counted 158); 53 of them stand on 18 skirmish maps, from 1 on Bear Town Beatdown, Manic Aggression, MountainFox and Winter Wolf to 6 on TournamentB; Tournament Desert holds none. 13 landmark bridges stand on 12 maps; two on skirmish maps, a `MonumentTrainBridge` on Alpine Assault, of the map property `objectIndestructible`, and one on Killing Fields. No two drawn bridges of a map come within 60 units of each other's center line, but two pairs stand side by side close enough that their decks overlap (2026-12-16): two `Concrete` bridges of chi02 whose center lines lie 73 apart, each deck 73 wide, and two `WoodenSectional` of gc_chinaboss 88 apart, each 94 wide; the original lays each on a layer of its own.
- **At most 13 bridges a map.** `PathfindLayerEnum` holds the ground at 1, the bridges at 2 to 14 and the wall at 15; each bridge takes a layer of its own (`TerrainLogic::addBridgeToLogic`).

## The deck

- **A drawn bridge's width is its model's.** `W3DBridge::load` reads the template's `BridgeModelName`, finds its sub-objects `<model>.BRIDGE_LEFT`, `.BRIDGE_SPAN` and `.BRIDGE_RIGHT`, and takes the left mesh's vertices through its transform: their least and greatest `Y` are the deck's sides, times `BridgeScale` (`W3DBridge::getBridgeInfo`). The sides need not lie evenly about the line between the ends.
- **Its height is a plane.** `Bridge::getBridgeHeight` takes the plane through the corners `fromLeft`, `fromRight` and `toLeft`; a drawn bridge's two corners of an end share its height, so the plane rises along its length alone.
- **A point is on the deck** when it lies in one of the two triangles of its corners (`Bridge::isPointOnBridge`).
- **Its look is stretched.** The left section starts at the bridge's start; as many spans as fill the length, `floor((length − (model length − span length) + span length / 2) / span length)`, follow, then the right section; the whole is scaled along its length to reach the end, and across and up by `BridgeScale`. A model with no span or right section, or whose sections overlap by more than 5 % of its length, is drawn whole, stretched (`W3DBridge::getIndicesNVertices`, `getModelVerticesFixed`). Its up axis leans by the ends' rise toward the world's `X` alone, whatever the bridge's heading. The template's `Texture` covers every section, and the terrain's lights light each vertex (`W3DBridge::getModelVertices`).
- **A bridge state draws another model.** `BridgeModelNameDamaged`, `BridgeModelNameReallyDamaged` and `BridgeModelNameBroken`, each with its texture, draw the states of `curDamageState`.

## Crossing

- **A bridge is a pathfinding layer.** A cell of the layer is clear when its four corners lie on the deck; a cell on a side is `CELL_BRIDGE_IMPASSABLE`; a cell an end's line crosses, the line shortened by a cell at each side, is clear; and a cell the same line crosses moved half a cell past the end is an entry point: clear, and connected both ways to the ground cell under it (`PathfindLayer::classifyLayerMapCell`, `Bridge::isCellOnEnd`, `isCellOnSide`, `isCellEntryPoint`).
- **The search crosses at the entry points.** A cell's `getConnectLayer` joins its layer to the ground at the same column and row, so the A\* of `Pathfinder::internalFindPath` expands across them, and each path node keeps its layer.
- **A walker takes its path's layer.** Each frame `AIUpdateInterface::doLocomotor` finds the path's point ahead and its layer, and `Pathfinder::updateLayer` moves the object to it if the object interacts with that bridge: on the deck or within its radius plus half a cell of an end, and within `LAYER_Z_CLOSE_ENOUGH_F`, 10 units, of its height (`TerrainLogic::objectInteractsWithBridgeLayer`).
- **A destination is on the highest layer.** A move's goal, a parachute's landing, a creation list's object and a missile's target take the highest living bridge over their point (`TerrainLogic::getHighestLayerForDestination`).

## Under a bridge

- **A low deck blocks the ground.** Each cell of a bridge's layer that is not impassable and not an entry point, under which the ground rises within 10 units of the deck, marks the ground cell under it `CELL_BRIDGE_IMPASSABLE`, an obstacle cell excepted (`classifyLayerMapCell`). Where the deck stands higher, ground units pass under it.
- **A landmark bridge's footprint is an obstacle.** `Pathfinder::newMap` classifies every object's footprint, a landmark bridge's box among them, so nothing passes under one; a bridge tower's footprint is skipped (`Pathfinder::classifyObjectFootprint`).

## Shots at a bridge

Read from GeneralsX's sources on 2026-12-18.

- **A click picks the bridge.** `W3DView::screenToTerrain` takes the higher of the terrain's point and the bridge's under the cursor (`TerrainLogic::pickBridge`), so a force-fire at a bridge, drawn or landmark, names a point at its deck's height.
- **A scattered shot falls on its target's layer.** `WeaponTemplate::fireWeaponTemplate` takes the height of a scattered shot's point from its victim's layer, the ground's for a shot at a point (`getLayerHeight`).
- **A shell that falls through a bridge detonates on it.** `DumbProjectileBehavior::update` and, for an armed missile, `MissileAIUpdate::update` set the projectile's layer to the highest bridge under it each frame (`getHighestLayerForDestination`); as that turns from a bridge to the ground while the projectile is over the bridge's area, it detonates 2 units above the deck.
- **A bomb ends over the bridge.** `HeightDieUpdate` measures a dropped object's height from the highest bridge under it.

## A bridge's life

- **A drawn bridge never dies.** `GenericBridge` has an `ImmortalBody` of 1 health, whose `internalChangeHealth` never lowers health below 1, and the code that would give it towers is compiled out, "since they aren't destructable" (`#define no_BRIDGE_TOWERS`).
- **A landmark bridge dies by its body.** `EuropeanLandmarkBridge` and `TsingMaLandmarkBridge` have a `StructureBody` of 2,000; `MonumentTrainBridge` an `ActiveBody` of 2,000 and `UNATTACKABLE`, which only refuses a target (`WeaponSet::getAbleToAttackSpecificObject`), so splash still reaches it.
- **Its fall kills what stands on it.** As the bridge's damage state turns to rubble, `Bridge::updateDamageState` closes its layer (`Pathfinder::changeBridgeState`) and deals `HUGE_DAMAGE_AMOUNT` of `DAMAGE_FALLING`, death `DEATH_SPLATTED`, to each object of its layer that interacts with it. `BridgeBehavior::handleObjectsOnBridgeOnDie` moves each object on the deck that is not airborne to the ground and lets it fall, or kills one of no physics.
- **Its death plays its lists.** `BridgeDieFX` and `BridgeDieOCL` play at their delays after the death, at a bone or a point of the deck; only `TsingMaLandmarkBridge`, of the campaign, holds them. A template's `TransitionToFX`, `TransitionToOCL` and sounds play at a change of state; only `Concrete` and `ConcreteWide`, drawn bridges, hold them.

## Towers

- **A landmark bridge stands on four towers.** `Bridge::Bridge(Object*)` creates the template's `TowerObjectNameFromLeft`, `FromRight`, `ToLeft` and `ToRight` at the deck's corners, each pushed out across the deck by the tower's `GeometryMajorRadius`, turned to the bridge's angle and the two of the start by half a turn more (`W3DBridgeBuffer::updateTowerPos`). They are reskins of `GenericBridgeTower`: `UNATTACKABLE`, an `ImmortalBody` of 1 health, a `BridgeTowerBehavior`, and models of abutments.
- **A tower shares damage, in code that never runs.** `BridgeTowerBehavior::onDamage` would hurt the bridge and the other towers by the share of its life a hit took, and `BridgeBehavior::onDamage` the towers by the bridge's; a bridge's death kills its towers (`BridgeBehavior::onDie`). `ActiveBody::attemptDamage` calls a damage module only when health fell, which an `ImmortalBody` at its whole health never does, and a kill leaves it standing, so no tower passes damage on or dies.

## Repair

- **No player repairs a bridge.** `ActionManager::canRepairObject` refuses a target of `KINDOF_BRIDGE` or `KINDOF_BRIDGE_TOWER` ("repairing bridges cut 12/12/02"), and `WeaponSet` no longer lets a player attack a tower for the same reason.
- **No order repairs one either.** `AISkirmishPlayer::checkBridges` finds a broken bridge on a path no route crosses (`Pathfinder::findBrokenBridge`) and queues it in `AIPlayer::repairStructure`, as the scripts' repair action does, and `AIPlayer::updateBridgeRepair` orders a dozer, or queues one when it holds none, to `aiRepair` the bridge once a second while it is not whole; but `DozerAIUpdate::privateRepair` and `WorkerAIUpdate::privateRepair` ask `canRepairObject` of every command's source, the AI's and the scripts' too, which refuses a bridge, a tower and every dead object, so the dozer takes no task and the bridge stays broken. The repair state that would raise the scaffolds (`DozerAIUpdate::createBridgeScaffolding`, `BridgeScaffoldBehavior`) and heal only once they stand runs for no bridge, and would end at once on a tower, whose `ImmortalBody` is always whole (2026-12-18).

## Water

- **Water stops the ground.** A pathfinding cell any of whose corners lies under a water area is `CELL_WATER` (`Pathfinder::classifyMapCell`, `TerrainLogic::isUnderwater`), which only a locomotor of the `WATER` surface crosses; in the install only the Spy Drone, the amphibious transport and two boats have one.
