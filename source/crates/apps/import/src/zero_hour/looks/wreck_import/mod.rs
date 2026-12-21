use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, PI};
use std::fmt::{self, Debug, Formatter};

use campfire_client_files::{
    ClientUnit, Collapse, DeathFall, DeathLook, DeathMotion, DeathWrecks, DieLook, FallStage,
    GroundDeath, ModelSink, SelfSpin, Shudder, SpanS, SpinChange, Spiral, ToppleLook, WayLook,
    Wreck, WreckLaunch, WreckList, WreckSink,
};
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::{PackagePath, Share, Speed};

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::game_frames;
use crate::zero_hour::format::ini::creation_list_ini::{Creation, CreationListIni, CreationNugget};
use crate::zero_hour::format::ini::locomotor_ini::LocomotorIni;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::format::ini::object_ini::ini_death::IniDeath;
use crate::zero_hour::format::ini::object_ini::ini_die::{DieLeft, IniDie};
use crate::zero_hour::format::ini::object_ini::ini_fall::{FallKind, IniFall};
use crate::zero_hour::format::ini::object_ini::ini_object::{IniFelled, IniObject};
use crate::zero_hour::format::ini::object_ini::ini_way::IniWay;
use crate::zero_hour::install::game_path;
use crate::zero_hour::looks::axes;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::effect_drop_cause::EffectDropCause;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::loss::part_error::PartError;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::type_name::TypeName;

/// The wrecks of the install's deaths, as each look names them (12-client.md, A death names
/// its wrecks by phase; 12-client.md, An aircraft's death falls as a wreck): the hulks and the
/// debris of the creation lists each phase of a slow death names, and an aircraft's fall with its
/// own; each model a wreck draws converted as a look's; and what it leaves, written to the losses.
pub(crate) struct WreckImport<'a> {
    objects: &'a ObjectIni,
    names: &'a RulesNames,
    lists: &'a CreationListIni,
    locomotors: &'a LocomotorIni,
    /// How a piece of debris sinks once it rests, as the game's `GenericDebris` does.
    debris: WreckSink,
    /// How high above the ground a jet dies on it, as `Thing::isSignificantlyAboveTerrain`
    /// tells: 9 frames squared of the game's gravity.
    ground_height: Num,
    /// The game's gravity, in metres a second squared, below 0.
    gravity: f32,
    /// Writes a model as a look's, a model the package lacks to the losses, and gives whether it
    /// draws.
    written: &'a mut dyn FnMut(&str, &mut LossLog) -> Result<bool, ZeroHourError>,
    /// Each creation list converted, by its name.
    converted: BTreeMap<String, WreckList>,
    losses: &'a mut LossLog,
}

/// What a wreck import reads of an install: its objects, the tags its dies' tests name, its
/// creation lists, the locomotors its aircraft fly by, and the game's gravity in world units a
/// second squared.
#[derive(Debug, Clone, Copy)]
pub(crate) struct WreckSources<'a> {
    pub(crate) objects: &'a ObjectIni,
    pub(crate) names: &'a RulesNames,
    pub(crate) lists: &'a CreationListIni,
    pub(crate) locomotors: &'a LocomotorIni,
    pub(crate) gravity: f32,
}

/// What an object's death throws: each way's wrecks, fall and motion, and each die's wrecks; and
/// how its drawing moves as it is felled.
#[derive(Debug)]
struct Thrown {
    death: DeathLook,
    topple: Option<ToppleLook>,
}

/// The game's object a `CreateDebris` makes, whose slow death a resting piece takes.
const DEBRIS: &str = "GenericDebris";

impl Debug for WreckImport<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("WreckImport")
            .field("debris", &self.debris)
            .field("ground_height", &self.ground_height)
            .field("converted", &self.converted)
            .finish_non_exhaustive()
    }
}

