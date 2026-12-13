# Zero Hour's upgrades left

What the released source of Zero Hour (GeneralsX, `GeneralsMD/Code/GameEngine`) and its INI data (`INIZH.big`) say about the upgrade modules the import does not convert yet, and what the Zero Hour check's import counted of them. Read on 2026-12-13.

## What the import drops

- **132 modules of an effect it does not hold.** Of the factions' objects, the check's import drops `ExperienceScalarUpgrade` 79 times, `UnpauseSpecialPowerUpgrade` 31, `LocomotorSetUpgrade` 12, `ReplaceObjectUpgrade` 5, `GrantScienceUpgrade` 4 and `CostModifierUpgrade` once, each as `UpgradeDropCause::Effect`.
- **7 modules of an upgrade no file defines.** `AmericaInfantryPilot`'s `LocomotorSetUpgrade` and the 6 Toxin Tractors' `WeaponSetUpgrade` name `Upgrade_Veterancy_HEROIC`, a trigger and a conflict, which no `Upgrade.ini` entry defines.
- **No `StatusBitsUpgrade`.** No object of the data holds one.

## Once given, an upgrade stays

- **A module runs once.** `UpgradeMux::wouldUpgrade` holds only while the module has not run, `m_upgradeExecuted`; `giveSelfUpgrade` runs its effect and marks it run. Nothing undoes an effect when its trigger goes.
- **A removal lets it run again.** `Object::removeUpgrade` clears the object's upgrade and calls `resetUpgrade` on each module it triggers, which only clears `m_upgradeExecuted`: "it is not removing anything in the sense of undoing the effects". `UpgradeDie` removes its upgrade from its producer this way (`UpgradeDie::onDie`), and a module's `RemovesUpgrades` removes its upgrades as it runs (`processUpgradeRemoval`), before its effect.
- **A conflict only stops a module that has not run.** `wouldUpgrade` tests `ConflictsWith` before it runs; a module that ran stays run whatever its object gains later.
- **The worker's set is a pair of toggles.** `GLAInfantryWorker`'s `CommandSetUpgrade` of `Upgrade_GLAWorkerFakeCommandSet` sets `GLAWorkerFakeBuildingsCommandSet` and removes `Upgrade_GLAWorkerRealCommandSet`; the one of `Upgrade_GLAWorkerRealCommandSet` sets `GLAWorkerCommandSet` and removes both. Both upgrades are of `Type = OBJECT`, no cost and no time. The fake set builds the five fake buildings and holds the real set's toggle at place 13.

## Locomotor sets

- **The upgraded set.** `LocomotorSetUpgrade` sets its AI's `setLocomotorUpgrade(true)`, which moves the object by its `SET_NORMAL_UPGRADED` locomotors in place of its `SET_NORMAL`.
- **The pairs of the data.** The GLA workers move by `FastHumanLocomotor` and, upgraded by `Upgrade_GLAWorkerShoes`, by `WorkerShoesLocomotor`; the Battlemasters by `BattleMasterLocomotor` and, by `Upgrade_ChinaNuclearTanks`, `NuclearBattleMasterLocomotor`; the Overlords and the Emperor by `OverlordLocomotor` and `NuclearOverlordLocomotor`.

| Locomotor | Speed | SpeedDamaged | Acceleration | AccelerationDamaged | Braking | TurnRate |
| --- | --- | --- | --- | --- | --- | --- |
| `FastHumanLocomotor` | 25 | 15 | 100 | 50 | 100 | 500 |
| `WorkerShoesLocomotor` | 30 | 20 | 150 | 75 | 150 | 500 |
| `BattleMasterLocomotor` | 25 | 25 | 1000 | 1000 | 1000 | 180 |
| `NuclearBattleMasterLocomotor` | 35 | 32 | 1000 | 1000 | 1000 | 180 |
| `OverlordLocomotor` | 20 | 20 | 15 | 15 | 50 | 60 |
| `NuclearOverlordLocomotor` | 30 | 30 | 30 | 30 | 50 | 60 |

Each pair shares its appearance, its surfaces, its turn rates and its other numbers.

## Veterancy upgrades

- **A level gives an object upgrade.** `UpgradeCenter` makes one upgrade for each level, `Upgrade_Veterancy_<LEVEL>`, of `Type = OBJECT` (`UpgradeTemplate::friend_makeVeterancyUpgrade`), and `Object::onVeterancyLevelChanged` gives the object the upgrade of its new level alone (`Object.cpp`, `findVeterancyUpgrade(newLevel)`).

## The experience scalar

- **A scalar of the gain.** `ExperienceScalarUpgrade` adds its `AddXPScalar` to the object's experience scalar, 1 at first (`ExperienceTracker::setExperienceScalar`); `addExperiencePoints` multiplies each gain by it, but a gain of `canScaleForBonus = false`, a pilot's veterancy crate alone (`VeterancyCrateCollide`); `gainExpForLevel` scales the experience a level needs alike.
- **Advanced Training.** Each of the 87 modules of the data adds 1.0, "an additional 100%", all of `Upgrade_AmericaAdvancedTraining`.

