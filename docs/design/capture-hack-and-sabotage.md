# Capture, hack and sabotage

A slice's proposal, R10 of [the roadmap](../../.notes/ROADMAP.md). At its end, a player of a Zero Hour skirmish sees:

- a Ranger, a Red Guard or a Rebel of the capture upgrade take an enemy building after 23 s beside it;
- the Black Lotus take a building, steal cash from a supply center and disable a vehicle;
- the Hacker disable a building while it hacks it;
- the Saboteur sabotage each kind of building it walks into;
- the Hijacker take an enemy vehicle;
- Jarmen Kell shoot a vehicle's pilot out, leaving the vehicle neutral for any infantry to take;
- the Missile Defender's laser lock fire its laser-guided missiles.

Its plan is `.notes/PLAN.md`'s R10. Its facts are [Zero Hour's capture, hack and sabotage](../research/zero-hour-capture-hack-and-sabotage.md). When the slice ends, its lasting decisions fold into `04-capabilities/interaction.md`, `04-capabilities/actions.md` and `09-zero-hour.md`, and this document goes.

## Decisions

### The special ability

- **A special ability is a cast.**
  - Its `StartAbilityRange` is the cast's range, which the unit walks into.
  - Its unpack and its preparation are the windup, which an order interrupts with nothing spent, as a command ends `SpecialAbilityUpdate`.
  - Its trigger is the resolve, whose checks run again, as `continuePreparation` checks its target each frame.
  - Its `ReloadTime` is the cooldown, spent at the resolve, as the capture's preparation restarts its recharge each frame.
  - A persistent ability's preparation again is its channel's tick (Persistence is a channel's tick).
  - Refused: a state machine of the ability's own, a second pipeline beside the casts' that every check would repeat.
- **The pack is the channel's wind-down.** An ability whose effect repeats packs as a hack does, as its channel's wind-down. An ability that triggers once packs no time: the unit is free as it triggers, where the original stands its `PackTime` more. Refused: a wind-down of every cast, which the engine holds only for a channel's cut, for a pause no rule reads.
- **Persistence is a channel's tick.**
  - An action's `on_channel_tick` is an effect list of its own, which each tick of its channel queues at its target before the hook of the same name, as `on_resolve` is.
  - A persistent ability triggers at its windup's end and again at each tick, its `PersistentPrepTime`.
  - Refused: a script of the rules package for each ability, a second route for what data says.

### Capture

- **A capture is an effect.**
  - `capture = {}` gives the unit it applies to the side its list acts for, its owner and team, by `change_side`, as `Object::defect` gives the original's to its capturer's team, and `ctx.capture(unit)` queues it from a script.
  - It does nothing to a unit that already holds that side.
  - It does nothing to a container of `capture`, which takes its riders' side (04-capabilities/interaction.md, A free building takes its riders' side), as the original's capture of a garrisonable building lets its riders out and stays.
  - Refused: an owner part of a capture beside the side, a second record of who holds the unit.
- **The import takes what a capture may target by tags.** A capture's targeting selects the enemies and the neutrals of `capturable`, of the tag `structure`, of no `immune_to_capture`, `constructing` or `holding`, as `canCaptureBuilding` refuses a building under construction and a garrison that holds riders; its resolve tests them again as a capture by the unit's team, a sale or a rider's entry would fail them. Refused: a test of the riders' stealth, as only a stealthed rider leaves the original's capture possible.

### Hack and steal

- **A hack disables for its time.** A hack applies the import's one modifier `hacked`, of the tag `disabled`, for its `EffectDuration`, by the modifier effect's own duration, as `setDisabledUntil(DISABLED_HACKED)` does, and the rules package's `disabled` blocks the unit's moves, attacks, casts, uses and production. The Hacker's targets are the enemies' structures of `capturable` or of `tech_building` and no `immune_to_capture`, the Black Lotus's vehicle hack the enemies' vehicles of no `aircraft` that are not in the air, and her steal the enemies' `cash_generator`s of `capturable` that are not under construction, as `ActionManager`'s tests of each hack read their kinds. Refused: a modifier of each duration, as the effect's duration already says it.
- **A steal moves money between players.**
  - `steal = { resource, amount }` takes the lesser of `amount` and what the player of the unit it applies to holds of `resource`, and gives it to the player its list acts for, as `triggerAbilityEffect` and `SabotageSupplyCenterCrateCollide` move cash.
  - Refused: a `resource` effect of a negative amount at the target and another at the caster, which cannot take only what the target holds.

### Sabotage, hijack and the pilot

- **A sabotage is a cast that spends its unit.** The Saboteur's sabotage is a cast at an enemy building within touch, a cell's 10 m as a rider reaches its container, of a kind one of its object's `Sabotage*CrateCollide` takes and neither under construction nor sold, each kind a tag of its `KindOf`. Its resolve:
  - runs a `first` of cases by the building's tags, one for each `Sabotage*CrateCollide` of its object: an outage, a hack, a `recharge = {}` that starts again the cooldown of each cast the building holds, as `startPowerRecharge` restarts its powers, a steal, or damage of its whole life;
  - then applies `remove = {}` to the saboteur, which leaves the match as the tick ends with no death, as a timed life ends and as `CrateCollide::onCollide` destroys its object once its behavior executes.

  Refused: a collision of the saboteur's own, which the engine's touch holds only for a pickup that takes its toucher; a death of the saboteur, which would leave a body and fire its death's effects.