impl<'a> WreckImport<'a> {
    /// The import of the deaths of `sources`, each model of a wreck as `written` writes it as a
    /// look's, which gives whether it draws, what it leaves written to `losses`. A number of the
    /// generic debris the engine does not hold drops its sink, so a piece of debris rests where
    /// it lands; an error for a gravity the engine does not hold, the mode's own
    /// (09-zero-hour.md, A fault of one object drops its part).
    pub(crate) fn new(
        sources: WreckSources<'a>,
        written: &'a mut dyn FnMut(&str, &mut LossLog) -> Result<bool, ZeroHourError>,
        losses: &'a mut LossLog,
    ) -> Result<Self, ZeroHourError> {
        let WreckSources {
            objects,
            names,
            lists,
            locomotors,
            gravity,
        } = sources;
        let generic = objects.named(DEBRIS).and_then(IniObject::slow_death);
        let debris = Self::sink(None, generic).unwrap_or_else(|cause| {
            losses.drop(Dropped::of(DEBRIS, cause));
            WreckSink {
                life: None,
                delay: Num::ZERO,
                rate: Num::ZERO,
                gone: Num::ZERO,
            }
        });
        let frame = gravity / (game_frames::PER_SECOND * game_frames::PER_SECOND);
        Ok(Self {
            objects,
            names,
            lists,
            locomotors,
            debris,
            ground_height: Self::num(-9.0 * frame).map_err(|_| ZeroHourError::Gravity)?,
            gravity,
            written,
            converted: BTreeMap::new(),
            losses,
        })
    }

    /// Names in `looks` each way of each object's death, its wrecks, its fall and its motion, and
    /// each die that plays as its death starts, its test and its wrecks; a look of a way or a die
    /// whose part the engine cannot hold keeps its ways and its dies, of no wrecks
    /// (04-capabilities/combat.md, A death takes a way of its type; 12-client.md, A death
    /// plays by its kind). It counts each slow death and each die it leaves, each exempt status
    /// no tag says, and each weapon of an instant death.
    pub(crate) fn name(
        mut self,
        looks: &mut BTreeMap<DeclaredName, ClientUnit>,
    ) -> Result<(), ZeroHourError> {
        for object in self.objects.objects() {
            let Some(look) = looks.get_mut(TypeName::of(object)?.declared()) else {
                continue;
            };
            self.count_left(object);
            match self.throw(object) {
                Ok(Thrown { death, topple }) => {
                    look.death = death;
                    look.topple = topple;
                }
                // A number of one object's wrecks the engine cannot hold drops its wrecks and its
                // fall alone (09-zero-hour.md, A fault of one object drops its part).
                Err(PartError::Dropped(cause)) => {
                    self.losses.drop(Dropped::of(&object.name, cause));
                    look.death = DeathLook {
                        ways: object.death_ways().map(|_| WayLook::NONE).collect(),
                        dies: (object.dies().flatten())
                            .map(|die| self.die_look(object, die))
                            .collect(),
                    };
                }
                Err(PartError::Stopped(error)) => return Err(error),
            }
        }
        Ok(())
    }

    /// Counts what `object`'s death leaves: each slow death no way takes, each die its look
    /// leaves, each exempt status no tag says of a way or a die, and each instant death's weapons.
    fn count_left(&mut self, object: &IniObject) {
        let name = object.name.as_str();
        let left = |left: DieLeft| match left {
            DieLeft::Level => EffectDropCause::DieLevel,
            DieLeft::Status => EffectDropCause::DieStatus,
            DieLeft::Overlap => EffectDropCause::DieOverlap,
        };
        let mut muxes = Vec::new();
        for death in object.slow_deaths() {
            match object.takes_way(death) {
                Ok(()) => muxes.push(&death.mux),
                Err(cause) => self.losses.drop(Dropped::of(name, left(cause))),
            }
        }
        for die in object.dies() {
            match die {
                Ok(die) => {
                    if let IniDie::Instant(death) = die
                        && !death.weapons.is_empty()
                    {
                        self.losses
                            .drop(Dropped::of(name, EffectDropCause::DieWeapon));
                    }
                    muxes.push(die.mux());
                }
                Err(cause) => self.losses.drop(Dropped::of(name, left(cause))),
            }
        }
        let exempt = muxes.iter().flat_map(|mux| &mux.status.exempt);
        for _ in exempt.filter(|&&status| !object.says(status)) {
            self.losses
                .drop(Dropped::of(name, EffectDropCause::ExemptStatus));
        }
    }

