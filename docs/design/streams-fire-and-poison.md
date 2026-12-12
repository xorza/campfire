# Streams, fire and poison

A slice's proposal, R8 of [the roadmap](../../.notes/ROADMAP.md). At its end, a player of a Zero Hour skirmish sees:

- the Toxin Tractor and the Dragon Tank spray their streams, a line through their shots, and a stream that strikes a garrisoned building kill the soldiers inside;
- a soldier struck by toxin go on losing life for 3 s;
- a Scud's toxin warhead leaves a field that hurts what stands in it for 30 s, and a Nuke Cannon's shell a radiation field;
- flame set a unit or a building aflame, burning for 5 s.

Its plan is `.notes/PLAN.md`'s R8; its facts are [Zero Hour's streams, fire and poison](../research/zero-hour-streams-fire-and-poison.md). When the slice ends, its lasting decisions fold into `04-capabilities/combat.md`, `04-capabilities/stats.md`, `04-capabilities/actions.md`, `04-capabilities/interaction.md`, `02-engine-core.md` and `09-zero-hour.md`, and this document goes.

## Decisions

### Streams

- **A stream is a look of its shots.** A projectile type's look may take `stream = { texture, width, tiles, scroll, shots }`: the client draws a strip through the living projectiles of one source and one action, in the order fired, broken where the aim changed or a shot went, through the newest `shots` alone, as Zero Hour's `W3DProjectileStreamDraw` joins the missiles its `ProjectileStreamUpdate` keeps; the shots stay the steered flights the import already makes of a `MissileAIUpdate`. Refused: an object of the stream in the sim, which no rule reads; a beam from the barrel to the target, which a turning tank's stream does not follow.
- **A detonation as the fuel ends is the steer's end.** A missile of `DetonateOnNoFuel` ends as its fuel runs out, its end delivered there, which the steer already does (04-capabilities/actions.md, Fuel ends every steered flight), so the import takes it.

### Garrison clears

- **A hit may clear a container.** Interaction's listed effect `clear = { count, riders }` kills up to `count` of the riders of its unit that its filter `riders` selects, in the order they entered, as Zero Hour's `GarrisonHitKillCount` kills those of its `GarrisonHitKillRequiredKindOf`; the import runs it from the weapon's `on_hit`, in a `first` whose `when` is the tag `clearable` of a garrison not `ImmuneToClearBuildingAttacks`. Refused: a projectile's own `clears`, a second way for a hit to act beside its lists; a damage kind that only riders take, `KILL_GARRISONED`, which needs the building's armor to pass it on.
- **A shot meets shrubbery by its tag.** `ProjectileCollidesWith = SHRUBBERY` converts to the projectile's hit of every unit of the tag `shrubbery`, of `KindOf = SHRUBBERY`, as the streams name it, in place of the weapon's drop.

### Damage over time

- **A modifier's interval may cast an action.** A modifier's `interval_action` names an action of the kind `interval` in its package, which its source casts unslotted at its carrier each interval, at the instance's rank, before the hook `on_interval`, as an action's delivery and a death already run theirs, and as StarCraft II's buff names its periodic effect by its id; a source the match no longer holds, or of no team, casts nothing. Refused: a list of the modifier's own, a second home for lists beside the actions'; a negative regen, which no armor, kill or death kind reaches; an interval hook in the rules package's script, a call for each carrier each interval.
- **A poison is its hit's modifier.** A weapon of `POISON` damage applies, in a `first` of its `on_hit` whose `when` is the tag `poisonable` of a type of a `PoisonedBehavior`, the modifier `poisoned_<amount>` of the times most of the game's poisoned objects give, 100 ms and 3000 ms, whose interval casts `poison_<amount>`: the weapon's amount of `POISON`, which the victim's armor takes as it took the hit, so each tick deals what the hit dealt, as `PoisonedBehavior` deals again its actual damage. Refused: a response to the damage taken, which only the fire's limit needs; an amount captured from the hit, which no param carries yet.
- **A reapply keeps the interval's clock.** An instance renewed keeps when its next interval comes, so a unit struck again each 40 ms still takes its poison each 100 ms, as Zero Hour takes the sooner of the two and Unreal's `NeverReset` period policy keeps the progress.

### Objects a list creates

