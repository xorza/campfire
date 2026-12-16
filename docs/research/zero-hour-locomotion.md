# Zero Hour's locomotion and physics

How Zero Hour moves a hover, a jet and a missile by forces, how its client tilts a chassis, how a
unit turns to aim and wanders, and how it measures a weapon's range, read on 16 December 2026 from
[GeneralsX](https://github.com/fbraz3/GeneralsX) (`Locomotor.cpp`, `PhysicsUpdate.cpp`,
`AIStates.cpp`, `ChinookAIUpdate.cpp`, `WanderAIUpdate.cpp`, `Drawable.cpp`, `Thing.cpp`), the
release game's `INIZH.big` (`Locomotor.ini`, `GameData.ini`, `Object/*.ini`) and the engine's code.

## The physics of a frame

- **A point mass.** `PhysicsBehavior::update` adds gravity, `GameData.ini`'s `Gravity = -64` a
  second squared, to its acceleration on `z`, then its friction, then adds the acceleration to its
  velocity, zeroes each axis below 0.001, and moves its object by the velocity; a braking object
  (`OBJECT_STATUS_BRAKING`) moves only on `z`. Below the ground it stands on the ground and loses its
  downward velocity.
- **Forces.** `applyForce` adds a force over the mass to the acceleration; while the object is
  motive, a force that is not a motive one keeps only its lateral part. `applyMotiveForce` makes the
  object motive for `MOTIVE_FRAMES`, 10 frames.
- **Friction on the ground.** An object not significantly above the ground, or of a locomotor of
  `Apply2DFrictionWhenAirborne`, loses its lateral velocity times its lateral friction each frame,
  and, while not motive, its forward velocity times its forward friction; `PhysicsBehavior`'s
  defaults are 0.15 a frame each, `ForwardFriction` and `LateralFriction` per second in the INI.
- **Friction in the air.** Any other object loses its velocity on every axis times its
  `AerodynamicFriction`, 0 by default.
- **Significantly airborne.** An object is so above `-(3·3)·gravity` over the ground, 0.64 at 30
  frames a second (`Thing::isSignificantlyAboveTerrain`).
- **Mass.** Every force a locomotor applies is its mass times an acceleration, so the mass cancels
  out of every motion a locomotor makes.

## Hover

- **The objects.** The Chinook, the Comanche and the Helix, each with its generals' copies, fly by
  a `HOVER` locomotor of `Surfaces = AIR`, `ZAxisBehavior = SURFACE_RELATIVE_HEIGHT`, a
  `PreferredHeight` of 100, a `Lift` of 120 and `Apply2DFrictionWhenAirborne = Yes`: the Chinook at
  150 a second, acceleration 60, braking 100; the Comanche 120, 60, 240; the Helix 75, 60, 60; each
  turns 180° a second. On the ground each takes `BasicHelicopterTaxiLocomotor`, `TREADS` at 30.
- **Its plane motion.** `moveTowardsPositionHover` is `moveTowardsPositionOther`: the object turns
  toward its goal at its turn rate about its pivot; its goal speed is its desired speed, or its
  `MinSpeed` within `calcSlowDownDist(speed, MinSpeed, Braking)`, `(speed − least)² / braking / 2 ×
  1.05`, of its path's end; it pushes along its facing by its acceleration to gain speed or its
  braking to lose it, no more than the speed it lacks.
- **Standing.** With no goal, a motive hover brakes toward a speed of none along its facing
  (`maintainCurrentPositionHover`); once its 10 motive frames lapse, forward friction stops it.
- **Its height.** `handleBehaviorZ` lifts it toward its preferred height above the surface,
  `PreferredHeightDamping`, 1 by default, of the way each frame, by `calcLiftToUseAtPt`: the net lift
  is its `Lift` plus gravity, at least 0; it brakes by the net lift going down and by gravity going
  up; within its braking distance, `v_z² / |brake|`, of its goal it takes that brake; past
  `SpeedLimitZ`, 999,999 by default, it takes the limit less its speed; else `2 (Δz − v_z)`; the
  lift it uses is that less gravity, from 0 to its `Lift`.
- **Landing.** `ChinookAIUpdate`'s landing sets `PRECISE_Z_POS`, a goal height of the ground at its
  landing point, and `ULTRA_ACCURATE`, under which it brakes by twice its net lift either way and
  its lift reaches from −`Lift` to 3 × `Lift`; it lands within 3 of the point, then takes its taxi
  locomotor.

## Wings

- **The objects.** The Raptor, the Aurora, the Stealth Fighter, the MiG and their copies fly by a
  `WINGS` locomotor: the Raptor at 175, at least 60, acceleration 120, braking 10, turn 120°, lift
  120, `CirclingRadius` 100; on the ground `BasicJetTaxiLocomotor`, `TREADS` at 50, turn 180°.
- **Its motion.** `moveTowardsPositionWings` is `moveTowardsPositionOther`, its circling for
  landing compiled out; a wing never brakes onto its goal, as `locoUpdate_moveTowardsPosition`
  clears `IS_BRAKING` for it; its height is a hover's.
- **Standing.** In the air with no goal, it steers at its least speed for the point of a circle of
  its `CirclingRadius` round its held place 157.5° round from its bearing to the place
  (`maintainCurrentPositionWings`).
- **No turn in place.** A locomotor of a `MinSpeed` above 0 cannot turn in place: told to face a
  way, it moves at its least speed toward a point twice its least speed along that way, as to a
  goal 99,999 away (`locoUpdate_moveTowardsAngle`).

