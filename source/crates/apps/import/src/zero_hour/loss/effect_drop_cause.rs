use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why the import drops a particle system, a part of one, a nugget of an effect list, or a part
/// of an object's death or its draw's marks on the ground (09-zero-hour.md, Particles and effects;
/// 09-zero-hour.md, The import hands the client consistent effects).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum EffectDropCause {
    /// A system of no particles' kind, which draws nothing, or of smudges, which blur what lies
    /// behind them.
    Kind,
    /// A system of no shader, which the game draws in the shader drawn before it.
    Shader,
    /// A system, or a list's scorch, whose texture no archive holds.
    Texture,
    /// A system's wind to and fro whose start may pass its end, which it moves without.
    Wind,
    /// A list's nugget, a system's slave or its particles' system, of a name no system has.
    NoSystem,
    /// A list's nugget of a ray effect.
    RayEffect,
    /// A list's tracer that never shows: of no chance, no width or no decay, or of a length or
    /// a speed below 0.
    Tracer,
    /// A list's tracer of its weapon's speed, of a list no weapon fires, which shoots none, or
    /// that weapons of several speeds fire, which takes the first's.
    TracerSpeed,
    /// A list's pulse of light too small to light anything, which `createLightPulse` draws none
    /// of, or that never falls.
    LightPulse,
    /// A list's pulse of light sized by its object, which takes its `Radius`.
    PulseSize,
    /// A list's scorch of no radius, which marks nothing.
    TerrainScorch,
    /// A list's nugget of a list played at a model's bones.
    AtBone,
    /// An object's slow death or die module tests a veterancy level other than every one.
    DieLevel,
    /// An object's slow death or die module requires a status no tag says, which no unit holds.
    DieStatus,
    /// An object's `InstantDeathBehavior` takes a death an earlier one takes, which the game
    /// plays not.
    DieOverlap,
    /// An object's `InstantDeathBehavior` fires a weapon, which its look leaves.
    DieWeapon,
    /// An object's slow death or die module exempts a status no tag says, which its test leaves.
    ExemptStatus,
    /// A death names an object creation list no list holds.
    NoCreationList,
    /// A creation list makes an object of gameplay, no hulk.
    CreationObject,
    /// A creation list's nugget delivers a payload, applies a force, fires a weapon or attacks.
    CreationNugget,
    /// A wreck's model writes nothing.
    WreckModel,
    /// A wreck floats, whirls or inherits its unit's velocity, which its launch leaves.
    WreckLaunch,
    /// An aircraft's fall plays a jet's secondary, a helicopter's blade or its pilot's ejection.
    FallMoment,
    /// An aircraft's slow death names an FX list, an object creation list or a weapon of a phase,
    /// which its fall leaves.
    FallPhase,
    /// A number of an object's wrecks, its chassis or its track is not finite or past what a
    /// number holds, so that part of its look goes.
    Number,
    /// A weapon's `ProjectileStreamName` names no object of a `W3DProjectileStreamDraw`.
    NoStream,
    /// A weapon's `LaserName` names no object of a `W3DLaserDraw`.
    NoBeam,
    /// A beam's object lives for ever, or for a time drawn at random, where a beam is drawn for
    /// one time.
    BeamLife,
    /// A beam curves in segments by its `ArcHeight`.
    BeamArc,
    /// A carried structure's state runs particle systems, which the look of its carrier, which
    /// draws its model, does not.
    CarriedSystem,
    /// An object's effect by its damage makes objects of a creation list, which a look does not.
    DamageCreation,
    /// An object's effects by its damage play for some types of damage alone, which a look plays
    /// for any.
    DamageKinds,
    /// An object's effects by its damage name more nodes than a look's damage holds.
    DamageNodes,
    /// An object's effect by its damage plays a list of a name no list has.
    NoList,
    /// An object's `FloatUpdate` lifts it onto the water, which its drawing's rock leaves.
    FloatLift,
    /// An object's `FloatUpdate` rocks a drawing of no chassis on springs, which its look rocks
    /// none of.
    FloatChassis,
    /// A radius decal of a style but the alpha decal's, of a throb of no time, or that every
    /// player sees, which the client draws by its alpha, for its owner alone.
    Decal,
}
