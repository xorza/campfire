# Crates and salvage

A slice's proposal, R4 of [the roadmap](../../.notes/ROADMAP.md). At its end, a player of a Zero Hour skirmish sees:

- as GLA, a vehicle its salvager kills leave a salvage crate where it died, which goes after 30 to 35 seconds;
- a GLA unit that drives over it take it: a Battle Bus's armor or an armed vehicle's weapons rise one crate level, up to the second, as the Technical's machine gun becomes its cannon and then its rocket launcher; else, a quarter of the time, a level of veterancy; else 25 to 75 dollars.

Its plan is `.notes/PLAN.md`'s R4; its facts are [Zero Hour's crates and salvage](../research/zero-hour-crates.md). When the slice ends, its lasting decisions fold into `04-capabilities/actions.md`, `04-capabilities/combat.md`, `04-capabilities/interaction.md`, `04-capabilities/progression.md` and `09-zero-hour.md`, and this document goes.

What the roadmap's R4 named and this slice leaves: no skirmish object drops a money, level or unit crate, and none carries a heal or a shroud crate (research, The objects that drop); the money and free unit crates convert, for the supply drop of R20 and the maps' scripts of R31, and the engine's `heal` and `reveal` already serve a game that drops the others. The pilot's veterancy comes with R12's pilots, a crate's squish with R7's crush.

## Decisions

### Deaths that act

- **A death runs its type's death actions.** A unit type's `combat.deaths` lists actions of the kind `death`, which run after the tick's deaths, in their order, each in one call of its `on_resolve` list and script, the dead unit acting at its last point, as Zero Hour's die modules run at `onDie`, StarCraft II's death responses run an effect and OpenRA's `SpawnActorOnDeath` spawns. So a list makes the objects of a death, as `spawn` and `land` make those of a cast and a delivery: this builds the plan's shared mechanism *Objects a list creates* for R8's fires, R11's mines, R12's pilots, R20's holes and R27's deaths. Refused: each game's `on_unit_death` in Rhai, which data could not list and each game would write again; an effect list on the type, of no action, which would need an action's package, params and rules of its own.
- **A death action tests its unit and its killer.** Its `when` tests the dead unit's tags as it died, and its targeting, a filter, selects its killer by how the dead unit's team regards the killer's, alive or not, so a death of no killer, of a killer gone, or of one the filter refuses runs none of a targeted action, which then reaches the killer; `targeting = "none"` runs whoever killed, and reaches nothing, so its effects go to its dead unit, which stands where it fell. The kind takes no cost, cooldown, windup, range, channel, toggle, charge or delivery, as a dead unit has no slot to run them: `CreateCrateDie` tests the dead object's veterancy and its killer's kind and player, and refuses an ally killer.
- **A spawn may name its team.** `spawn.team` puts the unit on a team of the mode, with no player, as `createCrate` puts a crate on the neutral team and OpenRA's `OwnerType = InternalName` on its `Neutral`. Refused: the dead unit's team alone, whose player would see and select the crate.
- **A spawn's life may be drawn.** `spawn.duration_ms_max` draws the life in whole ticks from `duration_ms` to it, both included, from the acting unit's stream, as `DeletionUpdate` draws its frames from `MinLifetime` to `MaxLifetime`. Refused: the mean, which a player times wrong by up to 2.5 s.

### Pickups

- **A pickup goes to the first unit that touches it.** A unit type's `pickup = { action, takers, radius }` makes its units pickups: each tick after collision, of the living units of a player on its layer whose bodies come within `radius` of its center, and that `takers` selects by how its team regards theirs and their tags, the lowest stable id takes it. Its action, of the kind `pickup`, runs in one call, the taker acting and the pickup reached, and the pickup despawns as the call ends, as `CrateCollide::onCollide` executes and destroys the crate and OpenRA's `Crate` disposes as its collector crushes it. Refused: a use by touch, as a use is an order run through a use slot that a taker would need; OpenRA's crush classes, a taker's locomotor's, where Zero Hour's crate chooses its takers; a body that collides, as a crate blocks nothing.
- **The taker acts.** Its allegiance spawns a free unit, its player takes the money, and `to = "source"` reaches it, as OpenRA activates a crate's action on its collector. A taker whose tags block `use` takes none. The kind takes a script, params and the `on_resolve` list alone.
- **Mines and crushes share the touch, not the section.** A mine acts on its toucher, from the mine's own side, and a crush runs from the crusher, whose pass would otherwise visit each crushable unit each tick, so R11 and R7 each give their own section over the pickup's test of touch.

### Effects