- **A sabotage cuts its player's power.** `outage = { duration_ms }` makes the units of the player of the unit it applies to give no power until its end, the later of two, so a player that uses any is short, as `Energy::setPowerSabotagedTillFrame` does and as [OpenRA's `InfiltrateForPowerOutage`](https://github.com/OpenRA/OpenRA/blob/bleed/OpenRA.Mods.Cnc/Traits/Infiltration/InfiltrateForPowerOutage.cs) triggers its player's `PowerManager` outage. Refused: a modifier on each of the player's units, which a unit built during the outage would miss.
- **A hijack captures and spends its unit.** The Hijacker's hijack is a cast at an enemy vehicle within touch, of its module's kinds and none that no capture takes, neither an aircraft, a boat nor a drone, nor a transport that holds riders, which two targets say as one of no transport or one of no riders. Its resolve captures the vehicle and removes the hijacker, as `ConvertToHijackedVehicleCrateCollide` does for a vehicle that ejects no pilot. Refused: the hijacker hidden inside a vehicle that ejects a pilot, which needs a rider of a unit of no container, a loss.
- **A pilot's death leaves its vehicle to any infantry.**
  - Jarmen Kell's `FIRE_WEAPON` button is a cast of his `KILL_PILOT` weapon's range, pre-attack and clip's reload at an enemy vehicle neither a drone, airborne nor unmanned (`ActionManager::canSnipeVehicle`). Its resolve captures the vehicle for the neutral team, `capture = { team }`, and applies the modifier `unmanned`, of the tags `disabled` and `unmanned`, held until it is taken, as `ActiveBody::attemptDamage` makes a vehicle `DISABLED_UNMANNED` on the neutral player's team. Refused: an attack of no damage whose `on_hit` does it, which needs an order to fire one slot's weapon once, `setWeaponLock(LOCKED_TEMPORARILY)`, for a weapon no source chooses; a cast of the same range, windup and reload fires it as that order does, and other `FIRE_WEAPON` buttons, whose weapons deal damage, a ground point or a detonation, drop, a loss.
  - A vehicle's `use`, which any infantry runs while it holds `unmanned`, its `open`, captures the vehicle for its user, purges the modifier and removes the user, as `PhysicsBehavior::onCollide` does.
  - Refused: a crew capability, which no other game needs.

### The laser lock

- **A laser lock is an assist of the unit's own.** The Missile Defender's ability is a cast at an enemy vehicle whose `attack` effect holds its `SECONDARY` slot's lock, under which the slot's weapon, which no source chooses, fires alone, as `triggerAbilityEffect` locks `SECONDARY_WEAPON` and attacks (04-capabilities/combat.md, An ability may give its unit a target). Its persistence, which repeats the lock each 500 ms, goes, as the target holds until it dies or an order comes. A type whose switch or assist locks its slots, or of no weapon the game defines in the slot, drops the button. Refused: a weapon the effect names, a choice of weapon beside the tags'.

## Losses

- **A pack after a trigger.** An ability that triggers once packs no time.
- **Experience by trigger.** `AwardXPForTriggering` and `SkillPointsForTriggering` give nothing.
- **A laser lock's abort range.** A laser lock holds its target at any distance, where the original ends its ability past `AbilityAbortRange`.
- **A capture's flash and sounds.** A building being captured does not flash its capturer's color, and no ability plays its sounds or its binary stream.
- **A hijacker inside.** A hijacker is spent as it takes a vehicle and does not come out as the vehicle dies; the vehicle keeps its own vision, neither unit takes the other's veterancy, and an enemy's hijacker may take the vehicle back, which `OBJECT_STATUS_HIJACKED` refuses while the hijacker rides it.
- **A bike's rider.** A pilot sniper's shot at a bike makes it unmanned as any vehicle, where the original kills a standing bike's rider and a moving bike.
- **A capture of a container that holds riders.** A capture refuses any container that holds riders, where the original refuses only a garrison and lets a transport's riders out as it changes side (`TransportContain::onCapture`).
- **Booby traps and charges.** A capture triggers no booby trap, which R11 holds.
- **A disabled plant's power.** A hacked power plant still gives its power, where the original's gives none while it is disabled.
- **A sabotage's leftovers.** A sabotage of a supply drop zone does not restart its drop's timer, and one of an internet center disables the building and not the hackers inside.

## Checks

Each check states exact values, hand-computed in its test.

- **Capture.** A capture resolves after its windup and gives its target the caster's owner and team; one at a unit of its side, or at a container of `capture`, changes nothing; a script's `ctx.capture` does the same.
- **Channel list.** A channel of ticks of 3 queues its `on_channel_tick` list at its target at each tick, before its hook.
- **Steal.** A steal of 1000 from a player of 600 moves 600; of 1000 from one of 5000 moves 1000.
- **Sabotage.** A saboteur's sabotage of each kind of building applies its case and spends the saboteur.
- **Hijack and pilot.** A hijack gives the vehicle to the hijacker's side and spends the hijacker; a pilot's shot leaves the vehicle neutral and unmanned, which an infantry's use takes for its player.
- **Laser lock.** A laser lock attacks its target with the locked weapon until its target dies.
- **Import.** The Ranger's, the Black Lotus's, the Hacker's and the Missile Defender's abilities, the Saboteur's sabotages, the Hijacker's hijack and Kell's pilot rifle convert with their times, ranges and targets.
- **Zero Hour's check.** A play on Tournament Desert: a Ranger of the capture upgrade captures China's barracks; a Black Lotus steals cash; a Hijacker takes a Crusader.