    /// What `object`'s death throws: each way's wrecks by phase, but a fall's, whose phases its
    /// fall leaves, its fall and its motion; each die's test and its wrecks; and how its drawing
    /// is felled.
    fn throw(&mut self, object: &IniObject) -> Result<Thrown, PartError<EffectDropCause>> {
        let name = object.name.as_str();
        let mut ways = Vec::new();
        for way in object.death_ways() {
            let mut look = WayLook::NONE;
            if let IniWay::Slow(death) = way {
                if death.fall.is_none() {
                    let [start, middle, end] = death.phases.each_ref().map(|phase| &phase.objects);
                    look.wrecks = DeathWrecks {
                        start: self.lists(name, start)?,
                        middle: self.lists(name, middle)?,
                        end: self.lists(name, end)?,
                    };
                }
                let fall = death.fall.as_ref().map(|fall| self.fall(object, fall));
                look.fall = fall.transpose()?;
            }
            look.motion = self.motion(object, way)?;
            ways.push(look);
        }
        let mut dies = Vec::new();
        for die in object.dies().flatten() {
            let mut look = self.die_look(object, die);
            look.wrecks = match die {
                IniDie::Effect(_) => Vec::new(),
                IniDie::Instant(death) => self.lists(name, &death.objects)?,
                IniDie::Create(die) => self.lists(name, die.list.as_slice())?,
            };
            dies.push(look);
        }
        Ok(Thrown {
            death: DeathLook { ways, dies },
            topple: Self::topple(object)?,
        })
    }

    /// The look of `object`'s die `die` of no effect and no wreck: the deaths it takes, every
    /// one when it takes each, and its test of its unit's tags.
    fn die_look(&self, object: &IniObject, die: IniDie<'_>) -> DieLook {
        let mux = die.mux();
        let deaths = mux.deaths.kinds();
        DieLook {
            deaths,
            when: self.names.die_when(mux, object),
            effects: Vec::new(),
            wrecks: Vec::new(),
        }
    }

    /// The fall of `fall`, of `object`, its stages' wrecks alone, their effects named after; a
    /// helicopter's spiral of its first normal locomotor that hovers, which brakes it as it falls.
    fn fall(
        &mut self,
        object: &IniObject,
        fall: &IniFall,
    ) -> Result<DeathFall, PartError<EffectDropCause>> {
        let name = object.name.as_str();
        if fall.left.effect.is_some() || fall.left.objects.is_some() {
            self.losses
                .drop(Dropped::of(name, EffectDropCause::FallMoment));
        }
        let height = self.ground_height;
        let mut stage = |objects: &Option<String>| {
            let objects: Vec<String> = objects.iter().cloned().collect();
            let wrecks = self.lists(name, &objects)?;
            Ok::<_, PartError<EffectDropCause>>(FallStage {
                effects: Vec::new(),
                wrecks,
            })
        };
        let start = stage(&fall.start.objects)?;
        let hit = stage(&fall.hit.objects)?;
        let blow_up = stage(&fall.blow_up.objects)?;
        let ground = match fall.kind {
            FallKind::Jet => Some(GroundDeath {
                height,
                stage: stage(&fall.ground.objects)?,
            }),
            FallKind::Helicopter => None,
        };
        let spiral = match fall.kind {
            FallKind::Jet => None,
            FallKind::Helicopter => Some(self.spiral(object, fall)?),
        };
        Ok(DeathFall {
            gravity: Self::num(fall.gravity)?,
            roll: Self::num(fall.roll * game_frames::PER_SECOND)?,
            spiral,
            start,
            hit,
            blow_up_after: Self::num(fall.blow_up_ms / 1000.0)?,
            blow_up,
            ground,
        })
    }

    /// The spiral of the helicopter `object`'s `fall`, as `HelicopterSlowDeathBehavior` pushes it
    /// (12-client.md, An aircraft's death falls as a wreck): its push, a velocity a frame
    /// over its `Mass` each frame, as `PhysicsBehavior::applyForce` takes a force, in metres a
    /// second squared; its turn and its spin's rates in radians a second, its spin's change in
    /// radians a second, as each change adds its amount over the frames of a second, and its delay
    /// in seconds; its fade a frame, the effects' step; and its hover's brake, the least of the
    /// locomotor's `Braking` and the death's `MaxBraking`, and its `AccelerationDamaged`, as a
    /// dead unit's body is past every damage state, none of no locomotor that hovers.
    fn spiral(&self, object: &IniObject, fall: &IniFall) -> Result<Spiral, EffectDropCause> {
        let hover = object
            .locomotors()
            .iter()
            .filter_map(|locomotor| self.locomotors.get(locomotor))
            .find(|locomotor| locomotor.hovers());
        let (braking, acceleration) = hover.map_or((0.0, 0.0), |hover| {
            (
                hover.braking().min(fall.braking),
                hover.acceleration_damaged(),
            )
        });
        let radians = |degrees: f32| Self::num(degrees.to_radians());
        Ok(Spiral {
            push: Self::num(fall.speed * game_frames::PER_SECOND / object.mass())?,
            turn: radians(fall.turn)?,
            fade: Self::num(fall.damping)?,
            braking: Self::num(braking)?,
            acceleration: Self::num(acceleration)?,
            spin: SelfSpin {
                least: radians(fall.spin[0])?,
                most: radians(fall.spin[1])?,
                change: Self::spin_change(fall)?,
            },
        })
    }

