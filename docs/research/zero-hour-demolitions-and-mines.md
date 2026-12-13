# Zero Hour's demolitions and mines

What the released source of Zero Hour (GeneralsX, `GeneralsMD/Code/GameEngine` and `Core/GameEngine`) and its INI data (`INIZH.big`) say about death weapons, suicide attacks, car bombs, charges, booby traps, demo traps, mines and the Bomb Truck's disguise. Read on 2026-12-12.

## Death types

- **A death has a type.** Each damage carries a `DeathType` beside its `DamageType` (`Damage.h`), since the two do not match one to one: a weapon's `DeathType`, `NORMAL` by default (`WeaponTemplate`), a crush's `CRUSHED` (`SquishCollide`), a fall's `SPLATTED`, a projectile's own detonation `DETONATED` (`DumbProjectileBehavior`). The types are `NORMAL`, `NONE`, `CRUSHED`, `BURNED`, `EXPLODED`, `POISONED`, `TOPPLED`, `FLOODED`, `SUICIDED`, `LASERED`, `DETONATED`, `SPLATTED`, `POISONED_BETA`, `POISONED_GAMMA` and seven spares.
- **A die module tests it.** Every die module holds a `DieMuxData` of `DeathTypes`, `VeterancyLevels`, `ExemptStatus` and `RequiredStatus` (`DieModule.cpp`), and runs only for a death it admits.

## Death weapons

- **`FireWeaponWhenDeadBehavior`.** At `onDie`, a module whose upgrade is active, whose `DieMuxData` admits the death, whose object is not under construction and none of whose `ConflictsWith` upgrades the object or its player holds fires its `DeathWeapon` at the object's position, `createAndFireTempWeapon(weapon, obj, obj->getPosition())`.
- **The install.** 203 modules: every one has a `DeathWeapon`; 202 a `StartsActive`; 97 a `TriggeredBy`, 53 a `ConflictsWith` and 36 `RequiresAllTriggers`; 63 a `DeathTypes`, of which 22 `NONE +SUICIDED`, 21 `NONE +SUICIDED +CRUSHED +SPLATTED +LASERED +BURNED +EXPLODED`, 15 `ALL -SUICIDED`, 3 of all but suicide and poisons; 16 a `RequiredStatus`, 9 of them `STATUS_RIDER5`, a bike's terrorist rider.
- **The Bomb Truck.** Eight modules choose its blast by its player's upgrades, the high explosive and the bio bomb, and Anthrax Beta: `BombTruckDefaultBombDamage` (1000 within 40, 100 within 65, `SELF ALLIES ENEMIES NEUTRALS`, `EXPLODED`) of no upgrade, and an effect weapon for each combination.
- **`SlowDeathBehavior`'s weapons.** A slow death names weapons at its `INITIAL`, `MIDPOINT` and `FINAL` phases; the charges fire theirs as `FINAL BurtonC4ChargeWeapon` (2000 within 25, 150 within 75) and `FINAL TNTDetonationWeapon` (500 within 10, 150 within 50).
- **`FireWeaponWhenDamagedBehavior`.** Six modules, all of map objects: the battleship's bogus target, two avalanche chunks and the chemical factory.

## Suicide

- **`SUICIDE` kills the source.** A weapon whose `RadiusDamageAffects` holds `SUICIDE` (`WEAPON_KILLS_SELF`) deals its source damage past any life, `HUGE_DAMAGE_AMOUNT`, of the weapon's death type, as it deals its blast (`Weapon::dealDamageInternal`).
- **`DamageDealtAtSelfPosition`** deals the blast about the attacker's position, not the victim's.
- **`NOT_SIMILAR`** spares a unit of an equivalent template that is the source's ally, so a group of terrorists does not blow up in a chain (`WEAPON_DOESNT_AFFECT_SIMILAR`).
- **The Terrorist.** `GLAInfantryTerrorist` fires `TerroristSuicideWeapon` (range 1, 999999 within 1, `SELF SUICIDE`, `SUICIDED`), which kills only him; his `FireWeaponWhenDeadBehavior` of `NONE +SUICIDED +CRUSHED +SPLATTED +LASERED +BURNED +EXPLODED` fires `SuicideDynamitePack` (500 within 18, 300 within 50, `SELF SUICIDE ALLIES ENEMIES NEUTRALS NOT_SIMILAR`, `SUICIDED`); a shot or a poison leaves no blast.
- **The Bomb Truck** fires `SuicideWeapon` (range 1, 999999 within 1, `SELF SUICIDE`, `SUICIDED`) and blows up by its death weapons.

