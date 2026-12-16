use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why the import drops a special power's button, which converts to no cast (09-zero-hour.md, A
/// power is a cast of its building), or a drop zone's delivery, or what either loses
/// (09-zero-hour.md, A drop zone's run is an interval).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum PowerDropCause {
    /// No file defines its power, or its building holds no module of it the import converts.
    NoPower,
    /// Its power is of another module than an `OCLSpecialPower`'s list made where its player
    /// aims or at the play area's edge nearest its building, as a unit's or a bounty.
    NotAtLocation,
    /// A list of its power at the play area's edge holds other than `DeliverPayload` nuggets, or
    /// none.
    NoDelivery,
    /// Its delivery's `Transport` is of no file, holds no `DeliverPayloadAIUpdate`, or flies on
    /// no wings.
    Transport,
    /// Its delivery drops other than one payload of objects that fall by themselves or ride a
    /// parachute, or visible items alone: in a `PutInContainer` of another contain module, or of
    /// no flier of the import, beside visible items, or of the transport's velocity; or its
    /// parachute's rider is of no unit type, or a projectile.
    Payload,
    /// Its delivery's payload, or its ability's `SpecialObject` it drops, is of no file, or no
    /// bomb the engine drops: of a locomotor, of no
    /// `HeightDieUpdate`, of no `AerodynamicFriction`, of a fall the engine does not hold, of no
    /// death weapon, nor a gas its `CreateObjectDie` makes where it dies that falls and fires one,
    /// nor an EMP it makes there, nor a field it lays as it dies, nor its leaflets, of another
    /// `CreateObjectDie`, `GenerateMinefieldBehavior` or `LeafletDropBehavior`, of more than one,
    /// of an EMP that spares its allies or its player's buildings, or of no unit type.
    Bomb,
    /// Its delivery's number is one the engine does not hold: a formation of no transport or of
    /// more than 255, a payload of none, visible items of none a drop, of more than 255, or that
    /// do not divide their count, a negative distance or count of tries, or a time of no count of
    /// frames.
    StrikeNumber,
    /// Its delivery's `DropOffset` or `DropVariance`, which no run's drop holds: each bomb
    /// leaves from its transport's center.
    DropScatter,
    /// Its aim's move to passable ground, `OCLAdjustPositionToPassable`, of a run whose drops carry
    /// no riders, whose aim stays where it is cast (09-zero-hour.md, A power's aim moves to
    /// passable ground).
    OpenAim,
    /// Its delivery's transport starts below its locomotor's height or speed, of
    /// `StartAtPreferredHeight` or `StartAtMaxSpeed` of no: every run's aircraft starts at both.
    Start,
    /// Its bomb's `SmartBombTargetHomingUpdate`, which steers it toward its target: it falls
    /// straight down.
    BombHoming,
    /// Its bomb's `CreateObjectDie` list's `CreateDebris`, which no death of a projectile throws.
    Debris,
    /// Its bomb's field's mine's `ScootFromStartingPointTime`, over which each mine rolls from
    /// the bomb to its place: each stands there at once.
    MineScoot,
    /// Its bomb's leaflets' or EMP's reach: its area reaches each body within its radius on the
    /// ground, where the original's reaches each bounding sphere within it in three dimensions,
    /// and shows no particles where it disables.
    DisableReach,
    /// Its parachute's `ParachuteOpenDist`, which it falls by before it opens: it sinks at its
    /// canopy's speed from the transport.
    FreeFall,
    /// Its delivery's `ParachuteDirectly` of no, which aims its parachute at a free spot within
    /// 100 of where it falls: it sinks straight down.
    Drift,
    /// Its delivery's visible items are no missiles the engine fires: of no file, of an object
    /// that flies as no projectile, of no `VisiblePayloadWeaponTemplate`, or of one a missile does
    /// not set off, of no splash, of a projectile or of an upgrade's bonus, or of an object
    /// another stage typed as a unit.
    Missile,
    /// Its delivery's `VisibleDropBoneBaseName`, the bones of its transport its visible items
    /// leave from: each leaves its transport's center.
    Bones,
    /// Its delivery's `InheritTransportVelocity` for its visible items, which pushes each by its
    /// transport's velocity: each leaves at its own launch speed.
    Inherited,
    /// Its delivery's `StrafeWeaponFX`, which plays at each strafe's point: the strafe's attack
    /// plays its weapon's own (04-capabilities/airfields.md, A run may dive and strafe).
    StrafeEffect,
    /// Its delivery's strafe names a slot its transport's weapon set of no condition holds no
    /// weapon in, or a weapon of no file, of a clip or of a random delay, or of no attack the
    /// import makes, or its dive does not end within its start.
    Strafe,
    /// A list of its power makes other than one object of a single-burst `AutoHealBehavior`, or,
    /// alone, of a `DynamicShroudClearingRangeUpdate` and a clearing range above 0.
    NoMarker,
    /// Its marker's clearing range does not grow whole before it shrinks, shrinks to above 0, or
    /// its object is deleted before it shrinks, which no scan's area holds.
    Scan,
    /// Its burst heals objects of another `KindOf` than `VEHICLE`, which no tag of the mode marks.
    Kind,
    /// Its power heals and needs no science, whose perk gives its building its tag.
    NoScience,
    /// Its name, as the package names it, passes the bytes a name holds.
    LongName,
    /// Its building's module of the power holds other lists, or its cannon other times, damage or
    /// speeds, than the module the power was made of, its first producer's, whose one action and
    /// shared cooldown it would cast, where only a spawn of units casts each producer's lists.
    OtherLists,
    /// Its producer runs its power by a `SpecialAbilityUpdate` whose effect, of the power's
    /// `Enum`, the import does not convert.
    Ability,
    /// Its producer's `SpecialAbilityUpdate` of it starts below 0 meters off, or takes a time
    /// below 0 or past what the game counts.
    AbilityNumber,
    /// Its unit packs after its ability triggers once, a wait its cast does not hold
    /// (09-zero-hour.md, The pack is the channel's wind-down).
    AbilityPack,
    /// Its bomb's `PersistenceRequiresRecharge` persistence, which drops a bomb again each time
    /// its power recharges while the order holds: it drops one an order.
    BombRepeat,
    /// Its `SABOTAGE_BUILDING` producer holds no `Sabotage*CrateCollide`, or one that takes a
    /// time below 0 or past what the game counts, or cash below 0.
    Sabotage,
    /// Its unit sabotages a supply drop zone, whose drop's timer it does not restart, or an
    /// internet center, whose hackers inside it does not disable
    /// (09-zero-hour.md, A sabotage's leftovers).
    SabotageLeftover,
    /// Its `HIJACK_VEHICLE` producer holds no `ConvertToHijackedVehicleCrateCollide`, or one of a
    /// kind the import does not read or of no tag.
    Hijack,
    /// Its `CONVERT_TO_CARBOMB` producer holds no `ConvertToCarBombCrateCollide`, or one of a
    /// kind the import does not read or of no tag.
    CarBomb,
    /// Its charge's `SpecialAbilityUpdate` names no `SpecialObject` a file defines, or one of no
    /// unit type, or its button targets no object for a power that only places its charges.
    Charge,
    /// Its `FIRE_WEAPON` at a point is of a slot no lock of its producer holds, or of a weapon
    /// that drops (09-zero-hour.md, A fire at a point is an attack its button orders), of the set
    /// that clears mines, or of a count of shots; or at a unit, its producer's weapon of its slot
    /// is not one weapon in every set that fills the slot, one a source chooses, or one that does
    /// not kill a vehicle's pilot in a clip of one shot from no least range: the weapon an order
    /// fires once, which only a pilot's shot converts (09-zero-hour.md, A pilot's death leaves its
    /// vehicle to any infantry).
    FireWeapon,
    /// Its list's `Attack` fires no shot or more than 255, or its building has a switch or an
    /// assist, or no weapon set of its own fills the slot its attack locks, or a weapon in it
    /// drops (09-zero-hour.md, The Scud Storm is an attack its power orders).
    Attack,
    /// Its laser lock's producer has a switch or an assist, or no weapon set of its own fills the
    /// slot its lock holds, or a weapon in it drops (09-zero-hour.md, A laser lock is an assist of
    /// the unit's own).
    LaserLock,
    /// Its disguise's producer holds no `StealthUpdate` that `DisguisesAsTeam`, which the game
    /// disguises by, or one that reveals below 0 meters from its target.
    Disguise,
    /// Its list's `FireWeapon` names no weapon a file defines, or one whose projectile is of no
    /// file, flies as no projectile the engine flies, dies by no neutron missile's slow death,
    /// whose blast its end spawns, or is of an object another stage typed as a unit
    /// (09-zero-hour.md, The Nuclear Missile is a cast of its missile).
    Fired,
    /// Its neutron missile's climb by its `SpecialSpeedHeight` and its fall at half its speed
    /// from over its target, and its `HeightDieUpdate`'s death over the ground: it flies as a
    /// steer from its building's center to its target (09-zero-hour.md, The Nuclear Missile is a
    /// cast of its missile).
    NeutronFlight,
    /// Its neutron missile's blasts' topple and push, which no splash holds, its scorches and its
    /// `FXList`, and its slow death's lists past its `MIDPOINT` list, which its blast's death runs
    /// (09-zero-hour.md, A neutron missile's death is an object of its blasts).
    NeutronBlast,
    /// Its cannon's beam is not made: of no laser's object of a laser's draw, of no damage pulse
    /// or of more than a spread counts, of a time or a speed the engine does not hold, or of an
    /// object another stage typed as a unit
    /// (09-zero-hour.md, The Particle Cannon's beam is a unit its building drives).
    Beam,
    /// Its cannon's laser differs from the first producer's, whose beam it fires.
    BeamLook,
    /// Its beam's leftovers: its pulses' reach of units whose centers lie within it alone, its sweep at a computer's or a script's
    /// command, its width's jump to whole as a disabled building's beam starts to narrow, and its
    /// uplink's lights, lists and sounds (04-capabilities/combat.md, A pulse may swell;
    /// 04-capabilities/production.md, A tied unit may be driven; 02-engine-core.md, A beam may fall
    /// from orbit).
    BeamLeftovers,
    /// Its marker's weapon bonus is of no frenzy's condition, which no stat of the mode holds, of
    /// a kind the import does not read or of no tag, or of a range or a time the engine does not
    /// hold (09-zero-hour.md, A frenzy is an area's timed modifier).
    Bonus,
    /// Its frenzy's reach: no rider of an ally within its range takes it, a unit holds two
    /// levels' at once where the original's newer clears the other, and its area reaches each
    /// body that comes within it where the original's reaches each center (09-zero-hour.md, A
    /// frenzy is an area's timed modifier).
    BonusReach,
    /// Its marker's grant of a stealth is of a kind the import does not read or of no tag, or of a
    /// radius the engine does not hold (09-zero-hour.md, A grant is a modifier of no end).
    Grant,
    /// Its grant's reach: its area reaches once at its final radius where the original's grows
    /// to it over its frames, no rider of a container takes it, it reaches each body that comes
    /// within it where the original's reaches each center, and a unit it reaches hides after its
    /// stealth's delay where the original's hides at once (09-zero-hour.md, A grant is a modifier
    /// of no end).
    GrantReach,
    /// Its units' count is none or past what a spawn makes, they stand off its point, or their
    /// spread is of radii the engine does not hold (04-capabilities/actions.md, A spawn may count
    /// and scatter).
    Spawn,
    /// Its units' leftovers: their fade in, which the engine's spawn shows at once, their spread's
    /// search, which tries water, cliffs and impassable ground where the original's skips them, and
    /// their death on such ground (04-capabilities/actions.md, A scatter is free of bodies alone).
    SpawnLeftovers,
    /// Its cash hack takes money below 0, its own `MoneyAmount` or a science's
    /// `UpgradeMoneyAmount` (09-zero-hour.md, A cash hack is a steal).
    CashHack,
    /// Its cash bounty's `Bounty` is below 0 %, past 100 % or of more than seven decimals
    /// (04-capabilities/games.md, A bounty is its center's upgrade).
    Bounty,
    /// Its `SpyVisionSpecialPower`'s object holds no `SpyVisionUpdate` it turns on, or no sight,
    /// or spies on a kind the import does not read or of no tag, or holds riders, for each of which
    /// its spy would stay on `BonusDurationPerCaptured` longer (09-zero-hour.md, The CIA's
    /// intelligence is a timed spy).
    SpyVision,
    /// Its `CleanupAreaPower`'s object holds no `CleanupHazardUpdate`, whose scan it widens, or
    /// scans a reach or at a rate of no number the engine holds (09-zero-hour.md, An ambulance
    /// cleans what its scan finds).
    CleanupArea,
    /// Its construct button's list places other than one object of a unit type where its player
    /// aims, of no science's other list, or that object lives other than a fixed time and then
    /// becomes one object its `CreateObjectDie` makes where it died, of every death
    /// (04-capabilities/production.md, A power that constructs is a build;
    /// 04-capabilities/production.md, A start becomes its tunnel).
    Construct,
    /// What its placed object becomes takes none of the damage the object had before it died, which
    /// the original's `TransferPreviousHealth` moves to it (04-capabilities/production.md, A start
    /// becomes its tunnel).
    ConstructHealth,
    /// Its building's `SpectreGunshipDeploymentUpdate`s of it hold none that acts whatever its
    /// player's sciences beside the power's, or one makes its gunship at the edge farthest from
    /// the building or nearest the aim, which no run enters at, of no object, of no
    /// `SpectreGunshipUpdate` of the power, of no portable structure in its contain, that flies on
    /// no wings, or of a number the engine does not hold (09-zero-hour.md, The Spectre Gunship is
    /// a run that orbits).
    Gunship,
    /// Its gunship's `HowitzerWeaponTemplate` is of no file, or neither a detonation nor a shell
    /// the engine fires: of no splash or of an upgrade's bonus, or of a projectile that flies as
    /// none the engine flies, sets off more than its weapon where it ends, or is of an object
    /// another stage typed as a unit (09-zero-hour.md, The Spectre Gunship is a run that orbits).
    Howitzer,
    /// Its gunship's leftovers: its transit locomotor, `SET_PANIC`, at whose speed it flies in and
    /// out where the engine's flies at its orbit's; the decals of its attack area and its reticle,
    /// and its gattling's strafing smoke; its selection as it deploys, so its player selects it
    /// to aim it; and a computer player's search of its whole attack area when no unit stands in
    /// its reticle (09-zero-hour.md, The Spectre Gunship is a run that orbits).
    GunshipLeftovers,
}