    /// The wreck lists of the creation lists `names`, the object `name`'s; each list of no wreck
    /// left out, and each name of no list counted.
    fn lists(
        &mut self,
        name: &str,
        names: &[String],
    ) -> Result<Vec<WreckList>, PartError<EffectDropCause>> {
        let mut lists = Vec::new();
        for list in names {
            if list.eq_ignore_ascii_case("none") {
                continue;
            }
            if !self.converted.contains_key(list) {
                let Some(nuggets) = self.lists.lists().get(list) else {
                    self.losses
                        .drop(Dropped::of(name, EffectDropCause::NoCreationList));
                    continue;
                };
                let wrecks = self.list(list, nuggets)?;
                self.converted.insert(list.clone(), wrecks);
            }
            let wrecks = &self.converted[list];
            if !wrecks.is_empty() {
                lists.push(wrecks.clone());
            }
        }
        Ok(lists)
    }

    /// The wrecks of the creation list `name` of `nuggets`: each hulk an object of it makes, and
    /// each debris; what else it makes counted.
    fn list(
        &mut self,
        name: &str,
        nuggets: &[CreationNugget],
    ) -> Result<WreckList, PartError<EffectDropCause>> {
        let mut wrecks = Vec::new();
        for nugget in nuggets {
            match nugget {
                CreationNugget::Debris(creation) => {
                    let names = creation
                        .names
                        .iter()
                        .map(|model| model.to_ascii_lowercase());
                    let drawn = self.models(name, names)?;
                    let sink = self.debris;
                    if let Some(wreck) = self.wreck(name, creation, drawn, creation.mass, sink)? {
                        wrecks.push(wreck);
                    }
                }
                CreationNugget::Objects(creation) => {
                    for object in &creation.names {
                        let hulk = self.objects.named(object).filter(|object| object.is_hulk());
                        let Some(hulk) = hulk else {
                            self.losses
                                .drop(Dropped::of(name, EffectDropCause::CreationObject));
                            continue;
                        };
                        let model = hulk.draws().iter().find_map(|draw| draw.model.clone());
                        let drawn = self.models(name, model.into_iter())?;
                        let [least, most] = hulk.lifetime_ms().unwrap_or_default();
                        let life = Self::seconds(f32::midpoint(least, most))?;
                        let sink = Self::sink(Some(life), hulk.slow_death())?;
                        if let Some(wreck) = self.wreck(name, creation, drawn, hulk.mass(), sink)? {
                            wrecks.push(wreck);
                        }
                    }
                }
                CreationNugget::Deliver(_)
                | CreationNugget::Attack(_)
                | CreationNugget::FireWeapon(_)
                | CreationNugget::Other(_) => self
                    .losses
                    .drop(Dropped::of(name, EffectDropCause::CreationNugget)),
            }
        }
        Ok(WreckList(wrecks))
    }

    /// How a wreck that lives `life` ends by the slow death `death`, a hulk's own or the generic
    /// debris's: its sink's delay, its rate, and when it is gone, each 0 of no slow death.
    fn sink(life: Option<Num>, death: Option<&IniDeath>) -> Result<WreckSink, EffectDropCause> {
        Ok(WreckSink {
            life,
            delay: Self::seconds(death.map_or(0.0, |death| death.sink_delay_ms))?,
            rate: Self::num(death.map_or(0.0, |death| death.sink_rate))?,
            gone: Self::seconds(death.map_or(0.0, |death| death.delay_ms))?,
        })
    }

