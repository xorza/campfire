# Weapon sets and bonuses

A slice's proposal, R3 of [the roadmap](../../.notes/ROADMAP.md). At its end, a player of a Zero Hour skirmish sees:

- five Red Guards or Tank Hunters together, or five Battlemasters, fire half again as fast, and faster still once China researches Nationalism;
- a Ranger with the flash-bang upgrade throw flash-bangs only once its button switches it to them, and its machine gun once switched back; a Scud Launcher switch between its explosive and its toxin warhead, a Nuke Cannon between its nuclear and its neutron shells;
- each unit take the weapon set and the armor set the original gives it for what it holds, by the original's best match, its second life's armor and each upgraded set among them.

Its plan is `.notes/PLAN.md`'s R3; its facts are [Zero Hour's weapon sets, bonuses and switches](../research/zero-hour-weapon-sets.md). When the slice ends, its lasting decisions fold into `04-capabilities/stats.md`, `04-capabilities/combat.md` and `09-zero-hour.md`, and this document goes.

What the roadmap's R3 named and this slice leaves: the crate sets' tags come with R4's salvage crates, which grant them, as the car bomb's with R10, the mine clearing detail's with R11 and the combat bike's riders with R14; Frenzy, a China power, with R18's powers; the battle plans with R15's Strategy Center; `TARGET_FAERIE_FIRE` with R9's Avenger, whose designator alone marks a target; and the Missile Defender's laser lock, a special ability, with R10's `SpecialAbility`.

## Decisions

### Sets

- **Each set condition is a tag.** The import declares a tag for each condition of a set that a unit may hold, `PLAYER_UPGRADE` the weapon's and the armor's upgrade tags it has, `SECOND_LIFE` the engine's `second_life`, and `CRATEUPGRADE_ONE`, `CRATEUPGRADE_TWO`, `CARBOMB`, `MINE_CLEARING_DETAIL` and `WEAPON_RIDER2` to `5` one each, which the slices that grant them find declared, as OpenRA names each condition a trait grants. Refused: a condition set of the engine's, which names one game's flags.
- **The import compiles the best match into tests.** For each object, the import takes every combination of the conditions its sets name that a unit can hold, two crate levels or two riders never together, gives each to the set the original's best match chooses (`SparseMatchFinder::findBestInfoSlow`), and writes each weapon of a slot, and each armor, a tag test of each conjunction of the fewest that covers the combinations where it serves and no other, one action or `armors` entry for each, so the engine's tests and first match choose as the original does. Refused: boolean expressions in the engine's tag tests, as OpenRA's `RequiresCondition`, which the conjunctions already say for the install's sets at the cost of an action more where one does not; a weapon set of the engine's chosen by best match, a rule of one game.

### Hordes

- **A trigger may need several sources.** An upgrade entry's `sources`, 1 by default, is how many sources each trigger must be held from, a player's modifier as one, so an entry of `sources = 4` holds while four units' auras reach its unit, as OpenRA's `ProximityExternalCondition` grants a token from each source and `RequiresCondition` compares their count. Refused: a count of the units round it of a capability of its own, a scan beside the auras' that selects alike.
- **A horde is auras.** Each horde member type holds an aura of its own presence, sparing itself, on the allied horde members its horde counts, of its kind or of its own type for an exact match, within its radius; an upgrade entry of `Count − 1` sources of it makes the unit a true member, whose aura gives the members it reaches the horde too, and each holds the horde's bonus while it is either, as `HordeUpdate` counts its kind within its radius and lends the horde to those within `RubOffRadius` of a true member among them.
- **Nationalism is the release game's.** A horde type of `AllowedNationalism` holds Nationalism's bonus while its player has `Upgrade_Nationalism`, in its horde or not, and Fanaticism's while it has both, as `evaluateNationalismBonusClassic` gives them, the one the release game runs. Refused: TheSuperHackers' `HORDE_FIXED`, which no install's data names.
- **The horde's bonuses are one stat.** The horde, Nationalism and Fanaticism each add their bonus less 1 to one rate stat every weapon's rate bonus reads, as `appendBonuses` sums them, as the propaganda towers' share one.
- **An upgrade of no trigger holds always.** An entry of no trigger is met whether `all` or not, as a test of nothing asks nothing, so the import writes no `all` for one. Refused: a refusal at the load, which leaves a field that means nothing alone.

### Switches

- **A lock is a tag of a slot.** A type with a switch button has a lock tag for each slot but the one it starts on, its `LockWeaponCreate`'s or `PRIMARY`; a weapon of that slot holds while no lock tag is held, and one of another slot while its slot's is, so the unit fires its locked slot alone, as `chooseBestWeaponForTarget` returns a locked weapon.
- **A switch is an action.** A `SWITCH_WEAPON` button becomes an instant action of its unit on itself, which purges every other slot's lock tag and applies its slot's lock modifier, of no duration, none for the starting slot, as `setWeaponLock` replaces a permanent lock. Refused: a toggle, whose one action the original's two buttons each flip.
- **A switch needs its upgrade by a tag.** A switch of `NEED_UPGRADE` holds while its unit holds a tag that an upgrade entry of its type grants by the button's upgrade, of the unit or its player, as `ControlBar::getCommandAvailability` restricts the button without it, as the power tags gate a building's actions. Refused: an action test of a player's upgrade, which the engine's tag tests do not read.

## Losses

- **A horde's count.** A horde counts the members whose body its aura reaches from its center each tick, where the original counts between bounding spheres every second from a random frame, and counts the dead.
- **The rub-off radius.** A true member lends the horde to the members its aura reaches, where the original's `RubOffRadius`, wider than the count's radius on every object, reaches no further.
- **A lock outlives a change of set.** A lock tag holds through every change of its unit's weapon set, where the original releases the lock on a change to a set not of `WeaponLockSharedAcrossSets` (`WeaponSet::updateWeaponSet`), as the Toxin general's Scud Launcher's upgraded and crate sets are.
- **A switch's light.** A switch button is not lit while its slot is locked, where the original's `CHECK_LIKE` lights it.

## Checks

Each check states exact values, hand-computed in its test.

- **Best match.** Of sets `None`, `PLAYER_UPGRADE`, `CRATEUPGRADE_ONE` and `CRATEUPGRADE_ONE PLAYER_UPGRADE`, a weapon of the first serves `!upgrade:!crate_one:!crate_two`; of sets `None` and `CRATEUPGRADE_ONE PLAYER_UPGRADE` alone, the second serves any unit of either tag; an armor of `SECOND_LIFE` serves `second_life`.
- **Sources.** An entry of one trigger and `sources = 2` holds with the trigger from two sources and not one; a player's holds as one.
- **Horde.** Five infantry of a horde of 30 m and 5 within 30 m each hold the horde; four do not; a sixth beside one true member and of four in reach holds it too; a horde weapon fires at 1.5 times its rate, 1.75 with Nationalism.
- **Switch.** A Ranger fires its machine gun, then flash-bangs alone after its switch, then its machine gun after the switch back.
- **Import.** The Red Guard's horde, the Battlemaster's exact match, Nationalism's and Fanaticism's entries, the Ranger's and the Scud Launcher's switches and the best match's tests of the Scud Launcher's six sets.
- **Zero Hour's check.** A play on Tournament Desert gathers five Red Guards, which fire at their horde's rate, and switches a Ranger to flash-bangs and back.
