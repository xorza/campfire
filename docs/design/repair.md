# Repair and heal

A slice's proposal, R2 of [the roadmap](../../.notes/ROADMAP.md). At its end, a player of a Zero Hour skirmish sees its units mended as in the original:

- a dozer or a worker repairs a building it is sent to, and one idle for 5 s repairs a hurt building of its player near it;
- a hurt vehicle sent to its war factory or arms dealer docks there and is mended in 5 s;
- a hurt infantry unit sent into its barracks heals in 2 s and comes out, and riders heal in the Troop Crawler and the ambulance;
- an ambulance heals the infantry and vehicles round it, and the GLA's vehicles mend themselves once Junk Repair is researched;
- a building regenerates once it took no damage for 3 s.

Its plan is `.notes/PLAN.md`'s R2; its facts are [Zero Hour's repair and heal](../research/zero-hour-repair.md). When the slice ends, its lasting decisions fold into `04-capabilities/combat.md`, `04-capabilities/stats.md`, `04-capabilities/interaction.md`, `04-capabilities/production.md`, `02-engine-core.md` and `09-zero-hour.md`, and this document goes.

## Decisions

### Heals over time

- **A struck unit holds a modifier for a time.** The mode's `[combat] struck` names a modifier that each damage of the pass that takes life applies to its target, from no source, for the modifier's own duration, so each such damage renews one instance, as Zero Hour's `BaseRegenerateUpdate::onDamage` puts its heal to sleep for `BaseRegenDelay`, OpenRA's `ChangesHealth` waits its `DamageCooldown` and Dota 2's Blink Dagger waits 3 s after a hit; an upgrade entry's `conflicts` then holds a heal only while the unit is not struck. Refused: a wait of the life pool's regen, which would also stop the ambulance's heal and Junk Repair's under fire, which the original keeps.
- **A heal over time is regen.** Each heal Zero Hour gives a unit every so often, `HealingAmount` every `HealingDelay`, a share of the most life a second, is a modifier of the life pool's `regen` or `regen_share`, carried as regen is (04-capabilities/stats.md, Regen carries its remainder), so a unit heals the same life a second. Refused: a heal effect each pulse, which would need a timer of its own beside the pool's.
- **An aura may spare its source.** A modifier's `aura` takes `spares_source`, as a splash does, so the ambulance's heal of vehicles passes over the ambulance, as `SkipSelfForHealing` does.

### Containers that heal

- **A rider regenerates.** The regen pass reaches a rider out of the world, as Zero Hour's `TransportContain` and `HealContain` heal their riders each frame, so a container's modifier of regen heals its riders inside. Refused: a heal of the container's own on its riders, which the modifier on them already says. Regen is a pass of each tick, no timer, so a rider's timers still wait (04-capabilities/interaction.md, A rider's timers wait and catch up).
- **A container may heal its riders whole.** A container's `enter` takes `heals = true`: it takes only a rider below its most life, and lets each rider out at its exit once its life is whole, as Zero Hour's `HealContain` lets a rider out once healed and `canEnterObject` refuses a whole one; the heal itself is the container's modifier on its riders (04-capabilities/combat.md, A container's modifier holds on its riders). Refused: a time inside after which a rider leaves, which the heal's share already gives.

### A builder repairs

- **Repair is a builder's own.** A unit type's `repair = { share, targets, reach, idle }` in production makes it repair: the order `repair` of a hurt, living unit its targets take, no site and not sold, walks it within its own `reach` of the unit's body and heals the unit `share` of its most life a second until whole, as Zero Hour's dozer task of `RepairHealthPercentPerSecond`; StarCraft II's SCV repairs by an ability of its own. Refused: a `use` the building gives, of which a type holds one, as the war factory's is its dock; a field of each build action, of which a builder holds one for each building; the reach of its build, as a builder holds several builds and the repair names none.
- **One repairer at a time.** A building heals from one builder: a repair of a building another builder repairs ends, as `attemptHealingFromSoleBenefactor` refuses the second dozer.
- **An idle builder repairs.** A builder idle for its `idle`'s `ms` repairs the nearest hurt unit of its own player within its `range`, between centers on the ground, the lower stable id at one distance, that its repair takes, and finding none waits its time again, as `DozerPrimaryIdleState`'s bored search, for every player's builders, as the original's runs for a human's dozer too; the import's time ends at the first frame past `BoredTime`, as the original compares its frames.

### A dock mends

