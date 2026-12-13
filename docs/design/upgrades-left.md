# Upgrades left

A slice's proposal, R15 of [the roadmap](../../.notes/ROADMAP.md). At its end, a player of a Zero Hour skirmish sees every upgrade of the install do what the original's does:

- GLA's workers run faster once they have their shoes, and China's Battlemasters and Overlords once its tanks are nuclear;
- America's units gain experience twice as fast once Advanced Training is researched, and the MOAB upgrade grants its science;
- a captured oil refinery takes 10 % off its player's vehicles;
- a GLA worker that has its shoes, and a Chinook once Supply Lines is researched, deliver more;
- a GLA worker builds fake buildings, and a fake building becomes its real one;
- a Ranger's, a Rebel's and a Red Guard's capture, the Radar Van's scan, the booby trap and the Helix's bombs come ready their reload after their upgrade;
- an American power plant's rods extend as the Control Rods come;
- an upgrade a unit holds stays when its player changes.

No object of the data holds a `StatusBitsUpgrade`, so the roadmap's status bits ask nothing. An oil derrick's and a money crate's `UpgradedBoost` wait for R20, which converts the derrick and the supply drop.

Its plan is `.notes/PLAN.md`'s R15. Its facts are [Zero Hour's upgrades left](../research/zero-hour-upgrades-left.md). When the slice ends, its lasting decisions fold into `04-capabilities/stats.md`, `04-capabilities/progression.md`, `04-capabilities/actions.md`, `04-capabilities/production.md` and `09-zero-hour.md`, and this document goes.

## Decisions

### Upgrades that stay

- **An upgrade may stay.** An upgrade entry of `stays = true`, once met, holds its modifier on its unit for good, by a hold of its own, whatever its triggers, its conflicts and its `when` do after, as `UpgradeMux` runs a module once and nothing undoes it; the import writes it on each entry of an upgrade module of the original. Refused: every entry staying, which the hordes', the auras' and the radar's entries, held while their test holds, contradict; a part of the entries each unit met, a second record of what its modifiers already hold.
- **A purge of a trigger lets its upgrades run again.** A purge of a modifier from a unit releases each modifier the unit holds for good by an entry that the modifier triggers, as `Object::removeUpgrade` resets each module the upgrade triggers, so a drone's death lets its upgrade be bought and run again, and the worker's toggles of its set swap it back and forth. The original's reset undoes nothing, where the release ends the modifier: every module the data resets this way is one whose effect its next run gives again.
- **A hurt is an upgrade entry.** An upgrade entry's `below` holds it while its unit's life is at most that share of its maximum, beside its triggers, and the type's `hurt` goes, an entry of no trigger and its `below`, so a locomotor set's hurt numbers are an entry of the set's trigger and the hurt's share. Refused: `hurt` beside `upgrades`, two ways to one test, under which no hurt could test a trigger.

### Locomotor sets and veterancy

- **An upgraded locomotor is a modifier.** The import converts a `LocomotorSetUpgrade` to an entry of its triggers whose modifier adds the upgraded set's speed, turn rate and acceleration less the normal set's, and a second of its triggers and the hurt's share that adds the difference of the two sets' hurt changes, so a hurt upgraded unit moves at the upgraded set's damaged numbers exactly. Each change is a modifier shared by the types of that change, as the hurts' are (04-capabilities/stats.md, A hurt type may hold a modifier).
- **A veterancy upgrade is its level's modifier.** The import resolves the trigger or conflict `Upgrade_Veterancy_<LEVEL>` to the modifier the veterancy track gives at that level, as `onVeterancyLevelChanged` gives the object that level's upgrade, so the American pilot's heroic locomotor and the Toxin Tractor's anthrax beta come.

### Progression

- **A track may scale its gains.** A track's `scale` names a stat of the mode, and each amount of experience a unit gains on the track is times one plus the unit's stat, as `addExperiencePoints` multiplies by the scalar; a gain of levels reaches its levels whatever the stat. The import converts `ExperienceScalarUpgrade` to a modifier of that stat, `AddXPScalar`, on the veterancy track. Refused: a gain of levels scaled, under which a pilot's levels, which the original leaves unscaled, would double.
- **A perk is an effect.** `perk = "<name>"` grants the player of the unit it applies to the mode's perk, as `ctx.grant_perk` does, with no point and no requirement. The import converts `GrantScienceUpgrade` to its entry's modifier's start action of that effect.

### Powers