    /// The package paths of the models `names`, each as `written` writes it as a look's, which
    /// gives whether it draws; one that draws nothing counted.
    fn models(
        &mut self,
        name: &str,
        names: impl Iterator<Item = String>,
    ) -> Result<Vec<PackagePath>, ZeroHourError> {
        let mut drawn = Vec::new();
        for model in names {
            if (self.written)(&model, self.losses)? {
                drawn.push(game_path::model(&model)?);
            } else {
                self.losses
                    .drop(Dropped::of(name, EffectDropCause::WreckModel));
            }
        }
        Ok(drawn)
    }

    /// The wreck of `creation` of the models `models`, of `mass`, ending by `sink`; none of no
    /// model. A launch the import leaves is counted, and the rest of the creation kept.
    fn wreck(
        &mut self,
        name: &str,
        creation: &Creation,
        models: Vec<PackagePath>,
        mass: f32,
        sink: WreckSink,
    ) -> Result<Option<Wreck>, EffectDropCause> {
        if models.is_empty() {
            return Ok(None);
        }
        let disposition = creation.disposition;
        if disposition.floating || disposition.whirling || disposition.inherit_velocity {
            self.losses
                .drop(Dropped::of(name, EffectDropCause::WreckLaunch));
        }
        let intensity = creation.intensity;
        // A force over the mass is one logic frame's change of velocity
        // (`PhysicsBehavior::applyForce`), in world units a frame.
        let speed =
            |force: f32| Self::num(force / mass.max(f32::MIN_POSITIVE) * game_frames::PER_SECOND);
        let launch = if disposition.send_it_flying {
            WreckLaunch::Fling {
                across: speed(4.0 * intensity)?,
                up: [speed(3.0 * intensity * 0.33)?, speed(3.0 * intensity)?],
            }
        } else if disposition.send_it_up {
            WreckLaunch::Fling {
                across: speed(2.0 * intensity)?,
                up: [speed(4.0 * intensity * 0.75)?, speed(4.0 * intensity)?],
            }
        } else if disposition.random_force {
            WreckLaunch::Force {
                speed: [speed(creation.force[0])?, speed(creation.force[1])?],
                pitch: [
                    Self::num(creation.pitch[0].to_radians())?,
                    Self::num(creation.pitch[1].to_radians())?,
                ],
            }
        } else if disposition.send_it_out {
            WreckLaunch::Out {
                across: speed(4.0 * intensity)?,
            }
        } else if disposition.like_existing {
            WreckLaunch::Still
        } else {
            WreckLaunch::Grounded
        };
        // A spin rate of none is π/32 a frame times the intensity.
        let spin = creation.spin.map_or(
            PI / 32.0 * intensity * game_frames::PER_SECOND,
            f32::to_radians,
        );
        let offset = axes::y_up(creation.offset);
        Ok(Some(Wreck {
            models,
            count: u8::try_from(creation.count.clamp(0, i32::from(u8::MAX)))
                .expect("a count clamped"),
            offset: [
                Self::num(offset[0])?,
                Self::num(offset[1])?,
                Self::num(offset[2])?,
            ],
            launch,
            spin: Self::num(spin)?,
            sink,
        }))
    }

    /// The seconds of the game's frames that `ms` of a wreck take, as the sim's death delay of the
    /// same time counts them (09-zero-hour.md, Thirty frames a second, the original's times), so a
    /// wreck sinks and its unit goes on one frame; dropped for a time the game takes no frames of.
    fn seconds(ms: f32) -> Result<Num, EffectDropCause> {
        let frames = game_time::of_duration(ms).map_err(|_| EffectDropCause::Number)?;
        Self::num(frames as f32 / 1000.0)
    }

    /// How `object`'s drawing moves while its death's way `way` keeps it: it collapses by its
    /// `StructureCollapseUpdate`, its drop's speed growing by the game's gravity less its damping
    /// and its shudder drawn each frame, as `StructureCollapseUpdate::update` steps it; or it
    /// sinks by its way's slow death, of one that sinks; none else (09-zero-hour.md, A slow death
    /// sinks).
    fn motion(
        &self,
        object: &IniObject,
        way: IniWay<'_>,
    ) -> Result<Option<DeathMotion>, EffectDropCause> {
        if let Some(collapse) = object.collapse() {
            let [least, most] = collapse.delay_ms;
            let shudder = Self::num(collapse.shudder)?;
            let every = Self::num(game_frames::SECONDS)?;
            let shudder = (shudder != Num::ZERO).then(|| Shudder::new(every, shudder));
            return Ok(Some(DeathMotion::Collapse(Collapse {
                delay: Self::span(least, most)?,
                gravity: Self::num(-self.gravity * (1.0 - collapse.damping))?,
                shudder: shudder.transpose().map_err(|_| EffectDropCause::Number)?,
            })));
        }
        let IniWay::Slow(death) = way else {
            return Ok(None);
        };
        let sinks = Some(death).filter(|death| death.sink_rate > 0.0);
        sinks
            .map(|death| Self::model_sink(death).map(DeathMotion::Sink))
            .transpose()
    }

