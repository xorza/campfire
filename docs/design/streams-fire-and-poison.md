# Streams, fire and poison

A slice's proposal, R8 of [the roadmap](../../.notes/ROADMAP.md). At its end, a player of a Zero Hour skirmish sees:

- the Toxin Tractor and the Dragon Tank spray their streams, a line through their shots, and a stream that strikes a garrisoned building kill the soldiers inside;
- a soldier struck by toxin go on losing life for 3 s;
- a Scud's toxin warhead and a toxin shell leave a field that hurts what stands in it for 10 s, and a nuclear tank's death a radiation field;
- flame set a unit or a building aflame, burning for 5 s, and a burning tree set the next on fire.

Its plan is `.notes/PLAN.md`'s R8; its facts are [Zero Hour's streams, fire and poison](../research/zero-hour-streams-fire-and-poison.md). When the slice ends, its lasting decisions fold into `04-capabilities/combat.md`, `04-capabilities/stats.md`, `04-capabilities/actions.md`, `04-capabilities/interaction.md`, `02-engine-core.md` and `09-zero-hour.md`, and this document goes.

## Decisions

### Streams

- **A stream is a look of its shots.** A projectile type's look may take `stream = { texture, width, tiles, scroll, shots }`: the client draws a strip through the living projectiles of one source and one action, in the order fired, broken where the aim changed or a shot went, through the newest `shots` alone, as Zero Hour's `W3DProjectileStreamDraw` joins the missiles its `ProjectileStreamUpdate` keeps; the shots stay the steered flights the import already makes of a `MissileAIUpdate`. Refused: an object of the stream in the sim, which no rule reads; a beam from the barrel to the target, which a turning tank's stream does not follow.
- **A detonation as the fuel ends is the steer's end.** A missile of `DetonateOnNoFuel` ends as its fuel runs out, its end delivered there, which the steer already does (04-capabilities/actions.md, Fuel ends every steered flight), so the import takes it.

### Garrison clears

- **A hit may clear a container.** Interaction's listed effect `clear = { count, riders }` kills up to `count` of the riders of its unit that its filter `riders` selects, in the order they entered, as Zero Hour's `GarrisonHitKillCount` kills those of its `GarrisonHitKillRequiredKindOf`; the import runs it from the weapon's `on_hit`, in a `first` whose `when` is the tag `clearable` of a garrison not `ImmuneToClearBuildingAttacks`. Refused: a projectile's own `clears`, a second way for a hit to act beside its lists; a damage kind that only riders take, `KILL_GARRISONED`, which needs the building's armor to pass it on.
- **A shot meets shrubbery by its tag.** `ProjectileCollidesWith = SHRUBBERY` converts to the projectile's hit of every unit of the tag `shrubbery`, of `KindOf = SHRUBBERY`, as the streams name it, in place of the weapon's drop.

### Damage over time

- **A modifier may run a list each interval.** A modifier's `on_interval`, an effect list, runs on its carrier from its source each interval, before the hook of the same name, as StarCraft II's buff runs its periodic effect and Unreal's Gameplay Effect executes each `Period`; its amounts may read the modifier's params, captured at application (04-capabilities/stats.md, A magnitude is captured at application). Refused: a negative regen, which no armor, kill or death kind reaches; an interval hook in the rules package's script, a call for each carrier each interval.
- **A type answers the damage it takes.** A type's `combat.responses` lists `{ kinds, when, limit, window_ms, modifier }`: each damage of a kind it names that takes life of a unit whose tags pass `when` takes that life from the response's `limit`, which comes back whole once `window_ms` passed since the last such damage, and at none or below applies `modifier` from the damage's source with the param `amount` the life the damage took, the limit then whole again; with no `limit` every such damage applies it, as StarCraft II's damage response answers its kinds and Zero Hour's `PoisonedBehavior` and `FlammableUpdate` answer `POISON` and `FLAME`. Refused: the mode's `struck` widened by kind, which no type tells apart; a response in the rules package's script.
- **A reapply keeps the interval's clock.** An instance renewed keeps when its next interval comes, so a unit struck again each 40 ms still takes its poison each 100 ms, as Zero Hour takes the sooner of the two and Unreal's `NeverReset` period policy keeps the progress.

