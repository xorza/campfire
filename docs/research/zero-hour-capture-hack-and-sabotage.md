# Zero Hour's capture, hack and sabotage

What the released source of Zero Hour (GeneralsX, `GeneralsMD/Code/GameEngine`) and its INI data say about the special abilities of infantry, the saboteur, the hijacker and the pilot sniper. Read on 2026-12-12.

## The special ability

`SpecialAbilityUpdate::update` runs one ability of a unit through its steps:

- **Approach.** An idle unit walks to its target until it stands within `StartAbilityRange`, then faces it (`NeedToFaceTarget`, default yes).
- **Unpack.** It unpacks for `UnpackTime`, spread by `PackUnpackVariationFactor`.
- **Preparation.** It prepares for `PreparationTime` (`startPreparation`), each frame checking the target with `continuePreparation`; a target beyond `AbilityAbortRange` ends it.
- **Trigger.** At the end of the preparation, `triggerAbilityEffect` applies the power's effect, awards `AwardXPForTriggering` experience and as many skill points (`SkillPointsForTriggering`, default the experience).
- **Persistence.** An ability of a `PersistentPrepTime` prepares again for that time and triggers again, until a new command or its abort.
- **Pack.** It packs for `PackTime`, after its trigger or as it aborts (`startPacking`); with no pack, it finishes.

What ends it:

- **A command.** A command from a player or a script (`getLastCommandSource() != CMD_FROM_AI`) ends it at once (`onExit`).
- **A move.** A move ends a capture as a command does.
- **The target.** Its death ends any ability.
- **A capture by its own team.** A capture's or a hack's target that joined the unit's team ends it.
- **A hidden target.** A target that stealths undetected ends a capture, a hack, a cash steal and a booby trap before its preparation is complete, and a vehicle hack and a laser lock at any time.
- **A building target.** A laser lock at a structure ends.
- **Damage.** Damage does not end an ability.

### The powers of R10

