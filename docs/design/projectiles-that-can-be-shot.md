# Projectiles that can be shot

A slice's proposal, R9 of [the roadmap](../../.notes/ROADMAP.md). At its end, a player of a Zero Hour skirmish sees:

- the Avenger's and the Paladin's lasers shoot missiles down, each a beam from its barrel;
- the Avenger's designator mark its target, at which every other attacker fires half again as fast;
- a Patriot battery call its neighbours to fire at what it fires at;
- an American aircraft of the countermeasures upgrade throw flares, which draw some missiles off;
- a missile coast before it ignites, fall when its fuel runs out or its target dies, and burst where it meets the ground.

Its plan is `.notes/PLAN.md`'s R9; its facts are [Zero Hour's projectiles that can be shot](../research/zero-hour-projectile-defense.md). When the slice ends, its lasting decisions fold into `04-capabilities/combat.md`, `04-capabilities/actions.md`, `02-engine-core.md` and `09-zero-hour.md`, and this document goes.

## Decisions

### Projectiles of life

- **A projectile type may have life.** A projectile type may take the life pool and `combat`, its armor and tags, so an attack whose targeting selects it reaches it, as StarCraft II's missiles are units its point defense drone's search kills. A projectile that dies ends where it stands with no hit and no end, as Zero Hour's `LASERED` death disintegrates a missile with no detonation. Refused: an interception outside combat, as OpenRA's `PointDefense` strikes projectiles that are no actors, a second route for damage beside the one pass; a projectile of no life struck by a flag.
- **A projectile of life flies by the places its pass started with.** The flight pass moves every projectile, of life or not, and reads each target's place as the pass started, writing the projectiles' new places after it, so a projectile homing on another reads it where it stood before the pass, whatever their order, as a lockstep simulation reads the state of the tick before; a dead projectile flies no more. Refused: a flight that writes each place as it goes, which a target of life could read moved or not by its stable id, and which the pass's query cannot write while it reads the targets.
- **A scan reaches a projectile of life.** The unit grid holds every unit of life, a projectile of life among them, so a scan, a splash and a target of an attack reach it as they reach any unit, measured from its point, as Zero Hour's Patriot fires at a Scud's missile. Refused: a search of its own for each defense, a second way to find a unit.
- **What a weapon may target is its targeting.** A projectile holds the engine's tag `projectile`, which a filter selects only when it names it, so a weapon reaches a projectile only by a targeting that names it. An action's targeting may list two filters or more and selects a unit any of them selects, as OpenRA's `ValidTargets` lists the target types a weapon hits, so the import writes a weapon anti-air and anti-ballistic, a Patriot's, as `["enemies:air_target", "enemies:projectile:ballistic_missile"]`; the import tags each projectile type `small_missile` or `ballistic_missile` by its `KindOf`, and names in a weapon's filters of projectiles the kinds it is anti-, by `AntiSmallMissile`, `AntiBallisticMissile` and `AntiProjectile`, as Zero Hour's `getVictimAntiMask` decides. Refused: a rule of its own that no scan selects a projectile, a second way beside the named tag; two actions of one weapon, one for each filter, whose readiness would split; alternatives inside every filter, which every reader of a filter would take on.

### Point defense

- **A type may defend with a weapon of its own.** A type's `combat.defenses` lists `{ weapon, targets, scan_ms, scan_range }`, `targets` a list of ranks, each the filters any of which selects a unit of it: whenever the weapon is ready, its unit fires it at the unit it tracks, whatever the unit does otherwise, as Zero Hour's `PointDefenseLaserUpdate` does. A scan every `scan_ms` within `scan_range` tracks the nearest enemy its team sees within the weapon's range of the first rank that selects one, else of the next, else the nearest beyond the range in the same order, which it fires at once it comes within, each distance from edge to edge as every reach, where the original measures from center to center; a target that dies, goes or leaves the range it stood in is scanned for again at once, where the original waits 0 to 3 frames of its random stream. A defense is a pulse whose aim is its target, of one book and one timed part with the pulses at a place, and its weapon hits at once, of no projectile and no speed. Refused: a weapon slot of the unit, which would hold its attack and its choice of target; one filter a rank, which cannot say the original's `BALLISTIC_MISSILE SMALL_MISSILE`; the original's velocity prediction, whose distance the code measures to the unmoved position anyway (`scanClosestTarget`); the random wait before a scan again, a spread of the scans' cost that no rule reads.
- **A beam is a look of its shot.** A weapon's look may name a `beam`, drawn from the barrel its shot left to the unit it struck, or to the ground its attack aims at, following both, for the beam's time, as Zero Hour's `LaserUpdate` follows its `LaserBoneName` and its target each frame; a beam whose target goes holds where it last stood. A beam is layers of strips of one texture facing the camera, each of its width and color, added over what lies behind, its texture repeated a number of times along it and scrolled from its shot, as `W3DLaserDraw` draws its `NumBeams` lines with an additive shader; the import writes each layer's width and color as the original's constructor computes them, its own sum of the colors kept. Refused: an object of the beam in the sim, which no rule reads; the inner and outer layers with their count, which the client would interpolate by a sum of one game.
- **A defense's shot reaches its clients as its last shot.** A unit of defenses holds each one's last shot, its tick and the unit it struck, sent on change to whoever sees the unit, as a slot's shot reaches them as the rise of its ready tick, and its client sees a shot in each change and plays it as it plays a slot's, its effects and its beam. Refused: the pulses' times sent, whose scans change them each scan and which no client reads; an event of the shot, which a client that joins or misses a frame would not hold.
- **A defense fires from a barrel of its own.** The look gives each defense a weapon group of its own after its slots', whose barrel in each state is its weapon's `LaserBoneName` on the state's own model, so its shot's effect and its beam start there by the one route of a slot's. A slot's laser starts at its slot's barrel, the bone the Laser General's tanks name as their `LaserBoneName`; the Avenger's designator, whose slot names no barrel, starts at its unit. Refused: a bone each beam names, which the client would place in each model as a shot fires, a second way to find a barrel.

