use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::num::{NonZeroU8, NonZeroU32};

use bevy_math::{Quat, Vec2, Vec3};
use campfire_client_files::{
    ActionLook, AlphaKey, BeamLayer, BeamLook, BeamStrips, BeamTiles, Blend, ClientUnit, ColorKey,
    DamageLook, EffectList, EffectsFields, EmissionVelocity, EmissionVolume, FireSound, LightPulse,
    ListScorch, ListTracer, ListedSystem, LookDraw, NodeSpread, OrbitLook, ParticleDraw,
    ParticleFacing, ParticleShape, ParticleSystem, ParticleWind, ScorchCell, ScorchMarks,
    ShakeCarry, SlaveSystem, SoundEvent, Spread, StagePlay, StreamLook, TrackLook, TreadLook,
    WayLook, WindTurn,
};
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::PackagePath;

use crate::quaternion::Quaternion;
use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::client::sound_import::SoundImport;
use crate::zero_hour::error::{NameError, NameSpace, ZeroHourError};
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::game_frames;
use crate::zero_hour::format::ini::fx_list_ini::{
    FxListIni, FxNugget, NuggetKind, ParticleNugget, PulseNugget, ScorchKind, ScorchNugget,
    TracerNugget,
};
use crate::zero_hour::format::ini::game_data_ini::IniShakes;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::format::ini::object_ini::ini_death::DeathPhase;
use crate::zero_hour::format::ini::object_ini::ini_die::IniDie;
use crate::zero_hour::format::ini::object_ini::ini_laser_draw::IniLaserDraw;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::ini_way::IniWay;
use crate::zero_hour::format::ini::object_ini::neutron_blast::NeutronBlast;
use crate::zero_hour::format::ini::particle_system_ini::{
    IniKey, IniParticleSystem, KEYS, ParticleKind, ParticlePriority, ParticleShader,
    ParticleSystemIni, VelocityKind, VolumeKind, WindMotion,
};
use crate::zero_hour::format::ini::weapon_ini::WeaponIni;
use crate::zero_hour::format::w3d::w3d_mesh::shader::CUTOFF;
use crate::zero_hour::install::game_path;
use crate::zero_hour::looks::axes;
use crate::zero_hour::looks::looks_import::ImportedLooks;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::effect_drop_cause::EffectDropCause;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::rules::claimed_names::ClaimedNames;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::stages::combat_import::converted_shot::{ConvertedShot, WeaponShot};

/// The install's particle systems and effect lists as the engine's effects file (02-engine-core.md,
/// Effects are a format of the engine; 09-zero-hour.md, The import hands the client consistent
/// effects): each list of the systems its nuggets start, and each system a list or another system
/// starts, those of its losses dropped and counted, each name resolved to a system it
/// holds; and the textures its systems draw, each once, for the import to convert. Its file is
/// built once, by `finish`, of the sounds every stage named.
#[derive(Debug)]
pub(crate) struct EffectsImport {
    systems: BTreeMap<DeclaredName, ParticleSystem>,
    lists: BTreeMap<DeclaredName, EffectList>,
    /// The most particles alive at once.
    cap: u32,
    /// How a shake of the view carries.
    shakes: ShakeCarry,
    /// How the scorches mark the ground, none of an install whose lists scorch nothing.
    scorches: Option<ScorchMarks>,
    pub(crate) textures: BTreeSet<ArchivePath>,
}

/// What the actions' looks are of: the install's weapons and objects, each weapon's actions as
/// combat converted them, by its name, and where the archives hold a texture of a name.
#[derive(Debug)]
pub(crate) struct ActionSources<'a, C, T> {
    pub(crate) weapons: &'a WeaponIni,
    pub(crate) objects: &'a ObjectIni,
    pub(crate) converted: C,
    pub(crate) texture: T,
}

/// The sources of the effects: the install's systems and lists, its weapons, whose speeds a
/// tracer of none of its own takes, the systems its weapons' projectiles carry, by their names,
/// the most particles alive at once, the view's shakes, and where the archives hold a texture of
/// a name.
#[derive(Debug)]
pub(crate) struct EffectSources<'a, F> {
    pub(crate) systems: &'a ParticleSystemIni,
    pub(crate) lists: &'a FxListIni,
    pub(crate) weapons: &'a WeaponIni,
    pub(crate) trails: &'a [&'a str],
    pub(crate) cap: u32,
    pub(crate) shakes: IniShakes,
    pub(crate) texture: F,
}

/// What a system the import keeps draws: its texture, which the archives hold at its path, or a
/// smudge, of none.
#[derive(Debug)]
enum SystemDraw {
    Texture(ArchivePath),
    Smudge,
}

impl EffectsImport {
    /// The width of a track whose model names no tread bones, 1.4 cells of 10
    /// (`W3DTerrainTracks.cpp`, `DEFAULT_TRACK_SPACING`).
    const TRACK_WIDTH: f32 = 14.0;

    /// The share of its strength a shake keeps each step, and the strength at or below which it
    /// stills (`W3DView::stepView`).
    const SHAKE_KEEP: f32 = 0.75;
    const SHAKE_STILL: f32 = 0.01;

    /// The most pulses alive at once, as the terrain lights the first 20 of the scene's dynamic
    /// lights (`MAX_ENABLED_DYNAMIC_LIGHTS`).
    const MOST_PULSES: u16 = 20;

    /// The least sum of a pulse's inner radius, 1, and its radius that `createLightPulse` lights,
    /// `2 × PATHFIND_CELL_SIZE_F + 1`.
    const LEAST_PULSE: f32 = 21.0;

    /// The layers a volume particle draws in, which retail sets for all
    /// (`OPTIMUM_VOLUME_PARTICLE_DEPTH`).
    const VOLUME_LAYERS: NonZeroU8 = NonZeroU8::new(6).unwrap();

    /// The head of a texture's name that makes its system a smudge, case ignored.
    const SMUDGE_NAME: &str = "SMUDGE.";

    /// The most of its side a smudge's middle moves along each side, drawn anew each step
    /// (`ParticleSystemManager::update`'s smudge offset).
    const SMUDGE_JITTER: f32 = 0.06;

    /// The color a smudge tints what lies behind it by (`W3DSmudgeManager::render`'s
    /// `THE_COLOR`).
    const SMUDGE_TINT: [f32; 3] = [1.0, 238.0 / 255.0, 221.0 / 255.0];

