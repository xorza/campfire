# Stealth and detection

A slice's proposal, R5 of [the roadmap](../../.notes/ROADMAP.md). At its end, a player of a Zero Hour skirmish sees:

- GLA's Jarmen Kell, America's Colonel Burton and Pathfinder, China's Black Lotus and Listening Outpost, and the Rebels and Stinger Sites camouflage reaches, stand hidden from their enemies once still or quiet for their delay, drawn translucent to their own player;
- a hidden unit that fires, or that its break forbids, shows itself until its delay passes again;
- a detector, the Listening Outpost, the Radar Van, the Sentry Drone, the Patriot battery, the Gattling Cannon, the Stinger soldier and the tunnel network among them, shows a hidden enemy within its detection range to its player, who can shoot it.

Its plan is `.notes/PLAN.md`'s R5; its facts are [Zero Hour's stealth and detection](../research/zero-hour-stealth.md). When the slice ends, its lasting decisions fold into `04-capabilities/vision.md`, `02-engine-core.md` and `09-zero-hour.md`, and this document goes.

What the roadmap's R5 named and this slice leaves: the GPS Scrambler's area comes with its power in R18, which lists it, and the Radar Van's scan with the scans of R6; the Bomb Truck's disguise and the dozers' and workers' detection of mines go to R11, the Strategy Center's detection by a battle plan to R12, and the Combat Bike's stealth by its rider to R14.

## Decisions

### Stealth

- **A type may hide.** A unit type's `stealth = { delay_ms, breaks, speed_max, requires }` makes its units hide from their enemies once no break has held for `delay_ms`, counted from the last tick one held and from the unit's spawn, as Zero Hour's `StealthUpdate` counts `StealthDelay` from the object's creation and from each frame it may not stealth, and OpenRA's `Cloak` its `InitialDelay` and `CloakDelay`. Refused: a script's toggle each tick, which every game of stealth would write again.
- **A hiding unit holds an engine tag.** The vision module declares `hiding`, of the property `hidden`, and its stealth pass gives it while the unit hides, so the rule of hidden units already in place decides who sees it and who may target it (04-capabilities/vision.md, Detection as Dota 2's true sight and StarCraft II's detectors), and a filter or a look may test it, as OpenRA's `CloakedCondition`. Refused: a mode tag that the type names, which each game would declare alike; a modifier, a stat pass and an application for one flag.
- **The breaks.** `attack`, a target its attacks aim at, from the approach on, as `ATTACKING` tests `IS_FIRING_WEAPON`, which Zero Hour holds "while aggressive (includes approaching)"; `fire`, a shot of any weapon, in its tick and the next, as `FIRING_PRIMARY` tests the last shot against the frame before; `cast`, a cast started, charging or channeling, as `USING_ABILITY`; `damage`, a strike that takes life, in its tick and the next, as `TAKING_DAMAGE` and OpenRA's `Damage`; `move`, a step past `speed_max` a second, as `MOVING` and `MoveThresholdSpeed`; `riders`, a rider that fires from the unit aiming at a target, as `RIDERS_ATTACKING`. Refused: OpenRA's move, a change of cell, where Zero Hour tests a speed each frame.
- **A break comes by a contract.** What vision cannot read below it comes by the units module's `BreakTicks`, on the units of a stealth alone: combat writes the tick of a strike as it deals it, and of a shot after its strikes, from the server's list of the units that fired, as the strike's system is shared with a predicting client, which reads no state of the server's alone, not even to test that a unit holds it; interaction writes the tick a rider attacks from its container; vision reads the attack and the cast from the actions' progress, a crate below it, and the step from where its own pass last found the unit, as no capability writes another's state (02-engine-core.md, Structural rules). Refused: `DamageHits`, which holds only a strike of a source, where Zero Hour's `TAKING_DAMAGE` counts any; an event for each shot, an observer's run for each unit of no stealth.
- **A stealth may need tags.** `requires`, a filter of tags, holds while its unit may hide, as an object of `InnateStealth = No` waits for its upgrade's `OBJECT_STATUS_CAN_STEALTH`, and OpenRA's `Cloak` its `RequiresCondition`; each tick it fails is a tick a break held.
- **The pass runs in Mode.** The stealth's pass runs after the tick's strikes and damage, so the units' tags derive again before Vision reads them and a break shows a unit in its own tick. Refused: a pass in Vision, whose tags would derive a tick late.