### A missile's flight

- **A steered flight may coast before it ignites.** A steer's `ignition_ms` flies the projectile along its first heading at its launch speed, with no thrust, no turn and no hit, that long, its fuel counted from its ignition, as Zero Hour's missile coasts in its `LAUNCH` state, unarmed (`MissileAIUpdate::doLaunchState`, `projectileHandleCollision`). Refused: a straight run counted from the ignition, as the original's `m_noTurnDistLeft`, a second count of meters for one frame's coast of three missiles.
- **A steered flight may fall.** A steer of `fall_gravity` falls as its fuel runs out, from where it stood along its last step's velocity by that gravity, each point computed from where its fall started (04-capabilities/actions.md, A falling projectile is a closed form), and ends where it meets the ground or a unit its `hits` selects, its end delivered there, as Zero Hour's missile does with no fuel, its locomotor's thrust and turn gone and its physics' gravity on (`MissileAIUpdate::doAttackState`, `PhysicsBehavior::applyGravitationalForces`); a steer of none ends where it stands, as a missile of `DetonateOnNoFuel` detonates. Its gravity is the steer's own, as the engine holds no gravity of a match. Refused: a fall as its target is lost, which the original's missile does not do: `airborneTargetGone` destroys it a few frames later with no detonation (`doKillSelfState`). This replaces, for such a steer, *Fuel ends every steered flight* (04-capabilities/actions.md, Fuel ends every steered flight).

### Designation

- **An attacker may gain by its target's tags.** The mode's `[combat] target_modifiers` lists `{ when, modifier }`: an attacker whose attack's target holds the tags of `when` as it fires holds the modifier until it fires at a target that does not, as Zero Hour's `FiringTracker::shotFired` sets and clears `TARGET_FAERIE_FIRE`. Refused: a bonus each weapon names, as the original's bonus is the game's.
- **A designator converts to a hit's modifier.** A weapon of `STATUS` damage of `FAERIE_FIRE` converts to an attack of no damage whose `on_hit` applies the modifier `designated` of its `PrimaryDamage` in milliseconds and the tag `designated`, as the poison converts to its hit's modifier.

### Assists

- **An attack may ask for help.** An attack's `assist = { range }` asks, as it fires at a unit, each unit of its player within the range whose type takes `combat.assists = { weapon, shots }`, that lives, is done and whose weapon is ready, to fire that weapon at the unit for its shots, as Zero Hour's `RequestAssistRange` and `AssistedTargetingUpdate` do; the assistant's attack is an attack of its own aim, which the assist sets. Refused: an order the engine issues for the player, which its log would not hold.

### Countermeasures

- **A type may throw decoys.** A type's `combat.decoys = { when, unit, volley, volleys, every_ms, chance, delay_ms }`, while its unit holds `when` and stands airborne, throws `volley` units of `unit` each `every_ms` for `volleys` once a projectile is fired at it; each steered projectile fired at it draws on the stream once, below `chance`, to turn after `delay_ms` toward the nearest of its last volley, as Zero Hour's `CountermeasuresBehavior`; its volleys refill as a clip that refills at home. Refused: a decoy each missile chooses for itself, which the original does not do.

## Losses

- **Flares stand.** A flare stands where it was thrown and does not fly from its aircraft.
- **A missile's death.** A missile shot down shows no disintegration.
- **A beam's ends.** A beam plays no particle system at its start or its end, where the original's `LaserUpdate` plays its `MuzzleParticleSystem` and `TargetParticleSystem`; it does not punch through the place of a target that goes, by its `PunchThroughScalar`; a curved beam, of an `ArcHeight`, and one tiled by its length, of a positive `TilingScalar`, are dropped, each counted.

## Checks

Each check states exact values, hand-computed in its test.

- **Projectile life.** A projectile of a life of 10 struck for 10 ends with no hit and no end, and one struck for 5 flies on.
- **Beam.** A defense's last shot is its clients' shot, of its action at the unit it struck, drawn as a strip of each layer from its barrel to its target for its time, which follows its target and holds where a target that went last stood; the import writes the Avenger's beam's layers as its draw computes them.
- **Defense.** A unit of a defense of a 5-tick weapon of range 4 fires at the nearest unit of its first filter within 4, at its spawn and each 5 ticks after, takes a unit of its second filter only when none of the first stands within range, and fires on while it attacks.
- **Ignition and fall.** A steer of an ignition of 3 ticks coasts at its launch speed for 3 ticks, striking nothing, then thrusts; one that falls stands at each point its fall computes and strikes the unit it meets, and one of no fall ends where its fuel runs out.
- **Designation.** An attacker of the target modifier fires at a designated target at its faster rate and at another at its own.
- **Assist.** A unit firing at a unit draws one assistant within range to fire at it for its shots, and none beyond it.
- **Decoys.** A projectile drawn to a decoy turns toward it after its delay and ends on it.
- **Import.** The Patriot missile converts with its life, armor and tags, the Paladin's defense with its targets, the Avenger's designator with its modifier, the Patriot's assist, and the aircraft's decoys.
- **Zero Hour's check.** A play on Tournament Desert: America's Avenger shoots down every missile of a GLA Tank Hunter's volley, and a Paladin's laser one of two.
