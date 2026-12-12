# Demolitions and mines

A slice's proposal, R11 of [the roadmap](../../.notes/ROADMAP.md). At its end, a player of a Zero Hour skirmish sees:

- a unit's death weapon go off as it dies, by the kind of its death and its player's upgrades;
- the Terrorist and the Bomb Truck blow themselves up at their target, and a Terrorist turn a vehicle into a car bomb;
- Colonel Burton's timed charges blow up after their time and his remote charges at his command, and the Tank Hunter's TNT after its time;
- a Rebel's booby trap go off as an enemy enters, captures or charges its building;
- GLA's demo trap go off as an enemy comes near, or at its player's command;
- China's mines lie round its buildings, blow up under enemies, wear down and grow back, and a dozer clear them;
- the Bomb Truck disguise itself as an enemy's vehicle.

Its plan is `.notes/PLAN.md`'s R11. Its facts are [Zero Hour's demolitions and mines](../research/zero-hour-demolitions-and-mines.md). When the slice ends, its lasting decisions fold into `04-capabilities/combat.md`, `04-capabilities/interaction.md`, `04-capabilities/vision.md` and `09-zero-hour.md`, and this document goes.

## Decisions

### Deaths

- **A death has a kind.** A mode's `[combat] death_kinds` names the kinds a death may be of, the first the kind of a damage that names none; an attack, a `damage` effect and each engine damage that kills, a crush's or a drain's, name one, and a death records the kind of the damage that killed, as Zero Hour's damage carries a `DeathType` beside its `DamageType` and StarCraft II's damage effect a `Death` type its unit's death responses test. Refused: the damage kind as the death's, which Zero Hour's types do not match one to one, as a `SUICIDED` death of `EXPLOSION` damage; a tag the killing hit grants, which a death would read from a state no hit keeps.
- **A death action may test the kind.** A death action's `deaths` lists the kinds it runs for, every kind when empty, as `DieMuxData::isDieApplicable` tests `DeathTypes`.
- **A detonation is an effect.** `detonate = { weapon }` sets off the named attack's splash about the place of the unit it applies to, from the acting unit for its list's allegiance, as a pulse's shot at its place does (04-capabilities/combat.md, A type may fire at its place), so a death action's `detonate` fires its unit's death weapon at its last point, as `createAndFireTempWeapon` does. Refused: an attack of the dead unit, which no pass runs for a dead unit; a weapon of the effect's own, a second form of what an attack holds.
- **A death weapon is a death action.** The import converts each `FireWeaponWhenDeadBehavior` to a death action of its object that detonates its weapon, its `DeathTypes` the action's `deaths`, its upgrades its `when` as a test of the upgrades' tags, its `TriggeredBy` of `RequiresAllTriggers` all of them, its `ConflictsWith` none; a module of a `RequiredStatus` or an `ExemptStatus` drops, a loss. A slow death's phase weapons convert alike, of its `DeathTypes`. The objects a death weapon's `FireOCL` creates are the action's spawns at the dead unit, of no player, as the fields a toxin's or a reactor's death leaves (09-zero-hour.md, A field is no player's); a death weapon of no radius that creates objects is its spawns alone. Its period is a frame, as it fires once, and its `SUICIDE` changes nothing, as its source is dead. Refused: an attack of each death weapon's `FireOCL` for every holder, which R8 kept for this slice as no other weapon fires its list at its attacker.
- **A death names its kind's death type.** A weapon's `DeathType` is its attack's `death_kind`; a crush kills by `crushed`, a burn by `burned`, and a poison by the death type of the hit that poisoned, as `PoisonedBehavior` keeps it, so a poison of each death type is a modifier of its own.

### Suicide

- **An attack may spend its unit.** An attack's `suicide` deals its unit that amount of the attack's kind and death kind, through its armor, as its hit lands, and an attack of no splash then strikes its unit alone, as a weapon of `SUICIDE` deals its source `HUGE_DAMAGE_AMOUNT` through `attemptDamage` and, of no radius, returns. The data names the amount, the import Zero Hour's 999,999. Refused: a kill past any armor, which the game does not make; an engine constant, which `Num` arithmetic would overflow on; a splash that names its source, which a weapon of no radius could not say.
- **A splash may go off at its source.** A splash's `at_source = true` deals its rings about the attacker's place as its hit lands, whatever its target, as `DamageDealtAtSelfPosition` does; a projectile's goes off where it ends, its own place, already.
- **A splash may spare its kin.** A splash's `spares_kin = true` passes over its source's allies of its source's type, as `NOT_SIMILAR` does, so a group of Terrorists does not blow up in a chain. Refused: the drop of `NOT_SIMILAR`, which the chain would make a loss of the Terrorist's play.
- **A suicide fires once.** A weapon of `SUICIDE` converts with a period of one frame, as a death weapon does, since its unit fires it once, and its radius spares its source, whose suicide stands for its damage there, so a radius that affects its source alone, the Terrorist's, is no splash. A suicide's radius about its target, which reaches its attacker only as it stands within it, drops by its cause.
- **A car bomb is a cast.** The Terrorist's `CONVERT_TO_CARBOMB` button is a cast at an allied or a neutral vehicle within touch of a `CARBOMB` weapon set, `car_bombable`, no car bomb yet, neither an aircraft nor a boat, as `ConvertToCarBombCrateCollide::isValidToExecute` tests; its resolve captures the vehicle for his side, gives it the modifier `car_bomb`, of no end, whose tag `set_car_bomb` holds its car bomb set, and removes him, as the hijack does (09-zero-hour.md, A hijack captures and spends its unit). Refused: a use of the vehicle's, as the pilot's death leaves a vehicle to infantry, since a type holds one use, which the crew takes on every vehicle, and the game gives the car bomb as the Terrorist's button.

