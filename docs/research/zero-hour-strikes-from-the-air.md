# Zero Hour's strikes from the air

What the released source of Zero Hour (GeneralsX, `GeneralsMD/Code/GameEngine`) and its INI data (`INIZH.big`) say about the powers whose aircraft fly in from the map's edge, and what OpenRA does for the same powers. Read on 2026-12-13.

## What the import drops

- **25 buttons of a delivery.** The check's import drops 25 power buttons as `PowerDropCause::NotAtLocation`, among them `Command_DaisyCutter`, `Command_A10ThunderboltMissileStrike`, `Command_Paradrop`, `Command_CrateDrop`, `Command_ArtilleryBarrage`, `Early_Command_ChinaCarpetBomb`, `Command_AnthraxBomb`, `Command_NapalmStrike`, `Command_LeafletDrop`, `Command_ClusterMines`, `Command_EMPPulse`, the generals' variants of these, and the superweapons `Command_NeutronMissile`, `Command_ScudStorm`, `SupW_Command_CruiseMissile`.
- **Where the factions' `OCLSpecialPower`s create.** Of the modules of a power, 50 create at `CREATE_AT_EDGE_NEAR_SOURCE`, 5 at `CREATE_AT_EDGE_FARTHEST_FROM_TARGET`, 4 at `CREATE_ABOVE_LOCATION` and 73 at `USE_OWNER_OBJECT`, the last on the transports themselves for the scripts alone (`ScriptedSpecialPowerOnly = Yes`).

## The power

- **The start.** `OCLSpecialPower::doSpecialPowerAtLocation` makes its list at `findClosestEdgePoint` of its building's position for `CREATE_AT_EDGE_NEAR_SOURCE`, with the aimed point as the list's second point.
- **The closest edge point.** `TerrainLogic::findClosestEdgePoint` takes the one of the 4 sides of `getExtent` nearest the point by its one coordinate, the top first on a tie, sets that coordinate to the side's and keeps the other, at the ground's height there.
- **The farthest edge point.** `TerrainLogic::findFarthestEdgePoint`, which `CREATE_AT_EDGE_FARTHEST_FROM_TARGET` takes of the aimed point, sets each coordinate apart to the extent's high side for a point below its half and the low side else, a corner, at the ground's height there; `OCLSpecialPower` raises it by `CREATE_ABOVE_LOCATION_HEIGHT`, which `StartAtPreferredHeight` replaces.
- **Two extents.** `W3DTerrainLogic::getExtent` is the active boundary, from 0 to the boundary's cells × 10; `getExtentIncludingBorder` reaches the border's width past it on every side, the whole height map.

## The delivery nugget

- **Its transports.** `DeliverPayloadNugget::create` makes `FormationSize` transports of `Transport` on its player's default team, each at the start plus its formation offset, facing its point, and `1.5 × DeliveryDistance` back along that facing when `DeliveryDistance` is above 0; at `StartAtPreferredHeight`, at the ground's height under that start plus its locomotor's `PreferredHeight`; at `StartAtMaxSpeed`, given its locomotor's `Speed` along its facing.
- **The formation.** With `d` the unit vector from the aimed point to the start, transport `i` takes the offset `(rot(d, ±90°) + d) × ⌊(i + 1) / 2⌋ × FormationSpacing`, odd `i` turned counterclockwise and even clockwise, so the formation is a V behind its lead; its point to fly to takes the same offset.
- **Its target.** A transport's target is the aimed point plus its offset times `1 − WeaponConvergenceFactor`, and, for every transport but the first, a draw of up to `WeaponErrorRadius` at a drawn angle when that radius passes 1.
- **A delay.** `DelayDeliveryMax` disables a transport for a draw of up to that many frames.
- **Its payload.** Each `Payload = <object> <count>` is made inside the transport, each inside a new `PutInContainer` object when it names one.

## The flight