- **A weapon's end may run a list.** An attack of a projectile takes `on_end`, the list it runs where its projectile ends, from its attacker of its allegiance as it fired, as an action's delivery runs its own, and as Zero Hour's `ProjectileDetonationOCL` creates its objects where the projectile detonates (`DumbProjectileBehavior::detonate`, which fires its detonation from the projectile); the load refuses `on_end` of an attack of no projectile, which ends nowhere. Zero Hour's `FireOCL` creates its objects at its attacker as it fires (`ObjectCreationList::create(ocl, sourceObj, nullptr)` in `Weapon::privateFireWeapon`), the death weapons' and the powers' bombs alone, so it is a death's list, which R11 brings with `FireWeaponWhenDeadBehavior`, and the import drops it. This is the shared mechanism of every slice whose objects a list creates: a list of spawns, which a death's actions, a weapon's end, a power and an upgrade each run (04-capabilities/actions.md, A spawn may name its team).
- **An end reaches its point.** The `on_end` of a delivery or of an attack's projectile reaches the point it ended at, where an effect that takes a point, as a spawn, applies, as an `on_resolve` aimed at a point does. Refused: an end of no place, whose spawn could stand only at its source; the attacker's place, which is `FireOCL`'s and not the detonation's.
- **A field is no player's.** A weapon's end spawns its objects on the neutral team. Refused: the attacker's own, as Zero Hour makes them, whose player would select the field and whose enemies would shoot it, as the engine has no unit its player cannot select and chooses no target by the damage its armor takes, where Zero Hour's field is not `SELECTABLE` and its `HazardousMaterialArmor` takes no damage an attacker estimates.
- **A splash may spare by its tags.** A splash's `affects` is a filter of relations and tags, as an area's `affects` and StarCraft II's search filters of an area effect are, so `NOT_AIRBORNE` converts to `!air_target`, as Zero Hour's `dealDamageInternal` skips an object `isAirborneTarget`. Refused: a flag of the airborne alone, a notion of one game's.
- **A splash needs no projectile.** An attack of no projectile may splash, its rings dealt about the place its target stood as it struck, or the point of the ground it aimed at, as its hit lands, a slow one's later at that place, as Zero Hour deals a radius weapon of no projectile at its victim's position as it fires, and a delayed one there (`Weapon::privateFireWeapon`, `setDelayedDamage`). Refused: a projectile of no flight made for it, a unit spawned for each shot. A radius of no projectile whose `NOT_SIMILAR` spares the allies of its attacker's own type drops, as no filter names that set.
- **A type may fire at its place.** A type's `combat.pulses` lists `{ weapon, delay_ms }`: from its spawn and the delay on, its unit fires each named attack at its own place whenever the weapon is ready, its period or its clip's reload after its last shot, its splash going off there as a hit of no projectile's, as Zero Hour's `FireWeaponUpdate` force-fires at its object's position (`FireWeaponUpdate::update`); a dead, unfinished or contained unit waits, as the original fires from no object under construction. The load refuses a pulse of no splash, of a projectile or of a clip that refills at home, which would strike no unit there. Refused: an area's modifier of an interval damage, whose first damage comes an interval after each unit enters, not in the field's beat; a slot whose attack aims at its own unit, which would hold the unit's attack and its choice of target.

### Fire

- **A type answers the damage it takes.** A type's `combat.responses` lists `{ kinds, limit, window_ms, modifiers }`: each damage of a kind it names that takes life of a unit it leaves living renews the response's window, and, unless the unit holds one of the response's modifiers, takes that life from its `limit`, which is whole again once more than `window_ms` passed since the last such damage; at none or below it applies its modifiers from the damage's source, the limit left spent, as Zero Hour's `FlammableUpdate::onDamage` ignites an object neither aflame nor burned at its limit and refills it only past its expiration, and as StarCraft II's damage response answers its kinds. A limit of 0 answers every such damage. Refused: a tag filter `when`, which reads the tags a modifier gives only at the tick's stats refresh, so a second damage in the tick would apply a second instance from another source; the mode's `struck` widened by kind, which no type tells apart; a response in the rules package's script; a param `amount` of the life taken, which no response reads.
- **Aflame is a modifier, burned a tag.** The flame response applies a modifier of the tag `aflame` for the burning's time, whose interval casts its damage of `FLAME`, as `FlammableUpdate::doAflameDamage` deals it; an object of no damage and a burned delay, as Zero Hour's trees, is burned by that interval instead, which applies the modifier `burned` of the tag `burned`, for good, once the delay passed, as `FlammableUpdate::update` burns it then; holding it, the unit answers flame no more. The client draws `AFLAME` and `SMOLDERING` by the two tags.

## Losses

