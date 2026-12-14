# Issues

The issue log: every open problem of the project, under the step it waits for. The rules are in [AGENTS.md](../AGENTS.md#issue-log).

## Decide

- **Combat.** A pulse spawns nothing, so the Particle Cannon's beam leaves none of its `ParticleUplinkCannonTrailRemnant`s, which burn where each pulse fell; the options are a pulse's spawn of a unit type at its shot's point, or a spawn of the driven unit's own each step of its drive.
- **Zero Hour check.** No play casts a strike from the air: each needs a general's rank of 3 or 5, which a play reaches only by its kills, as a skirmish of the original starts every player at rank 1 and only a campaign or a map script adds rank; the options are a play that earns the rank by kills, or a rank a map's script grants once R31 runs them.

## Research

- **Combat.** An ambulance's `CleanupHazardUpdate` does not import, so it clears no toxin or radiation field.
- **Combat.** An object of a `HighlanderBody` or an `ImmortalBody` imports with no life, so Zero Hour's trees take no damage and flame never sets them aflame, and their `FireSpreadUpdate` and `FireWeaponCollide` do not import.
- **Combat.** A weapon of no projectile that scatters, by its `ScatterRadius` or `ScatterRadiusVsInfantry`, drops, so the Laser General's Crusader and Paladin, of `Lazr_CrusaderTankGun` and `Lazr_PaladinTankGun`, and its Patriot battery's ground weapon import unarmed.
- **Combat.** The Dragon Tank's fire wall, a `FIRE_WEAPON` button of its secondary weapon, whose detonations create a `FireWallSegment` of a `LIKE_EXISTING` disposition, an `ImmortalBody`, a `DeletionUpdate` and a `WanderAIUpdate`, does not import.
- **Client.** A received unit's drawing takes as its velocity the step to its new spot over one tick, however many ticks the receipt spans: a spectator of a local match run fast by the game tools, as `sim_run` to a tick, draws moving vehicles at hundreds of metres a second, and their chassis kicks stand a Crusader on its end or roll a dozer on its side, tilted still after they stop.
- **Game tools.** `game_start` of the client with `local --data target/il21-data … target/zh-check/game`, paths relative to `source/` as its description gives them, ends at once with "the client does not start" and no cause, where the same paths made absolute start the match, and the same relative command in a shell from `source/` starts it too.
- **Import.** A combat cycle ridden by a Terrorist sets off no bomb as it dies: its `FireWeaponWhenDeadBehavior` of `RequiredStatus = STATUS_RIDER5`, the status the rider gives, drops, as a death action tests no tag.
- **Import.** A power that orders its building's weapon under a slot's lock, the Scud Storm's attack or the Missile Defender's laser lock, converts whether or not the building's weapon of that slot converts, as the production import, which makes the power, runs before the combat import, which drops the weapon: a building whose weapon drops holds a cast that fires nothing.
- **Import.** A power of a `SharedSyncedTimer` and a `PublicTimer`, the Carpet Bomb's, the Napalm Strike's and the Black Market Nuke's, shows its timer to no player, as only a unit's cooldown is public.
- **Import.** A slow death's `ExemptStatus` is not read, so a slow death that the original skips for its status, as a demo trap's `ExemptStatus = UNDER_CONSTRUCTION`, still fires its phase weapons as a death action, which tests no status.
- **Interaction.** Under `cargo zero-hour --record`, the state copy that follows a match misses a write to `interaction.riding`: the entry play fails after tick 1, and the drop zone play after the tick its first crate leaves its parachute.
- **Navigation.** America's start dozer on Tournament Desert's base start, at (1004.8, −475.9) by its command center, ordered to repair the barracks at (874.8, −583.6), drives 10 m and arrives short at (995, −495), where no route leaves the buildings round it; ordered to (1007.8, −1243.2) by the map's middle, it stops at (1005, −495), and the dozers its command center trained, at (944.8, −395.9) and (894.8, −395.9), take no goal at all.
- **Navigation.** China's Nuke Cannon, trained by its war factory on Tournament Desert's base start, leaves the factory to (985, −2295), and ordered to (1007.8, −1343.2) by the map's middle, takes a step and stops, with no route out of the buildings round it.
- **Navigation.** Two Crusaders ordered in one tick from America's base start on Tournament Desert to points 40 m or 100 m apart west of the map's middle: the second stops at a cell's center 32 m short of its goal, while ordered alone it stands at its goal.
- **Navigation.** Riders that leave a container to one end part as any crowd at one goal parts, up to about 20 m from it: the Red Guards a Troop Crawler lets out by its three exit paths on Tournament Desert stand over some 60 m by 70 m, so the first is in no horde, where Zero Hour's pathfinder gives each the free cell nearest the end and all eight stand in a horde.
- **Navigation.** A Red Guard ordered into a Helix that relocates to land as the Guards come, on Tournament Desert by China's command center, walks a route asked to the Helix in flight, arrives at (1035, −1995), 43.6 m from where it landed, and its entry drops, while a route asked from there to the landed Helix ends 8.6 m from it; it came with each rider given a place of its own by its crawler's exit ends.
- **Orders.** A type that builds or gathers takes no idle scan, as its loops stand its unit idle between their steps, so Zero Hour's dozers and workers clear no mine while idle and their `Command_DisarmMinesAtPosition` drops.
- **Orders.** `AttackMove::walk_on` runs on the server alone, while `AttackMove` is sent predicted: a predicting client keeps an attack-move the server ended.
- **Production.** GLA's second start worker on Tournament Desert's base start as player 1, ordered to build a barracks or a fake barracks at (1107, −1344) by the map's middle, takes the order, drops none and starts nothing, standing idle for good, where the same order at (1000, −950), south of its base, builds; the cause, a place its building may not stand or one its player has not seen, is not known, and a refused build counts no drop.
- **Sim.** `sim_update::tests::a_warning_of_bevy_fails_the_log_check` fails when `cargo xtask test --in campfire-sim` runs it, its warning raising no failure, and passes in the full `cargo xtask test`.
- **Stats.** A player modifier that a modifier's `player` gives reaches the player's units a tick after a modifier's `expire_action` applies the giver, as a battle plan's bonuses reach the Crusader of the Zero Hour check's battle plan play a tick after its strategy center holds the plan, where a cast's giver reaches them in its tick, as the plan's paralysis does.
- **Stats.** A modifier that starts after the tick's run of the modifiers' starts casts its start action in the next tick, so an upgrade's unpause restarts its power a tick after the research, as the Zero Hour check's capture play measures 15033 ms from the research to the Ranger's capture, where the original's upgrade module runs in the research's frame.

## Ready

- **Actions.** A pickup, crush, interval or start action loads with a delivery, which none of its casts sets out: only a death's and a drop's do.
- **Client.** The gauged HUD's cooldown gauge reads a slot's ready tick and not its wait, so the gauge of a cooldown that waits while its action is blocked fills on through the block, and steps back as it ends.
- **Import.** The heal import's healed kinds (`HealImport`'s filter of a mask) and the combat import's point defense targets (`CombatImport::defense_targets`) each turn a `KindOf` mask into tags by their own walk of `RulesNames::kind_tags`, beside `RulesNames::mask_tags`.
- **Navigation.** A crusher crushes no static body: a wall, a sandbag pile or a news stand its crush selects parts it and brakes it, where Zero Hour's crusher drives over them.
- **Navigation.** A flier spawned at its height holds neither `air_target` nor `on_wings` until the flight pass of its first tick ends, so in that tick it is no air target and a winged one stands still in the air.
- **Testing.** The tests of `campfire-test-packages` call `ModePackages::tag_names`, an `internals` item of `campfire-package`, whose dependency there enables no `internals`, so `cargo xtask test --in campfire-test-packages` fails to build them while the gate's unified features pass.
- **Testing.** No test mode installs every capability, so `every_order_each_mode_relies_on_in_each_role_is_stated` checks no pair of systems of two capabilities that no one test mode holds together: the order production's `Finish` needed against vision's `Hide` showed first in the Zero Hour check.

