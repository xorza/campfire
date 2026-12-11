# Zero Hour's repair and heal

How Zero Hour repairs buildings and vehicles and heals infantry, and how other engines give the same. Read on 11 December 2026 from these sources:

- the install's `INIZH.big` (`GameData.ini`, `Object\FactionBuilding.ini`, `Object\FactionUnit.ini`, `Object\AmericaVehicle.ini`, `Object\GLAVehicle.ini`, `Object\TechBuildings.ini` and the generals' files);
- [GeneralsX](https://github.com/fbraz3/GeneralsX) at `0e79905d1`: `BaseRenerateUpdate.cpp` (so misspelled in the source tree), `RepairDockUpdate.cpp`, `DockUpdate.cpp`, `HealContain.cpp`, `AutoHealBehavior.cpp`, `AutoFindHealingUpdate.cpp`, `CleanupHazardUpdate.cpp`, `DozerAIUpdate.cpp`, `ActionManager.cpp`;
- OpenRA's `RepairableBuilding.cs`, `RepairsUnits.cs`, `Repairable.cs` and `ChangesHealth.cs` on its `bleed` branch; Dota 2's and StarCraft II's published rules.

## Buildings regenerate

- **The rate.** `GameData.ini` gives `BaseRegenHealthPercentPerSecond = 0.3%` and `BaseRegenDelay = 3000` ms. 55 objects carry `BaseRegenerateUpdate`, every faction's buildings among them.
- **The wait.** Any damage but a heal, of any amount, puts the update to sleep for `BaseRegenDelay`; awake, it heals 3 frames' share of the rate every 3 frames until the life is whole, then sleeps until the next damage (`BaseRegenerateUpdate::onDamage`, `update`).
- **What stops it.** A building under construction heals nothing, and a sold one stops for good.

## A dozer repairs

- **Who and what.** A dozer or a worker (`KINDOF_DOZER`) repairs a structure that is not an enemy's, alive, hurt, not under construction, not a bridge and not a rebuild hole, and not from inside a container (`ActionManager::canRepairObject`). America's and China's dozers and the GLA worker have `RepairHealthPercentPerSecond = 2%`.
- **The rate.** Each frame of its repair state adds the target's most life × 2 % ÷ 30 (`DozerActionDoActionState`, `DOZER_TASK_REPAIR`), until the life is whole.
- **One repairer.** The heal goes through `attemptHealingFromSoleBenefactor` for this frame and the next: a second dozer at the same building is refused and its repair ends.
- **The bored repair.** A dozer idle with no task pending for `BoredTime`, 5,000 ms, repairs the nearest structure of its own player within `BoredRange`, 150, measured between centers on the ground, that it may repair (`findObjectToRepair`), for every player's dozers.

## A repair pad mends vehicles

- **The pads.** 17 objects carry `RepairDockUpdate`: every war factory and arms dealer, of each general, and the tech repair pad; their `KindOf` holds `REPAIR_PAD`. The factions' give `TimeForFullHeal = 5000` ms and `NumberApproachPositions = 5`.
- **Who docks.** A mobile vehicle, not an aircraft, hurt, at an allied pad that is not under construction or sold (`ActionManager::canGetRepairedAt`); an aircraft goes to an airfield instead.
- **The rate.** As a docker first acts, the dock takes its missing life over `TimeForFullHeal` frames, and adds that each frame until the life is whole, whatever it was (`RepairDockUpdate::action`). The dock remembers its last docker's rate until one ends whole, so a docker that leaves hurt hands its rate to the next.
- **The dock.** `DockUpdate` serves one docker at its `DockAction` bone; the others wait at its approach positions, 5 here, in order.

## Containers heal their riders

- **A heal container.** The three factions' barracks and the generals' copies carry `HealContain` of `TimeForFullHeal = 2000` ms for `INFANTRY`, room 10. Each frame it heals each rider its most life ÷ the frames, and once a rider has been inside that long, heals it whole and lets it out by a door (`HealContain::update`, `doHeal`). A rider at full life may not enter one (`ActionManager::canEnterObject`, `isHealContain`), and only infantry are healed at a `HEAL_PAD`.
- **A transport's heal.** `HealthRegen%PerSec` of a transport heals each rider that share of its most life a second: 10 % in the Troop Crawler, the Listening Outpost and the Internet Center, 25 % in the ambulance.

## Heals by a module

- **`AutoHealBehavior`, 90 uses.** Of no radius, its object heals itself `HealingAmount` every `HealingDelay` while hurt, as the GLA's vehicles do by 2 a second once the player researched `Upgrade_GLAJunkRepair`, and China's mines after `StartHealingDelay`, 15,000 ms, since their last damage. Of a radius, it heals each allied, living unit of its `KindOf` and none of its `ForbiddenKindOf` within the radius, between centers, every delay, through `attemptHealingFromSoleBenefactor` for the delay, so one healer heals a unit at a time: the ambulance heals infantry 4 and vehicles but aircraft 5 a second within 100, not itself for the vehicles (`SkipSelfForHealing`). `AffectsWholePlayer` heals every unit of its player of its kinds, as the tech hospital's infantry and the tech repair bay's vehicles by 2 a second; `SingleBurst` heals once, as the repair power's markers.
- **`AutoFindHealingUpdate`, 34 uses,** sends an idle unit below `NeverHeal`, 85 %, of its life to the nearest `HEAL_PAD` within `ScanRange`, 300, each `ScanRate`, 1,000 ms; it returns at once for a human player's unit, so it runs for computer players alone.
- **`CleanupHazardUpdate`, 6 uses,** makes the ambulance attack the nearest `CLEANUP_HAZARD` object, a toxin or radiation field, within its scan with its cleaning weapon.

## Other engines

- **OpenRA.** `RepairableBuilding` lets a player repair its building with no builder, at a cost, by `RepairStep` hit points every `RepairStep` ticks; `RepairsUnits` heals a unit docked on a service depot by `HpPerStep` every `Interval` ticks, at `ValuePercentage` of its cost, one unit at a time while the rest wait; `ChangesHealth` heals its actor `Step` every `Delay` ticks and waits `DamageCooldown` ticks after any damage.
- **StarCraft II.** An SCV's `Repair` is an ability of its own, autocast, that costs a share of the target's cost; a Protoss unit's shields regenerate 2 a second once it took no damage for 10 s.
- **Dota 2.** A Blink Dagger cannot be used for 3 s after its holder takes damage from an enemy hero, a timer each hit resets; a fountain heals as an aura.