- **A stream that falls.** A toxin missile whose fuel runs out ends there, where the original's falls to the ground before it detonates.
- **A stream's roof.** A stream is not raised over its vehicle's roof.
- **A clear's hit.** A hit that clears riders deals its damage too, where the original's missile is destroyed in place of its detonation, and its kills credit no one.
- **A splash clears.** A splash on a garrison clears it, as its `on_hit` runs for each unit the splash deals to, where the original clears only on its missile's collision.
- **A heal leaves poison.** A heal does not end a unit's poison, as the original's `onHealing` does.
- **A poison's amount.** A tick deals its weapon's amount of `POISON` through the victim's armor, with none of the hit's bonuses or splash falloff, where the original deals again the damage its hit dealt.
- **Two poisons.** Two weapons of different amounts poison a unit twice at once, where the original keeps the last hit's amount alone.
- **A poison's source.** A poison whose source the match no longer holds stops, where the original's goes on from a source gone.
- **A poison's times.** Every poisoned type takes the times most of them give.
- **Trees do not burn.** A tree, of a `HighlanderBody`, has no life, so flame never sets it aflame, and its `FireSpreadUpdate` and `FireWeaponCollide` do not import.
- **No fire wall.** The Dragon Tank's fire wall, its `FIRE_WEAPON` button's secondary weapon, whose detonations create a `FireWallSegment` `LIKE_EXISTING`, does not import.
- **A burning's flames.** A unit aflame draws its look's `AFLAME` state, not the flames the original's body adds at its `Aflame` bones.
- **A burning's source.** A burning whose source the match no longer holds deals no more damage, and a tree's never burns out, where the original's goes on.
- **Burned at once.** An object of both a burning's damage and a burned delay, which none of the game is, is burned as it ignites.
- **A field's kills.** A field's damage credits no player, where the original credits the player whose shot left it.
- **A field's height.** A field left by a projectile that ended on a unit stands at the center of the unit's volume, where the original's `ON_GROUND_ALIGNED` field stands on the ground.
- **A pulse's quiet.** A pulse fires on while its unit attacks, where the original's `ExclusiveWeaponDelay` holds it for that time after its object's last shot, as the Microwave Tank's emitter does.

## Checks

Each check states exact values, hand-computed in its test.

- **Stream.** The client's strip of three shots of one source, weapon and aim passes through their three points, and a shot at another aim starts a second strip.
- **Clear.** A clear of a count of 1 and a filter of riders that do not hold kills the first walker to enter of a humvee's crawler and two walkers, then the second, then none, the crawler left whole.
- **Interval action.** A modifier whose interval of 500 ms casts a damage of 2 deals 2 at 500 ms and at 1000 ms, a reapply at 667 ms keeps the next at 1000 ms, and a source gone at 667 ms casts no more.
- **Response.** A response of a limit of 20 and a window of 2 s applies its modifier at the damage that takes the limit to 0, not before, from that damage's source alone in its tick; held, a damage takes nothing from the limit; past its modifier, within the window, it applies again at once, and after more than 2 s of no such damage it starts from 20; a limit of 0 answers the first damage.
- **Pulse.** A unit of a pulse of a weapon of a 5-tick period and a splash of 3 deals its damage to each unit within 3 at its spawn and each 5 ticks after; delayed 3 ticks, of a clip of 2 that reloads in 20 and a period of 4, in ticks 3, 7, 27 and 31; dead, none until it lives again.
- **Weapon end.** An attack whose `on_end` spawns a unit spawns it where its projectile ends, of its attacker's allegiance, and an attack of no projectile that names `on_end` fails the load.
- **Filtered splash.** A splash of `all:!sheltered` deals nothing to a sheltered unit within it.
- **Import.** The toxin gun converts with its stream look and a clear of 2 infantry; a poison weapon's hit applies `poisoned_<amount>` to a `poisonable` unit, whose interval casts its amount of `POISON` each 100 ms for 3000 ms; a tree's flame response of a limit of 2 and no window, whose burning burns it out 2,500 ms in, and a building's of 20 and 2 s, whose burning casts its 5 of `FLAME` each 500 ms; a poison field's pulse of its weapon; a missile's detonation list of one object on the ground its spawn on the neutral team, of its object's lifetime, and a `FireOCL` and a list of two objects each dropped by its cause.
- **Zero Hour's check.** A play on Tournament Desert: GLA's Toxin Tractor sprays America's Rangers, which die poisoned; a Scud's toxin warhead leaves a field that hurts a Ranger standing in it.