## The science grant

- **A science for the player.** `GrantScienceUpgrade` grants its `GrantScience` to its object's controlling player (`Player::grantScience`). The data's 4 are the American command centers', `SCIENCE_MOAB` by `Upgrade_AmericaMOAB`.

## The unpause

- **A power starts recharging as its object is made.** `SpecialPowerModule::onObjectCreated` starts its recharge, so a power is ready its `ReloadTime` after its object is built, at once for `StartsReady`, which no object of the data sets, and a shared synced power only once its science is granted.
- **A paused power holds its countdown.** A power of `StartsPaused = Yes` pauses at once; `pauseCountdown(false)` moves its ready frame on by the time it was paused, so it is ready its whole `ReloadTime` after the unpause, and changes nothing of a power not paused. `StartsPaused` is a field of every module that derives `SpecialPowerModule`.
- **Every unpause of the data finds its power paused.** The 38 `UnpauseSpecialPowerUpgrade`s of all the objects, those of the cinematics and the challenge generals' among them, each name a power their object's module starts paused: 32 of a `SpecialAbility`, 6 of an `OCLSpecialPower` (measured 2026-12-13 on the install's `Object/*.ini`).
- **The upgrade unpauses one power.** `UnpauseSpecialPowerUpgrade` unpauses each power module of its `SpecialPowerTemplate`. The data's 31: the capture building of the Rangers, the Rebels and the Red Guards by `Upgrade_InfantryCaptureBuilding` (15 s), the Radar Van's scan by `Upgrade_GLARadarVanScan` (30 s), the Rebels' booby trap by `Upgrade_GLAInfantryRebelBoobyTrapAttack` (7.5 s), and the Helix's napalm (10 s) and nuke bombs by their upgrades.

## The cost change

- **A change of the player's price by kind.** `CostModifierUpgrade` adds its `Percentage` for its `EffectKindOf` to its object's controlling player; `onCapture` moves it to the new owner and `onDelete` takes it off (`CostModifierUpgrade.cpp`).
- **One change of a kind and percentage counts once.** `Player::addKindOfProductionCostChange` counts a second identical change by a reference, and `getProductionCostChangeBasedOnKindOf` multiplies `1 + percent` of each distinct change whose kinds the template has; `ThingTemplate::calcCostToBuild` multiplies the build cost by it and truncates to an integer.
- **The data's one.** `TechOilRefinery` grants itself `Upgrade_CostReduction` as it is made (`GrantUpgradeCreate`) and takes 10 % off its player's `VEHICLE`s.
- **The float's product.** `Percentage = -10%` reads as the `f32` −0.100000001490116, so the factor is the `f32` 0.89999998; 800 times it is 719.99998, which rounds to the `f32` 720 before the truncation, and 25 times it 22.4999994, which rounds to 22.5 and truncates to 22. The factor's nearest 24-bit fixed point, 15099494 / 2^24, gives 719.99998 for 800 too, short of 720 by less than 800 halves of its last bit (2026-12-13).

## Supply boosts

- **A delivery's boost.** `SupplyCenterDockUpdate::action` adds the gatherer's `getUpgradedSupplyBoost()` to each delivery, beside its boxes' value; the retail build adds it whole whatever the count of boxes, and TheSuperHackers' fix scales it by the boxes delivered over the most, unless `RETAIL_COMPATIBLE_CRC`.
- **Each gatherer names its upgrade.** `WorkerAIUpdate::getUpgradedSupplyBoost` gives its `UpgradedSupplyBoost`, 8, while its player has `Upgrade_GLAWorkerShoes`; `ChinookAIUpdate`'s gives 60 while it has `Upgrade_AmericaSupplyLines`, both names written in the code. An oil derrick's `AutoDepositUpdate` and a money crate take an `UpgradedBoost` of an upgrade their data names.

## The replacement

- **A new object in the old one's place.** `ReplaceObjectUpgrade` destroys its object and makes one of its `ReplaceObject` on the same team at the same matrix, added to the pathfinding map unchecked, runs its `onBuildComplete`, tells its player the structure is complete, and selects it and gives it the old one's squad when the old one was.
- **The data's 5.** The fake buildings, `FakeGLACommandCenter`, `FakeGLABarracks`, `FakeGLASupplyStash`, `FakeGLAArmsDealer` and `FakeGLABlackMarket`, each become their real building by an object upgrade of their own, `Upgrade_BecomeReal<Building>`, bought at their panel's second place.

## The rods

- **The rods extend for a time.** `PowerPlantUpgrade` gives its power bonus and calls `PowerPlantUpdate::extendRods`, which sets `POWER_PLANT_UPGRADING` and, `RodsExtendTime` later, 600 ms for `AmericaPowerPlant`, clears it and sets `POWER_PLANT_UPGRADED`. `AmericaPowerPlant`'s `POWER_PLANT_UPGRADING` states draw `ABPWRPLANT_A1`, its animation played once from its first frame.
