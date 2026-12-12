# Stealth and detection

A slice's proposal, R5 of [the roadmap](../../.notes/ROADMAP.md). At its end, a player of a Zero Hour skirmish sees:

- GLA's Jarmen Kell, America's Colonel Burton and Pathfinder, China's Black Lotus and Listening Outpost, and the Rebels and Stinger Sites camouflage reaches, stand hidden from their enemies once still or quiet for their delay, drawn translucent to their own player;
- a hidden unit that fires, or that its break forbids, shows itself until its delay passes again;
- a detector, the Listening Outpost, the Radar Van, the Sentry Drone, the Patriot battery, the Gattling Cannon, the Stinger soldier and the tunnel network among them, shows a hidden enemy within its detection range to its player, who can shoot it.

Its plan is `.notes/PLAN.md`'s R5; its facts are [Zero Hour's stealth and detection](../research/zero-hour-stealth.md). When the slice ends, its lasting decisions fold into `04-capabilities/vision.md`, `02-engine-core.md` and `09-zero-hour.md`, and this document goes.

What the roadmap's R5 named and this slice leaves: the GPS Scrambler's area comes with its power in R18, which lists it, and the Radar Van's scan with the scans of R6; the Bomb Truck's disguise and the dozers' and workers' detection of mines go to R11, the Strategy Center's detection by a battle plan to R12, and the Combat Bike's stealth by its rider to R14.

## Decisions

### Stealth

- **A type may hide.** A unit type's `stealth = { delay_ms, breaks, speed_max, requires }` makes its units hide from their enemies while no break has held for `delay_ms`, counted from the unit's spawn too, as Zero Hour's `StealthUpdate` counts `StealthDelay` from the object's creation and from each frame it may not stealth, and OpenRA's `Cloak` its `InitialDelay` and `CloakDelay`. Refused: a script's toggle each tick, which every game of stealth would write again.
- **A hidden unit holds the engine tag `stealthed`.** The vision module declares it, of the property `hidden`, and its stealth pass gives it while the unit hides, so the rule of hidden units already in place decides who sees it and who may target it (04-capabilities/vision.md, Detection as Dota 2's true sight and StarCraft II's detectors), and a filter or a look may test it, as OpenRA's `CloakedCondition`. Refused: a mode tag that the type names, which each game would declare alike; a modifier, a stat pass and an application for one flag.
- **The breaks.** `attack`, an attack under way, aiming or firing, as `ATTACKING` tests `IS_FIRING_WEAPON`; `fire`, a shot of any weapon in this tick or the last, as `FIRING_PRIMARY`; `cast`, a cast under way, as `USING_ABILITY`; `damage`, a strike in this tick or the last, as `TAKING_DAMAGE` and OpenRA's `Damage`; `move`, a step longer than `speed_max` a second, as `MOVING` and `MoveThresholdSpeed`; `riders`, a rider firing from the unit, as `RIDERS_ATTACKING`. Refused: OpenRA's move, a change of cell, where Zero Hour tests a speed each frame.
- **A break comes by a contract.** The units module's `Exposure` holds the last tick each break held, on the units of a stealth alone; actions writes `attack`, `fire` and `cast` as it runs them, combat `damage` as it strikes, interaction `riders` as a rider fires, and vision reads it, as no capability writes another's state (02-engine-core.md, Structural rules). Refused: vision depending on actions, combat and interaction, a layer below them; an event for each shot, a send on the hot path for each unit of no stealth.
- **A stealth may need tags.** `requires` names tags its unit holds to hide, as an object of `InnateStealth = No` waits for its upgrade's `OBJECT_STATUS_CAN_STEALTH`, and OpenRA's `Cloak` its `RequiresCondition`.

### Detection

- **A detector has its own range.** A type's `vision.detect_range` is how far its unit detects when its tags detect, its sight range when none, as Zero Hour's `DetectionRange` and OpenRA's `DetectCloaked.Range` are their own. A hidden unit is seen by a group that both sees and detects a cell it stands in, so a range past the sight shows nothing the group does not see, as a detected object stays under a player's shroud. Refused: detection within sight alone, which shows the Listening Outpost's 300 within its vision only.
- **Detection is its group's.** A detection shows a hidden unit to the detector's group alone, as OpenRA's and StarCraft II's do; Zero Hour's `DETECTED`, one status every player reads, is a loss.
- **Detection holds each stage.** Each Vision stage counts it, as it counts sight, where a Zero Hour detector looks every `DetectionRate`, 500 ms or 900 ms, and marks for that long and a frame: a loss of up to that rate in when a detection starts and ends.

### The client

- **A hidden unit draws translucent.** A unit that holds a tag of the property `hidden` draws at half opacity to every player who sees it, its own and its detectors', as OpenRA draws a cloaked actor at `CloakedAlpha` 0.55. Zero Hour's pulse from `FriendlyOpacityMin` to `FriendlyOpacityMax`, and its heat vision of a detected object, are losses.

### Zero Hour

- **A `StealthUpdate` is a stealth.** Its `StealthDelay` is the delay, its `MoveThresholdSpeed` the most speed, and its `StealthForbiddenConditions` the breaks, `FIRING_PRIMARY`, `FIRING_SECONDARY` and `FIRING_TERTIARY` each `fire`; one of `NO_BLACK_MARKET`, of `DisguisesAsTeam`, of `UseRiderStealth`, of a `RequiredStatus` or a `ForbiddenStatus` is dropped with its cause.
- **Camouflage is a tag.** An object of `InnateStealth = No` requires the tag `can_stealth`, which each of its `StealthUpgrade`s grants by its upgrade, as the import gives other upgrades' tags.
- **A `StealthDetectorUpdate` detects.** Its object holds the tag `detector`, of the property `detects`, and its `DetectionRange` is the type's detection range; one of `ExtraRequiredKindOf`, of `InitiallyDisabled`, or of `CanDetectWhileContained` is dropped with its cause.

## Losses

- **A shot of another slot.** A unit whose stealth breaks on its primary weapon's shot shows itself on any weapon's.
- **A reveal's wake.** `OrderIdleEnemiesToAttackMeUponReveal` wakes no idle enemy, which attacks the revealed unit as its scan finds it.
- **A hint.** `HintDetectableConditions` flashes nothing to the enemies.

## Checks

Each check states exact values, hand-computed in its test.

- **Stealth.** A unit of a stealth of 2,000 ms spawns seen by its enemies, hides 60 ticks later at 30 ticks a second, shows itself the tick it fires, a step past its `speed_max`, a strike or a cast, each by its break alone, and hides again 60 ticks after the break's last; one of a break it does not list stays hidden; one short of a required tag never hides.
- **Detection.** A detector of `detect_range` 300 and sight 400 shows a hidden enemy at 290 to its group and not at 310, and to no other group; one of sight 200 shows none at 250.
- **Import.** The Jarmen Kell's, the Pathfinder's and the camouflaged Rebel's stealth, the Listening Outpost's detection and range, and each dropped module with its cause.
- **Zero Hour's check.** A play on Tournament Desert: GLA's Jarmen Kell stands hidden from America's Ranger, which does not fire at it, until a Sentry Drone comes within its detection range, and the Ranger then kills him.