    /// A wind's change a step as it starts, which no field sets
    /// (`ParticleSystemInfo::m_windAngleChange`), the least a wind to and fro changes
    /// (`MINIMUM_CHANGE`), a particle's push, twice its draw of 0.7 to 1.3, and the distances
    /// within which it is pushed whole and past which not at all (`Particle::doWindMotion`).
    const WIND_CHANGE: f32 = 0.15;
    const WIND_LEAST: f32 = 0.005;
    const WIND_PUSH: Spread = Spread {
        low: 1.4,
        high: 2.6,
    };
    const WIND_FULL: f32 = 75.0;
    const WIND_REACH: f32 = 200.0;

    /// The texture of the scorches (`ScorchTextureClass`), its cells three a row, 1.5 of a
    /// cell's side apart, of a quarter of the texture's side each (`W3DScorch::writeScorchToBuffer`).
    const SCORCH_TEXTURE: &str = "EXScorch01.tga";
    const SCORCHES_A_ROW: u8 = 3;
    const SCORCH_PITCH: f32 = 1.5;
    const SCORCH_SIDE: f32 = 0.25;

    /// The most scorches at once (`MAX_SCORCH_MARKS`) and the most vertices they draw over
    /// (`MAX_SCORCH_VERTEX`).
    const MOST_SCORCHES: u16 = 500;
    const SCORCH_VERTICES: u32 = 32768;

    /// A scorch's lift over the terrain, a tenth of a height step, `MAP_HEIGHT_SCALE / 10`.
    const SCORCH_LIFT: f32 = 10.0 / 16.0 / 10.0;

    /// The effects of `sources`, each list's sounds of `sounds` (02-engine-core.md, A sound is an
    /// effect); an error for two systems or two lists whose names give one, a texture of a name no
    /// package path holds, or a number not finite.
    pub(crate) fn of<F, R, W>(
        sources: EffectSources<'_, F>,
        sounds: &mut SoundImport<'_, R, W>,
        losses: &mut LossLog,
    ) -> Result<Self, ZeroHourError>
    where
        F: Fn(&str) -> Option<ArchivePath>,
        R: FnMut(&ArchivePath) -> Result<Option<Vec<u8>>, ZeroHourError>,
        W: FnMut(&PackagePath, &[u8]) -> Result<(), ZeroHourError>,
    {
        let names = Self::names(NameSpace::System, sources.systems.systems().keys())?;
        let scorched = (sources.texture)(Self::SCORCH_TEXTURE);
        let mut drawn = BTreeMap::new();
        for (name, system) in sources.systems.systems() {
            // A system of a smudge's texture draws a smudge, whatever its kind, as TheSuperHackers'
            // `PRESERVE_RETAIL_PARTICLES` takes retail's (09-zero-hour.md, A smudge is a texture's
            // name).
            let smudge = system.kind == ParticleKind::Smudge
                || (system.texture.get(..Self::SMUDGE_NAME.len()))
                    .is_some_and(|head| head.eq_ignore_ascii_case(Self::SMUDGE_NAME));
            if smudge {
                drawn.insert(name.as_str(), SystemDraw::Smudge);
                continue;
            }
            // A drawable's particles draw nothing, as the game's draw passes over their system
            // (02-engine-core.md, Streaks and volumes are particles drawn otherwise).
            if system.kind == ParticleKind::Drawable {
                continue;
            }
            let cause = match (system.kind, system.shader) {
                (
                    ParticleKind::Particle | ParticleKind::Streak | ParticleKind::VolumeParticle,
                    ParticleShader::None,
                ) => Some(EffectDropCause::Shader),
                (
                    ParticleKind::Particle | ParticleKind::Streak | ParticleKind::VolumeParticle,
                    _,
                ) => None,
                (ParticleKind::None | ParticleKind::Drawable | ParticleKind::Smudge, _) => {
                    Some(EffectDropCause::Kind)
                }
            };
            let texture = (sources.texture)(&system.texture);
            match (cause, texture) {
                (Some(cause), _) => losses.drop(Dropped::of(name, cause)),
                (None, None) => losses.drop(Dropped::of(name, EffectDropCause::Texture)),
                (None, Some(texture)) => {
                    drawn.insert(name.as_str(), SystemDraw::Texture(texture));
                }
            }
        }
        let mut lists = BTreeMap::new();
        let mut open = Vec::new();
        let list_names = Self::names(NameSpace::List, sources.lists.lists().keys())?;
        // The speeds of the weapons that fire each list, in their names' order, which its
        // tracers of no speed take, as `Weapon::fireWeaponTemplate` passes its own.
        let mut fired_at: BTreeMap<DeclaredName, Vec<f32>> = BTreeMap::new();
        for weapon in sources.weapons.weapons().values() {
            let fired = weapon.fire_fx.as_deref().map(ImportName::latin);
            if let Some(Ok(list)) = fired.map(|name| name.declared()) {
                fired_at.entry(list).or_default().push(weapon.speed);
            }
        }
        for (name, nuggets) in sources.lists.lists() {
            let speeds = fired_at
                .get(&list_names[name.as_str()])
                .map_or(&[][..], Vec::as_slice);
            let mut systems = Vec::new();
            let mut heard = Vec::new();
            let mut shake = None;
            let mut pulses = Vec::new();
            let mut scorches = Vec::new();
            let mut tracers = Vec::new();
            for nugget in nuggets {
                let particles = match nugget {
                    FxNugget::ParticleSystem(particles) => particles,
                    FxNugget::Sound(sound) => {
                        heard.extend(sounds.event(sound, losses)?);
                        continue;
                    }
                    // Shakes of one list add, each of an angle drawn after the last's.
                    FxNugget::Shake(kind) => {
                        let strength = sources.shakes.intensity(*kind);
                        if strength > 0.0 {
                            shake = Some(shake.unwrap_or(0.0) + strength);
                        }
                        continue;
                    }
                    FxNugget::Pulse(pulse) => {
                        pulses.extend(Self::pulse(name, pulse, losses));
                        continue;
                    }
                    FxNugget::Tracer(tracer) => {
                        tracers.extend(Self::tracer(name, *tracer, speeds, losses));
                        continue;
                    }
                    FxNugget::Scorch(scorch) => {
                        if scorched.is_none() {
                            losses.drop(Dropped::of(name, EffectDropCause::Texture));
                        } else {
                            scorches.extend(Self::scorch(name, *scorch, losses));
                        }
                        continue;
                    }
                    FxNugget::Other(kind) => {
                        losses.drop(Dropped::of(name, Self::nugget_cause(*kind)));
                        continue;
                    }
                };
                if !drawn.contains_key(particles.name.as_str()) {
                    if !sources.systems.systems().contains_key(&particles.name) {
                        losses.drop(Dropped::of(name, EffectDropCause::NoSystem));
                    }
                    continue;
                }
                if let Some(entry) = Self::entry(particles, &names) {
                    open.push(particles.name.as_str());
                    systems.push(entry);
                }
            }
            let felt = shake.is_some()
                || !pulses.is_empty()
                || !scorches.is_empty()
                || !tracers.is_empty();
            if !systems.is_empty() || !heard.is_empty() || felt {
                let list = EffectList {
                    systems,
                    sounds: heard,
                    shake,
                    pulses,
                    scorches,
                    tracers,
                };
                lists.insert(list_names[name.as_str()].clone(), list);
            }
        }
        open.extend(
            sources
                .trails
                .iter()
                .filter(|trail| drawn.contains_key(*trail)),
        );
        let mut kept = BTreeSet::new();
        while let Some(name) = open.pop() {
            if !kept.insert(name) {
                continue;
            }
            let system = &sources.systems.systems()[name];
            open.extend(
                [system.slave.as_str(), system.attached.as_str()]
                    .into_iter()
                    .filter(|named| drawn.contains_key(named)),
            );
        }
        let mut systems = BTreeMap::new();
        let mut textures = BTreeSet::new();
        for name in kept {
            let system = &sources.systems.systems()[name];
            // A slave's particles stand off by the slave's own `SlavePosOffset`, as
            // `mergeRelatedParticleSystems` reads the slave's.
            let slave_offset = sources
                .systems
                .systems()
                .get(&system.slave)
                .map_or([0.0; 3], |slave| slave.slave_offset);
            let wind = Self::wind(system, name, losses);
            let named = |named: &str| {
                if named.is_empty() {
                    return None;
                }
                if !drawn.contains_key(named) {
                    if !sources.systems.systems().contains_key(named) {
                        losses.drop(Dropped::of(name, EffectDropCause::NoSystem));
                    }
                    return None;
                }
                Some(names[named].clone())
            };
            let converted = match &drawn[name] {
                SystemDraw::Texture(texture) => {
                    let draw = Self::painted(system, game_path::texture(texture)?);
                    textures.insert(texture.clone());
                    Self::system(system, draw, slave_offset, named)
                }
                SystemDraw::Smudge => {
                    let draw = ParticleDraw::Smudge {
                        jitter: Self::SMUDGE_JITTER,
                    };
                    Self::smudge(system, Self::system(system, draw, slave_offset, named))
                }
            };
            systems.insert(names[name].clone(), ParticleSystem { wind, ..converted });
        }
        let any_scorch = lists.values().any(|list| !list.scorches.is_empty());
        let scorches = match scorched.filter(|_| any_scorch) {
            Some(texture) => {
                let marks = Self::scorch_marks(game_path::texture(&texture)?);
                textures.insert(texture);
                Some(marks)
            }
            None => None,
        };
        Ok(Self {
            systems,
            lists,
            cap: sources.cap,
            shakes: ShakeCarry {
                range: sources.shakes.range,
                most: sources.shakes.most,
                keep: Self::SHAKE_KEEP,
                still: Self::SHAKE_STILL,
            },
            scorches,
            textures,
        })
    }