## Car bombs

- **`ConvertToCarBombCrateCollide`.** A Terrorist that touches the vehicle he was ordered at converts it, unless it is dead, an aircraft or a boat, a car bomb already, or of no weapon set of `CARBOMB` (`isValidToExecute`): the vehicle takes the `CARBOMB` set and the status `IS_CARBOMB`, defects to his player's team, takes his vision, shroud clearing and veterancy, and he is gone as a crate's collider is.
- **The set.** 68 vehicles hold a set of `CARBOMB`, each `PRIMARY SuicideCarBomb` (700 within 20, 100 within 50, at its own place, `SELF SUICIDE ALLIES ENEMIES NEUTRALS NOT_SIMILAR`, `SUICIDED`).

## Charges

- **The abilities.** Colonel Burton's remote charges (`RemoteC4Charge`, at most 8, gone with him) and timed charges (`TimedC4Charge`, at most 10, kept after him) unpack 5.5 s within touch, one per target, and he flees 100 after; China's Tank Hunter places `TNTStickyBomb` (`SPECIAL_TANKHUNTER_TNT_ATTACK`, 7.5 s reload); a Rebel with `Upgrade_GLAInfantryRebelBoobyTrapAttack` places a `BoobyTrap` within 5 (`SPECIAL_BOOBY_TRAP`, 7.5 s reload). Each places its `SpecialObject` on its target at the trigger (`SpecialAbilityUpdate::triggerAbilityEffect`), once a booby trap on the target has gone off, and no second booby trap on one target.
- **The charge.** A `StickyBombUpdate` object rides its target, at the target's position, or where the bomber stood for an immobile target; it is destroyed with no blast as its target dies; `detonate` kills it, so its death fires its weapon, and a booby trap's `GeometryBasedDamageWeapon` deals each unit within its radii plus the target's bounding circle the primary or the secondary amount.
- **Its life.** A timed charge and the TNT die after their `LifetimeUpdate`, 20 s for the timed charge; a remote charge lives until its owner's detonate command (`SPECIAL_REMOTE_CHARGES` with no target) detonates every charge of his.
- **Its body.** Each charge is invulnerable (`InvulnerableAllArmor`), of no collision, `MINE` and stealthed with no delay, seen by its own side at half opacity, and seen by an enemy only through detection.
- **The booby trap's trigger.** `Object::checkAndDetonateBoobyTrap` detonates a target's trap as a unit not allied to the trap's player enters it (`OpenContain`), captures, hacks or charges it (`SpecialAbilityUpdate`), converts it to a car bomb, or as the target dies.

## Demo traps

- **`DemoTrapUpdate`.** A built, unsold trap scans every `ScanRate` for units within `TriggerDetonationRange` (40) of its center, of no `IgnoreTargetTypes` kind (`PROJECTILE UNATTACKABLE`), living, on the ground, and not a dozer disarming: an enemy among them detonates it, and, unless `AutoDetonationWithFriendsInvolved`, a unit not its enemy stops the scan. Its weapon slots are its modes: the `ProximityModeWeaponSlot` scans, the `ManualModeWeaponSlot` waits, and a switch to the `DetonationWeaponSlot` detonates at once.
- **Its detonation** fires `DetonationWeapon` at its position and kills it (`Object::kill`, its health of `UNRESISTABLE` past any armor); `DetonateWhenKilled` detonates it as it dies. Every demo trap of the game comments its `DetonationWeapon` out, and `createAndFireTempWeapon` fires no weapon of none, so the detonation only kills it, and its blast is its `SlowDeathBehavior`'s `FINAL` weapon (`DemoTrapDetonationWeapon`, 600 within 25, 400 within 50, `EXPLODED`), 1000 ms after its death, which `UNDER_CONSTRUCTION` exempts. Read 2026-12-12 from `INIZH.big` and `DemoTrapUpdate.cpp`.
- **Its defaults.** All six demo traps start in proximity mode, `PRIMARY` detonates, `SECONDARY` scans and `TERTIARY` waits, within 40, ignoring `PROJECTILE UNATTACKABLE`, `AutoDetonationWithFriendsInvolved = Yes`, and no `ScanRate`, so they scan each frame; a switch from manual mode scans at once.

