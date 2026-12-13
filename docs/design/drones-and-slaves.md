# Drones and slaves

A slice's proposal, R13 of [the roadmap](../../.notes/ROADMAP.md). At its end, a player of a Zero Hour skirmish as America sees:

- a Humvee, a Crusader or another of its vehicles buy a Battle, Scout or Hellfire drone, which lifts off above it;
- the drone follow its vehicle as it drives, fly over its vehicle's target as it fights and fire at it, and the Battle drone weld its vehicle as it is hurt;
- the Scout drone reveal hidden units round its vehicle; a drone shot down free its vehicle to buy another, and a drone fall as its vehicle dies.

The Sentry drone, which the war factory trains, needs nothing more: it already converts. Of the roadmap's *Helicopters* loss, the drones are this slice's; the countermeasures and the Helix's upgrades stay R15's and R23's. The mob's `MobMemberSlavedUpdate` already converts as led spawns (09-zero-hour.md, The import converts a mob).

Its plan is `.notes/PLAN.md`'s R13. Its facts are [Zero Hour's drones and slaves](../research/zero-hour-drones.md). When the slice ends, its lasting decisions fold into `04-capabilities/actions.md`, `04-capabilities/production.md`, `04-capabilities/control.md` and `09-zero-hour.md`, and this document goes.

## Decisions

### Ties

- **A tie may die with its maker.** A `spawn`'s `tethered = "dies"` kills its unit as its maker dies or leaves, its death actions run with no killer, as a drone whose master falls is disabled and crashes to its death (`SlavedUpdate::update`) and StarCraft II's interceptors die with their carrier. Refused: `leaves`, under which a drone would go with no death, and none of its death actions would run.
- **An effect may reach the acting unit's maker.** A listed effect's `to = "maker"` applies to the unit the acting unit is tethered to, and to none when it is tied to none or its maker is gone, as `UpgradeDie` removes its upgrade from its producer as the drone dies. Refused: an effect of its own that ends a modifier on the maker, a second way to reach a unit the lists reach already.

### Following

- **A tied unit may follow its maker.** A type's `follow = { period_ms, guard = { range, settle }, attack = { range, wander }, scout = { range, wander } }` makes each unit of it that is tethered keep, on the server, every `period_ms`, the first of: over its maker's attack target, at most `attack.range` from its maker toward it; toward its maker's goal, while it lies farther than half the `guard.range` from its maker, at most `scout.range` from its maker toward it; and round its maker, at a point `guard.range` from it, while it stands idle farther than `settle` from that point or lies farther than twice the `guard.range` from its maker whatever it does; each point moved by a wander drawn from the unit's stream, as `SlavedUpdate` does four times a second and OpenRA's `Follow` moves its guard back within range of its target. Production keeps it, beside the spawns a leader leads (04-capabilities/production.md, A unit may lead its spawns). Refused: the guard of a unit (04-capabilities/control.md, A guard is a standing order at a point), which scans and chases round a post by the mode's numbers, where a slave goes where its master fights and walks.
- **A follower fights by its turret as it goes.** A step that walks a follower ends its attack target, so it fires at its turret's target on the way, and its idle scan takes a target once it rests, as the original's drone fires from its turret while `SlavedUpdate`'s moves take its AI. Refused: the follower's attack target kept through a walk, whose chase or hold would undo the walk each tick.
- **The follow measures as the original does.** The reaches toward a victim and a goal are measured on the ground between centres, the guard's settle and leash in space, so a hovering drone, its point on the ground, stays restless round its vehicle as the original's does, whose `CLOSE_ENOUGH` it never meets 50 m up; each point stands at its maker's height.
- **A follower mends its maker.** A follow's `mend = { below }` makes a follower of a `repair` repair its maker first whenever the maker's life is below `below` of its most, and after the attack and the scout whenever the maker is hurt, by its type's repair, as the Battle drone welds its master at or below 60 % before it fights and whenever it is hurt while it guards; a follow's step that walks ends the mend.
- **A repair's rate is a share or an amount.** A type's `repair` heals a share of its target's most life a second, `share`, or a number of life a second, `amount`, as Zero Hour's dozer repairs a share and its drone `RepairRatePerSecond` of health. Refused: an amount converted to a share of one type's most life, which a drone that follows a Humvee and one that follows a Crusader heal differently.
- **A follower answers its maker alone.** The client's pick passes over a unit of a type that follows, as the original's `Object::isSelectable` refuses `NO_SELECT`. Refused: a rule of the players' select, which lies below production and cannot read a type's follow, where an order a player forges to a drone lasts at most until the follow's next look takes the drone back.

### The import

- **A drone is its upgrade's spawn.** The import converts an `ObjectCreationUpgrade` whose list creates one object of a `SlavedUpdate` to its upgrade's modifier's start action, which spawns the object at the list's offset, of the vehicle's side, `tethered = "dies"`, as the list's nugget enslaves what it makes to its source; and the object's type joins the import as its upgrade reaches it. Refused: production's kept spawns, which come back by time, where a vehicle buys its drone again.
- **A drone's death frees its upgrade.** The import converts an `UpgradeDie` to a death action of its object, of its `DeathTypes`, that purges its upgrade's modifier from its maker, as `UpgradeDie::onDie` removes the upgrade from its producer.
- **A `SlavedUpdate` is a follow.** The import converts its ranges to its type's follow, `SLAVED_UPDATE_RATE` its period, 7 frames, and the `CLOSE_ENOUGH` of 15 its settle; one of a `RepairRatePerSecond` above 0 its type's repair of its rate as an amount, and its `RepairWhenBelowHealth%` of `p` the mend's `below` of `(p + 1) / 100`, as the original truncates the health share to a whole percent before it compares.
- **A weld is its mean.** A slave's repair converts at its rate times its mean weld over its mean weld and ready, 10 × 375 / 900 for the Battle drone, as the engine's repair heals each tick while within reach. Refused: the turns of ready and weld, a state of its own for one look.

## Losses

- **A drone's weld.** A Battle drone heals its master at its mean rate in each tick it stands within reach, where the original welds by drawn turns, flies to its master at a drawn altitude and shows its sparks.
- **A drone's fall.** A drone dies where it flies as its master dies, where the original's falls to the ground first.
- **A drone's spotting.** A Scout drone over its master's target gives its master no bonus, as the original's `DRONE_SPOTTING` gives none either: `GameData.ini` comments out its bonus.
- **A slave's side.** A follower stays on its own side as its maker changes sides, where the original's defects to its master's team.
