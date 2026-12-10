# Stats

## Mechanism

- **Unreal's Gameplay Ability System, where the field agrees.** A base value from type and level, a current value modifiers change through one formula, stacks counted by source, and tags that block actions and grant immunity; movement and pools follow League of Legends, where its rules are exact.

## Stats

- **One formula, order-free.** `value = (base + Σ add) × (1 + Σ pct) × (1 − max cut)`, clamped to the stat's limits: `add` and `pct` sum, so modifier order never matters, and only the largest `cut` counts, as only the strongest slow does in League of Legends; each product rounds once.
- **The engine reads only the stats its mechanisms need,** bound by the mode's names; a stat the mode does not declare keeps its type's value.
- **Regen carries its remainder,** so a second gains exactly the regen.

## Pools

- **At most eight pools,** so a unit's pools are fixed arrays a rollback copies without allocating.
- **A rising maximum raises the amount by as much, and a falling one keeps it.** League of Legends' rule, where Dota 2 keeps the fraction, which needs a rounding the engine does not take.
- **A pool regains a share of its maximum.** A pool's `regen_share` names a stat of the share of its maximum it regains a second, besides its `regen`, rounded down and carried as regen is, so a propaganda tower's aura heals each unit 1 % of its own most life a second, as `PropagandaTowerBehavior` heals `HealPercentEachSecond` of the unit's maximum. Refused: a heal by a script each pulse, beside the aura's pass that already holds the modifier; a regen scaled by a param, which reads its source's stats, the tower's, not the healed unit's.

## Modifiers

- **An interval's policy at a respawn.** A dead carrier's intervals run no hook, and keep their clock; as the carrier comes back, the modifier's `interval_revival` says what its interval does: `continue`, the default, comes when it would have, `reset` comes a whole interval later, and `fire_and_reset` comes at once, then a whole interval on, the three policies of Unreal's `EGameplayEffectPeriodInhibitionRemovedPolicy`. An interval never comes twice in one tick, so a clock that fell behind does not burst.
- **One instance per id and source.** A carrier holds at most one instance of an id from each source; a reapply refreshes, stacks or is ignored, as the modifier says.
- **A held modifier may hold from one source.** A modifier's `held_sources = "one"` keeps, of the holds a carrier takes of it in a tick, the lowest source's alone, so two towers heal a unit once, as `attemptHealingFromSoleBenefactor` takes one benefactor and Dota's auras of one name do not stack. Refused: an instance from each source, under which every tower in reach adds its heal.
- **A duration counts whole ticks from the end of its tick,** so it holds the same at any rate to within one tick.
- **An instance lives while something keeps it.** A passive's rank, an aura, an area, a player and an application each keep it; it ends only when nothing does.
- **An instance ends with its last stack.** An instance left with no stack ends, with its clock, its hooks and intervals, whether its stacks ran out or a script wrote `m.stacks = 0`, so the two ways to none end alike; a passive stays with none, as its rank keeps it. Refused: an instance of no stack that `has_modifier` reported and whose intervals ran on.
- **A script's write of stacks is refused above the limit.** `m.stacks = n` above the modifier's `max_stacks`, or past what a count holds, fails the call with `StatsRefusal::StacksAboveMax`, as a negative one fails with `NegativeStacks`, and a restore refuses an instance above it, so a per-stack change counts at most the limit's times. Refused: a clamp to the limit, which hides a script's error and has it read back a value it did not write; a limit that binds applications alone, which leaves a per-stack stat open to any count.
- **A book is one shared allocation, and a handle reads its modifier's spec from it.** `ModifierBook` is one `Arc` of its tables, as the param and item books are, a name table alone keeping its own for `MatchNames`; a script's handle holds its modifier's id and the book, and reads the limit and the state's fields there. Refused: an `Arc` a field, whose `same` compared three pointers that never differ; an `Arc` of each spec's state schema for each handle to clone, a second owner of package data; a read through the script view's column, by which the handle's module and the column's import each other.
- **Passives by one pass.** Each source pushes what its units want into one list, and one pass applies it and releases the rest, visiting only the units whose source or modifiers changed.
- **The holds of an instance agree on its rank.** An instance from one source has one rank, the highest any of its holds asks: a grant above it raises it, renewing its shares and keeping its stacks; a grant of a hold that asks a rank of its own, an action's passive or toggle, lowers it once no other such hold keeps it; every other grant joins the instance and changes nothing else, as an aura's or an area's hold joins one its source's own application made, so no hold runs the modifier's `reapply`; and the last of those holds gone, the rest keep it at the first rank. A source that wants one hold twice, as one action in two slots, grants it once, at the higher rank. Refused: a grant that applied at its own rank whenever it differed, under which a passive at rank 2 and an item at rank 1 renewed the instance at each stage, three times a tick, so an interval never fired and a `stack` modifier gained a stack each time; the passive's rank winning while others join, which left an item's hold at the rank of a passive gone; a held modifier applied to an instance it did not hold, under which a unit that walked into an aura of a modifier its source had applied gained a stack, or had its shield refilled; a rule of the item data against an action with a passive, which bars content to suit the pass.
- **Stats builds what the actions read of it.** The param book of every action and modifier, the modifier effects, `modifier`, `purge` and `restore`, the ways each modifier is applied and the grants of the actions' passives and holds are stats', as it sits above `actions`; it builds each from the actions' data once their load checked it, and pushes the passives' grants right before each grant pass, ordered against the actions' sets ([Actions](actions.md#mechanism)).
- **Auras with no linger.** Every unit within an aura's radius holds its modifier, and loses it the tick it leaves; the sim has no flicker to hide.
- **An area holds as an aura does.** An area's `inside` projects each of its modifiers, on its source, on the source's other allies or on the others that may be attacked, and the one pass that holds auras selects both, by the filter and the living test, as a Dota thinker carries an aura. Refused: a walk in each capability, which disagreed on a unit of no life and on the tags a filter selects only when it names them.
- **Player modifiers are upgrades.** A player's modifier holds on each living unit it selects, so an RTS's upgrades and a guild's bonuses are player modifiers.
- **A magnitude is captured at application,** as the Gameplay Ability System captures one: a later rank changes the next application, not one held. A scaling stat change follows its source's stats while held, as League of Legends' bonus-scaling passives do, so the load refuses a loop between such changes.
- **An application never fails after its call.** The load checks that every way a modifier is applied gives each param it reads, so no application fails later.
- **A unit type takes modifiers by upgrades.** A type's `upgrades` lists entries of `triggers`, modifier ids any one of which, or with `all` every one, its player's modifiers and its own must hold, `conflicts` none of which they may hold, and the `modifier` the unit takes while they are met, held by a hold of its own (An instance lives while something keeps it), as Zero Hour's `UpgradeMux` tests `TriggeredBy`, `RequiresAllTriggers` and `ConflictsWith` and OpenRA's `GrantConditionOnPrerequisite` grants a condition. A unit tests its entries as it spawns, as its site completes, and as it or its player gains or loses a modifier, and the test visits only the units of the types that name that modifier. Refused: a player modifier for each type an upgrade changes, whose filter would need a tag for each of Zero Hour's 643 types of its factions, past the 256 a match holds; the effect written into the research, which differs by type.
- **A hurt type may hold a modifier.** A type's `hurt = { below, modifier }` holds the modifier while its life share is at most `below`, as Zero Hour moves at its locomotor's `Damaged` numbers from `MovementPenaltyDamageState`; the import's modifier adds the differences to `move_speed`, `turn_rate` and a new stat `acceleration`, each exact. The hurt is one more of the type's upgrades, of no trigger and a share of life, which the upgrades' pass holds as it visits a unit whose life changed (04-capabilities/stats.md, A unit type takes modifiers by upgrades). Refused: the damaged numbers in the locomotor's data, which no slow or haste would then reach; a hold of its own beside the upgrades', which the eight bits of a modifier's holds have no room for and whose pass would repeat the upgrades'.

