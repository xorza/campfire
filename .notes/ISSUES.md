# Issues

The issue log: every open problem of the project, under the step it waits for. The rules are in [AGENTS.md](../AGENTS.md#issue-log).

## Decide

- **Client.** A tracked unit's drawing rides no unit it crushes, where Zero Hour's `calcPhysicsXformTreads` lifts it over the object its physics overlaps, since the client hears of no crush; the options: the sim's crush handed to the client as an event, or the client's own test of what its drawings overlap, which needs each type's crusher and crushable levels.
- **Production.** A hole's builder is selectable and takes its player's orders, where Zero Hour's is `UNSELECTABLE`, so an order that walks it away leaves its hole's rebuild waiting with its site unbuilt; the options are a tag that the client's selection and the orders refuse, or the builder's type made a follower of the hole, as a drone is unselectable.
- **Production.** A gatherer docks at a dock's `DockAction` point from outside its body, where Zero Hour's drives from `DockStart` through the dock's body to `DockAction` and out by `DockEnd`; the options: a path of the dock's points that the gather loop holds, which [A dock has its point](../docs/design/04-capabilities/production.md#gathering) refused, or the loss kept.

## Research

- **Combat.** China's Dragon Tank ordered by its fire wall's button at a ground point 10, 20 or 40 m from it, in its base or in the open, turns its turret to the point and never fires: its attack holds the fire wall's weapon aimed at the point with nothing under way, its body neither turns nor walks, and the route searches of its match climb by about a thousand a second, so no fire wall segment comes and nothing that wanders plays in a Zero Hour match.
- **Navigation.** A winged flier circles at its flight's `least_speed`, a second record of its locomotor's `min_speed`, which its drive set does not change, so a jet flying home sluggish circles its approach at its own least speed, not its set's.
- **Navigation.** A walker moved aside on a deck searches its place on the deck's layer alone, so one pushed along a deck's corridor to its end stands there, and a walker crossing behind it never passes.
- **Navigation.** A forced move hands a mover no velocity, so a jet's wings gather their speed again from a stop once its sortie's roll and climb out end, where the original's physics keep one velocity whatever moves the object; a forced move's step taken for the velocity moved the supply play's first delivery from 493 to 290 ticks and turned the bases' bots' match.
- **Navigation.** A walker in the plays' dense base start gives up its walk where idle friends that found no place to step aside wall it in, hemmed and so firm: the bike play's Jarmen Kell and the toxin play's Toxin Tractor took the unit of their type freest of the crowd to walk out.
- **Navigation.** The 3v3's route work rose from 481,982 to 1,638,865 over its 4,000 ticks, 618 to 1,600 a search, once an attack walked into its unit.

## Ready

- **Client.** A missile's drawing neither wobbles nor spins, where Zero Hour's `calcPhysicsXformThrust` turns the Scud Storm's by its `ThrustWobbleRate` and `ThrustRoll`, as a shot's drawing has no chassis.
- **Import.** A truck's tires neither spin nor steer, and its suspension lowers none, where Zero Hour's `W3DTruckDraw` turns its tire bones and moves them by its chassis's wheel offsets.
- **Import.** A power an `OCLSpecialPower` starts paused is cast before its unpause when its button needs no upgrade, as only an ability's cast tests its unpause's tag ([A recharge may name its actions](../docs/design/04-capabilities/actions.md#cooldown-cuts)); no button of the release game is such a power.
- **Navigation.** A crusher routes round a fence and is parted by it, where Zero Hour's crushers path through a fence's cells and a crusher of a level above 1 fells it ([A crusher passes a fence](../docs/research/zero-hour-pathfinder.md#obstacles)).
- **Production.** A fence's body refuses a building placed over it, where Zero Hour's fences are `CLEARED_BY_BUILD` and a build clears them ([A build clears a fence](../docs/research/zero-hour-pathfinder.md#obstacles)).
- **Zero Hour check.** A play that reads a unit gone from the match panics in `MatchUnits::unit`, as the line play's `play.life(worker)` does once its worker dies, and the panic aborts the whole check.