- **The states.** `DeliverPayloadStateMachine` runs `APPROACH`, `DELIVERING`, `CONSIDER_NEW_APPROACH`, `RECOVER_FROM_OFF_MAP`, `HEAD_OFF_MAP` and `CLEAN_UP`.
- **The approach.** The transport moves to its point and delivers once `isCloseEnoughToTarget`: within `DeliveryDistance` of its target on the ground plane, or within `DeliveryDistance + PreOpenDistance` while its distance falls from the last test.
- **The delivery.** It opens its doors for `DoorDelay`, then each `DropDelay` drops, while it stays close enough: its next contained item, which exits at its position plus `DropOffset` and a draw within `DropVariance` on each axis, its velocity inherited at `InheritTransportVelocity`, ordered to its point, or, with `ParachuteDirectly`, its parachute aimed at the target; and up to `VisibleItemsDroppedPerInterval` visible items, each a new object at its bone, which, when it is a missile, fires at the target by `VisiblePayloadWeaponTemplate`. It heads off the map once nothing is left; one that falls out of reach with payload left considers a new approach.
- **A new approach.** It counts its tries, and past `MaxAttempts` heads off the map; else it moves `2.2 ×` its turn radius, its speed over its turn rate, ahead along its facing, then approaches again.
- **The way off.** `HeadOffMapState` removes a transport of `SelfDestructObject` at once; else it moves `1.2 ×` the extent's diagonal ahead along its facing and is removed, by `CleanUpState`, once outside `getExtentIncludingBorder`; one turning so that its heading's dot with its heading at its delivery falls below 0.3 is killed.
- **The dive.** With `DiveStartDistance`, a transport dives from that distance of its target to `DiveEndDistance`, and, of a `StrafingWeaponSlot`, fires that weapon while it climbs at below 5 a second, at a point that moves from the target along its heading as the dive goes on.

## The fall

Read on 13 December 2026 in GeneralsX's `PhysicsUpdate.cpp`, `DeliverPayloadAIUpdate.cpp`, `HeightDieUpdate.cpp` and `Thing.cpp`, and in `INIZH.big`.

- **The order of forces.** Each frame `PhysicsBehavior::update` adds `Gravity` to its acceleration, then its friction, then adds the acceleration to its velocity, clamps each axis of the velocity below 0.001 to 0, adds the velocity to its position, and holds the position on the ground; its acceleration is zeroed each frame.
- **The air's friction.** Above `isSignificantlyAboveTerrain`, a height of more than 9 frames² of gravity, 0.64 at its default, the friction is `AerodynamicFriction` times the velocity, against it, on every axis; nearer the ground it is `LateralFriction` and, of an object with no motive force, `ForwardFriction`, along the ground alone. A friction reads per second and is divided by 30, so 1 a second is 1⁄30 a frame.
- **Gravity.** `GameData.ini` sets `Gravity = -64.0`, read per second squared and divided by 900, so a frame gains 64⁄900.
- **The bombs.** `CarpetBomb`, `ChinaCarpetBomb`, `DaisyCutterBomb` and `AnthraxBomb` hold `Mass = 75`, `AerodynamicFriction = 1` and `ForwardFriction = 33`; their `HeightDieUpdate`'s `TargetHeight` is 1, 1, 50 and 40, the daisy cutter's counting structures, and an object dies the frame its height is below it.
- **No inherited velocity.** A dropped item inherits its transport's velocity only with `InheritTransportVelocity`, which defaults to no; the lists set it for the artillery barrages and the A-10's strikes, whose visible payloads are fired, not for a bomb. A contained item's velocity is pushed in by `applyForce`, divided by its mass; a visible item's by `applyMotiveForce`, scaled by its mass first.

## The strikes

| List | Transport | Formation | Payload | DeliveryDistance | DropDelay |
| --- | --- | --- | --- | --- | --- |
| `SUPERWEAPON_DaisyCutter` | `AmericaJetB52` | 1 | `DaisyCutterBomb` | 140 | 0 |
| `SUPERWEAPON_CarpetBomb` | `AmericaJetB52` | 1 | 15 `CarpetBomb` | 400 | 300 |
| `SUPERWEAPON_ChinaCarpetBomb` | `ChinaJetCarpetBomber` | 1 | 10 `ChinaCarpetBomb` | 350 | 300 |
| `SUPERWEAPON_AnthraxBomb` | `GLAJetCargoPlane` | 1 | `AnthraxBomb` | 140 | 0 |
| `SUPERWEAPON_Paradrop1` | `AmericaJetCargoPlane` | 1 | 5 `AmericaInfantryRanger` in `AmericaParachute` | 0, early 300 | 150 |
| `SUPERWEAPON_CrateDrop` | `AmericaJetCargoPlane` | 1 | 10 `200DollarCrate` in `AmericaParachute` | 250 | 300 |
| `OCL_AmericaSupplyDropZoneCrateDrop` | `AmericaJetCargoPlane` | 1 | 6 `SupplyDropZoneCrate` in `AmericaCrateParachute` | 410 | 350 |
| `SUPERWEAPON_A10ThunderboltMissileStrike1` | `AmericaJetA10Thunderbolt` | 1 | 6 visible `A10ThunderboltMissile`, 2 a drop | 450 | 500 |
| `SUPERWEAPON_ArtilleryBarrage1` | `ChinaArtilleryCannon` | 12 | 1 visible `ChinaArtilleryBarrageShell` | 250 | 0 |

