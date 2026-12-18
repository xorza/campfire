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

## Phase 4: the map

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
  - *Takes:* the losses *Paths*, *The widest walkers*, *The ground under a building* and *The start*; a docker's drive through its dock's body from `DockStart` to `DockEnd`, of the loss *Supply*; the `navigation::zero_hour` pathfinding backend that [Generic modules are capabilities](../docs/design/09-zero-hour.md#decisions) names.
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
- **R25a. Windows and the score screen.**
  - *End:* at a match's end, the client shows the original's score screen, its art and labels, each player's result and the stats the original counts, until the player leaves.
  - *Takes:* the original's window layouts, imported as data the client draws, which the shell and the control bar then draw too; the `ScoreScreen` window and the original's `ScoreKeeper`; a result of winners and placements, of R24's *Takes*.
- **R25b. The shell.**
  - *End:* a player starts the client to a main menu and sets up a skirmish there, without a command line:
    - a map with its preview;
    - the slots' players and bots, their factions, colors, teams and starts;
    - money and options.
  - *End:* the player sets the game's options, plays, and returns to the main menu from the score screen.
  - *Takes:* the original's `Shell` windows; a client that opens its session from its own menu; a unit drawn in its owner's slot's color, as allies of R24 share their team's.
- **R25c. The online lobby.**
  - *End:* a host's session is listed over Nostr; another player finds it in the client's lobby, joins and plays.
  - *Takes:* the network's lobby over Nostr, and the original's LAN lobby windows its lobby draws.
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
    - the effects a unit's damage plays at its bones, `BoneFXUpdate`'s;
    - veterancy effects;
    - a death that plays by its death type.
  - *Takes:* the losses *Particles and effects*, *Deaths* and *Wrecks*; `BoneFXDamage`, `BoneFXUpdate`, `TransitionDamageFX`, `InstantDeathBehavior`, `CreateObjectDie`, `DestroyDie`, `KeepObjectDie`, `UpgradeDie`, `DeletionUpdate`, `EnemyNearUpdate`, `BattleBusSlowDeathBehavior`.
- **R28. The world drawn.**
  - *End:*
    - water, which ground units go round and cross by its bridges, and boats that rock on it;
    - tread marks;
    - swaying props;
    - radius decals for guard and power cursors;
    - the terrain lit as the original lights it;
    - snow and weather.
  - *Takes:* the loss *Terrain light*; `FloatUpdate`, `SwayClientUpdate`, `RadiusDecalUpdate`, the map's water areas.
- **R29. EVA and sound left.**
  - *End:*
    - EVA announces an attack, a lost unit, low power and a superweapon's detection and readiness;
    - units play their move, turret and ambient loops;
    - a sound under the shroud is silent;
    - events play their attack, decay, delay and low pass.
  - *Takes:* the loss *Sound*; the 168 sounds dropped under the shroud, 32 of an attack and decay, 11 of a low pass and 7 of a delay; the jets' afterburners' sound, of the loss *Jets*.

## Phase 7: the original's opponents

- **R30. The skirmish AI.**
  - *End:* bots play at the original's Easy, Medium, Hard and Brutal levels; they:
    - build from the original's build lists;
    - expand to new supplies;
    - garrison;
    - repair and rebuild, a broken bridge by its scaffolds among them;
    - research;
    - fire their powers;
    - attack in waves of teams.
  - *Takes:* *Bots that end a match of equals* and a bot that fires its powers, both planned in [Zero Hour](../docs/design/09-zero-hour.md); `AIData.ini`, the skirmish scripts' behaviors; `BridgeScaffoldBehavior` and the repair of a bridge, which only the AI and the scripts order ([Repair](../docs/research/zero-hour-bridges.md#repair)); a computer player's gatherer's doubled scan, `getWarehouseScanDistance`, planned in [Zero Hour](../docs/design/09-zero-hour.md). It needs R16 to R18.

## Phase 8: beyond the skirmish

- **R31. Map scripts.**
  - *End:* a multiplayer map's own scripts run, such as triggers, areas, reinforcements and messages.
  - *Takes:* the map's `PlayerScriptsList` and `PolygonTriggers`, as Rhai or data of a capability, `CommandButtonHuntUpdate`, `SpecialPowerCompletionDie`, which tells the scripts a power's object died; `WaveGuideUpdate`, a wave a script sets off.
- **R32. The campaign.**
  - *End:* a player plays the USA, China and GLA campaigns, with:
    - their objectives;
    - briefings;
    - cinematics;
    - campaign-only objects such as dams, railroads, prisons and the Baikonur launch.
  - *Takes:* the quests capability planned in [Quests](../docs/design/04-capabilities/quests.md); a carrier's deck, of the loss *Jets*; `DamDie`, `RailroadBehavior`, `RailedTransportAIUpdate`, `RailedTransportDockUpdate`, `PrisonBehavior`, `PrisonDockUpdate`, `POWTruckAIUpdate`, `POWTruckBehavior`, `CheckpointUpdate`, `BaikonurLaunchPower`, `FlightDeckBehavior`, `TensileFormationUpdate`, `PropagandaCenterBehavior`; the battleships' `FireWeaponPower`.
- **R33. Generals' Challenge.**
  - *End:* a player fights the challenge's generals in their order, with their maps, scripts and taunts.
  - *Takes:* the challenge's maps and its AI personalities. It needs R30 and R31.
- **R34. Saves and replays.**
  - *End:*
    - a player saves and loads a match;
    - a player watches a replay from the shell, with its speed and its view of each player.
  - *Takes:* the session's log, which a replay already plays; the shell of R25.

## Order

- **Phase 4's pathfinder, R21, replaces the routing every unit takes.** It stands after the mechanics, so its routes meet every unit kind they must carry.
- **Phase 5 can start at any point.** It touches the session and the client more than the sim.
- **Phase 7 waits for the powers**, as the original's AI fires them.
- **Phase 8 starts once a skirmish is whole.**