- **The first case that holds.** A listed effect `first = [{ when, chance, then }]` queues the `then` list of the first case whose `when` holds on the unit it applies to and whose `chance`, 1 by default, draws, from the acting unit's stream, at the list's queue, as StarCraft II's switch effect runs the first case whose validator passes and OpenRA's crate draws among the actions that can help its collector. Refused: the salvage crate's choice in a rules package's script, which needs an action's script and its modifiers of another package, for a choice data states.
- **A resource is an effect.** `resource = { name, amount, amount_max }` pays the player of the unit it applies to, a draw from `amount` to `amount_max`, both included, with a maximum; it declares the `add_resource` call, which queues the same effect for a player (04-capabilities/actions.md, An effect declares its call with its key). A unit of no player takes nothing.
- **A level is an effect.** `xp = { track, levels }` gives a unit the experience its type needs for that many levels more on the track, none past its last, as `gainExpForLevel` does, beside `xp = { track, amount }`; its call is `add_levels`.

### Zero Hour

- **A crate template is a death action.** A template of chance 1 and one crate becomes an action of the kind `death` of each object whose `CreateCrateDie` names it: its veterancy the `when`, its killer's kind and science the targeting's tags among `enemies`, and a spawn of its crate on the neutral team, or the dead unit's under `OwnedByMaker`. A template of no killer's kind or science still targets `enemies`, as `CreateCrateDie::onDie` refuses an ally killer before any template and `testKillerType` a death of no killer. A template of a draw is dropped with its cause; none that an object names has one.
- **A science a crate tests is a tag.** The perk of a science a template or a crate's `PickupScience` names grants a tag of its name to every unit of its player, as a perk's modifier is a player modifier (04-capabilities/progression.md, A perk's modifier is a player modifier), and `SALVAGER`, `WEAPON_SALVAGER` and `ARMOR_SALVAGER` are tags.
- **A level holds its set tag.** The veterancy's `veteran`, `elite` and `heroic` modifiers grant `set_veteran`, `set_elite` and `set_hero`, as `Object::onVeterancyLevelChanged` sets one set condition and clears the others, so the salvage crate refuses a heroic level and the sets of a veterancy hold (09-zero-hour.md, Weapon sets and bonuses). And a trainable type holds the tag `trainable`.
- **A crate object is a pickup.** Each object of `Crate.ini` becomes a unit type of its model, of no body, its `DeletionUpdate` the life its drop draws, and a pickup of its geometry's major radius, whose takers are its `RequiredKindOf` and `ForbiddenKindOf`, structures only under `BuildingPickup`, and its `PickupScience`. A `ForbiddenKindOf = PROJECTILE` states nothing to drop, as a projectile has no body that touches.
- **The salvage crate is a list.** Its action's `on_resolve` is one `first` of the cases of `SalvageCrateCollide`, to the taker: an armor salvager at crate level one rises to two, purging the first, then one at none rises to one; a weapon salvager the same, on its `WeaponChance`; a trainable unit below heroic gains a level on its `LevelChance`; else its player takes `MinMoney` to `MaxMoney`. The levels are the import's modifiers `crate_upgrade_one` and `crate_upgrade_two`, which grant R3's tags.
- **The other crates.** A money crate pays its `MoneyProvided`, and drops its `UpgradedBoost` with its cause, as no skirmish object drops it and the supply drop of R20 takes the boost with its upgrade's tag; the free unit crate spawns its `UnitCount` at its taker. A level crate of an `EffectRange` reaches its taker's player's units alone, which no filter of teams states, and the pilots' come with R12: both are dropped with their causes.

## Losses

- **A crate's place.** A crate stands at its dead unit's point, facing its type's way, where the original seeks a free place within 5 and faces it at random; as it blocks nothing, no unit is pushed.
- **A crate's sight.** Every player who sees its place sees a salvage crate, where the original draws it for a GLA player alone, and no cursor selects one.
- **A crate's touch.** A crate touches as a circle of its box's major radius, from its center.

## Checks

Each check states exact values, hand-computed in its test.

- **Death actions.** A unit of a death action that spawns at its point, targeted at `enemies:hero`, killed by a hero enemy spawns one unit there, on the named team, of a life drawn within its bounds; killed by an ally, by a non-hero or by `ctx.kill`, none; its `when` refuses a unit of a refused tag.
- **Pickups.** A pickup two units touch in one tick goes to the lower stable id, runs its list once and despawns; a unit beyond its radius, of no player, of a tag `takers` refuses, or on another layer takes none.
- **Effects.** A `first` of three cases queues the second's list when the first's `when` fails; a case of chance 0 never, of chance 1 always; `resource` pays a draw within its bounds to the reached unit's player; `xp.levels = 1` brings a unit at 30 of thresholds 50, 75 and 150 to 50, one at 75 to 150, and one at its last level nothing.
- **Import.** The Technical's salvage death action and the salvage crate's pickup and cases; the money and free unit crates; the dropped level crates and pilot.
- **Zero Hour's check.** A play on Tournament Desert: a GLA Technical kills an American vehicle, drives over its crate and fires its cannon, then over a second crate and fires its rockets.
