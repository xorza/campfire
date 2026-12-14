use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why the import drops an upgrade module, or an object's sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum UpgradeDropCause {
    /// A module of an effect other than an armor set, a weapon set, a weapon bonus, the most
    /// life, a model condition or sub-objects, by its object's name and its class's.
    Effect,
    /// A `ModelConditionUpgrade` of no `ConditionFlag`, which sets none.
    NoCondition,
    /// A `MaxHealthUpgrade` of a `ChangeType` other than `ADD_CURRENT_HEALTH_TOO`, which the
    /// engine's rising maximum does (04-capabilities/stats.md, A rising maximum raises the amount
    /// by as much, and a falling one keeps it).
    HealthChange,
    /// A module of no trigger, or of one no file defines.
    NoUpgrade,
    /// A `MaxHealthUpgrade` whose `AddMaxHealth` is no whole number above 0, or a
    /// `GenerateMinefieldBehavior` whose mine's radius is no number above 0 or whose distance or
    /// share is no number from 0 the engine holds.
    BadNumber,
    /// A module of a fired projectile's type, which holds its flight alone (09-zero-hour.md, The
    /// import converts shells, splash, scatter, pitch, turrets and slow weapons).
    Projectile,
    /// The name of a trigger's or a conflict's modifier, or of the effect's, passes the bytes a
    /// declared name holds.
    LongName,
    /// An object's weapon sets or armor sets name more conditions than the import's choice among
    /// them takes, `SetChoice::MOST_NAMED`, by the object's name.
    Set,
    /// A `GenerateMinefieldBehavior` that lays its mines as its object dies, `GenerateOnlyOnDeath`,
    /// as the cluster mines' bomb does, which waits for the general's power that drops it.
    FieldAtDeath,
    /// A `GenerateMinefieldBehavior` of no `SmartBorder`, of no `AlwaysCircular`, or that lays a
    /// mine at its center, none of which the game's upgrades lay.
    FieldShape,
    /// A `GenerateMinefieldBehavior` of no `MineName`, or of a mine no unit type converts or
    /// whose `MinefieldBehavior` does not; an upgradable one's of its `UpgradedMineName`.
    NoMine,
    /// A `GenerateMinefieldBehavior` that lays another field than the one a module of its first
    /// trigger lays already, which its one modifier's start cannot cast.
    FieldClash,
    /// An `Upgradable` `GenerateMinefieldBehavior` of no `UpgradedMineName`, of no
    /// `UpgradedTriggeredBy` or one no upgrade is, or of several triggers any one of which holds,
    /// which no entry of both its trigger and its upgraded one says.
    FieldUpgrade,
    /// An `ObjectCreationUpgrade` whose list makes one object of a `SlavedUpdate`, of no unit
    /// type the import converts (09-zero-hour.md, A drone is its upgrade's spawn).
    NoSlave,
    /// A `HordeUpdate` whose `KindOf` names a kind of no tag or one the import does not read,
    /// which an aura's filter cannot take alike, or whose radius no number holds, by the object's
    /// name.
    Horde,
    /// A `LocomotorSetUpgrade` of an object whose own set or whose `SET_NORMAL_UPGRADED` holds
    /// no locomotor that drives it as a mover (09-zero-hour.md, An upgraded locomotor is a
    /// modifier).
    Locomotor,
    /// A `GrantScienceUpgrade` of no `GrantScience`, of a science no file defines, or of a game
    /// of no ranks, which holds no perk (04-capabilities/progression.md, A perk is an effect).
    NoScience,
    /// An `UnpauseSpecialPowerUpgrade` of no `SpecialPowerTemplate`, or of a power that starts
    /// paused and that no button of its object made an action of (04-capabilities/actions.md, A
    /// recharge may name its actions).
    NoPower,
    /// A `CostModifierUpgrade` of a kind the import does not read or of no tag, which no player
    /// modifier's filter can select (04-capabilities/production.md, A player's modifiers may change
    /// its prices), or a `SpyVisionUpdate` of one, which no spy's filter can select.
    Kinds,
    /// A `SpyVisionUpdate` of an object of no sight, whose type holds no `vision` to spy by.
    NoSight,
    /// A `ReplaceObjectUpgrade` of no `ReplaceObject`, or of an object of no unit type the import
    /// converts (04-capabilities/actions.md, A replace is an effect).
    NoReplacement,
    /// The `RemovesUpgrades` of a module that lays a minefield or launches a drone, whose start
    /// the import makes apart, so the module runs and removes nothing; no module of the data does
    /// (09-zero-hour.md, An upgrade's set builds what it shows).
    Removes,
}