- **The bombs.** `CarpetBomb` and `DaisyCutterBomb` are objects of `PhysicsBehavior` of `AerodynamicFriction = 1` and `ForwardFriction = 33` a second, with no locomotor, dying by `HeightDieUpdate` at 1, or for the daisy cutter 50 counting structures, above the ground; the carpet bomb's `FireWeaponWhenDeadBehavior` fires `CarpetBombWeapon`, the daisy cutter's `CreateObjectDie` makes `OCL_DaisyCutterExplode`.
- **The gas.** `OCL_DaisyCutterExplode` makes one `DaisyCutterGas` of `Disposition = LIKE_EXISTING`, which `GenericObjectCreationNugget` places at the dying bomb's position and orientation, with no velocity, allowed to fall when the bomb was above the terrain, and four `CreateDebris` shards `SEND_IT_FLYING`. The gas holds 1 life, `PhysicsBehavior` of `Mass = 150` and `AerodynamicFriction = 7`, `HeightDieUpdate` at 40 counting structures, and a `SlowDeathBehavior` of `DestructionDelay = 1000` firing `DaisyCutterFlameWeapon` at `MIDPOINT` and `DaisyCutterDetonationWeapon`, 2000 `EXPLOSION` within 100, at `FINAL`, each of `ProjectileObject = NONE`. The MOAB's own `CreateObjectDie`s of `OCL_MOABExplode` and `OCL_MOABEffectSpheroid` are commented out; it fires `MOABDetonationWeapon` by `FireWeaponWhenDeadBehavior`.
- **The parachute.** `AmericaParachute` is a `ParachuteContain` of `ParachuteOpenDist = 25`, a free fall by `FreeFallLocomotor` until then and `ParachuteLocomotor` after, of `Speed = 60` and `PreferredHeight = -1`.
- **The artillery.** `ChinaArtilleryCannon` is an unattackable transport of `ChinaArtilleryBarrageCannonLocomotor`, at a `PreferredHeight` of 500 and a speed of 150, delayed up to `DelayDeliveryMax = 3000` ms, which fires one shell at its target, `WeaponErrorRadius = 100` off, and goes at once by `SelfDestructObject`.
- **The locomotors.** `B52Locomotor` flies at 125 at a height of 100, turning 25° a second; `A10ThunderboltLocomotor` at 120 at 150, 200° a second.
- **The drop zone.** `AmericaSupplyDropZone`'s `OCLUpdate` makes `OCL_AmericaSupplyDropZoneCrateDrop` every 120 s, `CreateAtEdge = Yes`, at the edge nearest itself with itself as the target.

## The visible payload

Read 14 December 2026 in GeneralsX's `DeliverPayloadAIUpdate.cpp`, `ObjectCreationList.cpp` and `TerrainLogic.cpp`, and in `INIZH.big`.