Each power's `ReloadTime` (`SpecialPower.ini`), the ability's times in milliseconds and its range (the objects' INI):

| Power | Reload | Range | Unpack | Preparation | Persistent | Pack | Effect |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `SpecialAbilityRangerCaptureBuilding` (Ranger, Red Guard, Rebel alike) | 15000 | 5 | 3000 | 20000 | — | 2000 | capture |
| `SpecialAbilityBlackLotusCaptureBuilding` | 0 | 150 | 6730 | 6000 | — | 2800 | capture |
| `SpecialAbilityBlackLotusDisableVehicleHack` | 0 | 150 | 2000 | 2000 | — | 1000 | 15000 ms hacked |
| `SpecialAbilityBlackLotusStealCashHack` | 2000 | 150 | 6730 | 6000 | — | 5800 | 1000 cash |
| `SpecialAbilityHackerDisableBuilding` | 500 | 150 | 7300 | 3000 | 333 | 5133 | 2000 ms hacked |
| `SpecialAbilityMissileDefenderLaserGuidedMissiles` | 0 | 200, abort 250 | 0 | 1000 | 500 | 0 | locked attack |

The infantry capture's button needs `Upgrade_InfantryCaptureBuilding` (`NEED_UPGRADE`); each button targets an enemy or a neutral object.

### Who each power takes

`ActionManager::canDoSpecialPowerAtObject` and the checks it calls:

- **A capture** (`canCaptureBuilding`): a structure, not `IMMUNE_TO_CAPTURE`, not under construction or sold, an enemy, or a neutral of `CAPTURABLE`; not a garrisonable building that holds a rider who is not stealthed; nothing that appears to hold friends. Its power must be ready.
- **A building hack** (`SPECIAL_HACKER_DISABLE_BUILDING`): an enemy structure of `CAPTURABLE`, not a `REBUILD_HOLE`.
- **A vehicle hack** (`canDisableVehicleViaHacking`): an enemy vehicle, not an aircraft or airborne.
- **A cash steal** (`canStealCashViaHacking`): an enemy `CASH_GENERATOR` of `CAPTURABLE`, not a `REBUILD_HOLE` or under construction.
- **A laser lock**: an enemy vehicle.

### What each power does

`triggerAbilityEffect`:

- **A capture.**
  - A garrisonable target lets its riders out and stays on its side.
  - Any other target defects to the unit's player's team (`Object::defect`).
  - The Black Lotus's power starts its recharge there.
  - The infantry capture's power restarts its recharge each frame of the preparation (`continuePreparation`), so its reload counts from the trigger.
- **A hack.** It disables its target, unless an ally, by `DISABLED_HACKED` for `EffectDuration` frames (`setDisabledUntil`).
- **A cash steal.**
  - It takes the lesser of `EffectValue` and its target's player's money from that player, and gives it to the unit's player.
  - A build of `RETAIL_COMPATIBLE_CRC` takes 1000 whatever the value, which is 1000 in the data.
- **A laser lock.**
  - It locks the unit's secondary weapon, `MissileDefenderLaserGuidedMissileWeapon`, whose `AutoChooseSources` is `NONE`, and attacks the target with no limit of shots (`setWeaponLock(SECONDARY_WEAPON, LOCKED_TEMPORARILY)`, `aiAttackObject`).
  - Its persistence repeats that each 500 ms.

## Sabotage

The Saboteur has no special ability. Its `SABOTAGE_BUILDING` command walks it into an enemy building, and each `Sabotage*CrateCollide` of its object (`BuildingPickup = Yes`) tests the building it touches (`CrateCollide::onCollide`). The first that executes destroys the Saboteur.

| Module | Building | Effect |
| --- | --- | --- |
| `SabotagePowerPlantCrateCollide` | power plant | its player's power sabotaged for `SabotagePowerDuration`, 30000 ms (`Energy::setPowerSabotagedTillFrame`) |
| `SabotageMilitaryFactoryCrateCollide` | barracks, war factory, airfield | `DISABLED_HACKED` for `SabotageDuration`, 30000 ms |
| `SabotageCommandCenterCrateCollide` | command center | each special power of the building starts its recharge |
| `SabotageSuperweaponCrateCollide` | superweapon | each special power of the building starts its recharge |
| `SabotageSupplyCenterCrateCollide` | supply center | the lesser of `StealCashAmount`, 1000, and the owner's money moves to the saboteur's player |
| `SabotageInternetCenterCrateCollide` | internet center | `DISABLED_HACKED` for `SabotageDuration`, 15000 ms, on the building and each hacker inside |
| `SabotageFakeBuildingCrateCollide` | fake building | unresistable damage of its whole life |

A sabotage needs an enemy target that lives, of a player, and a building neither under construction nor sold (`isValidToExecute`).

## The hijacker

`ConvertToHijackedVehicleCrateCollide`, of `RequiredKindOf = VEHICLE`, takes an enemy vehicle the hijacker touches. It does not take:

- a vehicle of `IMMUNE_TO_CAPTURE`;
- an aircraft, a boat or a drone;
- a vehicle already hijacked;
- a transport that holds riders.

The vehicle:

- joins the hijacker's player's team and stops;
- both units take the higher of their two veterancies;
- the vehicle takes the hijacker's vision.

The hijacker:

- is destroyed when the vehicle cannot eject a pilot;
- otherwise rides hidden in it (`HijackerUpdate`), and comes out when the vehicle dies.

## The pilot sniper

Jarmen Kell's secondary weapon, `GLAJarmenKellVehiclePilotSniperRifle`, deals `KILL_PILOT` damage. Its numbers:

- range 225;
- a clip of one shot, reloaded in 30000 ms.

Its `FIRE_WEAPON` button fires it at an enemy vehicle that is neither a drone, airborne nor already unmanned (`canSnipeVehicle`).

`ActiveBody::attemptDamage` takes no life for `DAMAGE_KILLPILOT`. Against a vehicle:

- **A rider's bike.** One whose contain changes riders (`isRiderChangeContain`):
  - if it moves, it dies;
  - if it stands, its rider dies.
- **Any other vehicle.** It becomes `DISABLED_UNMANNED`, idle, and joins the neutral player's team.

Infantry that touches an unmanned vehicle takes it (`PhysicsBehavior::onCollide`):

- the vehicle loses `DISABLED_UNMANNED` and defects to the infantry's team;
- the infantry is destroyed.

`ActionManager::canEnterObject` lets infantry enter an unmanned vehicle, so a player's order walks it there.