- **A dock mends one unit at a time.** A unit type's `dock = { filter, ms, reach, point }` in production makes it a repair dock at its `point`, or its body for none (04-capabilities/production.md, A dock has its point): the order `dock` of a hurt unit its filter takes walks it within `reach` there, the first come docks, and the dock heals it its missing life as it docked over `ms` until whole, while the rest wait at its side, as `RepairDockUpdate` and OpenRA's `RepairsUnits` serve one unit; a docked unit whose life is whole leaves the dock. Refused: the original's rate kept from a docker that left hurt, a fault of its last docker's id; a heal of all at once, which the original's queue does not give.

### The client

- **A right click repairs and docks.** A right click of a selected builder on a hurt building its repair takes orders `repair`, and of a selected unit a dock takes on that dock orders `dock`, before the right click's move, as a click on a node gathers (02-engine-core.md, A right-click on a node gathers); a hurt infantry unit's right click on a container that heals enters it.

### The import

- **The import converts every heal of a unit.** `BaseRegenerateUpdate` becomes an upgrade of no trigger, while built and not struck, of a share of `GameData.ini`'s `BaseRegenHealthPercentPerSecond`, and `[combat] struck` takes its `BaseRegenDelay`; an `AutoHealBehavior` of a radius an aura, of its kinds, held from one source, and of none an upgrade of its triggers, each an upgrade module the heals' own stage converts, a `SingleBurst` the repair power's, which its stage converts already; `HealContain` a container that heals, of a share of `TimeForFullHeal`; a transport's `HealthRegen%PerSec` its riders' modifier; `DozerAIUpdate` and `WorkerAIUpdate` a repair of allied and neutral structures, as `canRepairObject` refuses only an enemy's, from the dock range a dozer builds from; `RepairDockUpdate` a dock of allied vehicles but aircraft, as `canGetRepairedAt` takes them, from the dock range, at its model's `DockAction`.
- **What the import leaves to later slices.** `AffectsWholePlayer`, the tech hospital's and the repair bay's, waits for R20's tech buildings; `StartHealingDelay`, the mines', for R11; `CleanupHazardUpdate` for R8, which makes the hazards; and `AutoFindHealingUpdate`, which runs for computer players alone, for R30's skirmish AI.

## Losses

- **A heal's pulse.** A unit heals each tick, where the original heals each `HealingDelay`, each 3 frames for a building, so a unit that leaves an ambulance's radius has its heal to the tick.
- **One healer of each heal.** A unit heals from one healer of each heal module's numbers at a time, where the original's `attemptHealingFromSoleBenefactor` takes one healer of every kind: beside a propaganda tower and an ambulance, a unit heals from both.
- **A damage of nothing.** A damage that takes no life, as one its armor takes whole, does not hold off a building's regeneration, where the original's `onDamage` holds it off for any damage but a heal.
- **A sold building's regeneration.** A building whose sale started still regenerates until it goes, where the original stops.
- **The dock's approach.** A unit waits at the dock's side, not at the original's 5 approach positions, and drives to its point, not from `DockStart` to `DockEnd`.

## Checks

Each check states exact values, hand-computed in its test.

- **Struck.** A unit hit in tick 0 by a struck modifier of 100 ms holds it to tick 4 at 30 ticks a second, one instance from no source, renewed to tick 6 by a hit in tick 2; a heal, a damage of nothing and a killing one leave none.
- **Regeneration.** A building of 1,000 life at 400, struck at 0, regenerates 0.3 % a second from tick 90: 3 life a second; an upgrade of the struck modifier in its conflicts holds nothing while struck.
- **Aura.** An ambulance's vehicle heal of 5 a second heals a tank beside it and not itself; two ambulances heal a unit once.
- **Heal container.** A rider at 50 of 100 in a container of 50 % a second leaves whole at the tick its life reaches 100; a whole rider's entry is refused.
- **Repair.** A builder of 2 % a second repairs a building of 1,000 life from 500 to whole in 25 s; a second builder's repair ends; an idle builder repairs the nearest hurt building of its player within its range after its idle time.
- **Dock.** A tank at 200 of 400 docked at a dock of 5 s gains 40 a second and leaves whole at 5 s; a second tank waits and docks next.
- **Client.** A right click of a builder on a hurt building sends `repair`; of a hurt tank on its war factory sends `dock`.
- **Import.** A barracks heals infantry, a war factory docks vehicles, a dozer repairs, the ambulance's auras and the Junk Repair's upgrade hold their numbers, and the base regeneration's upgrade holds 0.3 %.
- **Zero Hour's check.** A play on Tournament Desert repairs a damaged barracks with a dozer, docks a damaged Crusader at the war factory, heals a damaged Ranger in the barracks, heals one beside an ambulance, and regenerates a building, each to whole.
