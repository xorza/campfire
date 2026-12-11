# Zero Hour's orders

How a Zero Hour player gives waypoints, guard, force-fire, force-move, scatter and formation orders, what each does in the logic, and how OpenRA gives the same. Read on 11 December 2026 from these sources:

- the install's `EnglishZH.big` (`Data\English\CommandMap.ini`) and `INIZH.big` (`CommandButton.ini`, `CommandSet.ini`);
- [GeneralsX](https://github.com/fbraz3/GeneralsX) at `0e79905d1`: `CommandXlat.cpp`, `GUICommandTranslator.cpp`, `SelectionXlat.cpp`, `GameLogicDispatch.cpp`, `AIGroup.cpp`, `AIGuard.cpp`, `AIUpdate.cpp`, `AIStates.cpp`, `JetAIUpdate.cpp`, `AI.cpp`, `W3dWaypointBuffer.cpp`;
- OpenRA's `UnitOrderGenerator.cs`, `Guard.cs` and `Mobile.cs` on its `bleed` branch.

## The keys

- **What the English map binds.** `SCATTER` is X, `CREATE_FORMATION` Ctrl+F and `STOP` S, each down, in a match. `BEGIN_FORCEATTACK` and `END_FORCEATTACK` are Ctrl held and let go, with no key; `BEGIN_WAYPOINTS` and `END_WAYPOINTS` the same of Alt. Each sets a mode of the UI while held (`CommandTranslator::translateGameMessage`).
- **Force-move has no key.** The map's `BEGIN_FORCEMOVE` and `END_FORCEMOVE` blocks, Alt held, are commented out, and `MetaMap::generateMetaMap` gives them none, so a player of the shipped game never enters force-move mode.
- **Alt does two things.** Held over a double click it selects matching units across the map, not the screen (`SelectionTranslator`); held over a command click it adds a waypoint.

## A click's order

- **One function picks the order of a click on the ground** (`CommandTranslator::issueMoveToLocationCommand`): in waypoint mode `MSG_ADD_WAYPOINT`; else in attack-move mode `MSG_DO_ATTACKMOVETO`; else in force-move mode `MSG_DO_FORCEMOVETO`; else, in force-attack mode over an object of `FORCEATTACKABLE`, `MSG_DO_ATTACK_OBJECT`; else `MSG_DO_MOVETO`.
- **Force-attack.** With Ctrl held, a click on an object any selected unit can force-attack sends `MSG_DO_FORCE_ATTACK_OBJECT`, and a click on the ground one any can attack there `MSG_DO_FORCE_ATTACK_GROUND` (`evaluateForceAttack`, `canAnyForceAttack`). The logic attacks with no limit of shots (`groupForceAttackObject(enemy, NO_MAX_SHOTS_LIMIT)`). An object of `FORCEATTACKABLE` or a shrubbery may be clicked while masked (`resolveContextTarget`).
- **A force-move is a move.** `onDoForcemoveto` and `onDoMoveto` both call `groupMoveToPosition(dest, false)`.

## Waypoints

- **A waypoint appends a move.** `onAddWaypoint` calls `groupMoveToPosition(dest, true)`, which skips the formation and the tightening of the group and gives each member `aiFollowPathAppend` of its own place by the group's offset. A unit that follows a path adds the point to its goal path; one that moves to a point makes a path of that point and this one; any other, idle or busy, starts a path of this point alone, ending what it did (`privateFollowPathAppend`).
- **Only a move is queued.** Waypoint mode changes only the order of a click on the ground; a click on an enemy still attacks it at once.
- **No bound.** The goal path is a vector with no limit, which skips a point equal to its last (`AIStateMachine::addToGoalPath`). The fixed queue of 16 (`MAX_WAYPOINTS`, `queueWaypoint`) serves another message, not the player's waypoints.
- **Drawn while Alt is held.** In waypoint mode each selected unit that follows a path draws a line from itself through its remaining points, with a marker at each (`W3DWaypointBuffer::drawWaypoints`); a unit of `IGNORED_IN_GUI`, a mob's member, draws none.

## Guard

- **The panel gives it.** A guard button takes a click: on a unit when its options hold `NEED_OBJECT_TARGET`, else at the clicked ground when they hold `NEED_TARGET_POS`, else at the first selected unit's place (`doGuardCommand`). Every member of the group takes the guard (`groupGuardPosition`, `groupGuardObject`).
- **What the install's sets hold.** `Command_Guard`, `GUARD`, options `OK_FOR_MULTI_SELECT NEED_TARGET_POS`, is in 147 command sets. `Command_GuardFlyingUnitsOnly`, `GUARD_FLYING_UNITS_ONLY`, the same options, is in 2: the Raptor's and the MiG's. `Command_GuardWithoutPursuit` is in none. No set's guard button takes a unit, so a player guards a point only.
- **The machine.** A guard starts in its inner state and goes idle when it finds no one; idle, it looks every `GuardEnemyScanRate`, 500 ms, its first look at a random time within that, for the nearest enemy it may attack within its inner range of the guarded point, from the center on the ground (`AIGuardIdleState`, `lookForInnerTarget`). The inner range is the unit's vision range times `GuardInnerModifierHuman`, 1.8, for a human player's unit, times `GuardInnerModifierAI` for a computer's (`getStdGuardRange`, `AI::getAdjustedVisionRangeForObject`).
- **Inner and outer.** The inner state attacks its target until the target leaves the inner range of the point or is gone. The outer state then chases it while it lies within the vision range times `GuardOuterModifierHuman`, 2.2, of the point, for `GuardChaseUnitsDuration`, 10,000 ms, a time that starts again each time the target is back within the inner range (`AIGuardInnerState`, `AIGuardOuterState`). The return state walks back to the point and looks every `GuardEnemyReturnScanRate`, 1,000 ms, for a target within the inner range (`AIGuardReturnState`).
- **The modes.** `GUARD_WITHOUT_PURSUIT` skips the outer state, so it never chases past the inner range. `GUARD_FLYING_UNITS_ONLY` adds a filter of airborne targets to the look (`PartitionFilterIsFlying`).
- **A guarded unit moves the point.** Guarding an object, each state takes the object's place as its center each update.
- **A jet guards from the air.** A parked jet takes off for a guard, and a guard lets it stop to reload and resume (`JetAIUpdate::aiDoCommand`, `ALLOW_INTERRUPT_AND_RESUME_OF_CUR_STATE_FOR_RELOAD`).

## Scatter

- **Each unit steps away from the group's center.** `groupScatter` takes the members that are mobile and not held in a container, sorted far to near from the group's center, and moves each by 4 times its bounding radius, away from the center, which it shifts by 0.01 along x before each unit, so a unit at the center still has a way.

## Formation

- **Ctrl+F makes or breaks one.** `groupCreateFormation` gives each member a new formation id and its offset from the group's center; when the group is one already, it clears them (`getMinMaxAndCenter` calls a group of 2 or more a formation by its first member's id).
- **A formation keeps its offsets on every move.** A move of a formation skips the tightening of a click inside the group's box and sends each member along the group's path at its offset (`friend_moveFormationToPos`); a helicopter, or a jet in the air, breaks it for that move.
- **At the slowest pace.** A member of a formation that moves sets its speed to the group's, the least of its members' locomotor speeds, past those damaged below the penalty state (`AIMoveToState::onEnter`, `AIGroup::recompute`), and brakes harder behind a member of its own formation (`calculateMaxBlockedSpeed`, 0.55).
- **A formation shows.** A member of one draws the group marker a control group draws (`Drawable`).

