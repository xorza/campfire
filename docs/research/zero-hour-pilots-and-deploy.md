# Zero Hour's pilots, prone and deploy

What the released source of Zero Hour (GeneralsX, `GeneralsMD/Code/GameEngine`) and its INI data (`INIZH.big`) say about ejected pilots, prone infantry, units that deploy to fire and the Strategy Center's battle plans. Read on 2026-12-13.

## Pilots

- **`EjectPilotDie`.** 51 objects hold one, America's vehicles and jets and their generals' copies. At `onDie`, a death its `DieMuxData` admits creates its `AirCreationList` when the object is significantly above the terrain, else its `GroundCreationList` (`EjectPilotDie::onDie`). The Crusader's: `OCL_EjectPilotOnGround`, `OCL_EjectPilotViaParachute`, `ExemptStatus = HIJACKED`, `VeterancyLevels = ALL -REGULAR`, so a regular vehicle and a hijacked one eject none.
- **The creation lists.** Each creates one `AmericaInfantryPilot` of `InheritsVeterancy = Yes`, `RANDOM_FORCE`, `InvulnerableTime = 2000` and `RequiresLivePlayer`; the air list puts it in an `AmericaParachute`.
- **`InheritsVeterancy`.** A created object that can gain experience takes its source's level, set outright, not raised to it (`GenericObjectCreationNugget`, `setVeterancyLevel`).
- **The pilot.** `VeterancyGainCreate StartingLevel = VETERAN`; a command set of Stop alone; `VeterancyCrateCollide` of `RequiredKindOf = VEHICLE`, `ForbiddenKindOf = DOZER`, `EffectRange = 0`, `AddsOwnerVeterancy = Yes`, `IsPilot = Yes`; and `PilotFindVehicleUpdate`.
- **The pilot's entry.** `ActionManager::canEnterObject` lets a unit enter an object one of its collide modules would like to collide with, before any container's test, so a right click of a pilot on a vehicle orders it in. Its crate is valid for a living vehicle on the ground of a trainable tracker that can gain a level, of the pilot's own controlling player and on no airborne locomotor (`VeterancyCrateCollide::isValidToExecute`); it executes only on the object its AI's goal names, and gives it the pilot's own level count, regular 0 to heroic 3, of levels, up to the last (`getLevelsToGain`, `ExperienceTracker::canGainExpForLevel`), and the pilot goes.
- **An unmanned vehicle first.** Any infantry not `REJECT_UNMANNED` may enter a vehicle `DISABLED_UNMANNED` (`canEnterObject`), a test before the collide modules', so a pilot crews an unmanned vehicle as any soldier does.
- **`PilotFindVehicleUpdate`.** An AI's idle pilot scans for a vehicle to enter, or walks to its base once; a human player's pilot does nothing (`update` returns at once for `PLAYER_HUMAN`).

## Prone

- **`ProneUpdate`.** Six objects name one, the Stinger Soldier and its copies, and each line is commented out, so no unit of the game goes prone.

## Deploy

- **`DeployStyleAIUpdate`.** Ten objects hold one: the Nuke Cannon (`ChinaVehicleNukeLauncher` and its generals' copies) and America's Sentry Drone and its copies. The Inferno Cannon and the Scud Launcher hold none.
- **The Nuke Cannon's.** `UnpackTime = 3333`, `PackTime` 3333, `TurretsFunctionOnlyWhenDeployed = Yes`, `TurretsMustCenterBeforePacking = Yes`, `ManualDeployAnimations = Yes`, `AutoAcquireEnemiesWhenIdle` absent; its turret `InitiallyDisabled = Yes`, of `ControlledWeaponSlots = PRIMARY SECONDARY`, turning 80 degrees a second.
- **The Sentry Drone's.** `UnpackTime` and `PackTime` 1000, `TurretsFunctionOnlyWhenDeployed` and `TurretsMustCenterBeforePacking`, `AutoAcquireEnemiesWhenIdle = Yes`.
- **Its states.** `READY_TO_MOVE`, `DEPLOY`, `READY_TO_ATTACK`, `ALIGNING_TURRETS` and `UNDEPLOY` (`DeployStyleAIUpdate::update`). A unit not trying to move, a path waited on or held, whose attack's victim or point lies within its weapon's range, or which idles on guard, deploys; one trying to move packs, after it centers its turrets when it must. A deploy under way reverses, its time left mirrored (`setMyState`), and `DEPLOY` ends in `READY_TO_ATTACK`, which sets the status `DEPLOYED`, the turret enabled; `UNDEPLOY` clears both and ends in `READY_TO_MOVE`.

## Battle plans

- **`BattlePlanUpdate`.** The Strategy Center and its three generals' copies hold one. Its `SpecialAbilityChangeBattlePlans` buttons, `CHECK_LIKE`, choose Bombardment (`OPTION_ONE`), Hold the Line (`OPTION_TWO`) and Search and Destroy (`OPTION_THREE`), of a power of `ReloadTime = 0` and no science.
- **Its states.** A first plan unpacks for its `...PlanAnimationTime`, 7000 each, then is active; a plan chosen while one is active packs the old for its time, 7000, idles `TransitionIdleTime`, 0, and unpacks the new (`BattlePlanUpdate::update`, `setStatus`). The plan's bonuses hold from its activation (`setBattlePlan` in `ACTIVE`) until its pack starts (`setBattlePlan(PLANSTATUS_NONE)` in `PACKING`).
- **A change paralyzes.** The pack's `setBattlePlan(PLANSTATUS_NONE)` disables each of its player's members `DISABLED_PARALYZED` for `BattlePlanChangeParalyzeTime`, 5000 (`paralyzeTroop`); a first plan paralyzes none.
- **The members.** An object of any of `ValidMemberKindOf = INFANTRY CAN_ATTACK VEHICLE` and none of `InvalidMemberKindOf = DOZER STRUCTURE AIRCRAFT DRONE`, of the center's controlling player; a projectile is judged by its producer and takes the weapon bonuses alone (`localApplyBattlePlanBonusesToObject`).
- **One count a plan.** The player counts each plan's active centers, and adds its bonuses to its objects at the first and takes them at the last (`Player::changeBattlePlan`), so two centers of one plan give it once; a center's death or capture takes its plan from its old player and gives it to the new (`onDelete`, `onCapture`).
- **Bombardment.** The members' weapon bonus `BATTLEPLAN_BOMBARDMENT`, `DAMAGE 120%` in `GameData.ini`; the center's turret, `StrategyCenterGun`, fires only while it is active.
- **Hold the Line.** The members' armor `HoldTheLinePlanArmorDamageScalar = 0.9`, a scalar of the damage they take, and their weapon bonus `BATTLEPLAN_HOLDTHELINE`, `RATE_OF_FIRE 100%`, which its line notes does nothing; the center's most life times `StrategyCenterHoldTheLineMaxHealthScalar = 2.0`, `PRESERVE_RATIO`.
- **Search and Destroy.** The members' vision and shroud range times `SearchAndDestroyPlanSightRangeScalar = 1.2` and their weapon bonus `BATTLEPLAN_SEARCHANDDESTROY`, `RANGE 120%`; the center's vision and shroud range times 2.0 and its `StealthDetectorUpdate` enabled.
- **The damage scalar.** Hold the Line's armor scalar multiplies its object's body's damage scalar (`applyDamageScalar`), which `ActiveBody::attemptDamage` applies to the damage past the armor, but to `DAMAGE_UNRESISTABLE` and to a subdual damage, which it counts apart; a plan's sight scalar multiplies the object's vision and shroud clearing ranges, and its end divides them back.