## Mines

- **`MinefieldBehavior`.** A mine object stands for `NumVirtualMines` mines, its life their share: a unit of a relation in `DetonatedBy` that collides with it detonates one, firing `DetonationWeapon` at the point of its footprint nearest the unit, unless the unit has not moved `RepeatDetonateMoveThresh` since its last detonation, or is a dozer clearing mines; damage to the mine detonates as many as its life lost, and a heal restores them. A mine of no mine left is masked and of rubble, and one that does not regenerate is gone.
- **Regeneration.** A mine of `Regenerates` heals by its `AutoHealBehavior`; one of `StopsRegenAfterCreatorDies` loses its regeneration as its creator dies, and drains `DegenPercentPerSecondAfterCreatorDies` of its life each second.
- **China's mine.** `ChinaStandardMine`: a cylinder of radius 30, 100 life, 8 mines, `DetonatedBy = ENEMIES NEUTRAL`, `StructureMineWeapon` (100 within 3, 100 within 5, `LAND_MINE`, `ENEMIES NEUTRALS`), stealthed innately and seen by no friend, healing 2 each 5 s after 15 s.
- **`GenerateMinefieldBehavior`.** It creates mines of `MineName` around its object, `DistanceAroundObject` out, at `MinesPerSquareFoot`, on the border alone or a smart border, jittered, at its upgrade or at its object's death (`GenerateOnlyOnDeath`); 63 modules, the China structures' mines of `Upgrade_ChinaMines` among them. The cluster mines' bomb (`ClusterMinesBomb`) generates `ChinaClusterMine` in a circle of 80 at its death, and comes by a delivery of the `SuperweaponClusterMines` power.
- **A smart border (2026-12-13).** `placeMines` lays its field once. Of `SmartBorder` and `AlwaysCircular`, it takes its object's bounding circle, or, unless `SmartBorderSkipInterior`, the mine's with a mine at the center, grows it by the mine's bounding radius, and lays rings: each of ⌈2π·R ÷ the mine's diameter⌉ mines, at least one, from the angle 0, then grows it by the mine's diameter while its radius stays below `DistanceAroundObject`, the first ring laid however far. `placeMineAt` skips a point on the ground under water or on a cliff, or where a `STRUCTURE` collides with the mine's footprint shrunk to `SkipIfThisMuchUnderStructure` of its radius, 0.33 by default; it turns each mine at random, makes it on its object's controlling player's default team, and sets the object as its producer. The module's defaults: `DistanceAroundObject` from `GameData.ini`'s `StandardMinefieldDistance`, 40, `BorderOnly`, `SmartBorderSkipInterior`, no `SmartBorder`, no `AlwaysCircular`, no jitter. No upgrade module runs while its object is under construction (`Object::updateUpgradeModules`).
- **The game's minefields (2026-12-13).** 62 modules are `MineName = ChinaStandardMine`, `SmartBorder`, `AlwaysCircular`, `TriggeredBy = Upgrade_ChinaMines`, `Upgradable` to `ChinaEMPMine` by `Upgrade_ChinaEMPMines`, each upgrade of `Type = OBJECT`; the one other is `ClusterMinesBomb`'s, of `GenerateOnlyOnDeath`, `DistanceAroundObject = 80`, `SmartBorderSkipInterior = No`. `ChinaStandardMine` is a cylinder of radius 30, `IMMOBILE MINE`, of 8 virtual mines.

## The Bomb Truck's disguise

- **The ability.** `SPECIAL_DISGUISE_AS_VEHICLE` disguises the truck as the vehicle it targets, over `DisguiseTransitionTime` (2 s), by its `StealthUpdate` of `DisguisesAsTeam` (`disguiseAsObject`): it is drawn as that vehicle's template in that vehicle's player's color.
- **What it changes.** A disguised truck is stealthed; a unit whose player is not the disguise's player's enemy treats it as stealthed and undetected, and one whose player is its enemy treats it as seen (`PartitionManager`, `WeaponSet::getAbleToAttackSpecificObject`); a force attack may still target it. Detection or an attack reveals it, over `DisguiseRevealTransitionTime` (1 s).
