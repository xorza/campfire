# Zero Hour's crush and topple

Read on 2026-12-12 from GeneralsX's `GeneralsMD/Code/GameEngine` and `Core/GameEngine` (`Object.cpp`, `PhysicsUpdate.cpp`, `SquishCollide.cpp`, `CrushDie.cpp`, `ToppleUpdate.cpp`, `StructureCollapseUpdate.cpp`, `StructureToppleUpdate.cpp`, `ThingTemplate.cpp`) and the shipped `INIZH.big`'s `Data\INI`.

## Levels

- **Two levels of a template.** `CrusherLevel`, "what can I crush? 1 = infantry, 2 = trees, 3 = vehicles", and `CrushableLevel`, "what am I? 0 = for infantry, 1 = for trees, 2 = general vehicles", in the INI's own comments; a template that names no `CrushableLevel` holds 255, "unable to be crushed by anything" (`ThingTemplate.cpp`), and no `CrusherLevel` 0.
- **The test.** `Object::canCrushOrSquish` refuses a crusher that is `DISABLED_UNMANNED`, one that regards the other as an ally, and one of level 0; it crushes where the crusher's level passes the other's crushable level, and squishes, for the pathfinder's ask alone, any object of a `SquishCollide` (`TEST_SQUISH_ONLY`).
- **The counts.** Of the INI's objects, `CrushableLevel` 0 on 154, 1 on 57, 2 on 249, 3 on 13, 4 on 31; `CrusherLevel` 0 on 10, 1 on 81, 2 on 176, 3 on 7, 4 on 29, reskins not counted. The Crusader and the Humvee crush at 2 and are crushable at 2, the Overlord at 3 and 3, a Ranger or a Rebel crushable at 0, a civilian car (`CarCamaro`) crushes at 1 and is crushable at 1, a train's engine at 4 and 4.

## The crush of a vehicle

- **Only while moving.** `PhysicsBehavior::checkForOverlapCollision` crushes nothing unless the crusher's velocity is above `isVerySmall3D`; for a pair where the crusher may crush the other, the two overlap with no push, and the crushed side is passive to the overlap.
- **A touch that does nothing.** The crusher's first overlap of an object deals it damage of `DAMAGE_CRUSH`, `DEATH_CRUSHED` and an amount of 0, which triggers its damage effects alone.
- **Three crush points.** The crushed object's center and two points half its major radius before and behind it along its facing; the crusher aims at the point nearest the ray of its own direction, the back once the front is crushed and the front once the back is, and crushes once it has passed that point, the dot of its direction and the way from it to the point below 0, within a distance; then it deals `HUGE_DAMAGE_AMOUNT` of `DAMAGE_CRUSH` and `DEATH_CRUSHED`.
- **`CrushDie`.** On 42 objects, civilian cars among them; on a death by crush it sets the body's front or back crushed, both for the center's, and the model conditions `FRONTCRUSHED` and `BACKCRUSHED` its draw shows.

## The squish of a soldier

- **`SquishCollide`.** On 153 objects, the infantry and the crates; on a collision with an object of `CrusherLevel` above 0 that does not regard it as an ally, the soldier is squished when a circle of 1 round its own position touches the crusher's geometry and the crusher's velocity points toward it, the dot of the velocity and the way from the crusher to it above 0: `HUGE_DAMAGE_AMOUNT` of `DAMAGE_CRUSH` and `DEATH_CRUSHED`. A soldier whose goal is the crusher does not squish while it hijacks it or places a TNT charge.

## Trees