- **A recharge may name its actions.** `recharge = { actions = [...] }` starts again the cooldowns of those actions alone, as `UnpauseSpecialPowerUpgrade` unpauses the power of its template alone. The import converts an unpause to its entry's modifier's start action of that recharge, so the power is ready its whole reload after its upgrade, as the original's countdown paused since its object was made moves on by the pause; an unpause of a power its object does not start paused converts to nothing, as the original's changes nothing, and one of a power no button of its object made an action of drops. The modifier is named after its action, which every upgrade that unpauses it shares.

### Production

- **A player's modifiers may change its prices.** A train or a build pays its cost times one plus the engine stat `cost_scale` that its player's modifiers that select its type's own tags give, rounded down, as `calcCostToBuild` truncates, and the panel shows that price; a product short of a whole number by no more than the share's error in a `Num`, times its amount, is that whole number, so 800 at −10 % is 720 as the original's float gives it. A cancel refunds what was paid, so a paid amount is any of the cost's resources the price may make. The import converts `CostModifierUpgrade` to its entry's modifier's player modifier, which selects every kind of its `EffectKindOf`, as `TEST_KINDOFMASK_MULTI` does, and adds its `Percentage` to `cost_scale`, held while the refinery stands its player's, as `onCapture` and `onDelete` move it, and once however many give it, as `addKindOfProductionCostChange` counts an identical change once. Refused: a price stored on each entry to check what it paid, a second record of what the paid amounts already hold.

- **A gatherer's delivery may take a bonus.** A gather's `bonus` names a stat of the mode, whose whole part its worker's player gains with each delivery beside its load, whatever the load's size, as the retail `SupplyCenterDockUpdate::action` adds the boost whole. The import converts `UpgradedSupplyBoost` to an entry of the upgrade the code names, `Upgrade_GLAWorkerShoes` for a worker and `Upgrade_AmericaSupplyLines` for a Chinook, that holds while its player holds the upgrade, as `getUpgradedSupplyBoost` asks the player at each delivery. Refused: TheSuperHackers' boost by the boxes delivered, a change of the retail game's rules.

### Fake buildings

- **An upgrade's set builds what it shows.** The import converts the buttons of a `CommandSetUpgrade`'s set as it converts its object's own, once each, so a GLA worker under its fake set builds the fake buildings and toggles back, as do a command center's and a building's upgraded sets' powers and trains; `RemovesUpgrades` converts to a purge of each of those upgrades, first, by its entry's modifier's start action, as `processUpgradeRemoval` removes them before the module's effect. Refused: dropping a button its object's own set does not make, under which the fake set showed nothing.
- **A replace is an effect.** `replace = { unit_type }` removes the unit it applies to with no death and spawns a unit of the type in its place, its facing and its owner's, whole, a box body in the place the old one left with no placement's checks, as `ReplaceObjectUpgrade` makes its replacement at its matrix and adds it to the pathfinding map unchecked. The import converts `ReplaceObjectUpgrade` to its entry's modifier's start action of that effect.

### The rods

- **The rods extend for a time.** The import's modifier of a `PowerPlantUpgrade` gives the power and a start action that applies the modifier `power_plant_upgrading`, of its tag, for the plant's `RodsExtendTime`, whose expiry gives the modifier `power_plant_upgraded`, of its tag, for good, as `PowerPlantUpdate::extendRods` sets one and then swaps it for the other, so the plant draws its rods' animation once before its upgraded states; a plant of no `PowerPlantUpdate` extends none, as `upgradeImplementation` finds no update to call. Refused: both tags at once with the upgrading state ranked first, which no state order of the original says. China's overcharge, which extends and retracts its plant's rods each toggle, stays a loss (09-zero-hour.md, Power).

## Losses

- **An upgraded hurt through a capture.** An upgraded locomotor's hurt entry holds while its trigger does, beside its hurt's share, where its set's entry stays, so a unit captured by a player of no such upgrade moves hurt at its own set's damaged change on its upgraded numbers, as an entry that stays may not test its unit's life.
- **The workers' braking.** An upgraded locomotor changes the speed, the turn rate and the acceleration, where the worker's shoes also brake at 150 in place of 100, as the engine's braking is its type's locomotor's.
- **A crate's levels by the scalar.** A veterancy crate gives its levels to a unit of Advanced Training, where the original's scales the experience they need, so a level may give two.
- **A replacement's selection.** A fake building that becomes real leaves its player's selection and control groups, where the original selects the real one and gives it the fake's squad.
- **A power ready as its unit is made.** A power of no upgrade is ready as its unit is made, where the original's recharges from its object's creation, as the issue log holds.
- **Two price changes of one type.** Two player modifiers that change the cost scale of one type add their shares, where the original multiplies its factors; the data's one `CostModifierUpgrade` never meets another.