### Detection

- **A detector has its own range.** A type's `vision.detect_range` is how far its unit detects when its tags detect, its sight range when none, as Zero Hour's `DetectionRange` and OpenRA's `DetectCloaked.Range` are their own. A hidden unit is seen by a group that both sees and detects a cell it stands in, so a range past the sight shows nothing the group does not see, as a detected object stays under a player's shroud. Refused: detection within sight alone, which shows the Listening Outpost's 300 within its vision only.
- **Detection is its group's.** A detection shows a hidden unit to the detector's group alone, as OpenRA's and StarCraft II's do; Zero Hour's `DETECTED`, one status every player reads, is a loss.
- **Detection holds each stage.** Each Vision stage counts it, as it counts sight, where a Zero Hour detector looks every `DetectionRate`, 500 ms or 900 ms, and marks for that long and a frame: a loss of up to that rate in when a detection starts and ends.

### The client

- **A hiding unit draws translucent.** A unit that holds `hiding` draws at half opacity to every player who sees it, its own and its detectors', as OpenRA draws a cloaked actor at `CloakedAlpha` 0.55: every other pixel of it, in a checkerboard, by a bit of its meshes' tag, as Godot's `DISTANCE_FADE_PIXEL_DITHER` fades a material that stays opaque. Refused: a blended copy of each of its materials, which Bevy's transparent phase orders by mesh, so a model's parts would show through one another and blend in the wrong order with the effects around it. Zero Hour's pulse from `FriendlyOpacityMin` to `FriendlyOpacityMax`, and its heat vision of a detected object, are losses.

### Zero Hour

- **A `StealthUpdate` is a stealth.** Its `StealthDelay` is the delay, 0 when absent, as the game's default of `UINT_MAX` frames wraps the frame it adds to, its `MoveThresholdSpeed` the most speed, and its `StealthForbiddenConditions` the breaks, `FIRING_PRIMARY`, `FIRING_SECONDARY` and `FIRING_TERTIARY` each `fire`; one of `NO_BLACK_MARKET`, of `DisguisesAsTeam`, of `UseRiderStealth`, of a `RequiredStatus` or a `ForbiddenStatus`, or of `GrantedBySpecialPower` is dropped with its cause.
- **Camouflage is a tag.** An object of `InnateStealth = No` requires the tag `can_stealth`, which each of its `StealthUpgrade`s grants by its upgrade, as the import gives other upgrades' tags.
- **A `StealthDetectorUpdate` detects.** Its object holds the tag `detector`, of the property `detects`, and its `DetectionRange` is the type's detection range; one of `ExtraRequiredKindOf`, of `InitiallyDisabled`, or of `CanDetectWhileContained` is dropped with its cause.

## Losses

- **A shot of another slot.** A unit whose stealth breaks on its primary weapon's shot shows itself on any weapon's.
- **A reveal's wake.** `OrderIdleEnemiesToAttackMeUponReveal` wakes no idle enemy, which attacks the revealed unit as its scan finds it.
- **A hint.** `HintDetectableConditions` flashes nothing to the enemies.
- **A detector in a garrison.** A detector detects from a garrison as its riders see from it, where Zero Hour's `CanDetectWhileGarrisoned` is off on every detector.

## Checks

Each check states exact values, hand-computed in its test.

- **Stealth.** A unit of a stealth of 3 ticks spawns seen by its enemies and hides 3 ticks later; a step past its most, a shot, a strike and a rider's attack each show it, the shot and the strike through the next tick, and it hides 3 ticks after; one of a break it does not list stays hidden; one that lacks a required tag hides 3 ticks after it gains it; an aim and a started cast are the attack's and the cast's breaks.
- **Detection.** Of a hidden enemy 5.5 m off, a detector that sees 6 m and detects 4 shows nothing, one that detects 9 shows it to its group alone, and one that sees 3 m and detects 9 shows nothing.
- **Import.** A hero's, a scout's, a camouflaged rebel's and an outpost's stealth, the outpost's detection within its range and a jet's within its sight, the camouflage's tag, and each dropped module with its cause.
- **Zero Hour's check.** A play on Tournament Desert: GLA's Jarmen Kell stands hidden from America's Ranger, which does not fire at it, until a Sentry Drone comes within its detection range, and the Ranger then kills him.
