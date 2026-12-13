# Pilots and deploy

A slice's proposal, R12 of [the roadmap](../../.notes/ROADMAP.md). At its end, a player of a Zero Hour skirmish sees:

- a veteran American vehicle eject its pilot as it dies, at the vehicle's level, and the pilot climb into another of its player's vehicles, which gains the pilot's levels;
- the Nuke Cannon unpack before it fires and pack before it drives on;
- the Strategy Center's battle plans unpack, give the player's army their bonuses, and paralyze it for a moment as the plan changes.

No unit goes prone: every `ProneUpdate` of the game is commented out, so the roadmap's prone infantry is no behavior a player of the original sees; and of the roadmap's three cannons only the Nuke Cannon deploys, as the Inferno Cannon and the Scud Launcher hold no `DeployStyleAIUpdate` ([Deploy](../research/zero-hour-pilots-and-deploy.md#deploy)).

Its plan is `.notes/PLAN.md`'s R12. Its facts are [Zero Hour's pilots, prone and deploy](../research/zero-hour-pilots-and-deploy.md). When the slice ends, its lasting decisions fold into `04-capabilities/actions.md`, `04-capabilities/combat.md`, `04-capabilities/interaction.md`, `04-capabilities/stats.md` and `09-zero-hour.md`, and this document goes.

## Decisions

### Pilots

- **A spawn may take its maker's level.** `spawn = { inherits = "<track>" }` spawns its unit at its acting unit's level on the track at least, its experience at the level's threshold, as a type's start does (04-capabilities/progression.md, A start level by a modifier), so a death list spawns a pilot at its vehicle's level, as `InheritsVeterancy` sets it; the actions read the level from the units' `TrackLevels`, which progression writes, and hand it to progression's spawn callback on the unit as it spawns. Refused: a spawn at a level the data names, a case for each level, which states three times what one copy says.
- **An ejection is a death action.** The import converts each `EjectPilotDie` to a death action of its object for each level its `VeterancyLevels` admits, of its `DeathTypes` as `deaths` and `when` the level's tag and, under `ExemptStatus = HIJACKED`, `!hijacked`, that spawns its ground list's unit at its own level, as Zero Hour's die module creates its list at `onDie`; one of every level tests no level. Refused: one action of a `first` of the levels, as a death action's `when` is what tests its unit as it died.
- **A hijack marks its vehicle.** The hijack's capture gives the vehicle the modifier `hijacked`, of the tag `hijacked` and no end, so an ejection passes it over, as `ExemptStatus = HIJACKED` does; a first of the original's object statuses as tags (`.notes/PLAN.md`, Conditions as tags).
- **A type may hold several uses.** A type's `use` is a list, and a user takes the first use whose tags open it and whose users admit it, as OpenRA ranks an actor's order targeters and takes the first that accepts the target, so a vehicle takes any soldier as its crew while unmanned and a pilot while manned. Refused: a pilot's cast by a right click of its own, a second way to order what a use orders.
- **A pilot's entry is a use.** The import gives each vehicle of `VEHICLE` and no `DOZER`, `AIRCRAFT` or untrainable tracker a second use, after the crew, open while it is not unmanned nor heroic, whose users are its allies' pilots, the types of `VeterancyCrateCollide` of `IsPilot`, by a tag `pilot`; its action gives the vehicle a level for each of the pilot's, by a case for each level's tag, and removes the pilot, as `VeterancyCrateCollide` gives `getLevelsToGain` levels and the pilot goes.

### Deploy

- **A type may deploy to attack.** A type's `combat.deploy = { unpack_ms, pack_ms, modifier }`: its unit starts no attack until it stands deployed; one whose attack's chosen weapon could start but for its deploy, and which walks nowhere, unpacks, and one deployed or unpacking that must walk packs, a deploy under way turning back with its time mirrored; from its unpack to the end of its pack it holds the `modifier`, whose tags the mode makes block moving, as `DeployStyleAIUpdate` deploys a unit in range that is not trying to move and OpenRA's `GrantConditionOnDeploy` grants a condition `Mobile` pauses on; its turret turns only while it stands deployed, and rests otherwise, as `TurretsFunctionOnlyWhenDeployed` disables it. Refused: the weapons' `when` of a deployed tag, under which combat would choose no weapon for a packed unit, and nothing would start its unpack.
- **The Nuke Cannon deploys.** The import converts each `DeployStyleAIUpdate` to its type's `deploy`, of its `UnpackTime` and `PackTime`, and its modifier `deployed`, whose tag blocks moving.

### Battle plans

- **A unit's modifier may give its player one.** A modifier's `player` names a player modifier its carrier's player holds while a living carrier of the player holds it, each once however many carriers give it, granted to the player's units as its own player modifiers are (04-capabilities/stats.md, An instance lives while something keeps it), as OpenRA's `ProvidesPrerequisite` gives its owner a prerequisite while its condition holds and Zero Hour's player counts each plan's centers and gives a plan once; the grants read only the units that carry such a modifier. Refused: an aura over the whole map, which selects by team and not by player, and scans every unit each tick; a hold from each carrier on each unit, under which two centers' plan would stack unless each plan said otherwise.
- **A modifier may act as it expires.** A modifier's `expire_action` names an action of its package, of the `start` kind, its source runs at its carrier as an instance of it runs out its duration, and not as it is purged or its carrier dies, as `start_action` runs at its start and StarCraft II's buff runs its expire effect. Refused: a cast whose windup holds the unpack, which runs a change's pack and the new plan's unpack as one and keeps the old plan through both.
- **A battle plan is a cast and a chain of modifiers.** The import converts each `BattlePlanUpdate` to three casts of the center's command slots, one a plan, each refused while the center holds that plan or one under way: a first plan unpacks, a modifier of the plan's animation time whose expiry gives the plan's modifier; a change purges the plan held, paralyzes the members for `BattlePlanChangeParalyzeTime` and packs, a modifier of the old plan's time whose expiry unpacks the new, as `BattlePlanUpdate` steps through its transitions.
- **A plan's bonuses are its player's modifier.** Each plan's modifier on the center gives its player the plan's player modifier, which holds on the members, units of any of `ValidMemberKindOf` and none of `InvalidMemberKindOf`: the plan's armor and sight scalars and the stat of its weapon bonus condition, which every weapon's bonuses name; and the plan's modifier gives the center its own: Bombardment its gun, Hold the Line its doubled life and Search and Destroy its doubled sight and its detection.

## Losses

- **A pilot's flight.** An ejected pilot spawns on the ground where its vehicle died: one of an aircraft lands at once, with no parachute, and none is flung by `RANDOM_FORCE`; none is invulnerable for its first `InvulnerableTime`.
- **An ally's vehicle.** A pilot may enter an allied player's vehicle, as a use's users select by team, where `VeterancyCrateCollide` takes its own player's alone.
- **The pilot's scan.** `PilotFindVehicleUpdate` is a computer player's behavior and waits for R30.
- **A deploy's turret.** A packing unit's turret turns back to its rest as it packs, not before; a unit guarding does not deploy idle.
- **A plan's buttons.** The command bar marks no plan button as checked; a plan chosen while one packs or unpacks is refused, where the original takes it as the next.