## Tags

- **A tag has properties only when the mode gives them:** it blocks moving, an action group, being a target or taking damage, hides or detects, or makes the unit immune to modifiers that grant other tags.
- **One question each.** Each system asks only its own question of the tags, and none reads modifiers for a tag.
- **Stopped, not dropped.** A block keeps the order behind it, and the action runs again when it ends, as League of Legends buffers input; an interrupted windup starts again from nothing, as Dota 2's cast point.
- **Immunity suppresses, not refuses,** as tags are derived: a suppressed modifier takes effect again when the immunity ends, and no order of modifiers changes the result.
- **The engine's tags hold the first places,** each declared by its module, so they are numbered the same in every match.
- **Airborne is a tag of height.** A flier holds the engine's tag `air_target` while its height above the ground passes its airborne height, granted and taken as it crosses it, as Zero Hour marks `OBJECT_STATUS_AIRBORNE_TARGET` and OpenRA grants its `AirborneCondition`; a weapon picks air or ground targets by it; its name says what it serves, as `airborne` is a game's own word, the test MOBA's knock-up. Refused: the tag of the type's layer, fixed per type, under which a helicopter on its pad is immune to ground weapons.

## Levels

- **A level is state, and stats follow it at once.** `progression` changes it.

## State and derived

- **Stats and tags are derived, never state.** They are computed again whenever a unit's modifiers, level or type change, and after a restore, before any system reads them; the parts that hold a stat's effect, a step and the pools' maxima, are state.
- **Stats' rules as data, planned.** With the slice that needs each: `Mul` and `Set` modifiers with a priority, hooks and intervals that stats owns, and a unit's pools as `Option<Meter>` with a niche in place of a fixed array of 256 bytes.

## Network

- **A client derives what it predicts.** It keeps its own units' modifiers as the server sends them and derives their stats, tags and step as the server does, so its predicted movement obeys them; it creates no modifier but an aura's, so a stun learned late costs a correction.