## Thrust

- **The objects.** 26 locomotors are `THRUST`, each a projectile's: the missiles, the toxin and
  flame streams, the Spectre's shell and the artillery barrage's; no unit a player commands has one.
- **Its motion.** `moveTowardsPositionThrust` clamps its goal speed from its `MinSpeed` to its
  speed, brakes to its least within its slow-down distance, aims at its goal, its preferred height
  above the surface damped where it has one, finds the way to thrust that reaches it
  (`calcDirectionToApplyThrust`), turns that way no further than `MaxThrustAngle` from its facing,
  and turns its facing toward its velocity at its turn rate, three times as fast while braking; its
  force is `thrust × accel − velocity × damping`, the damping its acceleration over its speed from 0
  to 1. The Patriot's missile flies at 400, at least 120, acceleration 450, turn 300°, a thrust
  angle of 30°.

## The chassis

- **A client transform.** `Drawable::calcPhysicsXform` gives each drawable a pitch, a roll, a yaw
  and a height by its locomotor's appearance each frame, which the logic never reads.
- **Treads.** A spring and a damper pitch and roll it toward the ground's normal, and its
  acceleration kicks it; an object it overlaps, but shrubbery, within 0.8 of the two bounding
  radii lifts it: a flat one, infantry, a low overlappable or one crushed front and back, by 0.5,
  else by the other's height times twice its share of overlap, tilting the normal toward the other,
  with a random rough vibration by its speed squared; leaving an overlap kicks its pitch by π/128;
  the lift falls by 0.2 a frame squared.
- **Wheels.** As treads, but no overlap; above a tenth of its speed, a wheel whose pitch and roll
  rates are small takes a random kick of its `BounceAmount` by its share of its speed, at one of
  four corners; a wheel of `HasSuspension` lowers each wheel's bone by its pitch and roll through a
  spring factor of 0.9, to at most `MaximumWheelExtension`, turns its front wheels by
  `FrontWheelTurnAngle` as it turns, and raises its body by its tilt. 39 locomotors have a
  suspension; 7 a bounce, the Rocket Buggy's of 200.
- **Motorcycle.** `calcPhysicsXformMotorcycle` bounces and lifts as wheels do, but halves no
  pitch's rate and springs level in the air; it draws a roll only above 0.5 and below −0.5, which
  no roll is, so the combat bike never rolls.
- **Hover and wings.** No ground: the springs pull pitch and roll to level, and while motive its
  forward velocity times `ForwardVelocityPitchFactor` pitches it, its lateral velocity times
  `LateralVelocityRollFactor` rolls it, its `z` velocity's angle times
  `PitchInDirectionOfZVelFactor` pitches it, and its acceleration kicks it; `RudderCorrection` and
  `ElevatorCorrection` sway it by a sine.
- **Thrust.** `ThrustRoll` spins it and `ThrustWobbleRate` wobbles it between its bounds.

## Turning to aim

- **Turning in place.** `AIAttackAimAtTargetState` holds an attacker can turn in place when its
  locomotor's `MinSpeed` is 0, and then sets its locomotor's goal orientation, which turns it about
  its pivot (`rotateObjAroundLocoPivot`) at its turn rate; else it sets its goal position to the
  victim, so it drives at it.
- **Who cannot.** Of the release game's locomotors, those of a `MinSpeed` above 0 are the wings',
  the thrusts' and `InchForwardLocomotor`, a `HOVER` of the fire wall's segments, which attack by
  no aim; every wheel, tread and leg turns in place.
- **The pivot.** 51 locomotors have a `TurnPivotOffset`, from −0.7 to 0, the Humvee's −0.33 of its
  bounding radius; a wheel turning in place to aim so swings its nose about its rear.

## Wandering

- **The module.** `WanderAIUpdate`, idle, moves its object to its own place plus a random 5 to 50
  on each of `x` and `y`, both whole numbers from `GameLogicRandomValue`, each frame it is idle.
- **The objects.** `FlamingInfantry`, a burning soldier a death makes, which runs on
  `PanicHumanLocomotor` for its 3 s of life; `FireWallSegment` and `FireWallSegmentUpgraded`, the
  Dragon tank's fire wall, on `InchForwardLocomotor`.

## Range

- **Between bounding circles.** A weapon's range is measured in 2D between the attacker's and the
  victim's bounding circles (`ATTACK_RANGE_IS_2D`, `Weapon::isWithinAttackRange`), a box's circle
  holding its corners.

## What the engine holds

- **Ground movers.** `navigation::zero_hour` ports `TREADS`, `TWO_LEGS`, `FOUR_WHEELS` and
  `MOTORCYCLE` with their lateral friction and their pivot; a mover keeps its velocity on the plane.
- **Fliers.** `flight` holds a height, a fixed climb a second, and `wings` with a least speed and a
  circling radius; a flier walks by its step on the plane. The import gives a hover a climb of the
  mean of its lift and gravity, 38.6 a second for the Helix.
- **Steered projectiles.** A missile flies by a heading, a speed gained by its acceleration and a
  turn rate, no thrust angle and no damping.
- **The chassis.** The client springs a tracked or wheeled drawing's pitch and roll toward the
  ground's slope and kicks it by its change of velocity.
- **Aim.** Combat turns an attacker's facing about its center toward its target.
- **Range.** Combat measures from each body's edge, a box's from its box.
