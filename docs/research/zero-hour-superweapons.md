# Zero Hour's superweapons

What the released source of Zero Hour (GeneralsX, `GeneralsMD/Code/GameEngine`) and its INI data (`INIZH.big`) say about the Particle Cannon, the Nuclear Missile and the Scud Storm, their timers and their limit. Read on 2026-12-14.

## The powers

- **Three templates of a public timer.** `SuperweaponParticleUplinkCannon` (`ReloadTime = 240000`), `SuperweaponNeutronMissile` (`360000`) and `SuperweaponScudStorm` (`300000`) each hold `PublicTimer = Yes`, and none `SharedSyncedTimer`, so each building keeps its own timer.
- **Their buildings.** `AmericaParticleCannonUplink` runs its power by a `ParticleUplinkCannonUpdate`; `ChinaNuclearMissileLauncher` by an `OCLSpecialPower` whose list `SUPERWEAPON_NeutronMissile` is one `FireWeapon` nugget of `NeutronMissileWeapon`, beside a `MissileLauncherBuildingUpdate`; `GLAScudStorm` by an `OCLSpecialPower` whose list `SUPERWEAPON_ScudStorm` is one `Attack` nugget of `WeaponSlot = PRIMARY` and `NumberOfShots = 9`, its weapon set's `ScudStormWeapon`. Each also holds a `SpecialPowerCreate`, costs 5000 and takes 10 power.

## The timer

- **A unit's power starts cooling as it is made.** `SpecialPowerModule`'s constructor starts the recharge of a power that is not `SharedSyncedTimer` unless its object is under construction, and `SpecialPowerCreate::onBuildComplete` starts it again through `onSpecialPowerCreation` as a building completes, so a superweapon waits its whole `ReloadTime` from its completion. A shared timer is set ready at the creation instead (`Player::expressSpecialPowerReadyFrame` with the current frame), and a science learned makes its powers ready at once (`Player::addScience`).
- **A disabled object's powers wait.** `Object::pauseAllSpecialPowers` pauses each power of an object as it becomes disabled, of any `DisabledType`, and unpauses it as the last is cleared; `pauseCountdown` pushes the ready frame back by the frames paused, and `getReadyFrame` of a paused or disabled module adds the frames since the pause, so a timer shown stands still while its building is unpowered. A shared timer is the player's, and pauses with no object.
- **Every player sees each public timer.** `SpecialPowerModule::onSpecialPowerCreation` adds a structure's power of `PublicTimer` to `InGameUI`'s superweapons of its player, for every player whatever the shroud; `InGameUI::draw` writes, from `SuperweaponCountdownPosition = X:0.90 Y:0.01`, one line a timer under the last, the power's name, `GUI:<template>`, then `m:ss` of the whole seconds left, none while its building is under construction, bold once ready and then flashing every `SuperweaponCountdownFlashDuration = 500` ms.

## The limit

- **A type's simultaneous count.** `Player::canBuildMoreOfType` refuses a build or a train while the player holds `MaxSimultaneousOfType` living objects of the type or of its `MaxSimultaneousLinkKey`, sites among them, and, for a type that is no structure, those its factories queue. `BuildAssistant` calls it at the placement.
- **The superweapons' count is the lobby's.** 25 types hold `MaxSimultaneousOfType = DeterminedBySuperweaponRestriction` and `MaxSimultaneousLinkKey = Superweapon`, every faction's superweapons; the count is `GameLogic::getSuperweaponRestriction`, the skirmish's and LAN's *Limit Superweapons* box, 1 when checked and 0, no limit, when not. 27 other types hold a count of their own, 1 for the heroes and 5 for one type.

## The Scud Storm