## OpenRA

- **Modifiers.** Ctrl makes an order force-attack, Alt force-move and Shift queued (`UnitOrderGenerator.OrderForUnit`: `TargetModifiers.ForceAttack`, `ForceMove`, `ForceQueue`); a queued order joins its actor's activity queue (`Order.Queued`, `QueueActivity`), any order, not only a move.
- **Guard follows a unit.** `Guard` takes an actor alone and queues an attack-move that follows it within the guarded actor's `Guardable` range (`GuardTarget`, `MoveFollow`).
- **Scatter nudges.** `Scatter` queues a `Nudge` of each unit (`Mobile.ResolveOrder`).

## The engine

- **Orders.** `OrdersDirective` holds move, attack, slot, build, stop, use, enter, exit, evacuate and attack-move; a unit holds one order, and queues, `hold`, patrol and stances are planned (04-capabilities/control.md).
- **An attack's target is a unit.** `AttackTarget` names a unit and its source, an order, the scan or a retaliation, and an attack order takes only a living enemy one of the unit's weapons selects (`ActionSlots::may_attack`); no attack aims at a point or at an ally.
- **Retaliation is close to guard.** A retaliation chases its target to a leash from where its unit stood, until a time, then attack-moves back (`TargetSource::Retaliation`), which `AIGuardRetaliate` gives in the original.
- **Moves keep a shape away from the group.** A group's move keeps each unit's offset when the goal lies outside the group's box (04-capabilities/navigation.md, Formation only away from the group); no move holds a formation's pace.
- **The panel.** `PanelCommand` holds sell, stop, attack-move, rally, exit and evacuate; the import drops the guard buttons as commands of no order. A command that takes a point puts the client in its aim mode (`PointCommand`).
- **Held modifiers.** The keys file's `orbit`, Ctrl, orbits the camera with the middle button; `add`, Shift, adds to the selection; `across_map`, Alt, selects matching units across the map by a double click.