- **`ToppleUpdate`.** On `GenericTree`, whose 6 reskins of `NatureProp.ini` include the palms Tournament Desert places, `TreePalm1short` among them, of `CrushableLevel` 1, a `HighlanderBody` of 50 that only an unresistable damage kills, and `GeometryIsSmall`; `onCollide` topples the tree for any object of `CrusherLevel` above 1, away from it, at its speed, though a comment names the crusher's level past the tree's as "the proper tree method".
- **The fall.** Its angular velocity starts at the speed times `InitialVelocityPercent`, 20 % by default, and grows each frame by the speed times `InitialAccelPercent`, 1 %, about the axis across its direction, until its angle reaches π/2 − π/64; there it bounces back at `BounceVelocityPercent`, 30 %, of its velocity, and stops when that is at most 0.01 a frame. `KillWhenFinishedToppling`, true by default, then kills it by `DEATH_TOPPLED`, and `GenericTree`'s `SlowDeathBehavior` of `DeathTypes = NONE +TOPPLED` sinks it at 2 a second from 14 s and destroys it at 20 s. `StumpName` creates a stump in its place as it falls.
- **The optimized trees.** `GenericOptTree` and its reskins draw by `W3DTreeDraw`, whose `DoTopple` topples the tree in the client's tree buffer alone, with `SinkDistance` and `SinkTime`.
- On Tournament Desert, each of the 27 units of a type of `ToppleUpdate`, its palms, stands in a cell of the walls the import makes of the map's cliff cells, as `Pathfinder::classifyMap` grows them: the Zero Hour check's Crusader, ordered onto a palm, stood at the end of a route short of it (measured 2026-12-12).

## Buildings

- **`StructureCollapseUpdate`.** On 10 objects, civilian buildings; once dead it waits `MinCollapseDelay` to `MaxCollapseDelay`, 500 to 1000 ms, then sinks, its downward velocity growing each frame by `Gravity`, −64 in `GameData.ini`, times one less `CollapseDamping`, 0, shuddering up to `MaxShudder`, 0.6, with bursts of its FX and OCLs every `MinBurstDelay` to `MaxBurstDelay`, until its top is below the ground, where it is destroyed.
- **`StructureToppleUpdate`.** On 6 objects, tall towers as `StanWatchTowerTall`; once dead it waits `MinToppleDelay` to `MaxToppleDelay`, then falls about the axis across a direction away from its killer, its angular velocity growing each frame, to π/2, crushing what lies under it with `CrushingWeaponName`.
- **Every other structure** dies by `SlowDeathBehavior`, sinking at its `SinkRate` from its `SinkDelay` until its `DestructionDelay`.

## The ride over what a tread crushes

Read on 2026-12-16 from GeneralsX's `GeneralsMD/Code/GameEngine` (`Drawable.cpp`, `PhysicsUpdate.cpp`, `Geometry.cpp`) and the shipped `INIZH.big`'s `Data\INI\Object`.

- **The physics' overlap.** `PhysicsBehavior::m_currentOverlap`, saved with the physics, is cleared at the end of each physics update, the cleared value kept as `m_previousOverlap`, and set by `checkForOverlapCollision` to each object the mover, its velocity not very small, collides with and may crush by `canCrushOrSquish`, the last of a frame's collisions kept.
- **Treads alone ride it.** `calcPhysicsXformTreads` alone reads the overlap; the wheels', the motorcycle's, the hover's and the thrust's transforms do not. A `KINDOF_SHRUBBERY` object is driven through as though none.
- **The reach.** The ride holds while the two centers lie within 0.8 (`OVERLAP_SHRINK_FACTOR`) of the drawable's and the object's bounding circle radii together, a box's √(major² + minor²), a cylinder's or a sphere's major radius; its amount is 1 less the centers' distance over that reach.
- **A flat object.** A `KINDOF_INFANTRY` or `KINDOF_LOW_OVERLAPPABLE` object, or one whose front and back are both crushed, is ridden at 0.5 (`FLATTENED_OBJECT_HEIGHT`); six objects of `CivilianProp.ini` are low overlappable, its sandbag walls.
- **A ramp, then the top.** Of any other object, an amount below 0.5 lifts the chassis by twice the amount times the object's `getMaxHeightAbovePosition`, a box's or a cylinder's height, a sphere's major radius, and replaces the ground's normal by the one across the way to the object, a vector toward it raised by 0.2, under an up shaken by a random `rough` each way; from an amount of 0.5, and on a flat object at any amount, the chassis sits on the object's height and the normal is up shaken by a random `rough` each way. `rough` is 5 times the velocity's squared length on the ground, in units a frame, at most 0.5.
- **The spring.** The ground's spring pulls the pitch and the roll only while an object is overlapped or the chassis's lift is down to 0; a frame of no overlap after one of an overlap, the lift above 0, kicks the pitch's rate by π/128 (`LEAVE_OVERLAP_PITCH_KICK`).
- **The lift.** A lift higher than the kept one replaces it, its velocity 0; the chassis is drawn at half the kept lift, which then falls by its velocity, less 0.2 a frame each frame, to 0.