- **Nine missiles at a pattern.** `ScudStormWeapon` fires `ScudStormMissile` in a clip of 9, `DelayBetweenShots = Min:100 Max:1000`, after `PreAttackDelay = 3000` once a clip (`PER_CLIP`); each shot aims at the target plus one of its 9 `ScatterTarget`s times `ScatterTargetScalar = 120`, drawn without repeat from those its clip has not used (`Weapon::privateFireWeapon`), at the ground's height there. Four weapons hold scatter targets: the three Scud Storms' and the Comanche's rocket pods (20).
- **The missile.** `ScudStormMissile` flies by `MissileAIUpdate`, `DistanceToTravelBeforeTurning = 500`, `DistanceToTargetBeforeDiving = 200`, on its locomotor, dies by `HeightDieUpdate` at 15 over the ground or a structure, and fires as it dies `ScudStormDamageWeapon`, 500 within 50 and 150 within 200 of `EXPLOSION`, its `FireOCL` a large poison field, or its upgraded weapon after `Upgrade_GLAAnthraxBeta`.

## The Nuclear Missile

- **The silo's door.** `MissileLauncherBuildingUpdate` opens its door `DoorOpenTime = 8000` before its power's ready frame, holds it open while ready, and closes it over `DoorCloseTime = 8000` after the launch; its states are the model's `DOOR_1_OPENING`, `DOOR_1_WAITING_OPEN` and `DOOR_1_CLOSING`.
- **The missile's flight.** `NeutronMissileWeapon` fires `NeutronMissile`, whose `NeutronMissileUpdate` climbs from its launch bone by `SpecialSpeedHeight = 160 × t²` over `SpecialSpeedTime = 1500`, then accelerates by `RelativeSpeed = 2` less `ForwardDamping = 0.1` of its velocity each frame, turning at most `MaxTurnRate = 7200` toward the point `TargetFromDirectlyAbove = 500` over its target, and from there falls straight down at a third of its speed. `HeightDieUpdate` kills it 100 over the ground once it moves down.
- **Its death.** `NeutronMissileSlowDeathBehavior` holds the missile 3501 ms and goes off in 9 blasts at its delays from its death, each toppling what stands within its outer radius; only `Blast6` at 1180 ms deals damage, 3500 within 60 falling to 300 at 210, of `EXPLOSION`, and its list `OCL_NukeRadiationField` makes `NukeRadiationFieldWeapon` at the slow death's midpoint.

## The Particle Cannon

- **The charge.** `ParticleUplinkCannonUpdate` sets its building's states by its power's ready frame: charging from `BeginChargeTime + RaiseAntennaTime + ReadyDelayTime = 11667` ms before it, `UNPACKING` from `6667`, `DEPLOYED` from `2000`, through the firing; then `PACKING`.
- **The beam.** A human player's fire starts the beam `BeamTravelTime = 2500` ms later at the aimed point; it lives `TotalFiringTime = 10000` ms, its width growing over `WidthGrowTime = 2000` from 0, then 2000 ms more as it shrinks to 0. Over those 12 s it deals `TotalDamagePulses = 40` pulses at even times from its birth, each `10 × DamagePerSecond / 40 = 100` of `PARTICLE_BEAM` to every living object whose center lies within `13 × width × DamageRadiusScalar (3.4)` on the ground, 13 half the beam's `OuterBeamWidth = 26`; each pulse leaves a `ParticleUplinkCannonTrailRemnant`, which fires 15 within 10 every 250 ms for 4 s.
- **The drive.** A human player's beam moves toward the last point its player clicks with the building selected (`setSpecialPowerOverridableDestination`) at `ManualDrivingSpeed = 20` a second, or `ManualFastDrivingSpeed = 40` after two clicks within `DoubleClickToFastDriveDelay = 500`; a computer player's and a script's beam sweeps an S of `SwathOfDeathDistance = 200` by `SwathOfDeathAmplitude = 50` about the target.
- **Disabled, it ends.** An uplink underpowered, under EMP, subdued or hacked while firing ends its beam's life at once, into its shrink.

## The neutron blast

- **What it does.** `NeutronBlastBehavior` on the death of `NeutronBlastObject` (`BlastRadius = 20`, the projectile of `NeutronMineWeapon`, the detonation of `ChinaEMPMine`) and `NeutronCannonShell` (`BlastRadius = 70`, the Nuke Cannon's neutron shells) kills every infantry within the radius on the ground, every rider of a container there, a vehicle of `CLIFF_JUMPER`, and leaves every other vehicle that is not a drone unmanned and neutral, sparing aircraft and airborne targets unless `AffectAirborne`, and allies of `AffectAllies = No`.