- **Each drop.** Past its contained items, a drop makes up to `VisibleItemsDroppedPerInterval` new objects of `VisiblePayloadTemplateName`, until `VisibleNumBones` are made, each at its transport's bone `VisibleDropBoneBaseName` and its number, or at the transport, facing as it does; with `InheritTransportVelocity` it gives each the transport's velocity, by `applyMotiveForce` of the velocity times the item's mass, and moves it one frame of that velocity back. A transport of no contained item delivers until its visible items are made.
- **A missile.** An item of a projectile update fires by `projectileFireAtObjectOrPosition` at the transport's target point, of no victim, with `VisiblePayloadWeaponTemplate` as the weapon it detonates; any other item is a bomb, pitched by `ExitPitchRate` and moved to the target.
- **The missiles.** `A10ThunderboltMissile` and `ChinaArtilleryBarrageShell` are `MissileAIUpdate` objects of 100 health, `FuelLifetime = 10000`, `InitialVelocity = 30`, `TryToFollowTarget`, both of `A10ThunderboltMissileLocomotor` (speed 240, acceleration 900, turn 200° a second, `THRUST`), which `DETONATED` kills with no weapon of its own; no weapon fires either as its projectile.
- **Their weapons.** `A10ThunderboltMissileWeapon` deals 200 `EXPLOSION` within 50, `ENEMIES NEUTRALS ALLIES NOT_SIMILAR`; `ArtilleryBarrageDamageWeapon` 105 within 50, `ENEMIES NEUTRALS ALLIES`; neither names a `ProjectileObject`.
- **The A-10's lists.** `SUPERWEAPON_A10ThunderboltMissileStrike1` to `3` fly 1, 2 and 3 `AmericaJetA10Thunderbolt` of `FormationSpacing = 35` and `WeaponConvergenceFactor = 0.5`, each 6 visible missiles 2 a drop every 500 ms within 450, of `InheritTransportVelocity`, a dive from 500 to 300 and a strafe of its `PRIMARY` weapon 450 long.
- **The barrage's lists.** `SUPERWEAPON_ArtilleryBarrage1` to `3` make 12, 24 and 36 `ChinaArtilleryCannon` of `FormationSpacing = 1`, `WeaponErrorRadius = 100` and `DelayDeliveryMax = 3000`, each one visible shell within 250, of `InheritTransportVelocity` and `SelfDestructObject`, created at `CREATE_AT_EDGE_FARTHEST_FROM_TARGET`; the cannon flies `ChinaArtilleryBarrageCannonLocomotor`, `WINGS` at 150 and 500 high.

## OpenRA

- **An airstrike.** `AirstrikePower` spawns its squad `Cordon` (5 cells 0) past the map's edge, on the side opposite a facing drawn among `QuantizedFacings` or taken from the order, flies each to the target, then to the mirror point past the far edge, then removes it; `AttackBomber` drops while the target is within its armament's range.
- **A squad.** `SquadSize` aircraft at `i × SquadOffset.Y` beside and `|i| × SquadOffset.X` behind the lead, for `i` from `−SquadSize/2` to `SquadSize/2`.
- **Paratroopers.** `ParaDrop` drops a passenger every `DropInterval` (5) ticks while within `DropRange` (4 cells) of its drop point, and `Parachutable` lands it, killing it on a cell it may not enter.

## The parachute

Read 13 December 2026 in GeneralsX's `ParachuteContain`, `DeliverPayloadAIUpdate` and `INIZH.big`.

- **The start.** `DeliverPayloadNugget` makes each item a new `PutInContainer` object and puts the item in it, then drops the container from the transport; with `ParachuteDirectly`, the parachute is aimed at the target point, else at a free spot within 100 of where it falls.
- **The fall.** The parachute starts at least twice `ParachuteOpenDist` above the ground and falls by `FreeFallLocomotor` (speed 0, lift 0: physics alone) until it has fallen `ParachuteOpenDist`, 25 for `AmericaParachute` and 12.5 for `AmericaCrateParachute`; it then opens and falls by `ParachuteLocomotor`, of `Speed = 60`, `SpeedLimitZ = 15` and `CloseEnoughDist = 50`.
- **The landing.** On touching the ground, `onCollide` with no other object, it lets out every rider (`removeAllContained`) and kills itself; it also kills itself once empty. The rider out is idle, or exits by its producer's rally point, and dies on a cliff, water, impassable or off-map cell.
- **Its death in the air.** A parachute that dies while significantly above the terrain lets its rider free-fall, dealt `FreeFallDamagePercent` (0.5) of its most health.
- **The object.** It is `UNATTACKABLE`, of 100000 health and `Mass = 5`, and takes `INFANTRY PARACHUTABLE` riders, the crate parachute `PARACHUTABLE` ones.
