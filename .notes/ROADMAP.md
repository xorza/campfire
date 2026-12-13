# Roadmap: Zero Hour parity

The slices that remain between Campfire's import and the original game, in the order they are proposed. The goal is the one in [Zero Hour](../docs/design/09-zero-hour.md): a match of Zero Hour played on Campfire is so close to the original that no player notices a difference. Each slice follows the four steps of [the workflow](../AGENTS.md#workflow); its first step, Decide, may reshape it. Parity is what a player of the original reaches by its default keys, its mouse and its panel, the workflow's rule. [The plan](PLAN.md) takes the slices in this order.

## Where the import stands

Measured on 2026-12-11, by the Zero Hour check on Tournament Desert and by a comparison of the importer's sources with GeneralsX's `ModuleFactory`:

- **A skirmish plays.** Players and bots of the 3 factions and 9 generals start at the map's starts or with a whole base. They build, gather supplies, earn from hackers, train, research and fight with shells, missiles, splash, turrets and streaks. They garrison, ride transports and fly helicopters and jets from airfields. They rank up, learn sciences and lose power. Fog, minimap, sounds, music, deaths and animated looks all show. The match ends at the last building that counts.
- **Modules.** The importer names 67 of the original's 204 module types. The other 137 have no conversion yet, and each is named by the slice below that takes it.
- **Drops in one import.** The importer converts 107 weapons and drops 66, among them 29 assisted weapons, 10 that leave objects where they detonate, and 9 streams. It drops 74 power buttons, keeping only Emergency Repair, and 182 upgrade modules whose effect it does not hold. It drops 62 panel buttons of an upgrade's set and 30 of a command with no order.
- **Losses.** Each loss [Losses](../docs/design/09-zero-hour.md#losses) lists belongs to the slice that names it below, or else to *Accepted differences*.

## Accepted differences

These are decisions, not gaps, and no slice takes them:

- **A random outcome is Campfire's.**
- **The skirmish AI is a server bot** that reads what its team sees.
- **Units are picked before structures.**
- **The preorder bonus is not imported.** `PreorderCreate` marks the units of a player who preordered the game.

They follow [Zero Hour's decisions](../docs/design/09-zero-hour.md#decisions).

## Open slices

- **Power, Model meshes and R1a** wait for the user's play, which [the plan](PLAN.md) lists to play.

## Phase 1: what every match uses

The commands and mechanics a player meets within the first minutes of any skirmish.

- **R1a. Selection and camera.**
  - *End:* a player selects and finds units with the original's keys:
    - control groups: Ctrl+n makes one, n selects it, a double tap centers on it, Shift+n adds it, Alt+n views it;
    - select all (Q), all aircraft (W) and matching units (E), on the screen and then the map;
    - the next and previous unit and worker;
    - the idle worker's button;
    - the hero (Ctrl+H);
    - the command center's view (H);
    - eight saved views (Ctrl+F1 to F8, then F1 to F8).
  - *Takes:* the original's `CommandMap.ini`, which the import writes as the mode's keys.
- **R1b. Orders.**
  - *End:* a player gives queued and special orders as in the original:
    - a waypoint path: each click with Alt held adds a move, and the path shows while Alt is held;
    - guard of a point by the panel's Guard button, and of flying units only by the Raptor's and the MiG's;
    - force-fire with Ctrl held, at the ground or at an ally or a neutral unit;
    - scatter (X);
    - a formation (Ctrl+F), which keeps its shape on every move at its slowest member's pace.
  - *Not in it:* force-move, to which the original binds no key, and guard of a unit or without pursuit, which no button of the original gives ([Zero Hour's orders](../docs/research/zero-hour-orders.md)).
  - *Takes:* order queues and standing orders planned in [Control](../docs/design/04-capabilities/control.md), an attack at a point and at a unit of no enemy; the panel's guard buttons, dropped as commands with no order.
- **R2. Repair and heal.**
  - *End:*
    - a dozer or a worker repairs a building;
    - a war factory's or airfield's repair point mends vehicles;
    - a barracks' or hospital's riders heal;
    - an ambulance heals infantry and clears hazards;
    - buildings regenerate as in the original.
  - *Takes:* `RepairDockUpdate`, `AutoFindHealingUpdate`, `BaseRegenerateUpdate`, `CleanupHazardUpdate`; the 15 healing and 14 rider-heal containers dropped.
- **R3. Weapon sets and bonuses.**
  - *End:* a weapon set or armor set changes by condition:
    - garrisoned, veteran, upgraded, a second life, by the original's best match;
    - China's Horde and Nationalism.
  - *End:* weapon switches work: the Ranger's flash-bang, the Scud Launcher's warheads and the Nuke Cannon's shells.
  - *Takes:* the loss *Weapon sets and bonuses*; `HordeUpdate`, `LockWeaponCreate`; the 116 objects of a set of another condition; the panel's weapon switches.
- **R4. Crates and salvage.**
  - *End:* a destroyed unit drops its crates:
    - money;
    - veterancy;
    - heal;
    - units;
    - shroud;
    - GLA salvage, which arms a vehicle up to its third level.
    - the crate sets' weapons and armors, of the tags R3 declares.
  - *End:* a unit that drives over a crate picks it up.
  - *Takes:* `CreateCrateDie`, `MoneyCrateCollide`, `VeterancyCrateCollide`, `HealCrateCollide`, `UnitCrateCollide`, `ShroudCrateCollide`, `SalvageCrateCollide`, an object on the ground that a unit picks up (items' world items, planned).
- **R5. Stealth and detection.**
  - *End:*
    - GLA's camouflage hides its units and buildings;
    - the Stealth Fighter and Jarmen Kell stay hidden;
    - a stealthed unit that fires shows itself;
    - a detector reveals them: the Listening Outpost, the Sentry Drone, the Radar Van and others.
  - *Takes:* `StealthUpdate` (132 objects), `StealthDetectorUpdate`, `StealthUpgrade`, the losses *Stealth* and stealth in *Shroud and minimap*.
- **R6. Line of sight and reveals.**
  - *End:*
    - a weapon that needs a clear line holds its fire behind a cliff;
    - sight starts at the seer's cell;
    - an object revealed to all shows to every player;
    - the scans and spy objects reveal their areas.
  - *Takes:* the losses *Line of sight* and *Shroud and minimap*; `DynamicShroudClearingRangeUpdate`'s pings, `ShroudRevealToAllRange`. `SpyVisionUpdate` goes to R18 and the Spy Drone and `VisionObject` to the objects a list creates; `ActiveShroudUpgrade` is on no object.
- **R7. Crush and topple.**
  - *End:*
    - a tank crushes infantry and cars;
    - trees and props topple as a unit drives through them;
    - a building collapses or topples as it dies.
  - *Takes:* `CrushDie`, `SquishCollide`, `ToppleUpdate`, `StructureCollapseUpdate`, `StructureToppleUpdate`, the crush of the loss *A chassis*.

## Phase 2: every weapon and ability

- **R8. Streams, fire and poison.**
  - *End:*
    - the Toxin Tractor, the Dragon Tank and the flame weapons spray their streams;
    - ground and buildings burn and the fire spreads;
    - poison and radiation fields hurt what stands in them;
    - toxins and flames clear a garrison.
  - *Takes:* `ProjectileStreamUpdate`, `FlammableUpdate` (612 objects), `FireSpreadUpdate`, `PoisonedBehavior`, `FireWeaponUpdate`, `FireWeaponCollide`, `FireOCLAfterWeaponCooldownUpdate`, `FirestormDynamicGeometryInfoUpdate`, `DynamicGeometryInfoUpdate`, `BunkerBusterBehavior`; the weapons of 9 streams, 10 detonation objects and 8 radii with no projectile; a garrison's clearing.
- **R9. Projectiles that can be shot.**
  - *End:*
    - the Avenger's and Paladin's lasers and the Patriot's assist shoot missiles and shells down;
    - jets and helicopters fire countermeasures;
    - a missile coasts, falls and dies as in the original.
    - the Avenger's designator marks its target, at which others fire faster (`TARGET_FAERIE_FIRE`).
  - *Takes:* the losses *A projectile's life and its sound* and *A missile's flight*; `PointDefenseLaserUpdate`, `CountermeasuresBehavior`, `AssistedTargetingUpdate` (29 assisted weapons), `LaserUpdate`.
- **R10. Capture, hack and sabotage.**
  - *End:*
    - Rangers, Red Guards and Rebels capture a building;
    - the Black Lotus captures, steals cash and disables a vehicle;
    - the Hacker disables a building;
    - the Saboteur sabotages each kind of building;
    - the Hijacker takes a vehicle;
    - Jarmen Kell shoots its pilot out.
    - the Missile Defender's laser lock fires its laser-guided missiles.
  - *Takes:* `SpecialAbility`, `SpecialAbilityUpdate`, `HijackerUpdate`, `ConvertToHijackedVehicleCrateCollide`, `SabotageCommandCenterCrateCollide`, `SabotageFakeBuildingCrateCollide`, `SabotageInternetCenterCrateCollide`, `SabotageMilitaryFactoryCrateCollide`, `SabotagePowerPlantCrateCollide`, `SabotageSuperweaponCrateCollide`, `SabotageSupplyCenterCrateCollide`, `SabotageSupplyDropzoneCrateCollide`; the weapons whose damage takes no life, 4.
- **R11. Demolitions and mines.**
  - *End:*
    - Colonel Burton's timed and remote charges blow up;
    - the Terrorist and the Bomb Truck blow themselves up, and the Bomb Truck disguises itself;
    - GLA's demo traps and Rebels' booby traps go off;
    - China's mines and cluster mines lie as minefields that dozers clear.
  - *Takes:* `StickyBombUpdate`, `ConvertToCarBombCrateCollide`, the Bomb Truck's `DisguisesAsTeam`, the detectors of mines alone, `DemoTrapUpdate`, `MinefieldBehavior`, `GenerateMinefieldBehavior`, `FireWeaponWhenDeadBehavior`, `FireWeaponWhenDamagedBehavior`; the small structures the import leaves out.
- **R12. Pilots and deploy.**
  - *End:*
    - America's pilots eject and climb into their player's vehicles;
    - the Nuke Cannon deploys before it fires, as the Inferno Cannon and the Scud Launcher hold no deploy and every `ProneUpdate` of the game is commented out;
    - the Strategy Center's battle plans give their bonuses.
  - *Takes:* `EjectPilotDie`, `VeterancyCrateCollide` of `IsPilot`, `DeployStyleAIUpdate`, `BattlePlanUpdate` and the Strategy Center's detection it turns on.
- **R13. Drones and slaves.**
  - *End:* America's vehicles take their Sentry, Battle, Hellfire and Scout drones; slaved units follow, repair and spot for their master.
  - *Takes:* `SlavedUpdate`, the drones of the loss *Helicopters*.
- **R14. Containers left.**
  - *End:*
    - GLA's tunnel network shares its riders between tunnels;
    - the Overlord and the Helix hold their bunkers and portable structures;
    - the Combat Cycle takes its rider;
    - the Internet Center holds its hackers;
    - riders leave by their exit paths and doors.
  - *Takes:* the 12 tunnels, 6 Overlords, 9 rider changes, 4 internet hacks and 4 station points dropped; `TransportAIUpdate`; `UseRiderStealth`; a stealthed garrison's look; the loss *Transports and garrisons*; `TunnelContain`'s defenders.
- **R15. The remaining upgrades.**
  - *End:* every upgrade of the install does what the original's does:
    - a locomotor set;
    - a cost change;
    - an experience scalar;
    - a science grant;
    - status bits;
    - an object's replacement;
    - Supply Lines' boost;
    - the Control Rods' extension.
  - *End:* an upgrade's effect stays once it is given.
  - *Takes:* `LocomotorSetUpgrade`, `CostModifierUpgrade`, `ExperienceScalarUpgrade`, `GrantScienceUpgrade`, `StatusBitsUpgrade`, `ReplaceObjectUpgrade`, `UnpauseSpecialPowerUpgrade`; the 182 modules of an effect the import does not hold; the loss *Upgrades' other effects*.

## Phase 3: generals' powers

- **R16. Strikes from the air.**
  - *End:* a player aims a power at a point, and its aircraft fly in from the map's edge and deliver it:
    - the A-10 strike;
    - the Carpet Bomb;
    - the Fuel Air Bomb;
    - the Paradrop;
    - the Anthrax Bomb;
    - the Artillery Barrage;
    - the cargo plane's supply drop.
  - *Takes:* `DeliverPayloadAIUpdate`, `ParachuteContain`, `OCLSpecialPower` of a delivery (25 of another module than a list made where its player aims), the supply drop zone's crates of an `OCLUpdate`.
- **R17. Superweapons.**
  - *End:*
    - the Particle Cannon, the Nuclear Missile and the Scud Storm charge, fire and strike;
    - every player sees their public timers;
    - the lobby's option limits superweapons.
  - *Takes:* `ParticleUplinkCannonUpdate`, `NeutronMissileUpdate`, `NeutronBlastBehavior`, with it China's EMP mines, whose weapon fires a neutron blast, `NeutronMissileSlowDeathBehavior`, `MissileLauncherBuildingUpdate`, `SpecialPowerCompletionDie`, the public timers of the loss *Veterancy and generals*.
- **R18. The other powers.**
  - *End:* every remaining power works, each with its cursor of its radius:
    - the Spy Drone, and the CIA's intelligence and China's satellite hacks;
    - Cash Hack and Cash Bounty;
    - Leaflet Drop;
    - Frenzy;
    - the EMP pulse;
    - the GPS Scrambler;
    - Sneak Attack;
    - the Spectre Gunship;
    - Cleanup Area;
    - Defector;
    - the Rebel ambush.
  - *Takes:* `SpyVisionSpecialPower`, `SpyVisionUpdate`, `GrantStealthBehavior`, `WeaponBonusUpdate`, `CashHackSpecialPower`, `CashBountyPower`, `LeafletDropBehavior`, `EMPUpdate`, `SpectreGunshipUpdate`, `SpectreGunshipDeploymentUpdate`, `CleanupAreaPower`, `DefectorSpecialPower`, `DemoralizeSpecialPower`, `FireWeaponPower`, `SpecialPowerCreate`, `SmartBombTargetHomingUpdate`; the 40 powers no `OCLSpecialPower` holds and the 9 of another list; the loss *Veterancy and generals*.

## Phase 4: the map

- **R19. Bridges.**
  - *End:*
    - units cross a bridge on its own layer and pass under it;
    - a bridge falls when its towers die;
    - a dozer rebuilds it.
  - *Takes:* `BridgeBehavior`, `BridgeTowerBehavior`, `BridgeScaffoldBehavior`, a pathing layer above the ground.
- **R20. Tech buildings and holes.**
  - *End:*
    - a captured Oil Derrick pays;
    - an Oil Refinery lowers costs;
    - a Hospital heals;
    - an Artillery Platform and a Reinforcement Pad serve their owner;
    - a GLA building leaves a hole that rebuilds it;
    - a supply warehouse is crippled as in the original.
  - *Takes:* `TechBuildingBehavior`, `RebuildHoleBehavior`, `RebuildHoleExposeDie`, `SupplyWarehouseCripplingBehavior`, `SupplyWarehouseCreate`, `SupplyCenterCreate`, the loss *Supply*.
- **R21. The original's pathfinder.**
  - *End:* units route as in the original:
    - whole cells must be clear;
    - fences block;
    - wide units take wide paths;
    - the ground flattens under a building.
  - *Takes:* the losses *Paths*, *The widest walkers*, *The ground under a building* and *The start*; the `navigation::zero_hour` pathfinding backend that [Generic modules are capabilities](../docs/design/09-zero-hour.md#decisions) names.
- **R22. Locomotion and physics.**
  - *End:*
    - hovers, thrusts and wings move by the original's physics;
    - a chassis rides, bounces, leans and tilts;
    - a wheeled attacker drives to aim;
    - a leg wanders.
  - *Takes:* the losses *Driving*, *A chassis*, *A turn in place* and *Range*; `WanderAIUpdate`, `PhysicsBehavior`'s forces, the physics capability planned in [Physics](../docs/design/04-capabilities/physics.md).
- **R23. Aircraft left.**
  - *End:*
    - jets fly their approach, afterburners, pitch and roll;
    - the Aurora drops its bomb;
    - the Comanche lands at its airfield;
    - the Helix takes its upgrades.
  - *Takes:* the losses *Jets* and *Helicopters*; `HeightDieUpdate`, `AnimationSteeringUpdate`.

## Phase 5: teams, lobby and the shell

- **R24. Teams and alliances.**
  - *End:*
    - a 2v2 or a 4v4 plays with teams the lobby sets;
    - allies share vision and do not fire on each other;
    - allies win together.
  - *Takes:* the loss *Alliances*; teams from the session's terms in [Games](../docs/design/04-capabilities/games.md), a result of winners and placements.
- **R25. The shell and the lobby.**
  - *End:* a player starts the client to a main menu and sets up a skirmish there, without a command line:
    - a map with its preview;
    - the slots' players and bots, their factions, colors, teams and starts;
    - money and options.
  - *End:* the player sets the game's options and sees the score screen at the end.
  - *Takes:* the original's `Shell` and `ScoreScreen` windows; the network's lobby over Nostr.
- **R26. The control bar and the HUD.**
  - *End:* the original's control bar:
    - its frame and art, with the minimap inside it;
    - button tooltips with descriptions;
    - the queue's clock;
    - the generals' powers' shortcut bar;
    - radar events and beacons;
    - chat;
    - the diplomacy screen.
  - *Takes:* the losses *The panel* and the HUD's part of *Veterancy and generals*; `BeaconClientUpdate`, `RadarUpdate`.

## Phase 6: presentation

- **R27. Effects left.**
  - *End:*
    - streak, volume and drawable particles;
    - wind;
    - tracers and lasers;
    - light pulses;
    - view shake;
    - terrain scorch;
    - effects at bones, such as a damaged building's smoke and fire;
    - veterancy effects;
    - a death that plays by its death type.
  - *Takes:* the losses *Particles and effects*, *Deaths* and *Wrecks*; `BoneFXDamage`, `BoneFXUpdate`, `TransitionDamageFX`, `AnimatedParticleSysBoneClientUpdate`, `InstantDeathBehavior`, `CreateObjectDie`, `DestroyDie`, `KeepObjectDie`, `UpgradeDie`, `DeletionUpdate`, `EnemyNearUpdate`, `BattleBusSlowDeathBehavior`.
- **R28. The world drawn.**
  - *End:*
    - water with its waves;
    - tread marks;
    - swaying props;
    - radius decals for guard and power cursors;
    - the terrain lit as the original lights it;
    - snow and weather.
  - *Takes:* the loss *Terrain light*; `WaveGuideUpdate`, `FloatUpdate`, `SwayClientUpdate`, `RadiusDecalUpdate`, the map's water areas.
- **R29. EVA and sound left.**
  - *End:*
    - EVA announces an attack, a lost unit, low power and a superweapon's detection and readiness;
    - units play their move, turret and ambient loops;
    - a sound under the shroud is silent;
    - events play their attack, decay, delay and low pass.
  - *Takes:* the loss *Sound*; the 168 sounds dropped under the shroud, 32 of an attack and decay, 11 of a low pass and 7 of a delay.

## Phase 7: the original's opponents

- **R30. The skirmish AI.**
  - *End:* bots play at the original's Easy, Medium, Hard and Brutal levels; they:
    - build from the original's build lists;
    - expand to new supplies;
    - garrison;
    - repair and rebuild;
    - research;
    - fire their powers;
    - attack in waves of teams.
  - *Takes:* *Bots that end a match of equals* and a bot that fires its powers, both planned in [Zero Hour](../docs/design/09-zero-hour.md); `AIData.ini`, the skirmish scripts' behaviors. It needs R16 to R18.

## Phase 8: beyond the skirmish

- **R31. Map scripts.**
  - *End:* a multiplayer map's own scripts run, such as triggers, areas, reinforcements and messages.
  - *Takes:* the map's `PlayerScriptsList` and `PolygonTriggers`, as Rhai or data of a capability, `CommandButtonHuntUpdate`.
- **R32. The campaign.**
  - *End:* a player plays the USA, China and GLA campaigns, with:
    - their objectives;
    - briefings;
    - cinematics;
    - campaign-only objects such as dams, railroads, prisons and the Baikonur launch.
  - *Takes:* the quests capability planned in [Quests](../docs/design/04-capabilities/quests.md); `DamDie`, `RailroadBehavior`, `RailedTransportAIUpdate`, `RailedTransportDockUpdate`, `PrisonBehavior`, `PrisonDockUpdate`, `POWTruckAIUpdate`, `POWTruckBehavior`, `CheckpointUpdate`, `BaikonurLaunchPower`, `FlightDeckBehavior`, `TensileFormationUpdate`, `PropagandaCenterBehavior`.
- **R33. Generals' Challenge.**
  - *End:* a player fights the challenge's generals in their order, with their maps, scripts and taunts.
  - *Takes:* the challenge's maps and its AI personalities. It needs R30 and R31.
- **R34. Saves and replays.**
  - *End:*
    - a player saves and loads a match;
    - a player watches a replay from the shell, with its speed and its view of each player.
  - *Takes:* the session's log, which a replay already plays; the shell of R25.

## Order

- **Phases 1 and 2 come first.** They change every match a player plays.
- **Phase 3 needs R16's delivery for its strikes.**
- **Phase 4's pathfinder, R21, replaces the routing every unit takes.** It stands after the mechanics, so its routes meet every unit kind they must carry.
- **Phase 5 can start at any point.** It touches the session and the client more than the sim.
- **Phase 7 waits for the powers**, as the original's AI fires them.
- **Phase 8 starts once a skirmish is whole.**
