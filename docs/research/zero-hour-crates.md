# Zero Hour's crates and salvage

What drops a crate in Zero Hour, how a unit picks one up and what each gives, and how OpenRA does the same. Read on 12 December 2026 from these sources:

- the install's `INIZH.big` (`Crate.ini` and every file of `Object\`);
- [GeneralsX](https://github.com/fbraz3/GeneralsX) at `0e79905d1`: `CreateCrateDie.cpp`, `CrateCollide.cpp`, `MoneyCrateCollide.cpp`, `VeterancyCrateCollide.cpp`, `HealCrateCollide.cpp`, `UnitCrateCollide.cpp`, `ShroudCrateCollide.cpp`, `SalvageCrateCollide.cpp`, `SquishCollide.cpp`, `DeletionUpdate.cpp`, `ExperienceTracker.cpp`, `AIUpdate.cpp`, `GameEngine.cpp`;
- OpenRA's `Crate.cs` and the names of its crate actions, on its `bleed` branch at `b70cab2b4`.

## Drops

- **`CreateCrateDie`.** A die module that names `CrateData` templates; as its object dies, under its die filter, each template that passes makes at most one crate. No crate comes of a death whose killer is the object's ally. A template tests, in order: its `CreationChance`, a draw; its `VeterancyLevel`, the dead object's; its `KilledByType`, a `KindOf` the killer holds; its `KillerScience`, a science the killer's player holds. A killer gone fails the last two. The crate is then the first of its `CrateObject`s whose running sum of chances passes a second draw (`CreateCrateDie::onDie`, `createCrate`).
- **Where.** The crate stands at the free place nearest the dead object within 5, where its allies and the neutral units do not block, else within 125 where nothing does; on a layer other than the ground at the object's own point. It faces a random way, and it is on the neutral team unless its template is `OwnedByMaker`, which puts it on the dead object's player's team (`createCrate`).
- **The AI does not come for it.** A crate whose killer's player is the computer tells the killer's AI, but `AIUpdateInterface::checkForCrateToPickup` clears the crate's id before it looks it up, so it never finds one and no AI unit goes for a crate.
- **The templates in the install.** `Crate.ini` holds 8: `SalvageCrateData`, chance 1, killed by a `SALVAGER` of a player of `SCIENCE_GLA`, making `SalvageCrate`; `EliteTankCrateData` and `HeroicTankCrateData`, by the dead object's veterancy, making money, level and unit crates; and four `GLA02_Always*DollarCrate`, `OwnedByMaker`, each one money crate, for the campaign's maps.
- **The objects that drop.** 172 objects carry a `CreateCrateDie` that names a template, every one a `VEHICLE` and every one naming `SalvageCrateData` alone: each line of `EliteTankCrateData` and `HeroicTankCrateData` is commented out. So a skirmish drops salvage crates alone, at a vehicle a GLA salvager kills, every template it uses of chance 1 and of one crate.

## Pickup

- **The collide.** A crate runs its collide module on each object that collides with it, and goes when the module executes (`CrateCollide::onCollide`). It takes an object that is not neutral, has an AI or is a structure under `BuildingPickup`, holds every `RequiredKindOf` and no `ForbiddenKindOf`, is not dead or a parachute, and, when the crate is above the terrain, none but a structure under `BuildingPickup`; one of the crate's own player under `ForbidOwnerPlayer`, a player not human under `HumanOnly` and a player of no `PickupScience` it refuses (`CrateCollide::isValidToExecute`). Every crate of `Crate.ini` forbids `PROJECTILE`.
- **Money.** `MoneyCrateCollide` pays the taker's player `MoneyProvided`, plus the first `UpgradedBoost` whose upgrade the player completed: 100, 200, 1,000, 1,500 and 2,500 dollar crates, two of `BuildingPickup`, of which `SupplyDropZoneCrate` is the supply drop zone's, 250 and 25 more under `Upgrade_AmericaSupplyLines`, the one boost of the install.
- **Veterancy.** `VeterancyCrateCollide` gives the taker a level, `gainExpForLevel`: the experience its type needs for its next level, never past heroic; with an `EffectRange`, every unit of the taker's player within it on the same map status. It refuses a taker that is not trainable or is heroic, or is significantly above the terrain. `SmallLevelUpCrate` reaches 100 and `MediumLevelUpCrate` 250. Under `IsPilot`, the pilot's own case, of the 5 pilots, it gives the pilot's levels to a vehicle of its own player that it was sent to.
- **Units.** `UnitCrateCollide` makes `UnitCount` of `UnitName` on the taker's player's team, each at a free place within 20 of the taker, facing the taker's way: `2FreeCrusadersCrate`.
- **Heal and shroud.** `HealCrateCollide` heals every object of the taker's player, and `ShroudCrateCollide` reveals the whole map to it; no object of the install carries either.
- **Salvage.** `SalvageCrate` takes a `SALVAGER` alone, of a player of `SCIENCE_GLA`, and runs the first of these that holds: a taker of `ARMOR_SALVAGER` below its second crate armor rises one, with no draw; one of `WEAPON_SALVAGER` below its second crate weapon rises one, on a draw under `WeaponChance`, 100 %; one trainable below heroic gains a level, on a draw under `LevelChance`, 25 %; else its player gets a draw from `MinMoney` to `MaxMoney`, 25 to 75, both included. A rise from one to two clears the first flag as it sets the second (`SalvageCrateCollide::executeCrateBehavior`, `doWeaponSet`, `doArmorSet`).
- **The salvagers.** 152 objects are `SALVAGER`, the GLA's infantry and vehicles; 38 are `WEAPON_SALVAGER`, its armed vehicles; 6 are `ARMOR_SALVAGER`, the Battle Bus and its generals' copies.

## The crate objects

- **Eleven.** `Crate.ini` holds 11 objects, loaded after every file of `Object\` (`GameEngine.cpp`): `SalvageCrate`, the five money crates, `100DollarCrateForBuildings`, `SupplyDropZoneCrate`, `SmallLevelUpCrate`, `MediumLevelUpCrate` and `2FreeCrusadersCrate`. Each is a box of radius 12 and height 12, `GeometryIsSmall`, with no body module.
- **The salvage crate's life and sight.** `SalvageCrate` goes after a `DeletionUpdate`'s draw of frames from its `MinLifetime` to its `MaxLifetime`, 30 to 35 s, both included; the other crates have no end. Its `W3DScienceModelDraw` draws it only for a player of `SCIENCE_GLA` and an observer. It is `SELECTABLE`, so a GLA player's cursor finds it.
- **Squish.** The money, level and unit crates carry a `SquishCollide`, which crushes an object it collides with that a crusher not its ally drives into.

## OpenRA

- **A crate is crushed.** `Crate` is an actor of one cell that an actor collects as its locomotor `Crushes` the crate's `CrushClass`, `crate`, on the ground; it goes once collected, or after its `Duration` in ticks, none by default.
- **A collector's draw.** On collection each of its `CrateAction` traits gives a share for the collector, none for one it cannot help, as a level-up for a unit at its last level, and a draw of the sum picks one to activate on the collector (`OnCrushInner`): give cash, give a unit, duplicate a unit, heal, level up, grant a condition, reveal or hide the map, a support power, explode, a base builder.