    /// The fields of the effects file of its systems and lists and of `sounds`, every sound the
    /// import's stages named, those of its lists among them, which meet no ground yet. The import
    /// resolves every name and orders every key, so the file refuses a number of the install's
    /// alone, one not finite.
    pub(crate) fn finish(self, sounds: BTreeMap<DeclaredName, SoundEvent>) -> EffectsFields {
        EffectsFields {
            systems: self.systems,
            sounds,
            lists: self.lists,
            shakes: self.shakes,
            pulses: Self::MOST_PULSES,
            scorches: self.scorches,
            ..EffectsFields::new(game_frames::SECONDS, self.cap)
        }
    }

    /// Names, in `looks`, the effects each unit type of an object of `objects` plays as it dies, of
    /// the lists it holds: each way's, as the wrecks' import named its ways, the FX lists of its
    /// slow death's `INITIAL`, `MIDPOINT` and `FINAL` phases (02-engine-core.md, A death plays its
    /// phases), or an aircraft's fall's; each die's, an `FXListDie`'s `DeathFX` and an
    /// `InstantDeathBehavior`'s FX lists, a die that plays nothing left (02-engine-core.md, A
    /// death plays by its kind), and its ways left when none plays anything; and what its
    /// treads do, their particle systems of the file and their track: its marks' texture, which
    /// `texture` finds and the import converts, of the look's width, or the game's
    /// `DEFAULT_TRACK_SPACING` for a model of no tread bones (02-engine-core.md, A tread throws
    /// dust while it drives; 02-engine-core.md, A tread lays track marks). It counts what it leaves
    /// of each: a fall's phases, a tread's system the file lacks and a texture no archive holds.
    /// An error for an object of no name a package holds.
    pub(crate) fn name_deaths(
        &mut self,
        objects: &ObjectIni,
        texture: impl Fn(&str) -> Option<ArchivePath>,
        looks: &mut ImportedLooks,
        losses: &mut LossLog,
    ) -> Result<(), ZeroHourError> {
        let ImportedLooks {
            units: looks,
            track_widths,
            ..
        } = looks;
        for object in objects.objects() {
            let name = TypeName::of(object)?;
            let declared = name.declared();
            let Some(look) = looks.get_mut(declared) else {
                continue;
            };
            let name = &object.name;
            let death = &mut look.death;
            assert_eq!(
                death.ways.len(),
                object.death_ways().count(),
                "the wrecks named each way"
            );
            assert_eq!(
                death.dies.len(),
                object.dies().flatten().count(),
                "the wrecks named each die"
            );
            for (way, taken) in death.ways.iter_mut().zip(object.death_ways()) {
                let IniWay::Slow(slow) = taken else {
                    continue;
                };
                let phases = &slow.phases;
                let Some(falls) = &slow.fall else {
                    let [start, middle, end] = phases
                        .each_ref()
                        .map(|phase| phase.effects.iter().map(String::as_str));
                    way.start = self.lists(start)?;
                    way.middle = self.lists(middle)?;
                    way.end = self.lists(end)?;
                    continue;
                };
                if let Some(fall) = &mut way.fall {
                    fall.start.effects = self.lists(falls.start.effect.as_deref())?;
                    fall.hit.effects = self.lists(falls.hit.effect.as_deref())?;
                    fall.blow_up.effects = self.lists(falls.blow_up.effect.as_deref())?;
                    if let Some(ground) = &mut fall.ground {
                        ground.stage.effects = self.lists(falls.ground.effect.as_deref())?;
                    }
                }
                if phases.iter().any(|phase| *phase != DeathPhase::NONE) {
                    losses.drop(Dropped::of(name, EffectDropCause::FallPhase));
                }
            }
            for (die, taken) in death.dies.iter_mut().zip(object.dies().flatten()) {
                die.effects = match taken {
                    IniDie::Effect(death) => self.lists(death.effect.as_deref())?,
                    IniDie::Instant(death) => {
                        self.lists(death.effects.iter().map(String::as_str))?
                    }
                    IniDie::Create(_) => Vec::new(),
                };
            }
            death
                .dies
                .retain(|die| !(die.effects.is_empty() && die.wrecks.is_empty()));
            if death.ways.iter().all(|way| *way == WayLook::NONE) {
                death.ways.clear();
            }
            let mut tread = TreadLook::default();
            for draw in object.draws() {
                for system in draw.tread_dust.iter().flatten() {
                    let named = ImportName::latin(system).declared()?;
                    if self.systems.contains_key(&named) {
                        if !tread.systems.contains(&named) {
                            tread.systems.push(named);
                        }
                    } else {
                        losses.drop(Dropped::of(name, EffectDropCause::NoSystem));
                    }
                }
                if let Some(track) = &draw.track_marks
                    && tread.track.is_none()
                {
                    match texture(track) {
                        Some(path) => {
                            let width = track_widths.get(declared).copied();
                            let width = width.unwrap_or(Self::TRACK_WIDTH);
                            match game_float::to_num(width) {
                                Ok(width) => {
                                    tread.track = Some(TrackLook {
                                        texture: game_path::texture(&path)?,
                                        width,
                                    });
                                    self.textures.insert(path);
                                }
                                Err(_) => losses.drop(Dropped::of(name, EffectDropCause::Number)),
                            }
                        }
                        None => losses.drop(Dropped::of(name, EffectDropCause::Texture)),
                    }
                }
            }
            look.tread = tread;
            // A state's system the effects lack runs not, counted.
            let variations = look.variations.iter_mut();
            let draws = (look.draws.iter_mut()).chain(variations.flat_map(|v| &mut v.draws));
            for systems in draws.flat_map(LookDraw::systems_mut) {
                let before = systems.len();
                systems.retain(|system| self.systems.contains_key(&system.system));
                for _ in systems.len()..before {
                    losses.drop(Dropped::of(name, EffectDropCause::NoSystem));
                }
            }
            // A damage's effect or spread of a list or a system the effects lack plays not,
            // counted, and a damage of none left goes.
            if let Some(damage) = &mut look.damage {
                let (lists, systems) = (&self.lists, &self.systems);
                let spread = |spread: &NodeSpread| systems.contains_key(&spread.system);
                let spreads = damage.spreads().iter().filter(|held| !spread(held));
                let mut lacked: Vec<_> = spreads.map(|_| EffectDropCause::NoSystem).collect();
                damage.retain(
                    |effect| {
                        let (held, cause) = match &effect.play {
                            StagePlay::List(list) => {
                                (lists.contains_key(list), EffectDropCause::NoList)
                            }
                            StagePlay::System(system) => {
                                (systems.contains_key(system), EffectDropCause::NoSystem)
                            }
                        };
                        if !held {
                            lacked.push(cause);
                        }
                        held
                    },
                    spread,
                );
                for cause in lacked {
                    losses.drop(Dropped::of(name, cause));
                }
            }
            if look.damage.as_ref().is_some_and(DamageLook::is_empty) {
                look.damage = None;
            }
        }
        Ok(())
    }

