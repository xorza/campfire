# Zero Hour's stealth and detection

Read on 2026-12-12 from GeneralsX's `GeneralsMD/Code/GameEngine` (`StealthUpdate`, `StealthDetectorUpdate`, `GrantStealthBehavior`, `StealthUpgrade`) and the shipped `INIZH.big`'s `Data\INI\Object`, and from OpenRA's `Cloak.cs` and `DetectCloaked.cs` on its `bleed` branch.

## Stealth

- **A module of each stealthy object.** 132 objects hold a `StealthUpdate`, among them 26 of `InnateStealth = No`, which stealth only once a `StealthUpgrade` or a grant gives them `OBJECT_STATUS_CAN_STEALTH`.
- **When it stealths.** `StealthUpdate::update` sets `OBJECT_STATUS_STEALTHED` each frame `allowedToStealth` holds and `StealthDelay` has passed since it last did not, and clears it, pushing that frame `StealthDelay` ahead, each frame it does not. The delay also runs from the object's creation (`m_stealthAllowedFrame` starts at the creation frame plus the delay).
- **What forbids it.** `StealthForbiddenConditions`, a set of: `ATTACKING`, the object's `IS_FIRING_WEAPON` status, which its attack state holds as it aims and fires; `MOVING`, a speed above `MoveThresholdSpeed`; `USING_ABILITY`; `FIRING_PRIMARY`, `FIRING_SECONDARY`, `FIRING_TERTIARY`, a shot of that slot in this frame or the last; `TAKING_DAMAGE`, damage in this frame or the last; `RIDERS_ATTACKING`, a rider that fires from it; `NO_BLACK_MARKET`. Besides, a rider of a container that is no garrison never stealths, and `RequiredStatus` and `ForbiddenStatus` test statuses.
- **The sets the install uses.** `FIRING_PRIMARY` 23; `ATTACKING USING_ABILITY TAKING_DAMAGE` 18, the camouflaged buildings; none 21; `ATTACKING USING_ABILITY` 13, the camouflaged Rebels and Stingers; `ATTACKING` 11; `MOVING` 10; `USING_ABILITY` 7; `FIRING_PRIMARY MOVING` 6; `MOVING RIDERS_ATTACKING` 4, the Listening Outposts; `FIRING_PRIMARY ATTACKING USING_ABILITY` 2. None uses `NO_BLACK_MARKET`, `RequiredStatus` or `ForbiddenStatus`.
- **The delays.** `StealthDelay` 2,500 ms on 41 modules, 2,000 on 41, 1,500 on 8, 500 on 5, and 0 or 1 frame on 29; `MoveThresholdSpeed` 3 on 28.
- **The other fields.** `DisguisesAsTeam`, the Bomb Truck's disguise, on 6; `UseRiderStealth`, a Combat Bike stealthed by its rider's module, on 8; `OrderIdleEnemiesToAttackMeUponReveal` on 118, which wakes each idle enemy within its own vision range to attack as the object is detected; `FriendlyOpacityMin` and `FriendlyOpacityMax`, 50 % to 100 % on most, the pulse its own player sees it at; `HintDetectableConditions`, a flash its enemies see as it fires.
- **A stealthed object's idle scan.** `AIUpdateInterface::getNextMoodTarget` takes no target for a stealthed object when called from the idle state, `AIIdleState::update`, or a turret's idle check, `TurretAI`, unless its `AutoAcquireEnemiesWhenIdle` holds `Stealthed` or it rides a container that lets riders fire; the attack-move's and the approach's calls, `AIAttackMoveToState::update` and `AIAttackApproachTargetState::update`, pass no idle flag and so take one. Of the install's `AutoAcquireEnemiesWhenIdle` lines, 34 hold `Stealthed` and 272 `Yes` without it (read 2026-12-12).

## Detection

- **A detector's pass.** `StealthDetectorUpdate::update`, every `DetectionRate`, marks each stealthed object of an enemy or a neutral, within `DetectionRange` of its center, or its vision range when none, `markAsDetected` for the rate and a frame more, which sets `OBJECT_STATUS_DETECTED`: one status of the object, which every player then reads, so a detection by one player shows the object to every enemy that sees its cell.
- **Its fields.** `DetectionRange` on the Listening Outpost 300, the Radar Van 250, the Sentry Drone 225, the Patriot battery, the Gattling Cannon, the Stinger soldier and the Helix's gattling 200, the tunnel network 150; the rest, as the Pathfinder, the Black Lotus and the Raptor, detect within their vision. `DetectionRate` 500 ms on most, 900 on the outpost, the crawler and the drone. `ExtraRequiredKindOf = MINE` on 17, the dozers and workers, which detect mines alone. `InitiallyDisabled` on 4, the Strategy Center, which a battle plan turns on. `CanDetectWhileGarrisoned` and `CanDetectWhileContained`, no on every infantry detector.
- **A stealthed garrison.** A detector that finds a garrison of stealthed riders marks each rider detected.
- **Targets.** A stealthed object that is not detected is no target of its enemies.

## Grants and upgrades

- **`StealthUpgrade`** on 25 objects, by `Upgrade_GLACamouflage` for the Rebels and `Upgrade_GLACamoNetting` for the Stinger Site, the tunnel network and the Stinger soldier, gives the object `OBJECT_STATUS_CAN_STEALTH`.
- **`GrantStealthBehavior`** on the GPS Scrambler's marker alone: a radius growing from `StartRadius` 20 to `FinalRadius` 100 by 10 a frame, which grants stealth to each vehicle and infantry of its player within it.

## OpenRA

- **`Cloak`.** `InitialDelay`, 10 ticks, and `CloakDelay`, 30, with `UncloakOn`, the events that uncloak: `Attack`, `Move`, `Load`, `Unload`, `Infiltrate`, `Demolish`, `Damage`, `Heal`, `SelfHeal`, `Dock`, `SupportPower`; an uncloak sets the time left to at least `CloakDelay`, and a move uncloaks on each change of cell. `CloakedCondition` grants a condition while cloaked; `CloakedAlpha` 0.55 draws it to those who see it.
- **`DetectCloaked`.** `Range`, 5 cells, its own and not its actor's vision, and `DetectionTypes`. `Cloak.IsVisible` shows a cloaked actor to its owner's allies, and to a player one of whose allies' detectors holds it within range: detection is shared with the detector's allies alone.
