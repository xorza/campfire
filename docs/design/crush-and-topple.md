# Crush and topple

A slice's proposal, R7 of [the roadmap](../../.notes/ROADMAP.md). At its end, a player of a Zero Hour skirmish sees:

- a Crusader, a Humvee or an Overlord ordered through enemy soldiers drive over them and kill them, and a Crusader drive over a civilian car and crush it;
- a palm tree topple away from a tank that drives into it, lie fallen, then sink;
- a destroyed building sink into the ground, a civilian building collapse, and a tall tower topple.

Its plan is `.notes/PLAN.md`'s R7; its facts are [Zero Hour's crush and topple](../research/zero-hour-crush-and-topple.md). When the slice ends, its lasting decisions fold into `04-capabilities/navigation.md`, `04-capabilities/interaction.md`, `02-engine-core.md` and `09-zero-hour.md`, and this document goes; `04-capabilities/interaction.md`'s "Mines and crushes share the touch, not the section" then says the crush's own test, a center within the crusher's body.

## Decisions

### Crush

- **A type may crush.** A type's navigation `crush = { crushes, action }` lets its unit, while it walks, drive through each unit that `crushes`, a filter of relations and tags, selects: collision parts neither from the other, and neither brakes the other, as OpenRA's `Locomotor` enters a cell of `Crushable` actors of its `Crushes` classes and Zero Hour's crusher overlaps its crushee with no push. Refused: Spring's `crushStrength` over a `crushResistance`, and Zero Hour's levels, numbers no modifier or tag test can change on one unit, where a filter tests the tags a modifier grants and the relation a game's crush needs; the crush in interaction, as the earlier note on mines had it, where the parting and the braking it changes are navigation's.
- **A crush is the crusher's action.** Each tick after collision, a crusher that walks casts its crush's `action` at each unit `crushes` selects whose center lies within its body and ahead of its facing, the unit's stable id ordering the casts, as a pickup's take runs its action (04-capabilities/interaction.md, A pickup goes to the first unit that touches it), and as OpenRA's `Crushable` kills its actor by its crusher's `CrushDamageTypes`; the action's list deals the game's damage. Refused: a kill the engine makes, which a game whose crush stuns or pushes cannot say; a crush at the first touch of the bodies, which kills a soldier the original's 1 m circle has yet to reach.
- **A crusher's short route passes what it crushes.** A crusher steers through the units that stand which its crush selects, as its collision and its brake pass them; its long route already prices only its own team's units, which its crush never selects (04-capabilities/navigation.md, A route prices the units on it). Refused: a price of the crushed kept for the long route, which it never had.
- **Only walkers are driven through.** A crusher drives through the walkers its crush selects; a static body, as a wall or a sandbag pile, parts it and brakes it as before. Refused: a lookup of each static contact's team and tags, which no unit of the slice's end needs, as Zero Hour's trees have no body.

### Topple

- **A type may topple.** A type's navigation `topple = { keep_ms }` lets a crusher fell it instead of crushing it, in the crush's pass, as navigation finds the crush: the first crusher by stable id gives it `Toppled`, the way from the crusher to it on the ground plane and the tick, and a lifespan of `keep_ms`, as Zero Hour's `ToppleUpdate` falls away from the object that collides with it and its slow death keeps the tree; its fall is the client's, by its look's `fall`. Refused: a topple of the sim's angle each tick, which no rule reads, as a fallen tree blocks nothing; a kill the death's keep holds, as combat keeps only a unit of life, which a tree has not.

### Deaths drawn

- **A dying look may sink, collapse or fall.** A look's `dying` says how its unit's model moves while its death keeps it: `sink`, at a rate from a delay; `collapse`, at a growing speed from a delay, shuddering; or `fall`, about the axis across the way its `Toppled` holds, or away from its killer, at a growing speed to lying flat, as Zero Hour's `SlowDeathBehavior` sinks, `StructureCollapseUpdate` collapses and `StructureToppleUpdate` and `ToppleUpdate` fall; the client derives each from the death's tick and the look's numbers alone (02-engine-core.md, A wreck is the client's). Refused: the sim's motion of a dead unit, which no rule reads.

### Zero Hour

- **The levels become tags.** Each type of a `CrushableLevel` below 4 holds the tags `crushable_<n>` for each level `n` above its own to 4, and each type of a `CrusherLevel` above 0 crushes `enemies:crushable_<level>`, its own level's tag, so a crusher of 2 crushes a soldier of 0 and a palm of 1 but not a vehicle of 2, as `canCrushOrSquish` tests the levels, and a `SquishCollide` holds every such tag, as any crusher squishes it; its action deals the game's `CRUSH` damage of `HUGE_DAMAGE_AMOUNT`, as both the squish and the crush do.
- **`ToppleUpdate` topples a unit of no life.** A type of a `ToppleUpdate` and of no life topples for the `DestructionDelay` of its `SlowDeathBehavior` of `TOPPLED`, as the original's trees and palms; a type of life, as a street lamp, or of no such slow death, stands. Its look falls at its `InitialVelocityPercent` and `InitialAccelPercent` of the crusher's speed and bounces at its `BounceVelocityPercent`; its `SlowDeathBehavior` of `TOPPLED` keeps it.
- **A slow death sinks.** A kept death's look sinks at its `SlowDeathBehavior`'s `SinkRate` from its `SinkDelay`, collapses by a `StructureCollapseUpdate`, or falls by a `StructureToppleUpdate`.

## Losses

- **A crush point.** A crusher crushes a unit once its center lies within its body, where the original crushes a vehicle once the crusher passes one of three points along it, and a car's front and back are not crushed apart.
- **The crush's touch.** The first touch of a crusher deals no damage of 0, whose damage effects the original shows.
- **A hijacker's crush.** A soldier that hijacks or places a charge on a crusher is crushed as any other.
- **An unmanned crusher** crushes as a manned one.
- **A tree's stump** is not created as it falls.
- **A topple point.** A crusher fells a tree once its center lies within its body, where the original's fall starts at the first overlap of the two.
- **A prop of life stands.** A street lamp, a sign or a fence, which has life and a `ToppleUpdate`, is not felled.
- **A structure's crush.** A falling tower crushes nothing under it.

## Checks

Each check states exact values, hand-computed in its test.

- **Crush.** A crusher that walks through a soldier its crush selects passes through it and casts its action when the soldier's center enters its body ahead of it; one that stands, or a soldier of its team or one the filter refuses, is parted and not cast at.
- **Topple.** A crusher that drives into a tree that topples gives it the way from the crusher, once, the first crusher by stable id of two in one tick; the tree lies for its time and goes; a tree the crush refuses stands.
- **Dying.** A sink, a collapse and a fall give the model's offset and turn at a tick, hand-computed.
- **Import.** A Crusader crushes `enemies:crushable_2`, a Ranger holds `crushable_1` to `crushable_4`, a palm `crushable_2` to `crushable_4` and topples, a Crusader holds `crushable_3` and `crushable_4`.
- **Zero Hour's check.** A play on Tournament Desert: a Crusader ordered through GLA's Rebels kills them by crushing, and topples a palm.
