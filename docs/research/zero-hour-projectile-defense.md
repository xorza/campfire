# Zero Hour's projectiles that can be shot

How Zero Hour shoots missiles down, decoys them, designates targets and flies its missiles, read on 12 December 2026: Zero Hour from GeneralsX's `GeneralsMD` source and the INI files of the install `GENERALSZH_DATA` names.

## Missiles that can die

- **A missile has a body.** `PatriotMissile` holds an `ActiveBody` of `MaxHealth = 100`, the armor `ProjectileArmor` and `KindOf = PROJECTILE SMALL_MISSILE`; 20 objects of `Object/*.ini` name `SMALL_MISSILE` in their `KindOf`, and the Scud's `SCUDMissile` names `BALLISTIC_MISSILE`, where the Scud Storm's comments it out (`Object/WeaponObjects.ini`).
- **The projectile armor takes lasers whole.** `ProjectileArmor` takes 25% of every damage it does not name, 100% of `LASER` and of `SUBDUAL_MISSILE`, and 0% of `FALLING`, `MICROWAVE`, `HAZARD_CLEANUP`, `KILL_PILOT`, `SURRENDER` and the other subduals (`Armor.ini`).
- **A missile dies three ways.** `PatriotMissile`'s `InstantDeathBehavior`s play nothing for a death of `DETONATED`, its detonation's own, `FX_GenericMissileDisintegrate` and `OCL_GenericMissileDisintegrate` for one of `LASERED`, and `FX_GenericMissileDeath` for any other.

## The point-defense laser

- **A laser scans and fires on its own.** `PointDefenseLaserUpdate` holds a `WeaponTemplate`, `PrimaryTargetTypes`, `SecondaryTargetTypes`, `ScanRate`, `ScanRange` and `PredictTargetVelocityFactor`; it fires its weapon at its object's best target whenever its own delay between shots allows, whatever its object does, and creates the weapon for each shot rather than holding it in a slot (`PointDefenseLaserUpdate::fireWhenReady`). Its object's creation asserts its scan range above its weapon's range (`onObjectCreated`).
- **The scan takes the nearest, primary first.** Every `ScanRate` frames it iterates the objects within `ScanRange` of its center in 2D; an object of a primary kind ranks before one of a secondary kind; it skips an object that is not an enemy, a stealthed one not detected, and one not airborne when its weapon is not anti-ground; within its weapon's range the nearest wins, and only when no object of that rank stands within range does it keep the nearest beyond it, whose distance it may first move along its velocity times the factor, though the code measures the distance to its unmoved position again (`scanClosestTarget`).
- **A target leaving range or dying rescans.** A tracked target found beyond range after it was within, or dead after a shot, clears the target and rescans within 0 to 3 frames of the logic's random stream (`fireWhenReady`).
- **Four objects hold one.** The Paladin's `PaladinPointDefenseLaser` scans every 500 ms within 120 for `BALLISTIC_MISSILE SMALL_MISSILE`, then `INFANTRY`, and deals 100 of `LASER` within 65 every 1000 ms; the Avenger holds two, `AvengerPointDefenseLaserOne` scanning every frame and `…Two` every 100 ms, within 200, each dealing 100 within 100 every 500 ms; the Boss general's Raptor holds `AirF_RaptorPointDefenseLaser` (`Object/AmericaVehicle.ini`, `Object/LaserGeneral.ini`, `Object/BossGeneral.ini`, `Weapon.ini`). Each weapon is `AntiSmallMissile = Yes`, the Avenger's `AntiProjectile = Yes`, of `WeaponSpeed = 999999` and `AcceptableAimDelta = 180`, and names a `LaserName` drawn from its `LaserBoneName`.

## Countermeasures

- **An upgrade arms the flares.** `CountermeasuresBehavior` of 43 objects acts once its `TriggeredBy` upgrade, `Upgrade_AmericaCountermeasures`, is active (`CountermeasuresBehavior::isActive`).
- **A missile reported to the target may be diverted.** Each missile fired at the object is reported; while the object holds flares available or active, a draw on the logic's stream below `EvasionRate`, 30%, sets the missile to divert after `MissileDecoyDelay`, 200 ms, and, with no flare out, starts the first volley after `ReactionLaunchLatency`, 0 (`reportMissileForCountermeasures`). A diverted missile flies at the flare nearest the object among its last volley.
- **Volleys while airborne.** While its object is an airborne target, a volley of `VolleySize` 4 flares of `CountermeasureFlare` leaves each `DelayBetweenVolleys` 1000 ms, spread over `VolleyArcAngle` 90° about its facing at `VolleyVelocityFactor` 2 times its speed, for `NumberOfVolleys` 5; a `ReloadTime` of 0 reloads them only at an airstrip (`update`, `launchVolley`, `reloadCountermeasures`). A flare is a `PROJECTILE` of a `LifetimeUpdate` of 3000 ms.

## Assisted targeting

- **A request names its victim.** A weapon of `RequestAssistRange`, 200 on six Patriot weapons, asks, each time it fires at an object, every object of its player within that range that holds an `AssistedTargetingUpdate` and is free, able to attack and of a current weapon ready to fire, to assist (`Weapon::processRequestAssistance`, `AssistedTargetingUpdate::isFreeToAssist`).
- **An assist is a clip of another slot.** The assistant locks its `AssistingWeaponSlot`, `SECONDARY`, for the time, and attacks the victim for `AssistingClipSize` 4 shots, drawing a `LaserFromAssisted` from the requester to itself and a `LaserToTarget` from itself to the victim (`assistAttack`, `makeFeedbackLaser`). The Patriot's secondary is its assist weapon of a long range and no natural clip.

## Faerie fire

- **A designator marks its target.** The Avenger's `AvengerTargetDesignator` deals `STATUS` damage of `DamageStatusType = FAERIE_FIRE` within 200 every 200 ms, its `PrimaryDamage` of 200 the status's time in ms, and draws `AvengerTargetingLaserBeam` (`Weapon.ini`).
- **A marked target speeds its attackers.** As an object fires at a victim of the status `FAERIE_FIRE`, its weapon bonus condition `TARGET_FAERIE_FIRE` is set, and cleared at its next shot at an unmarked victim (`FiringTracker::shotFired`); `GameData.ini` gives that condition `RATE_OF_FIRE 150%`.

## A missile's flight

- **Ignition.** A missile of `IgnitionDelay` coasts that long before its thrust and its fuel start; 3 missiles of `Object/WeaponObjects.ini` give 30 ms and the others 0 (`MissileAIUpdate::doIgnitionState`).
- **Fuel's end.** A missile whose fuel runs out detonates where it stands when it is of `DetonateOnNoFuel`; otherwise its locomotor loses its acceleration and turning, and it falls until it meets the ground or a unit, where it detonates (`MissileAIUpdate::doAttackState`).
- **A lost target.** A missile that tracked an object that is gone sets its fuel to run out at once and enters `KILL_SELF` (`airborneTargetGone`), which destroys it after its `KillSelfDelay`, 3 frames by default, with no detonation when it holds its weapon's detonation, as every missile a weapon fires does (`doKillSelfState`, `projectileLaunchAtObjectOrPosition`).
- **Gravity.** A missile's physics adds the game's `Gravity` to its acceleration each frame, which its thrust overcomes while it burns (`PhysicsBehavior::applyGravitationalForces`).
- **An unarmed missile.** A missile is armed at its ignition, and collides with nothing before (`doIgnitionState`, `projectileHandleCollision`).
- **The lock kills.** A missile within its `DistanceToTargetForLock` enters `KILL`, moves straight at its target and detonates on reaching it (`doKillState`).
