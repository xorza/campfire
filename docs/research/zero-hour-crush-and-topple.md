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