    /// How `object`'s drawing falls once felled, as `ToppleUpdate` steps it: its speed and its
    /// acceleration, of each metre a second of its feller's speed, its percents of a frame's speed
    /// made a second's; it lies at π/2 − π/64 and stills once it bounces at under 0.01 radians a
    /// frame (`ANGULAR_LIMIT`, `VELOCITY_BOUNCE_LIMIT`); then it sinks as its slow death of
    /// `TOPPLED`, if that sinks (09-zero-hour.md, `ToppleUpdate` fells for a crusher above 1).
    fn topple(object: &IniObject) -> Result<Option<ToppleLook>, EffectDropCause> {
        let Some(IniFelled { topple, death }) = object.felled() else {
            return Ok(None);
        };
        let bounce = Self::share(topple.bounce)?;
        let sinks = death.sink_rate > 0.0;
        Ok(Some(ToppleLook {
            velocity: Self::num(topple.velocity / 100.0)?,
            acceleration: Self::num(topple.acceleration / 100.0 * game_frames::PER_SECOND)?,
            bounce,
            rest: Self::num(0.01 * game_frames::PER_SECOND)?,
            angle: Self::num(FRAC_PI_2 - PI / 64.0)?,
            sink: sinks.then(|| Self::model_sink(death)).transpose()?,
        }))
    }

    /// The share `percent` of 100 writes, in billionths, 10⁷ a percent, to the nearest; dropped
    /// past 0 to 100.
    fn share(percent: f32) -> Result<Share, EffectDropCause> {
        if !(0.0..=100.0).contains(&percent) {
            return Err(EffectDropCause::Number);
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a percent of 0 to 100 is 0 to 10⁹ billionths, which a u32 holds"
        )]
        let parts = (f64::from(percent) * 1e7).round() as u32;
        Share::billionths(parts).ok_or(EffectDropCause::Number)
    }

    /// How a slow death's drawing sinks: from its `SinkDelay`, up to its `SinkDelayVariance`
    /// later, at its `SinkRate`.
    fn model_sink(death: &IniDeath) -> Result<ModelSink, EffectDropCause> {
        let most_ms = death.sink_delay_ms + death.sink_variance_ms;
        Ok(ModelSink {
            delay: Self::span(death.sink_delay_ms, most_ms)?,
            rate: Speed::new(Self::num(death.sink_rate)?).ok_or(EffectDropCause::Number)?,
        })
    }

    /// The span of seconds from `least_ms` to `most_ms` milliseconds; dropped for a least below 0
    /// or past the most.
    fn span(least_ms: f32, most_ms: f32) -> Result<SpanS, EffectDropCause> {
        let span = SpanS::new(Self::seconds(least_ms)?, Self::seconds(most_ms)?);
        span.map_err(|_| EffectDropCause::Number)
    }

    /// How `fall`'s spin changes: by its `SelfSpinUpdateAmount` each `SelfSpinUpdateDelay`;
    /// never, of a delay of no frame, as the game's delay of 0 turns its changes off.
    fn spin_change(fall: &IniFall) -> Result<Option<SpinChange>, EffectDropCause> {
        let every = Self::seconds(fall.spin_delay_ms)?;
        if every == Num::ZERO {
            return Ok(None);
        }
        let by = Self::num(fall.spin_change.to_radians())?;
        let change = SpinChange::new(by, every).map_err(|_| EffectDropCause::Number)?;
        Ok(Some(change))
    }

    /// `value` of a wreck as a number; dropped for one not finite or past a number.
    fn num(value: f32) -> Result<Num, EffectDropCause> {
        game_float::to_num(value).map_err(|_| EffectDropCause::Number)
    }
}

#[cfg(test)]
mod tests;