### Objects a list creates

- **A weapon's end may run a list.** An attack takes `on_end`, the list it runs where its projectile ends, at the end's point, from its attacker, as an action's delivery runs its own, and as Zero Hour's `ProjectileDetonationOCL` creates its objects where the projectile detonates; a weapon of no projectile runs it where its hit lands, as `FireOCL` creates its objects at the target. This is the shared mechanism of every slice whose objects a list creates: a list of spawns, which a death's actions, a weapon's end, a power and an upgrade each run (04-capabilities/actions.md, A spawn may name its team).
- **A splash needs no projectile.** An attack of no projectile may splash, its rings dealt about its target's ground point as its hit lands, as Zero Hour deals a radius weapon of no projectile at its victim's position. Refused: a projectile of no flight made for it, a unit spawned for each shot.
- **A type may fire at its place.** A type's `combat.pulses` lists `{ weapon, delay_ms }`: from its spawn and the delay on, its unit fires each named weapon at its own ground point whenever the weapon is ready, as Zero Hour's `FireWeaponUpdate` force-fires at its object's position. Refused: an area's modifier of an interval damage, whose first damage comes an interval after each unit enters, not in the field's beat.

### Fire

- **Aflame is a modifier, burned a tag.** The flame response applies a modifier of the tag `aflame`, its duration and an `on_interval` damage of its burning, and a tree's a second, applied with it, that grants `burned` once its delay ends; the response's `when` passes neither tag, as Zero Hour ignites only an object neither aflame nor burned.
- **Fire spreads by a pulse.** A burning tree's spread is a pulse of a weapon whose `on_end` applies `aflame` to the nearest unit its filter selects within its range, as `FireSpreadUpdate` ignites the closest object that would ignite.

## Losses

- **A stream that falls.** A toxin missile whose fuel runs out ends there, where the original's falls to the ground before it detonates.
- **A stream's roof.** A stream is not raised over its vehicle's roof.
- **A clear's hit.** A hit that clears riders deals its damage too, where the original's missile is destroyed in place of its detonation, and its kills credit no one.
- **A splash clears.** A splash on a garrison clears it, as its `on_hit` runs for each unit the splash deals to, where the original clears only on its missile's collision.
- **A heal leaves poison.** A heal does not end a unit's poison, as the original's `onHealing` does.
- **A fire wall stands.** A fire wall's segment does not inch forward.
- **Embers.** A burning tree's embers are drawn by its look, not created as objects.

## Checks

Each check states exact values, hand-computed in its test.

- **Stream.** The client's strip of three shots of one source, weapon and aim passes through their three points, and a shot at another aim starts a second strip.
- **Clear.** A clear of a count of 1 and a filter of riders that do not hold kills the first walker to enter of a humvee's crawler and two walkers, then the second, then none, the crawler left whole.
- **Interval list.** A modifier of `on_interval` damage of 2 every 500 ms deals 2 at 500 ms and at 1000 ms, and a reapply at 700 ms keeps the next at 1000 ms.
- **Response.** A response of a limit of 20 and a window of 2 s applies its modifier at the damage that takes the limit to 0, not before, and starts from 20 again after 2 s of no such damage; a response of no limit applies it with `amount` the life taken.
- **Pulse.** A unit of a pulse of a weapon of a 500 ms period and a splash of 12 deals its damage to each unit within 12 at its spawn and each 500 ms after.
- **Weapon end.** An attack whose `on_end` spawns a unit spawns it where its projectile ends.
- **Import.** The toxin gun converts with its stream look and a clear of 2 infantry; a poisoned type's response of `poison`; a tree's flame response of a limit of 2; a poison field's pulse of its weapon.
- **Zero Hour's check.** A play on Tournament Desert: GLA's Toxin Tractor sprays America's Rangers, which die poisoned; a Scud's toxin warhead leaves a field that hurts a Ranger standing in it.