### Charges

- **A charge is a unit stuck to its target.** A `spawn`'s `stick = true` spawns its unit on the unit it applies to, and the unit stands at its host's place each tick after the moves and leaves with no death as its host dies, as `StickyBombUpdate` follows its target and is destroyed with it. Its body is the original's `HighlanderBody`, read as a life of its health under its invulnerable armor, so no damage takes it and its time or its detonation alone kills it, and its tag `charge` blocks every attack's and order's targeting, as a weapon of the original reaches a `PROJECTILE` only when it is anti-projectile. Refused: a modifier on the target whose end detonates, as StarCraft II's buffs end, which every client that sees the target would read, where Zero Hour hides a charge from its enemies; a death of a unit of no life, which would let combat's deaths hold a unit no damage reaches and break the rule that a unit that can die is one that combat kills.
- **A timed charge is a spawn's life.** A `spawn`'s `dies = true` gives its unit a timed death at its duration's end, `TimedDeath`, whose life ends whole in that tick's Resolve stage, after the tick's damage and before its deaths, so its death actions run as any death's do and detonate its weapon, as `LifetimeUpdate` kills its object; a `Lifespan`, which takes a unit out with no death, stays the life of a summon. Refused: a damage of its whole life, which armor would scale.
- **A remote charge waits for its maker.** A `spawn`'s `tethered = true` ties its unit to the acting unit, which it leaves with no death as its maker dies or leaves, as `SpecialObjectsPersistWhenOwnerDies = No` removes them; the detonate button is a cast of no target whose `kill_tethered` gives each living unit of the charge's type tethered to its unit a timed death of this tick, as `SPECIAL_REMOTE_CHARGES` of no target detonates every special object. Refused: an owner's list of its spawns, a second record of a fact each charge holds.
- **A booby trap goes off as its building is used.** A trap's host that an enemy enters, captures, hacks or charges, or that dies, detonates the trap, as `checkAndDetonateBoobyTrap` does.

### Traps and mines

- **A demo trap is a defense that spends its unit.** Its proximity mode scans as a defense does, for an enemy on the ground within its range, and its weapon at its place spends it; its manual mode holds no scan, and its detonate button kills it, its death action detonating, as `DemoTrapUpdate` switches its weapon slot.
- **A mine is a unit its toucher sets off.** A type's `mine` detonates its weapon at the toucher once per touch of a unit its filter selects, as `MinefieldBehavior::onCollide` does, so a toucher that stands still sets off one; its life is its mines, as `NumVirtualMines` follow its health (04-capabilities/interaction.md, Mines and crushes share the touch, not the section).
- **A minefield is a list of spawns about its building.** `GenerateMinefieldBehavior` converts to spawns of its mine at points about its object's footprint, at its upgrade or at its death.
- **A detector may detect mines alone.** A detection's tags may select the hidden it reveals, as a mine detector's `ExtraRequiredKindOf = MINE` does.

### The disguise

- **A disguise is a hiding seen as another.** A disguised unit hides as a stealth does from the groups that regard its disguise's player as a friend, and is seen as its disguise's type and player by the others, as `StealthUpdate::disguiseAsObject` draws the disguise's template and treats the unit as undetected for the disguise's friends alone.

## Losses

- **A death weapon of a status.** A `FireWeaponWhenDeadBehavior` of a `RequiredStatus` or an `ExemptStatus`, as a combat bike's rider's, does not convert.
- **A weapon at a death's phase.** A slow death's weapons at its phases go off as the unit dies, where the original fires them at their phase.
- **A drawn death weapon.** A phase's weapons past its first, of which the original draws one, and the weapons of a slow death a death draws among others by their weights, do not convert.
- **A death weapon of any one trigger.** A `FireWeaponWhenDeadBehavior` of several `TriggeredBy` without `RequiresAllTriggers`, which a test of tags that all hold does not say, does not convert; no object of the game holds one.
- **A death weapon at a veterancy.** A death weapon whose `VeterancyLevels` leave out `REGULAR` does not convert, as no tag says a unit's level.
- **A car bomb's vision and veterancy.** A car bomb keeps its own vision and veterancy, where the original gives it its Terrorist's.
- **Damaged reactions.** `FireWeaponWhenDamagedBehavior`, which only map objects hold, does not convert.
- **A charge's limits.** A player's charges have no cap, where `MaxSpecialObjects` refuses one past it; a target takes any number of charges of either kind, where `UniqueSpecialObjectTargets` allows one and a timed charge refuses a remote one; a bridge and its towers take a charge.
- **A charge's planter.** A colonel plants with no flip of the charge's owner after his unpack, no flight away after it and no loss of his stealth at a detonation; the detonate button stays live with no charge to detonate; a charge's pack time is lost.
- **The cluster mines' delivery.** The cluster mines come with R16's deliveries; this slice converts the minefield their bomb leaves.