    /// What each action of a weapon of `sources` plays, as its `converted` gives each weapon's
    /// actions by its name, its `_starting` and `_upgraded` ones among them (09-zero-hour.md,
    /// A look follows its converted action): its fire's list and its fire's sound of `sounds`, a
    /// loop of it counted, and, of a shot of no projectile, its hit's list; and, in `units`, what
    /// the type of its projectile plays, its hit's list where it ends, its exhaust as it flies,
    /// each of those the file holds, and the stream its `ProjectileStreamName`'s object draws
    /// (02-engine-core.md, A stream is a look of its shots); and of a shot of no projectile, the
    /// beam its `LaserName`'s object draws (02-engine-core.md, A beam is a look of
    /// its shot). None for an action that plays nothing.
    pub(crate) fn action_looks<'d, C, T, R, W>(
        &mut self,
        sources: ActionSources<'_, C, T>,
        sounds: &mut SoundImport<'_, R, W>,
        units: &mut BTreeMap<DeclaredName, ClientUnit>,
        losses: &mut LossLog,
    ) -> Result<BTreeMap<DeclaredName, ActionLook>, ZeroHourError>
    where
        C: Fn(&str) -> &'d [ConvertedShot<'d>],
        T: Fn(&str) -> Option<ArchivePath>,
        R: FnMut(&ArchivePath) -> Result<Option<Vec<u8>>, ZeroHourError>,
        W: FnMut(&PackagePath, &[u8]) -> Result<(), ZeroHourError>,
    {
        let ActionSources {
            weapons,
            objects,
            converted,
            texture,
        } = sources;
        let mut looks = BTreeMap::new();
        // What each projectile type plays where it ends, as it flies and with its fellow shots.
        // Every weapon of one type plays the same, as combat gives weapons that play otherwise
        // types of their own (09-zero-hour.md, A weapon action's id holds all that decides it).
        let mut flights = BTreeMap::new();
        for (name, weapon) in weapons.weapons() {
            let shots = converted(name);
            if shots.is_empty() {
                continue;
            }
            let list = |name: &Option<String>| name.as_deref().map(|name| self.list(name));
            let fire = list(&weapon.fire_fx).transpose()?.flatten();
            let hit = list(&weapon.detonation_fx).transpose()?.flatten();
            let fire_sound = match &weapon.fire_sound {
                None => None,
                Some(sound) => sounds.event(sound, losses)?.map(|sound| FireSound {
                    sound,
                    held_ms: u32::try_from(weapon.fire_sound_loop_ms)
                        .ok()
                        .and_then(NonZeroU32::new),
                }),
            };
            let beam = match (
                &weapon.laser,
                shots.iter().any(|shot| shot.shot == WeaponShot::Shot),
            ) {
                (Some(laser), true) => self.beam(laser, objects, &texture, losses)?,
                _ => None,
            };
            for &ConvertedShot { action, shot } in shots {
                let look = match shot {
                    WeaponShot::Shot => ActionLook {
                        fire: fire.clone(),
                        hit: hit.clone(),
                        fire_sound: fire_sound.clone(),
                        beam: beam.clone(),
                        ..ActionLook::default()
                    },
                    WeaponShot::Projectile(projectile) => {
                        let trail = weapon.exhaust.as_deref().map(|name| {
                            let name = ImportName::latin(name).declared()?;
                            Ok::<_, NameError>(self.systems.contains_key(&name).then_some(name))
                        });
                        let trail = trail.transpose()?.flatten();
                        let stream = match &weapon.stream {
                            Some(stream) => self.stream(stream, objects, &texture, losses)?,
                            None => None,
                        };
                        // A neutron missile's weapon detonates nothing: it ends with its slow
                        // death's effect (09-zero-hour.md, The Nuclear Missile is a cast of its
                        // missile).
                        let end = if let Some(hit) = &hit {
                            Some(hit.clone())
                        } else {
                            let object = weapon.projectile.as_deref();
                            let object = object.and_then(|name| objects.named(name));
                            let death = object.and_then(NeutronBlast::death);
                            let neutron = death.and_then(|death| death.neutron.as_ref());
                            let effect = neutron.and_then(|neutron| neutron.effect.as_deref());
                            effect.map(|name| self.list(name)).transpose()?.flatten()
                        };
                        let flight = (end, trail, stream);
                        match flights.entry(projectile) {
                            Entry::Occupied(held) => assert_eq!(
                                *held.get(),
                                flight,
                                "the weapons of the projectile type {projectile} play alike"
                            ),
                            Entry::Vacant(new) => {
                                let (end, trail, stream) = new.insert(flight);
                                if end.is_some() || trail.is_some() || stream.is_some() {
                                    let look = units
                                        .entry(projectile.clone())
                                        .or_insert_with(|| ClientUnit::new(Vec::new()));
                                    look.end.clone_from(end);
                                    look.trail.clone_from(trail);
                                    look.stream.clone_from(stream);
                                }
                            }
                        }
                        ActionLook {
                            fire: fire.clone(),
                            fire_sound: fire_sound.clone(),
                            ..ActionLook::default()
                        }
                    }
                };
                if look != ActionLook::default() {
                    looks.insert(action.clone(), look);
                }
            }
        }
        Ok(looks)
    }

    /// The stream the object `name` of `objects` draws, by its first `W3DProjectileStreamDraw`,
    /// of its texture, which `texture` finds and the import converts, its width, its tiles, its
    /// scroll and its `MaxSegments`, the most of the newest shots it passes through. None for an
    /// object of no such draw, a texture no archive holds or a number past what the engine holds,
    /// each counted.
    fn stream(
        &mut self,
        name: &str,
        objects: &ObjectIni,
        texture: &impl Fn(&str) -> Option<ArchivePath>,
        losses: &mut LossLog,
    ) -> Result<Option<StreamLook>, ZeroHourError> {
        let Some(draw) = objects.named(name).and_then(IniObject::stream_draw) else {
            losses.drop(Dropped::of(name, EffectDropCause::NoStream));
            return Ok(None);
        };
        let Some(path) = texture(&draw.texture) else {
            losses.drop(Dropped::of(name, EffectDropCause::Texture));
            return Ok(None);
        };
        let numbers = [draw.width, draw.tile_factor, draw.scroll_rate].map(game_float::to_num);
        let shots = match draw.max_segments {
            ..=0 => Ok(None),
            most => u8::try_from(most).map(NonZeroU8::new),
        };
        let ([Ok(width), Ok(tiles), Ok(scroll)], Ok(shots)) = (numbers, shots) else {
            losses.drop(Dropped::of(name, EffectDropCause::Number));
            return Ok(None);
        };
        let look = StreamLook {
            texture: game_path::texture(&path)?,
            width,
            tiles,
            scroll,
            shots,
        };
        self.textures.insert(path);
        Ok(Some(look))
    }

    /// The beam the object `name` of `objects` draws, as `Weapon::createLaser` makes it for its
    /// weapon's shot: its strips (`strips`), for its `LifetimeUpdate`'s time. None for an object
    /// of no such draw, of no lifetime, of one drawn at random or past what the engine holds, or
    /// whose strips are none, each counted.
    fn beam(
        &mut self,
        name: &str,
        objects: &ObjectIni,
        texture: &impl Fn(&str) -> Option<ArchivePath>,
        losses: &mut LossLog,
    ) -> Result<Option<BeamLook>, ZeroHourError> {
        let object = objects.named(name);
        let Some((object, draw)) = object.and_then(|object| Some((object, object.laser_draw()?)))
        else {
            losses.drop(Dropped::of(name, EffectDropCause::NoBeam));
            return Ok(None);
        };
        let life = object.lifetime_ms().map(|[least, most]| {
            let [least, most] = [least, most].map(game_time::of_duration);
            match (least, most) {
                (Ok(least), Ok(most)) if least == most => Some(least),
                _ => None,
            }
        });
        let Some(Some(ms)) = life else {
            losses.drop(Dropped::of(name, EffectDropCause::BeamLife));
            return Ok(None);
        };
        let Ok(ms) = u32::try_from(ms) else {
            losses.drop(Dropped::of(name, EffectDropCause::Number));
            return Ok(None);
        };
        let strips = self.strips(name, draw, texture, losses)?;
        Ok(strips.map(|strips| BeamLook { strips, ms }))
    }

    /// The beam each cannon's beam object of `objects` draws from orbit, `ORBITAL_BEAM_Z_OFFSET`
    /// above it, of its laser's strips, set in `units`, the looks by their types' names
    /// (02-engine-core.md, A beam may fall from orbit).
    pub(crate) fn orbit_looks(
        &mut self,
        objects: &ObjectIni,
        texture: &impl Fn(&str) -> Option<ArchivePath>,
        units: &mut BTreeMap<DeclaredName, ClientUnit>,
        losses: &mut LossLog,
    ) -> Result<(), ZeroHourError> {
        /// The original's height of the beam's top over its target, in units.
        const HEIGHT: i64 = 3500;
        let beams = objects.objects().filter(|object| object.beam_of.is_some());
        for object in beams {
            let draw = object
                .laser_draw()
                .expect("a cannon's beam draws its laser");
            let Some(strips) = self.strips(&object.name, draw, texture, losses)? else {
                continue;
            };
            let name = TypeName::of(object)?;
            let look = units
                .entry(name.declared().clone())
                .or_insert_with(|| ClientUnit::new(Vec::new()));
            look.orbit = Some(OrbitLook {
                strips,
                height: Num::int(HEIGHT),
            });
        }
        Ok(())
    }

    /// The strips of `draw`, the first `W3DLaserDraw` of the object `name`: its texture, which
    /// `texture` finds and the import converts, its layers, its tiles and its scroll. Of
    /// `NumBeams` layers, as `W3DLaserDraw`'s constructor sets its lines, each from the inner
    /// beam's width out to the outer's, the last outer, its color the inner color moved towards
    /// the outer by the layer's share times the inner alpha, the game's own sum; one layer the
    /// inner beam, its color times its alpha; each channel of 255. Its texture once along it,
    /// the tile factor its lines keep, or by its strips' widths for a draw that tiles by a scalar
    /// above 0, or none for one of 0 or below, whose factor
    /// `SegLineRendererClass::Set_Texture_Tile_Factor` clamps to 0. None for a draw whose texture
    /// no archive holds, of a number past what the engine holds, or that curves its beam, each
    /// counted.
    fn strips(
        &mut self,
        name: &str,
        draw: &IniLaserDraw,
        texture: &impl Fn(&str) -> Option<ArchivePath>,
        losses: &mut LossLog,
    ) -> Result<Option<BeamStrips>, ZeroHourError> {
        if draw.segments > 1 && draw.arc_height > 0.0 {
            losses.drop(Dropped::of(name, EffectDropCause::BeamArc));
            return Ok(None);
        }
        let Some(path) = texture(&draw.texture) else {
            losses.drop(Dropped::of(name, EffectDropCause::Texture));
            return Ok(None);
        };
        let tiles = match (draw.tile, draw.tiling_scalar > 0.0) {
            (false, _) => Ok(BeamTiles::Along(Num::ONE)),
            (true, false) => Ok(BeamTiles::Along(Num::ZERO)),
            (true, true) => game_float::to_num(draw.tiling_scalar).map(BeamTiles::ByWidth),
        };
        let (Some(layers), Ok(tiles), Ok(scroll)) = (
            Self::beam_layers(draw),
            tiles,
            game_float::to_num(draw.scroll_rate),
        ) else {
            losses.drop(Dropped::of(name, EffectDropCause::Number));
            return Ok(None);
        };
        let strips = BeamStrips {
            texture: game_path::texture(&path)?,
            layers,
            tiles,
            scroll,
        };
        self.textures.insert(path);
        Ok(Some(strips))
    }

    /// The layers of `draw`, as `beam` gives them; none for a count or a number past what the
    /// engine holds.
    fn beam_layers(draw: &IniLaserDraw) -> Option<Vec<BeamLayer>> {
        let count = u8::try_from(draw.beams.max(0)).ok()?;
        let channels = |color: [u8; 4]| color.map(|channel| f32::from(channel) / 255.0);
        let [inner, outer] = [draw.inner_color, draw.outer_color].map(channels);
        let alpha = inner[3];
        let layer = |at: u8| {
            let (width, color) = if count == 1 {
                let color = [0, 1, 2].map(|channel| inner[channel] * alpha);
                (draw.inner_width, color)
            } else {
                let scale = f32::from(at) / (f32::from(count) - 1.0);
                let width = draw.inner_width + scale * (draw.outer_width - draw.inner_width);
                let color = [0, 1, 2].map(|channel| {
                    inner[channel] + scale * (outer[channel] - inner[channel]) * alpha
                });
                (width, color)
            };
            let color = color.map(game_float::to_num);
            let [Ok(red), Ok(green), Ok(blue)] = color else {
                return None;
            };
            Some(BeamLayer {
                width: game_float::to_num(width).ok()?,
                color: [red, green, blue],
            })
        };
        (0..count).map(layer).collect()
    }

    /// The package's names of the lists of the game's `names` the file holds, in their order.
    fn lists<'a>(
        &self,
        names: impl IntoIterator<Item = &'a str>,
    ) -> Result<Vec<DeclaredName>, NameError> {
        let mut held = Vec::new();
        for name in names {
            held.extend(self.list(name)?);
        }
        Ok(held)
    }

    /// The package's name of the list of the game's name `name`, when the file holds it.
    fn list(&self, name: &str) -> Result<Option<DeclaredName>, NameError> {
        let name = ImportName::latin(name).declared()?;
        Ok(self.lists.contains_key(&name).then_some(name))
    }

    /// The package's name of each of `names`, the game's of `space`; an error for two that give
    /// one.
    fn names<'a>(
        space: NameSpace,
        names: impl Iterator<Item = &'a String>,
    ) -> Result<BTreeMap<&'a str, DeclaredName>, NameError> {
        let mut claimed = ClaimedNames::new(space);
        names
            .map(|name| Ok((name.as_str(), claimed.claim(name)?)))
            .collect()
    }

    /// The cause of a nugget of `kind`.
    const fn nugget_cause(kind: NuggetKind) -> EffectDropCause {
        match kind {
            NuggetKind::RayEffect => EffectDropCause::RayEffect,
            NuggetKind::FxListAtBonePos => EffectDropCause::AtBone,
        }
    }

    /// The pulse of the list `list` that `nugget` makes (02-engine-core.md, A light pulse is a Bevy
    /// point light): its color's channels as shares of 255, its times in frames, as the game turns
    /// them; none, counted, for one too small to light anything, whose inner radius of 1 and
    /// radius add to less than `LEAST_PULSE`, or that never falls, of a fall of no frame. A pulse
    /// sized by its object takes its `Radius`, counted.
    fn pulse(list: &str, nugget: &PulseNugget, losses: &mut LossLog) -> Option<LightPulse> {
        let frames = |ms: u32| {
            #[expect(
                clippy::cast_precision_loss,
                reason = "the game reads the milliseconds as a `Real`, as `(Real)val`"
            )]
            let frames = game_time::frames_of_duration(ms as f32)
                .expect("a u32 of milliseconds is far below 2³¹ frames");
            u32::try_from(frames).expect("below 2³¹ frames")
        };
        if !nugget.radius.is_finite() {
            losses.drop(Dropped::of(list, EffectDropCause::Number));
            return None;
        }
        let lights = 1.0 + nugget.radius >= Self::LEAST_PULSE;
        let fall = NonZeroU32::new(frames(nugget.decrease_ms)).filter(|_| lights);
        let Some(fall) = fall else {
            losses.drop(Dropped::of(list, EffectDropCause::LightPulse));
            return None;
        };
        if nugget.of_size > 0.0 {
            losses.drop(Dropped::of(list, EffectDropCause::PulseSize));
        }
        Some(LightPulse {
            color: nugget.color.map(|channel| f32::from(channel) / 255.0),
            radius: nugget.radius,
            rise: frames(nugget.increase_ms),
            fall,
        })
    }

    /// The scorch of the list `list` that `nugget` makes (02-engine-core.md, A scorch is a mark of
    /// the ground): of its cell, or of the four scorches' at random, as
    /// `TerrainScorchFXNugget::doFXPos` draws one from `SCORCH_1` to `SCORCH_4`; none, counted, for
    /// one of no radius, which draws nothing a mark can show, or of a radius not finite.
    fn scorch(list: &str, nugget: ScorchNugget, losses: &mut LossLog) -> Option<ListScorch> {
        if !nugget.radius.is_finite() {
            losses.drop(Dropped::of(list, EffectDropCause::Number));
            return None;
        }
        if nugget.radius <= 0.0 {
            losses.drop(Dropped::of(list, EffectDropCause::TerrainScorch));
            return None;
        }
        let (first, last) = match nugget.kind {
            ScorchKind::Scorch1 => (0, 0),
            ScorchKind::Scorch2 => (1, 1),
            ScorchKind::Scorch3 => (2, 2),
            ScorchKind::Scorch4 => (3, 3),
            ScorchKind::Shadow => (4, 4),
            ScorchKind::Random => (0, 3),
        };
        Some(ListScorch {
            radius: nugget.radius,
            first,
            last,
        })
    }

    /// The tracer of the list `list` that `nugget` makes (02-engine-core.md, A tracer is a streak
    /// toward the target): its color's channels as shares of 255, its chance at most 1, its speed
    /// its own, or that of the first of `speeds`, the speeds of the weapons that fire the list,
    /// counted where they differ; none, counted, for one that never shows, of no chance, no
    /// width, no decay, or a length or a speed below 0, or one of no speed of a list no weapon
    /// fires; or of a number not finite.
    fn tracer(
        list: &str,
        nugget: TracerNugget,
        speeds: &[f32],
        losses: &mut LossLog,
    ) -> Option<ListTracer> {
        let numbers = [
            nugget.length,
            nugget.width,
            nugget.speed,
            nugget.decay,
            nugget.probability,
        ];
        if !numbers.iter().all(|number| number.is_finite()) {
            losses.drop(Dropped::of(list, EffectDropCause::Number));
            return None;
        }
        let shows = nugget.probability > 0.0
            && nugget.width > 0.0
            && nugget.decay > 0.0
            && nugget.length >= 0.0
            && nugget.speed >= 0.0;
        if !shows {
            losses.drop(Dropped::of(list, EffectDropCause::Tracer));
            return None;
        }
        let speed = if nugget.speed > 0.0 {
            nugget.speed
        } else {
            let Some(&first) = speeds.first() else {
                losses.drop(Dropped::of(list, EffectDropCause::TracerSpeed));
                return None;
            };
            if speeds.iter().any(|&speed| speed != first) {
                losses.drop(Dropped::of(list, EffectDropCause::TracerSpeed));
            }
            first
        };
        Some(ListTracer {
            length: nugget.length,
            width: nugget.width,
            color: nugget.color.map(|channel| f32::from(channel) / 255.0),
            speed,
            decay: nugget.decay,
            chance: nugget.probability.min(1.0),
        })
    }

    /// The scorches' marks, of the texture `texture`: a cell of each kind a scorch names, its
    /// texture's `v` running down as the game's `y` runs up, so up as the engine's `z` does not.
    fn scorch_marks(texture: PackagePath) -> ScorchMarks {
        let cells = (0..=4)
            .map(|kind: u8| {
                let corner = Vec2::new(
                    f32::from(kind % Self::SCORCHES_A_ROW),
                    f32::from(kind / Self::SCORCHES_A_ROW),
                ) * (Self::SCORCH_PITCH * Self::SCORCH_SIDE);
                ScorchCell {
                    low: [corner.x, corner.y + Self::SCORCH_SIDE],
                    high: [corner.x + Self::SCORCH_SIDE, corner.y],
                }
            })
            .collect();
        ScorchMarks {
            texture,
            cells,
            most: Self::MOST_SCORCHES,
            vertices: Self::SCORCH_VERTICES,
            lift: Self::SCORCH_LIFT,
        }
    }

    /// The entry of a list that `nugget` makes, of a system `names` gives; none for a count
    /// below 1, which starts nothing.
    fn entry(
        nugget: &ParticleNugget,
        names: &BTreeMap<&str, DeclaredName>,
    ) -> Option<ListedSystem> {
        let count = u32::try_from(nugget.count)
            .ok()
            .filter(|&count| count > 0)?;
        // The game's rotations, about its x, its y and its z in turn, each of a local frame, as
        // one rotation on the engine's axes: its y the engine's −z, its z the engine's y.
        let [x, y, z] = nugget.rotate;
        let rotation = Quaternion::about_x(x) * Quaternion::about_z(-y) * Quaternion::about_y(z);
        let steps = |spread: Spread| Spread {
            low: spread.low * game_frames::PER_MS,
            high: spread.high * game_frames::PER_MS,
        };
        Some(ListedSystem {
            system: names[nugget.name.as_str()].clone(),
            count,
            offset: Vec3::from_array(axes::y_up(nugget.offset)),
            radius: nugget.radius,
            height: nugget.height,
            delay: (nugget.delay.high >= 0.0).then(|| steps(nugget.delay)),
            rotation: Quat::from_array(rotation.to_array()),
            orient_to_object: nugget.orient_to_object,
            attach_to_object: nugget.attach_to_object,
            at_ground: nugget.at_ground,
            callers_radius: nugget.callers_radius,
            ricochet: nugget.ricochet,
        })
    }

    /// The wind `system`, of `name`, moves its particles on, none for one it does not use; a
    /// wind to and fro whose start may pass its end goes, as `updateWindMotion` asserts it never
    /// does.
    fn wind(system: &IniParticleSystem, name: &str, losses: &mut LossLog) -> Option<ParticleWind> {
        let turn = match system.wind {
            WindMotion::Unused => return None,
            WindMotion::None => WindTurn::Still,
            WindMotion::PingPong if system.wind_start.high >= system.wind_end.low => {
                losses.drop(Dropped::of(name, EffectDropCause::Wind));
                return None;
            }
            WindMotion::PingPong => WindTurn::PingPong {
                change: Self::WIND_CHANGE,
                changes: system.wind_change,
                least: Self::WIND_LEAST,
            },
            WindMotion::Circular => WindTurn::Circular {
                change: Self::WIND_CHANGE,
            },
        };
        Some(ParticleWind {
            turn,
            start: system.wind_start,
            end: system.wind_end,
            push: Self::WIND_PUSH,
            full: Self::WIND_FULL,
            reach: Self::WIND_REACH,
        })
    }

    /// The engine's system of `system`, drawn as `draw` says, its slave's particles
    /// `slave_offset` off its own, each system it names by its name `named` gives, none for one
    /// it drops.
    fn system(
        system: &IniParticleSystem,
        draw: ParticleDraw,
        slave_offset: [f32; 3],
        mut named: impl FnMut(&str) -> Option<DeclaredName>,
    ) -> ParticleSystem {
        let vector = |vector: [f32; 3]| Vec3::from_array(axes::y_up(vector));
        // A box's half sizes are lengths, which the turn of the axes keeps of their sign.
        let [x, y, z] = system.box_half;
        let volume = match system.volume {
            VolumeKind::None | VolumeKind::Point => EmissionVolume::Point,
            VolumeKind::Line => EmissionVolume::Line {
                start: vector(system.line_start),
                end: vector(system.line_end),
            },
            VolumeKind::Box => EmissionVolume::Box {
                half: Vec3::new(x, z, y),
            },
            VolumeKind::Sphere => EmissionVolume::Sphere {
                radius: system.sphere_radius,
            },
            VolumeKind::Cylinder => EmissionVolume::Cylinder {
                radius: system.cylinder_radius,
                length: system.cylinder_length,
            },
        };
        let [ortho_x, ortho_y, ortho_z] = system.ortho;
        let velocity = match system.velocity {
            VelocityKind::None => EmissionVelocity::Still,
            VelocityKind::Ortho => EmissionVelocity::Ortho {
                x: ortho_x,
                y: ortho_z,
                z: Spread {
                    low: -ortho_y.high,
                    high: -ortho_y.low,
                },
            },
            VelocityKind::Spherical => EmissionVelocity::Spherical {
                speed: system.spherical,
            },
            VelocityKind::Hemispherical => EmissionVelocity::Hemispherical {
                speed: system.hemispherical,
            },
            VelocityKind::Cylindrical => EmissionVelocity::Cylindrical {
                radial: system.cylindrical_radial,
                normal: system.cylindrical_normal,
            },
            VelocityKind::Outward => EmissionVelocity::Outward {
                speed: system.outward,
                other: system.outward_other,
            },
        };
        let slave = named(&system.slave).map(|slave| SlaveSystem {
            system: slave,
            offset: vector(slave_offset),
        });
        ParticleSystem {
            rank: Self::rank(system.priority),
            draw,
            up_towards_emitter: system.up_towards_emitter,
            above_ground_only: system.above_ground_only,
            angle: system.angle_z,
            angular_rate: system.angular_rate_z,
            angular_damping: system.angular_damping,
            velocity_damping: system.velocity_damping,
            gravity: system.gravity,
            drift: vector(system.drift),
            lifetime: system.lifetime,
            system_lifetime: system.system_lifetime,
            size: system.size,
            start_size_rate: system.start_size_rate,
            size_rate: system.size_rate,
            size_rate_damping: system.size_rate_damping,
            alpha: Self::keys(&system.alpha)
                .map(|key| AlphaKey {
                    alpha: key.value,
                    at: key.frame,
                })
                .collect(),
            color: Self::keys(&system.color)
                .map(|key| ColorKey {
                    color: key.value,
                    at: key.frame,
                })
                .collect(),
            color_scale: system.color_scale,
            burst_delay: system.burst_delay,
            burst_count: system.burst_count,
            initial_delay: system.initial_delay,
            velocity,
            volume,
            hollow: system.hollow,
            wind: None,
            slave,
            attached: named(&system.attached),
        }
    }

    /// What `system` draws of its texture at `texture`: in its shader's blend, as squares of its
    /// facing, of its volume's layers, or as a streak.
    fn painted(system: &IniParticleSystem, texture: PackagePath) -> ParticleDraw {
        let facing = if system.ground_aligned {
            ParticleFacing::Ground
        } else {
            ParticleFacing::Camera
        };
        let shape = match system.kind {
            ParticleKind::Particle => ParticleShape::Square {
                facing,
                layers: NonZeroU8::MIN,
            },
            ParticleKind::VolumeParticle => ParticleShape::Square {
                facing,
                layers: Self::VOLUME_LAYERS,
            },
            ParticleKind::Streak => ParticleShape::Streak { facing },
            ParticleKind::None | ParticleKind::Drawable | ParticleKind::Smudge => {
                unreachable!("a system of no drawn kind is dropped")
            }
        };
        let blend = match system.shader {
            ParticleShader::Additive => Blend::Add,
            ParticleShader::Alpha => Blend::Alpha,
            ParticleShader::AlphaTest => Blend::Mask { cutoff: CUTOFF },
            ParticleShader::Multiply => Blend::Multiply,
            ParticleShader::None => unreachable!("a system of no shader is dropped"),
        };
        ParticleDraw::Painted {
            texture,
            blend,
            shape,
        }
    }

    /// `converted`, the engine's system of the smudge `system`, as the game draws its smudges
    /// (`W3DSmudgeManager::render`): tinted by `SMUDGE_TINT` alone, whatever its colors, and
    /// square to the view, whatever its angles; of its first alpha alone when it adds, as
    /// `Particle::update` moves no alpha of an additive system.
    fn smudge(system: &IniParticleSystem, converted: ParticleSystem) -> ParticleSystem {
        let still = Spread {
            low: 0.0,
            high: 0.0,
        };
        let mut alpha = converted.alpha;
        if system.shader == ParticleShader::Additive {
            alpha.truncate(1);
        }
        ParticleSystem {
            alpha,
            color: vec![ColorKey {
                color: Self::SMUDGE_TINT,
                at: 0,
            }],
            color_scale: still,
            angle: still,
            angular_rate: still,
            up_towards_emitter: false,
            ..converted
        }
    }

    /// The rank of `priority` under the cap, the game's order from its lowest; none for
    /// `ALWAYS_RENDER`, which passes the cap.
    fn rank(priority: ParticlePriority) -> Option<u8> {
        (priority != ParticlePriority::AlwaysRender).then_some(priority as u8)
    }

    /// The keys the game runs of `keys`: the first, then each up to the first of frame 0 after
    /// it, which ends them (`Particle::update`); in the order of their frames, the last of each
    /// frame kept, so each runs to a later one.
    fn keys<T: Copy>(keys: &[IniKey<T>; KEYS]) -> impl Iterator<Item = IniKey<T>> {
        let ended = keys[1..].iter().position(|key| key.frame == 0);
        let mut run = keys[..ended.map_or(KEYS, |at| at + 1)].to_vec();
        run.sort_by_key(|key| key.frame);
        let mut kept: Vec<IniKey<T>> = Vec::with_capacity(run.len());
        for key in run {
            match kept.last_mut() {
                Some(last) if last.frame == key.frame => *last = key,
                _ => kept.push(key),
            }
        }
        kept.into_iter()
    }
}

#[cfg(test)]
mod tests;
