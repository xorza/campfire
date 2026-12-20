use std::num::NonZeroU32;

use campfire_airfields::{AimOffsetData, SortieData, StrandedData};
use campfire_combat::{
    CombatData, CombatPatch, DeathWayData, DeployData, OnDeathData, TaggedArmorData, TurretData,
    TurretPatch, TurretPitchData, TurretSweepData, UndyingData,
};
use campfire_common::DeclaredName;
use campfire_declarations::SectionWriter;
use campfire_geometry::BodyBox;
use campfire_math::{Distance, Num, Vec3};
use campfire_mode::{BountyData, IncomeData, IncomePays, Pays};
use campfire_navigation::{
    CrushData, DeckUnitData, FlightData, FlightLift, FlightRise, Gait, RailEngineData, RailcarData,
    RemainsData, ToppleData, TrampledUnitData, UnitNavigationData, WingsData,
};
use campfire_orders::{AcquirePatch, RetaliatePatch, WanderData, WanderRange};
use campfire_production::FlattensData;
use campfire_projectiles::ProjectileData;
use campfire_stats::{StatValue, StatsData, TypePoolsData};
use campfire_units::{
    BodyShape, CollisionData, LifespanData, TypeTagsData, VariationData, VariationsData,
};
use campfire_values::{EngineStat, FilterTag, Stat, TagFilterData};
use campfire_vision::{ShownRangeData, Sight, VisionData, Watch};

use crate::zero_hour::error::TypeError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::game_frames;
use crate::zero_hour::format::ini::ai_data_ini::HumanAi;
use crate::zero_hour::format::ini::damage_type::DamageType;
use crate::zero_hour::format::ini::locomotor_ini::Locomotor;
use crate::zero_hour::format::ini::object_ini::die_end::DieEnd;
use crate::zero_hour::format::ini::object_ini::fight_data::{
    BodyKind, IniBody, IniTurretPitch, IniTurretSweep,
};
use crate::zero_hour::format::ini::object_ini::geometry::GeometryShape;
use crate::zero_hour::format::ini::object_ini::ini_locomotor_set::IniLocomotorSet;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::ini_railroad::IniRailroad;
use crate::zero_hour::format::ini::object_ini::ini_supply::IniSpawn;
use crate::zero_hour::format::ini::object_ini::ini_way::IniWay;
use crate::zero_hour::format::ini::object_ini::object_kinds::ObjectKind;
use crate::zero_hour::format::ini::object_ini::set_condition::{SetCondition, SetKind};
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::additions::TypeAdditions;
use crate::zero_hour::types::crush_import::CrushImport;
use crate::zero_hour::types::mover_import::ImportedMover;
use crate::zero_hour::types::set_choice::SetChoice;

/// An object's unit type as the import writes it in `data/units.toml`  (09-zero-hour.md, Units move
/// by the generic backends with the original's numbers; 09-zero-hour.md, Only walkers and standing
/// structures have bodies; 09-zero-hour.md, Life is the original's; 09-zero-hour.md, Defeat by the
/// last building that counts): the speed and the turn rate of its first normal locomotor that
/// drives on the ground or hovers, and of one that hovers its flight on the air layer
/// (09-zero-hour.md, The import flies a hovering locomotor); its body: a circle of its bounding
/// radius when it drives, as the original's collision takes it, its room on the pathing grid the
/// mode's (04-capabilities/navigation.md, A walker's body and its room are apart), or a box of its
/// fence's line, or, when it is a structure that is not small, a box of twice its radii for a box
/// geometry, else a circle of its radius, of its geometry's height (04-capabilities/00-overview.md,
/// A body has a height); the life of an active or a structure body, with its `combat` section of
/// the armor of its starting armor set and, as its `armors`, the one of its armor set of
/// `PLAYER_UPGRADE` while its unit holds the tag of that flag (09-zero-hour.md, Zero Hour's upgrade
/// flags are tags and stats); the tags of its kinds, of victory for a structure that counts for
/// one, and of a structure, a wall and infantry, which a projectile's hits and a scatter name; the
/// turn rate of the turret of its AI module, which turns its weapons; and, of a life, its
/// `BuildCost` in money as the cost a kill's bounty takes its share of; and the money its
/// `AutoDepositUpdate` pays over time, a capture's bonus among it (04-capabilities/games.md, Income
/// over time); and of one that drives, its `navigation`: it drives as a vehicle of `KindOf` that
/// does not hover and steps as any other, at a weight of its circle's radius squared, as a body's
/// area weighs it (04-capabilities/navigation.md, A unit moves by its kind of motion;
/// 04-capabilities/navigation.md, A unit has a weight), and of one whose locomotor drives as a
/// mover, its mover (04-capabilities/navigation.md, Each appearance moves as its mover). Every
/// other object has none of these. What every type shares, a death that despawns and a turret's
/// tolerance and slot kind, is Zero Hour's rules data, `[defaults]`, which lies under each type's
/// own (03-game-scripting.md, Defaults under each unit type). A fired projectile's type is a
/// projectile, with its life alone of a unit's (09-zero-hour.md, The import converts shells,
/// splash, scatter, pitch, turrets and slow weapons; 09-zero-hour.md, A missile converts to a
/// steered projectile; 04-capabilities/actions.md, A projectile type may have life).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ImportedType {
    Unit(Box<ImportedUnit>),
    /// A walker that leads its spawns, which carry out its orders and fight in its place: its
    /// tags alone, as it has no life, body, walk, turret or scan of its own, its health theirs
    /// (09-zero-hour.md, The import converts a mob).
    Leader(ImportedLeader),
    /// A fired projectile's type: its flight, and, of an object of a living body, the life, the
    /// armor and the tags of its unit, as `unit`, which an attack that names its tags shoots down
    /// (04-capabilities/actions.md, A projectile type may have life).
    Projectile {
        flight: ProjectileData,
        unit: Option<Box<ImportedUnit>>,
    },
}

/// A leader's type: the tags of its kinds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImportedLeader {
    tags: Option<TypeTagsData>,
}

/// A unit's type, each part of it the install gives.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ImportedUnit {
    /// Its most life, of a type that lives, which its `stats` hold too.
    life: Option<Num>,
    pools: Option<TypePoolsData>,
    tags: Option<TypeTagsData>,
    stats: StatsData,
    collision: Option<CollisionData>,
    /// The body of each of its build variations, in their order, of a type that varies, in place
    /// of its own `collision` (04-capabilities/00-overview.md, A unit type may vary its units).
    variations: Option<VariationsData>,
    /// The armor of its starting armor set, and of its upgrade's, the fields of its `combat` the
    /// install gives; the engine's own load completes it from the rules data's defaults.
    combat: Option<CombatPatch>,
    /// Its `turret`, of the fields the install gives, completed as `combat` is, and the weapon
    /// slots it carries.
    turret: Option<ImportedTurret>,
    bounty: Option<BountyData>,
    income: Option<IncomeData>,
    navigation: Option<UnitNavigationData>,
    /// Its box's deck, of a landmark bridge, an object of `IsBridge` (09-zero-hour.md, A landmark
    /// bridge holds a deck and stands on its towers).
    deck: Option<DeckUnitData>,
    /// Whether its sites flatten the ground under them, of a structure of no small geometry, as
    /// `TerrainLogic::flattenTerrain` flattens what a dozer, a worker or an object creation list
    /// places (04-capabilities/00-overview.md, A building flattens the ground under it).
    flattens: bool,
    /// Whether a crusher walks through its body, of a fence (09-zero-hour.md, A fence is trampled).
    trampled: bool,
    /// The ground its dead body is, of a building its death keeps (09-zero-hour.md, A dead
    /// building stands as rubble).
    remains: Option<RemainsData>,
    /// The units it drives over, of a type that drives and crushes (09-zero-hour.md, The
    /// levels become tags).
    crush: Option<CrushData>,
    /// How long it lies once felled, of a type of a `ToppleUpdate` whose fall's death keeps it,
    /// and whether it falls to its sides (09-zero-hour.md, `ToppleUpdate` fells for a crusher
    /// above 1).
    topple: Option<ToppleData>,
    /// How it runs on a map's rails, of a train's engine or car (campaign.md, A train runs on its
    /// map's waypoints).
    railcar: Option<RailcarData>,
    /// Its mover, of a type whose locomotor drives as one (04-capabilities/navigation.md, Each
    /// appearance moves as its mover).
    mover: Option<ImportedMover>,
    /// What its second life raises its most life by, of a type of an undead body
    /// (04-capabilities/combat.md, A type may live twice).
    second_life: Option<Num>,
    /// Its floor of life, of a type of a highlander body, which keeps 1 health against all but
    /// `UNRESISTABLE` damage, or of an immortal body, which keeps it against all
    /// (04-capabilities/combat.md, A type may be undying).
    undying: Option<UndyingData>,
    /// The flight of a type whose locomotor hovers (09-zero-hour.md, The import flies a hovering
    /// locomotor).
    flight: Option<FlightData>,
    /// The sortie of a jet, which an airfield parks (09-zero-hour.md, The import flies a winged
    /// locomotor).
    sortie: Option<SortieData>,
    /// The period of its AI module's idle scan, and every hostile unit for one that attacks
    /// buildings, as the install gives them, completed from the rules data's defaults, for a type
    /// of a weapon (09-zero-hour.md, A scan follows `AutoAcquireEnemiesWhenIdle`;
    /// 09-zero-hour.md, A clearer's idle scan).
    acquire: Option<AcquirePatch>,
    /// Its leash and its target's reach as it answers an ally's call, of a type of an AI module
    /// that drives, of no kind that answers none (09-zero-hour.md, The import converts what the
    /// choice and the answer read).
    retaliate: Option<RetaliatePatch>,
    /// How far it sees, of a type whose range clears the shroud (09-zero-hour.md, Zero Hour sees by
    /// the vision capability).
    vision: Option<VisionData>,
    /// Its wander, of a type of a `WanderAIUpdate` that walks (04-capabilities/control.md, A unit
    /// may wander).
    wander: Option<WanderData>,
    /// How long each of its units lives, of a ping a map's scripts make (campaign.md, A ping a
    /// script makes is a unit of its own type).
    lifespan: Option<LifespanData>,
}

/// A type's turret: the fields of its `turret` the install gives, and by weapon slot, `PRIMARY`
/// first, whether it carries the slot, `ControlledWeaponSlots`, and its sweep of the slot, of a
/// `TurretFireAngleSweep` above 0.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ImportedTurret {
    patch: TurretPatch,
    slots: [bool; 3],
    sweeps: [Option<SlotSweep>; 3],
}

/// A turret's sweep of a weapon slot: its angle either side in degrees, and its speed against the
/// turret's turn rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SlotSweep {
    deg: Num,
    speed: Num,
}

impl ImportedType {
    /// The type of the projectile `object`, of `flight`, with the life, the death, the armor and
    /// the tags of its unit when its body lives, and nothing else of a unit's: its flight moves it
    /// (04-capabilities/actions.md, A projectile type may have life).
    pub(crate) fn projectile(
        flight: ProjectileData,
        object: &IniObject,
        rules: &ZeroHourRules,
    ) -> Result<Self, TypeError> {
        let unit = match Self::plain(object, rules)? {
            Self::Unit(unit) => unit.life.map(|life| {
                let ImportedUnit {
                    pools,
                    tags,
                    combat,
                    ..
                } = *unit;
                let life_stat = (rules.names.life_stat.clone(), StatValue::flat(life));
                Box::new(ImportedUnit {
                    life: Some(life),
                    pools,
                    tags,
                    stats: StatsData::from([life_stat]),
                    combat,
                    ..ImportedUnit::default()
                })
            }),
            Self::Leader(_) | Self::Projectile { .. } => None,
        };
        Ok(Self::Projectile { flight, unit })
    }

    /// The type of a decoy `object`, which a thrower's decoys name: its tags of `names` alone, as
    /// a decoy stands where it is thrown, of no life and no body
    /// (04-capabilities/actions.md, A type may throw decoys).
    pub(crate) fn decoy(object: &IniObject, names: &RulesNames) -> Self {
        Self::Unit(Box::new(ImportedUnit {
            tags: Self::tags(object, names),
            ..ImportedUnit::default()
        }))
    }

    /// The unit type of `object`, its locomotors found in `rules`, its names those `rules`
    /// give; an error for a locomotor no file defines, as the game refuses one, a number past what
    /// the engine holds, or a body or a turret a unit type's load refuses, as the engine's types
    /// refuse them. An object of build variations takes its first variation's type, of the body of
    /// each.
    pub(crate) fn of(object: &IniObject, rules: &ZeroHourRules) -> Result<Self, TypeError> {
        match rules.variations.objects_of(&rules.objects, object) {
            Some(variations) => Self::varied(variations, rules),
            None => Self::plain(object, rules),
        }
    }

    /// The type of the first of `variations`, of the body of each, which every other part of
    /// theirs is alike in; of no body, of none; an error for a variation of no body beside one
    /// of a body.
    fn varied<'r>(
        mut variations: impl Iterator<Item = &'r IniObject>,
        rules: &ZeroHourRules,
    ) -> Result<Self, TypeError> {
        let first = variations.next().expect("a parent's variations are some");
        let mut varied = match Self::plain(first, rules)? {
            Self::Unit(unit) => unit,
            other @ (Self::Leader(_) | Self::Projectile { .. }) => return Ok(other),
        };
        let Some(collision) = varied.collision.take() else {
            return Ok(Self::Unit(varied));
        };
        let mut bodies = vec![VariationData { collision }];
        for variation in variations {
            let Self::Unit(unit) = Self::plain(variation, rules)? else {
                return Err(TypeError::Body);
            };
            let collision = unit.collision.ok_or(TypeError::Body)?;
            bodies.push(VariationData { collision });
        }
        varied.variations = Some(VariationsData(bodies));
        Ok(Self::Unit(varied))
    }

    /// The unit's type, each of whose units lives `ms` milliseconds; an error for a time past what
    /// a type holds, and for a type that is no unit's.
    pub(crate) fn living(self, ms: u64) -> Result<Self, TypeError> {
        let Self::Unit(mut unit) = self else {
            return Err(TypeError::Lifespan);
        };
        let ms = u32::try_from(ms).ok().and_then(NonZeroU32::new);
        unit.lifespan = Some(LifespanData {
            ms: ms.ok_or(TypeError::Lifespan)?,
        });
        Ok(Self::Unit(unit))
    }

    /// The type of `object` alone.
    fn plain(object: &IniObject, rules: &ZeroHourRules) -> Result<Self, TypeError> {
        let names = &rules.names;
        let mut drive = None;
        for name in object.locomotors() {
            let locomotor = rules
                .locomotors
                .get(name)
                .ok_or_else(|| TypeError::NoLocomotor(name.clone()))?;
            // A jet, a delivery's transport and a gunship fly their wings; another winged object
            // flies none.
            let fight = object.fight();
            let flown =
                fight.jet.is_some() || fight.delivery.is_some() || object.gunship().is_some();
            let flies = locomotor.wings() && flown;
            let moves = locomotor.drives() || locomotor.sails() || locomotor.hovers() || flies;
            if drive.is_none() && moves {
                drive = Some(locomotor);
            }
        }
        let flight = drive
            .filter(|locomotor| locomotor.hovers() || locomotor.wings())
            .map(|locomotor| Self::flight(locomotor, rules.game_data.gravity))
            .transpose()?;
        if drive.is_some() && object.supply().kept().is_some_and(IniSpawn::leads) {
            let tags = Self::tags(object, names);
            return Ok(Self::Leader(ImportedLeader { tags }));
        }
        let geometry = object.geometry();
        let walker = drive.map(|_| num(geometry.bounding_circle())).transpose()?;
        let navigation = walker
            .map(|radius| {
                // A hover moves any way, as a soldier steps.
                let gait = if object.is_vehicle() && flight.is_none() {
                    Gait::Drive
                } else {
                    Gait::Step
                };
                let data = UnitNavigationData::new(gait, radius * radius);
                // A walker whose locomotor moves on water or rubble moves on them, and on the
                // ground when it drives (09-zero-hour.md, Water is a surface; 09-zero-hour.md, A
                // dead building stands as rubble).
                let past_ground = [
                    (drive.is_some_and(Locomotor::sails), &names.water),
                    (drive.is_some_and(Locomotor::climbs_rubble), &names.rubble),
                ];
                let data = if past_ground.iter().any(|&(moves, _)| moves) {
                    let ground = (drive.is_some_and(Locomotor::drives), &names.ground);
                    let surfaces = [ground].into_iter().chain(past_ground);
                    let surfaces = surfaces.filter(|&(moves, _)| moves);
                    let surfaces = surfaces.map(|(_, surface)| surface.clone()).collect();
                    data.and_then(|data| data.on(surfaces))
                } else {
                    data
                };
                data.ok_or(TypeError::Body)
            })
            .transpose()?;
        let fence = object.fence();
        // A walker that collides with nothing has no body, as no collision, push or block of
        // Zero Hour meets an object of `NO_COLLIDE` (09-zero-hour.md, An object of no collision
        // walks of no body).
        let shape = match (walker.filter(|_| object.collides()), fence) {
            (Some(radius), _) => Some(BodyShape::circle(radius)),
            // A fence's body is its line, 2 m wide, as `classifyFence` marks it a tenth of a cell
            // to each side, centered on its place, which the map's load moves to the line's
            // middle (09-zero-hour.md, A fence is a line).
            (None, Some(fence)) => Some(BodyShape::box_sized([num(fence.width)?, Num::int(2)])),
            // A train's engine or car is its box, as `makeAWallOutOfThisTrain` walls the ground under
            // one that stands.
            (None, None)
                if (object.is_structure() && !geometry.small)
                    || (object.railroad().is_some() && geometry.shape == GeometryShape::Box) =>
            {
                Some(match geometry.shape {
                    GeometryShape::Box => BodyShape::box_sized([
                        num(2.0 * geometry.major)?,
                        num(2.0 * geometry.minor)?,
                    ]),
                    GeometryShape::Sphere | GeometryShape::Cylinder => {
                        BodyShape::circle(num(geometry.major)?)
                    }
                })
            }
            (None, None) => None,
        };
        let collision = match shape {
            Some(shape) => {
                let height = num(geometry.height())?;
                let shape = shape.and_then(|shape| shape.raised(height));
                let shape = shape.ok_or(TypeError::Body)?;
                let layer = flight.map(|_| names.air.clone());
                Some(CollisionData { shape, layer })
            }
            None => None,
        };
        // A landmark bridge's deck is its box, as `Bridge::Bridge(Object*)` takes its geometry's
        // radii, of a body that stands.
        let deck = object
            .is_bridge()
            .then(|| match collision {
                Some(CollisionData { shape, .. }) if shape.is_box() && walker.is_none() => {
                    Ok(DeckUnitData)
                }
                _ => Err(TypeError::Deck),
            })
            .transpose()?;
        let flattens = object.is_structure() && !geometry.small;
        // A flier drives by its locomotor as a ground unit does (04-capabilities/navigation.md, A
        // hover drives as Zero Hour's `HOVER`; 04-capabilities/navigation.md, Wings drive as Zero
        // Hour's `WINGS`).
        let mover = drive
            .map(|locomotor| {
                let threshold = rules.game_data.really_damaged_threshold;
                let mover = ImportedMover::of(object, locomotor, threshold)?;
                mover
                    .map(|mover| mover.driven(object, locomotor, rules))
                    .transpose()
            })
            .transpose()?
            .flatten();
        let sortie = drive
            .filter(|locomotor| locomotor.wings() && object.fight().jet.is_some())
            .map(|locomotor| Self::sortie_of(object, locomotor, mover.as_ref(), rules))
            .transpose()?;
        let mut stats = Vec::new();
        if let Some(locomotor) = drive {
            let speed = StatValue::flat(num(locomotor.speed)?);
            stats.push((Stat::Engine(EngineStat::MoveSpeed), speed));
            let turn_rate = StatValue::flat(num(locomotor.turn_rate)?);
            stats.push((Stat::Engine(EngineStat::TurnRate), turn_rate));
        }
        if let Some(mover) = &mover {
            let acceleration = StatValue::flat(mover.acceleration);
            stats.push((Stat::Engine(EngineStat::Acceleration), acceleration));
        }
        let fight = object.fight();
        let body = object.living_body();
        let life = body.map(|body| num(body.max)).transpose()?;
        if let Some(life) = life {
            stats.push((names.life_stat.clone(), StatValue::flat(life)));
        }
        // A unit gives its `EnergyProduction` above 0 and takes it below
        // (04-capabilities/production.md, A unit's power is a stat).
        if object.energy() != 0 {
            let power = Num::from_int(i64::from(object.energy())).expect("an `Int` is a `Num`");
            stats.push((names.power.clone(), StatValue::flat(power)));
        }
        // Each armor its sets hold where the original's best match chooses them, the one of no
        // condition its own, and each other by the tests of its conditions
        // (09-zero-hour.md, The import compiles the best match into tests).
        let mut armor = None;
        let mut armors = Vec::new();
        if !fight.armor_sets.is_empty() {
            let choice = SetChoice::of(&fight.armor_conditions()).ok_or(TypeError::ArmorSets)?;
            let held = |at: usize| fight.armor_sets[at].armor.as_deref();
            armor = held(choice.starting())
                .map(|armor| ImportName::latin(armor).declared())
                .transpose()?;
            let mut seen = vec![held(choice.starting())];
            for at in (0..fight.armor_sets.len()).filter(|&at| choice.chooses(at)) {
                if seen.contains(&held(at)) {
                    continue;
                }
                seen.push(held(at));
                let named = held(at).ok_or(TypeError::ArmorSets)?;
                let named = ImportName::latin(named).declared()?;
                for test in choice.tests(|chosen| held(chosen) == held(at)) {
                    let when = test.when(SetKind::Armor, names);
                    armors.push(TaggedArmorData {
                        when: when.ok_or(TypeError::ArmorSets)?,
                        armor: named.clone(),
                    });
                }
            }
        }
        // An undead body's second life raises its most life to its `SecondLifeMaxHealth`, and its
        // armor is that of its set of `SECOND_LIFE` (04-capabilities/combat.md, A type may live
        // twice).
        let second_life = body
            .filter(|body| body.kind == BodyKind::Undead && life.is_some())
            .map(|body| Ok::<_, TypeError>(num(body.second_life)? - num(body.max)?))
            .transpose()?;
        let lethal = |body: &IniBody| match body.kind {
            BodyKind::Highlander => Some(vec![DamageType::Unresistable.kind()]),
            BodyKind::Immortal => Some(Vec::new()),
            BodyKind::Active | BodyKind::Structure | BodyKind::Undead | BodyKind::Other => None,
        };
        let undying =
            (body.filter(|_| life.is_some()).and_then(lethal)).map(|lethal| UndyingData {
                floor: Num::ONE,
                lethal,
            });
        let armors = (!armors.is_empty()).then_some(armors);
        // Each way of its death keeps the object for its slow death's delay and a draw of its
        // variance (04-capabilities/combat.md, A death takes a way of its type), or until its
        // collapse is under the ground (09-zero-hour.md, A collapse keeps its building until it
        // is under the ground).
        let collapses = object
            .collapse()
            .map(|collapse| collapse.lasts_ms(object.geometry().height, rules.game_data.gravity));
        let ms = |delay_ms: f32| {
            let ms = game_time::of_duration(delay_ms).map_err(|_| TypeError::DeathDelay)?;
            u32::try_from(ms).map_err(|_| TypeError::DeathDelay)
        };
        let way = |way: IniWay<'_>| {
            let kept = |delay_ms: f32, variance_ms: f32| match collapses {
                Some(lasts_ms) => Ok::<_, TypeError>([ms(lasts_ms)?, 0]),
                None => Ok([ms(delay_ms)?, ms(variance_ms)?]),
            };
            let IniWay::Slow(death) = way else {
                let [keep_ms, spread_ms] = kept(0.0, 0.0)?;
                return Ok(DeathWayData {
                    deaths: Vec::new(),
                    when: None,
                    weight: NonZeroU32::MIN,
                    overkill_percent: Num::ZERO,
                    keep_ms,
                    spread_ms,
                });
            };
            let [keep_ms, spread_ms] = kept(death.delay_ms, death.delay_variance_ms)?;
            let deaths = death.mux.deaths.kinds();
            let weight = u32::try_from(death.weight.max(1)).expect("a weight of 1 or more");
            Ok(DeathWayData {
                deaths,
                when: names.die_when(&death.mux, object),
                weight: NonZeroU32::new(weight).expect("a weight of 1 or more"),
                overkill_percent: num(death.overkill_percent)?,
                keep_ms,
                spread_ms,
            })
        };
        let ways = object.death_ways().map(way);
        let ways = ways.collect::<Result<Vec<_>, TypeError>>()?;
        // A building its die modules leave stays dead as its rubble, for the rest of the match; a
        // bomb they leave, which the original strews about its map, goes as it dies
        // (09-zero-hour.md, A dead building stands as rubble).
        let stays = object.is_structure() && object.die_end() == DieEnd::Stays;
        let on_death = if ways.is_empty() {
            stays.then_some(OnDeathData::Stay)
        } else {
            Some(OnDeathData::Ways(ways))
        };
        let body_stands = collision.is_some() && object.is_structure() && drive.is_none();
        let remains = (life.is_some() && body_stands && on_death.is_some())
            .then(|| RemainsData(names.rubble.clone()));
        // A `DeployStyleAIUpdate` deploys its unit to attack, which holds `deployed` from its
        // unpack to the end of its pack (09-zero-hour.md, The Nuke Cannon deploys).
        let deploy = fight
            .deploy
            .filter(|_| life.is_some())
            .map(|deploy| {
                let ms = |ms| game_time::of_ms(ms).map_err(|_| TypeError::Deploy);
                Ok::<_, TypeError>(DeployData {
                    unpack_ms: ms(deploy.unpack_ms)?,
                    pack_ms: ms(deploy.pack_ms)?,
                    modifier: names.deployed.clone(),
                })
            })
            .transpose()?;
        let combat = life.map(|_| CombatPatch {
            on_death,
            armor,
            armors,
            deaths: None,
            pulses: None,
            defenses: None,
            mine: None,
            responses: None,
            assists: None,
            struck: None,
            deploy,
        });
        // A turret that turns no weapon, or does not turn, aims nothing the engine's turret aims.
        let turret = fight
            .turret
            .filter(|turret| turret.slots.contains(&true) && turret.turn_rate > 0.0)
            .map(|turret| {
                let turn_rate = num(turret.turn_rate)?;
                let turns = turn_rate > Num::ZERO;
                let pitch = turret
                    .allows_pitch
                    .then(|| Self::pitch(turret.pitch))
                    .transpose()?
                    .flatten();
                let patch = TurretPatch {
                    turn_rate: Some(turn_rate),
                    pitch,
                    ..TurretPatch::default()
                };
                let mut sweeps = [None; 3];
                for (swept, sweep) in sweeps.iter_mut().zip(turret.sweeps) {
                    *swept = Self::sweep(sweep)?;
                }
                turns
                    .then_some(ImportedTurret {
                        patch,
                        slots: turret.slots,
                        sweeps,
                    })
                    .ok_or(TypeError::Turret)
            })
            .transpose()?;
        let scan = fight.scan;
        let acquire = scan
            .idle
            .then(|| {
                let scan_ms = game_time::of_ms(scan.check_rate_ms);
                let scan_ms = scan_ms.map_err(|_| TypeError::Number)?;
                Ok::<_, TypeError>(AcquirePatch {
                    scan_ms: Some(scan_ms),
                    targets: scan.attack_buildings.then(|| vec![names.hostiles.clone()]),
                    requires: (!scan.stealthed).then(|| names.shown.clone()),
                })
            })
            .transpose()?;
        // A cleanup scans for the hazards each `ScanRate`, hidden or not, in place of an idle
        // scan, which no type of the install has beside it (09-zero-hour.md, An ambulance cleans
        // what its scan finds).
        let acquire = match object.cleanup() {
            Some(cleanup) => {
                let scan_ms = game_time::of_duration(cleanup.scan_ms);
                Some(AcquirePatch {
                    scan_ms: Some(scan_ms.map_err(|_| TypeError::Number)?),
                    targets: Some(vec![names.hazards.clone()]),
                    requires: None,
                })
            }
            None => acquire,
        };
        let cost = object.build().cost;
        let bounty = (life.is_some() && cost > 0).then(|| BountyData {
            resource: names.money.clone(),
            pays: Pays::Cost(u32::from(cost)),
        });
        let income = Self::income(object, names)?;
        let crush = navigation
            .as_ref()
            .map(|_| CrushImport::crush(object.crush(), names))
            .transpose()?
            .flatten();
        let topple = object
            .felled()
            .map(|felled| {
                let ms = game_time::of_duration(felled.death.delay_ms);
                let ms = ms.map_err(|_| TypeError::DeathDelay)?;
                let keep_ms = u32::try_from(ms).map_err(|_| TypeError::DeathDelay)?;
                Ok::<_, TypeError>(ToppleData {
                    keep_ms,
                    sideways: felled.topple.sideways,
                })
            })
            .transpose()?;
        let railcar = object
            .railroad()
            .filter(|_| drive.is_none() && geometry.shape == GeometryShape::Box)
            .map(|railroad| Self::railcar(railroad, names))
            .transpose()?;
        let retaliate = Self::retaliating(object, rules.ai.human, navigation.is_some())?;
        Ok(Self::Unit(Box::new(ImportedUnit {
            life,
            pools: life.map(|_| TypePoolsData(vec![names.life.clone()])),
            tags: Self::tags(object, names),
            stats: stats.into_iter().collect(),
            collision,
            variations: None,
            combat,
            turret,
            bounty,
            income,
            navigation,
            deck,
            flattens,
            trampled: fence.is_some(),
            remains,
            crush,
            topple,
            railcar,
            mover,
            second_life,
            undying,
            flight,
            sortie,
            acquire,
            retaliate,
            vision: Self::vision(object, names)?,
            wander: (object.wanders() && drive.is_some()).then(Self::wander),
            lifespan: None,
        })))
    }

    /// The railcar of `railroad`: its speeds a frame as speeds a second, and the shares it keeps a
    /// frame as those it loses; its engine speeds up by 0.02 a frame and then by its growth, leaves
    /// a station at 0.05 a frame and stands below 0.1, as `RailroadBehavior::update` steps it, and
    /// leaves one while no script holds it (campaign.md, A held train is a modifier).
    fn railcar(railroad: &IniRailroad, names: &RulesNames) -> Result<RailcarData, TypeError> {
        let a_second = |a_frame: f32| num(a_frame * game_frames::PER_SECOND);
        let lost = |kept: f32| Ok::<_, TypeError>(Num::ONE - num(kept)?);
        let engine = (railroad.locomotive)
            .then(|| {
                let wait_ms = game_time::of_duration(railroad.wait_ms);
                let wait_ms = wait_ms.map_err(|_| TypeError::Number)?;
                let held = FilterTag {
                    name: names.train_held.clone(),
                    negated: true,
                };
                Ok::<_, TypeError>(RailEngineData {
                    speed: a_second(railroad.speed)?,
                    acceleration: num(0.02 * game_frames::PER_SECOND * game_frames::PER_SECOND)?,
                    growth: num(railroad.acceleration)? - Num::ONE,
                    start_speed: a_second(0.05)?,
                    braking: lost(railroad.braking)?,
                    wait_ms: u32::try_from(wait_ms).map_err(|_| TypeError::Number)?,
                    leaves: Some(TagFilterData::new([held])),
                })
            })
            .transpose()?;
        Ok(RailcarData {
            friction: lost(railroad.friction)?,
            rest_speed: a_second(0.1)?,
            engine,
            strikes: CrushImport::strikes(railroad, names).ok_or(TypeError::Number)?,
        })
    }

    /// A wander's offsets, 5 to 50 east and north on Zero Hour's plane, whose north is the
    /// engine's −z, as `WanderAIUpdate::update` draws each of `x` and `y` from 5 to 50.
    fn wander() -> WanderData {
        let range = |low, high| WanderRange::new(low, high).expect("a wander's ends are in order");
        WanderData {
            x: range(5, 50),
            z: range(-50, -5),
        }
    }

    /// The `retaliate` of `object`, by `ai`'s factors of a human player's guard, which `drives`
    /// tells: of a type of an AI module that drives and answers, its leash `GuardInnerModifierHuman`
    /// of its watch, and its target's reach that and `GuardOuterModifierHuman` of it, as
    /// `GuardRetaliateExitConditions` bounds the chase by the unit's `VisionRange`
    /// (`AIGuardRetaliateMachine::getStdGuardRange`); none for another, one that sees nothing,
    /// whose watch the engine holds none of, as its bounds of none end its chase as it starts, or
    /// with no factor of `AIData`, and an error for a factor below 0.
    fn retaliating(
        object: &IniObject,
        ai: HumanAi,
        drives: bool,
    ) -> Result<Option<RetaliatePatch>, TypeError> {
        let answers = object.fight().ai && drives && object.may_retaliate() && object.sees();
        let (Some(inner), Some(outer), true) = (ai.inner, ai.outer, answers) else {
            return Ok(None);
        };
        // A ratio below 0 is no ratio the engine holds.
        let ratio = |value: f32| num(value).ok().filter(|ratio| *ratio >= Num::ZERO);
        let (Some(leash), Some(outer)) = (ratio(inner), ratio(outer)) else {
            return Err(TypeError::Number);
        };
        Ok(Some(RetaliatePatch {
            leash: Some(leash),
            reach: Some(leash.checked_add(outer).ok_or(TypeError::Number)?),
        }))
    }

    /// The flight of a hovering `locomotor` under the game's `gravity`, in units a second squared,
    /// below 0: at its `PreferredHeight`, an air target past its `AirborneTargetingHeight`, or
    /// never for none, climbing by its `Lift` against gravity (09-zero-hour.md, The import flies a
    /// hovering locomotor; 04-capabilities/navigation.md, A flier may climb by lift). Of a
    /// `PreferredHeight` below 0, as low as it goes, at height 0, sinking and climbing at its
    /// `SpeedLimitZ`, as `calcLiftToUseAtPt` brakes its fall past it, and an error for none
    /// (09-zero-hour.md, A hover below the ground sinks at its limit).
    fn flight(locomotor: &Locomotor, gravity: f32) -> Result<FlightData, TypeError> {
        let height = locomotor.preferred_height;
        let airborne = match locomotor.airborne_height {
            Some(airborne) => num(airborne as f32)?,
            None => Vec3::BOUND,
        };
        if height < 0.0 && locomotor.hovers() {
            let limit =
                FlightRise::Climb(num(locomotor.speed_limit_z.ok_or(TypeError::Flight)?)?);
            return FlightData::new(Num::ZERO, limit, airborne).ok_or(TypeError::Flight);
        }
        let lift =
            FlightLift::new(num(locomotor.lift)?, num(-gravity)?).ok_or(TypeError::Flight)?;
        let height = num(height)?;
        if height <= Num::ZERO {
            return Err(TypeError::Flight);
        }
        let flight =
            FlightData::new(height, FlightRise::Lift(lift), airborne).ok_or(TypeError::Flight)?;
        if !locomotor.wings() {
            return Ok(flight);
        }
        let wings = WingsData::new(num(locomotor.min_speed)?, num(Self::circling(locomotor)?)?);
        Ok(flight.winged(wings.ok_or(TypeError::Flight)?))
    }

    /// The radius winged `locomotor` circles at: its `CirclingRadius`, or for 0 the least it
    /// turns at, its least speed over its turn rate, each a frame's, as
    /// `maintainCurrentPositionWings` takes `calcMinTurnRadius` (09-zero-hour.md, Wings of
    /// no circling radius circle at their least turn); `Flight` for one below 0, which circles the
    /// other way, or of no turn, which the engine's wings do not hold.
    fn circling(locomotor: &Locomotor) -> Result<f32, TypeError> {
        let radius = locomotor.circling_radius;
        if radius != 0.0 {
            return (radius > 0.0).then_some(radius).ok_or(TypeError::Flight);
        }
        let frame = 1.0 / game_frames::PER_SECOND;
        let speed = locomotor.min_speed * frame;
        let turn = locomotor.turn_rate * (frame * (std::f32::consts::PI / 180.0));
        (turn > 0.0).then(|| speed / turn).ok_or(TypeError::Flight)
    }

    /// The sortie of the jet `object` of the wings `locomotor`: its `JetAIUpdate`'s `TakeoffPause`
    /// and `ReturnToBaseIdleTime`, none for 0, the locomotor's `Acceleration`, which its takeoff
    /// rolls by (04-capabilities/airfields.md, A jet takes off as a jet), its
    /// `OutOfAmmoDamagePerSecond` as `unresistable` damage, as Zero Hour deals it, none for 0, and
    /// the speed of its first taxi locomotor that drives (09-zero-hour.md, The import flies a
    /// winged locomotor); an error for a jet of none, or of a loss past its whole life a second.
    fn sortie_of(
        object: &IniObject,
        locomotor: &Locomotor,
        mover: Option<&ImportedMover>,
        rules: &ZeroHourRules,
    ) -> Result<SortieData, TypeError> {
        let jet = object.fight().jet.expect("a jet has its AI's sortie");
        let taxi = object
            .locomotor_set(IniLocomotorSet::Taxiing)
            .iter()
            .filter_map(|name| rules.locomotors.get(name))
            .find(|locomotor| locomotor.drives())
            .ok_or(TypeError::Sortie)?;
        let ms = |ms: i32| u32::try_from(ms).map_err(|_| TypeError::Sortie);
        let stranded = match num(jet.out_of_ammo_damage)? {
            share if share <= Num::ZERO => None,
            share if share <= Num::ONE => Some(StrandedData {
                share,
                kind: DamageType::Unresistable.kind(),
            }),
            _ => return Err(TypeError::Sortie),
        };
        Ok(SortieData {
            pause_ms: ms(jet.takeoff_pause_ms)?,
            acceleration: num(locomotor.acceleration)?,
            taxi_speed: num(taxi.speed)?,
            idle_ms: Some(ms(jet.idle_ms)?).filter(|&ms| ms > 0),
            stranded,
            // A jet keeps its attack's set the frames of its persist past its aim, and flies home
            // empty by its way home's, of a mover that has them (04-capabilities/navigation.md, A
            // mover may drive by its sortie's locomotor).
            attack_drive_ms: (mover.and_then(|mover| mover.locomotor.attack))
                .map(|_| {
                    let ms = game_time::of_ms(jet.attack_persist_ms);
                    ms.ok()
                        .and_then(|ms| u32::try_from(ms).ok())
                        .ok_or(TypeError::Sortie)
                })
                .transpose()?,
            home_drive: mover.is_some_and(|mover| mover.locomotor.home.is_some()),
            // Shots at a jet aim along its facing by its sneaky offset as it attacks and the frames
            // of its persist after, of a jet that has one: one of no frames never holds, as its
            // window closes the frame it opens (04-capabilities/combat.md, A shot at an attacking
            // jet aims behind it).
            aim_offset: (jet.attackers_miss_ms > 0)
                .then(|| {
                    let ms = game_time::of_ms(jet.attackers_miss_ms);
                    let persist_ms = ms.ok().and_then(|ms| u32::try_from(ms).ok());
                    Ok::<_, TypeError>(AimOffsetData {
                        along: num(jet.sneaky_offset)?,
                        persist_ms: persist_ms.ok_or(TypeError::Sortie)?,
                    })
                })
                .transpose()?,
        })
    }

    /// The sight of `object`, of its range that clears the shroud, its watch its `VisionRange`
    /// (09-zero-hour.md, A type watches by its `VisionRange`), shown to the others within its
    /// `ShroudRevealToAllRange` above 0 while neither hiding nor constructing (09-zero-hour.md,
    /// `ShroudRevealToAllRange` shows its object); none for one of no range above 0, which
    /// reveals nothing, nor shows it, as `Object::look` skips both.
    fn vision(object: &IniObject, names: &RulesNames) -> Result<Option<VisionData>, TypeError> {
        if !object.sees() {
            return Ok(None);
        }
        let sight =
            Sight::new(num(object.sight_range())?).expect("a range above 0 is no negative sight");
        let watch = Watch::new(num(object.vision_range())?).ok_or(TypeError::Number)?;
        let shown = object.reveal_to_all_range();
        let shown = if shown > 0.0 {
            let range = Distance::new(num(shown)?).expect("a range above 0 is a distance");
            Some(ShownRangeData {
                range,
                requires: names.exposed.clone(),
            })
        } else {
            None
        };
        Ok(Some(VisionData {
            sight,
            watch: Some(watch),
            detect: None,
            detects: None,
            shown,
            spies: Vec::new(),
        }))
    }

    /// The tags of `object`'s kinds that the rules data declares, a faction structure's, a
    /// wall's, a garrison's a garrison kill clears, a poison's victim's, a flammable object's, a
    /// vehicle's a car bomb takes, a charge's, and those of the
    /// crushers that crush it, and the condition of a mine clearing set, which it holds for good,
    /// as its type clears mines whenever it is idle or ordered to and its set reaches mines alone
    /// (09-zero-hour.md, A clearer holds its clearing set); a radar is its upgrade's
    /// (09-zero-hour.md, The radar falls by an upgrade's conflict; 09-zero-hour.md, The levels
    /// become tags).
    fn tags(object: &IniObject, names: &RulesNames) -> Option<TypeTagsData> {
        let kinds = object.kinds();
        let of_kinds = names
            .kind_tags()
            .into_iter()
            .map(|(kind, tag)| (kinds.holds(kind), tag));
        let victory = (object.counts_for_victory(), &names.counts_for_victory);
        let faction = kinds.holds(ObjectKind::Structure) && kinds.faction();
        let others = [
            (faction, &names.faction_structure),
            (object.is_wall(), &names.wall),
            (object.experience().trainable, &names.trainable),
            (object.clearable(), &names.clearable),
            (object.is_tunnel(), &names.tunnel),
            (object.poisoned().is_some(), &names.poisonable),
            (object.flammable().is_some(), &names.flammable),
            (object.car_bombable(), &names.car_bombable),
            (object.sticky().is_some(), &names.charge),
            (
                object.clears_mines(),
                names.set_condition(SetKind::Weapon, SetCondition::MineClearingDetail),
            ),
        ];
        let tags: Vec<DeclaredName> = [victory]
            .into_iter()
            .chain(of_kinds)
            .chain(others)
            .filter(|&(holds, _)| holds)
            .map(|(_, tag)| tag)
            .chain(CrushImport::tags(object, names))
            .cloned()
            .collect();
        (!tags.is_empty()).then_some(TypeTagsData(tags))
    }

    /// The income of `object`'s `AutoDepositUpdate` in money: its amount each period of its
    /// timing, and its capture's bonus; none for a deposit of no money, of no amount, or of no
    /// time, which pays each frame (`AutoDepositUpdate::update`).
    fn income(object: &IniObject, names: &RulesNames) -> Result<Option<IncomeData>, TypeError> {
        let Some(deposit) = object.supply().deposit else {
            return Ok(None);
        };
        let period_ms = game_time::of_ms(deposit.timing_ms).map_err(|_| TypeError::Number)?;
        let Ok(amount) = u32::try_from(deposit.amount) else {
            return Ok(None);
        };
        if !deposit.actual_money || amount == 0 || period_ms == 0 {
            return Ok(None);
        }
        Ok(Some(IncomeData {
            resource: names.money.clone(),
            pays: IncomePays::Amount(amount),
            period_ms,
            capture: u32::try_from(deposit.capture).unwrap_or(0),
        }))
    }

    /// The pitch of a turret of `AllowsPitch` (04-capabilities/combat.md, A turret may pitch):
    /// its fire pitch when above 0, as `TurretAIAimTurretState::update` takes one; none for a
    /// pitch rate not above 0, which never turns the pitch; an error for an angle past a quarter
    /// turn either way.
    fn pitch(pitch: IniTurretPitch) -> Result<Option<TurretPitchData>, TypeError> {
        if pitch.rate <= 0.0 {
            return Ok(None);
        }
        let fire = (pitch.fire > 0.0).then(|| num(pitch.fire)).transpose()?;
        let data =
            TurretPitchData::new(num(pitch.rate)?, fire, num(pitch.least)?, num(pitch.rest)?);
        data.map(Some).ok_or(TypeError::Turret)
    }

    /// The places among `weapons` of those of the weapon slots `slots` names, as Zero Hour's
    /// turret aims the slots its `ControlledWeaponSlots` names
    /// (`AIUpdateInterface::getWhichTurretForWeaponSlot`); none when they are every one, as a
    /// turret carries every slot of its kind by default (04-capabilities/combat.md, A unit type may
    /// have a turret). A weapon of a slot it names and of one it does not is carried.
    fn places(
        slots: [bool; 3],
        all: &[DeclaredName],
        by_slot: &[Vec<DeclaredName>],
    ) -> Option<Vec<u8>> {
        let carried = |weapon: &DeclaredName| {
            let named = by_slot.iter().zip(slots);
            named
                .into_iter()
                .any(|(of_slot, named)| named && of_slot.contains(weapon))
        };
        let places: Vec<u8> = (0_u8..)
            .zip(all)
            .filter(|(_, weapon)| carried(weapon))
            .map(|(place, _)| place)
            .collect();
        (places.len() < all.len()).then_some(places)
    }

    /// The sweep of a turret's `sweep` of a slot, of an angle above 0, as
    /// `TurretAIAimTurretState::update` sweeps no slot of none; an error for an angle past a half
    /// turn or a speed not above 0, which no turret's sweep takes.
    fn sweep(sweep: IniTurretSweep) -> Result<Option<SlotSweep>, TypeError> {
        if sweep.deg <= 0.0 {
            return Ok(None);
        }
        let (deg, speed) = (num(sweep.deg)?, num(sweep.speed)?);
        let held = deg <= Num::int(180) && speed > Num::ZERO;
        held.then_some(Some(SlotSweep { deg, speed }))
            .ok_or(TypeError::Turret)
    }

    /// The sweeps of the weapons among `weapons` of the weapon slots a turret carries, by
    /// `slots`, and sweeps, by `sweeps`, each its slot's, the first slot's of a weapon of two, as
    /// `TurretAIAimTurretState::update` sweeps the weapon of its slot
    /// (04-capabilities/combat.md, A turret may sweep as it fires); none when it sweeps none. A
    /// weapon past a turret's places, which no turret carries (`Turret::MOST_PLACES`), sweeps not.
    fn sweeps(
        slots: [bool; 3],
        sweeps: [Option<SlotSweep>; 3],
        all: &[DeclaredName],
        by_slot: &[Vec<DeclaredName>],
    ) -> Option<Vec<TurretSweepData>> {
        let swept: Vec<TurretSweepData> = (0_u8..)
            .zip(all)
            .filter_map(|(place, weapon)| {
                let of_slot = by_slot.iter().zip(slots).zip(sweeps);
                let mut held =
                    of_slot.filter(|((of_slot, carried), _)| *carried && of_slot.contains(weapon));
                let (_, sweep) = held.next()?;
                let sweep = sweep?;
                TurretSweepData::new(place, sweep.deg, sweep.speed)
            })
            .collect();
        (!swept.is_empty()).then_some(swept)
    }

    /// Its parts, of a unit's type or a projectile's of life; none for a leader's or another
    /// projectile's.
    fn unit(&self) -> Option<&ImportedUnit> {
        match self {
            Self::Unit(unit) => Some(unit),
            Self::Projectile { unit, .. } => unit.as_deref(),
            Self::Leader(_) => None,
        }
    }

    /// Its idle scan, which a type of a weapon gives, its requirement that its unit not hide kept
    /// only for a type `added` gives a stealth (04-capabilities/control.md, A hiding unit scans as
    /// its type allows).
    pub(crate) fn acquire(&self, added: &TypeAdditions) -> Option<AcquirePatch> {
        let acquire = self.unit()?.acquire.as_ref()?;
        let hides = added.stealth.is_some();
        Some(AcquirePatch {
            requires: acquire.requires.clone().filter(|_| hides),
            ..acquire.clone()
        })
    }

    /// Its `retaliate`, of a type that answers an ally's call.
    pub(crate) fn retaliate(&self) -> Option<&RetaliatePatch> {
        self.unit()?.retaliate.as_ref()
    }

    /// Writes each section it gives into `writer`, a unit type's table: whole, or the patch of
    /// what the install gives, with what the stages gave it, `added`: its turret turning and
    /// pitching about the pivots of the bones its model gives and carrying its weapons, its
    /// death actions in its `combat`, the tags they give beside its kinds', and its detection's
    /// range in its `vision`.
    pub(crate) fn write(&self, writer: &mut SectionWriter, added: &TypeAdditions) {
        let unit = match self {
            Self::Unit(unit) => unit,
            Self::Leader(leader) => {
                if let Some(tags) = &leader.tags {
                    writer.section(tags);
                }
                return;
            }
            Self::Projectile { flight, unit } => {
                writer.section(flight);
                match unit {
                    Some(unit) => unit,
                    None => return,
                }
            }
        };
        if let Some(pools) = &unit.pools {
            writer.section(pools);
        }
        let mut tags = unit
            .tags
            .as_ref()
            .map_or_else(Vec::new, |tags| tags.0.clone());
        for tag in &added.tags {
            if !tags.contains(tag) {
                tags.push(tag.clone());
            }
        }
        if !tags.is_empty() {
            writer.section(&TypeTagsData(tags));
        }
        if !unit.stats.is_empty() {
            writer.section(&unit.stats);
        }
        if let Some(collision) = &unit.collision {
            writer.section(collision);
        }
        if let Some(variations) = &unit.variations {
            writer.section(variations);
        }
        let mut combat = unit.combat.clone();
        if !added.deaths.is_empty() {
            combat.get_or_insert_default().deaths = Some(added.deaths.clone());
        }
        if !added.pulses.is_empty() {
            combat.get_or_insert_default().pulses = Some(added.pulses.clone());
        }
        if !added.defenses.is_empty() {
            combat.get_or_insert_default().defenses = Some(added.defenses.clone());
        }
        if let Some(mine) = &added.mine {
            combat.get_or_insert_default().mine = Some(mine.clone());
        }
        if !added.responses.is_empty() {
            combat.get_or_insert_default().responses = Some(added.responses.clone());
        }
        if let Some(assists) = &added.assists {
            combat.get_or_insert_default().assists = Some(assists.clone());
        }
        if let Some(struck) = &added.struck {
            combat.get_or_insert_default().struck = Some(struck.clone());
        }
        if let Some(combat) = &combat {
            writer.patch::<CombatData>(combat);
        }
        if let Some(ImportedTurret {
            patch,
            slots,
            sweeps,
        }) = &unit.turret
        {
            let bones = added.bones.as_ref();
            let pivot = bones.and_then(|bones| bones.pivot);
            let pitch_pivot = bones.and_then(|bones| bones.pitch_pivot);
            let turret = TurretPatch {
                pivot,
                pitch: patch
                    .pitch
                    .map(|pitch| pitch.about(pitch_pivot.unwrap_or_default())),
                places: Self::places(*slots, &added.weapons, &added.weapon_slots),
                sweeps: Self::sweeps(*slots, *sweeps, &added.weapons, &added.weapon_slots),
                ..patch.clone()
            };
            writer.patch::<TurretData>(&turret);
        }
        if let Some(bounty) = &unit.bounty {
            writer.section(bounty);
        }
        if let Some(income) = &unit.income {
            writer.section(income);
        }
        if let Some(navigation) = &unit.navigation {
            writer.section(navigation);
        }
        if let Some(deck) = &unit.deck {
            writer.section(deck);
        }
        if unit.flattens {
            writer.section(&FlattensData(true));
        }
        if unit.trampled {
            writer.section(&TrampledUnitData);
        }
        if let Some(remains) = &unit.remains {
            writer.section(remains);
        }
        if let Some(crush) = &unit.crush {
            writer.section(crush);
        }
        if let Some(topple) = &unit.topple {
            writer.section(topple);
        }
        if let Some(railcar) = &unit.railcar {
            writer.section(railcar);
        }
        if let Some(undying) = &unit.undying {
            writer.section(undying);
        }
        if let Some(mover) = &unit.mover {
            writer.section(&mover.data());
        }
        if let Some(sortie) = &unit.sortie {
            writer.section(sortie);
        }
        if let Some(flight) = &unit.flight {
            writer.section(flight);
        }
        if let Some(wander) = &unit.wander {
            writer.section(wander);
        }
        if let Some(lifespan) = &unit.lifespan {
            writer.section(lifespan);
        }
        if let Some(vision) = &unit.vision {
            writer.section(&VisionData {
                detect: added.detect_range,
                detects: added.detects.clone(),
                spies: added.spies.clone(),
                ..vision.clone()
            });
        }
    }

    /// Whether it crushes.
    pub(crate) fn crushes(&self) -> bool {
        self.unit().is_some_and(|unit| unit.crush.is_some())
    }

    /// Whether it runs on a map's rails.
    pub(crate) fn rails(&self) -> bool {
        self.unit().is_some_and(|unit| unit.railcar.is_some())
    }

    /// Whether it deploys to attack.
    pub(crate) fn deploys(&self) -> bool {
        let combat = self.unit().and_then(|unit| unit.combat.as_ref());
        combat.is_some_and(|combat| combat.deploy.is_some())
    }

    /// Its mover, of a type whose locomotor drives as one.
    pub(crate) fn mover(&self) -> Option<&ImportedMover> {
        self.unit()?.mover.as_ref()
    }

    /// What its second life raises its most life by, of a type that lives twice.
    pub(crate) fn second_life(&self) -> Option<Num> {
        self.unit()?.second_life
    }

    /// Whether it leads its spawns, which carry out its orders and fight in its place.
    pub(crate) const fn leads(&self) -> bool {
        matches!(self, Self::Leader(_))
    }

    /// Its most life, of a type that lives.
    pub(crate) fn life(&self) -> Option<Num> {
        self.unit()?.life
    }

    /// Whether it is a fired projectile's type, which holds its flight alone.
    pub(crate) const fn is_projectile(&self) -> bool {
        matches!(self, Self::Projectile { .. })
    }

    /// Its armor, of a type that lives.
    pub(crate) fn armor(&self) -> Option<&DeclaredName> {
        self.unit()?.combat.as_ref()?.armor.as_ref()
    }

    /// The armors it takes by its tags, of a type that lives.
    pub(crate) fn tagged_armors(&self) -> &[TaggedArmorData] {
        let combat = self.unit().and_then(|unit| unit.combat.as_ref());
        combat
            .and_then(|combat| combat.armors.as_deref())
            .unwrap_or_default()
    }

    /// How far its body reaches from its unit's place along `x` and `z`, at `angle` degrees, as
    /// a map's load measures a placed box against its bounds, of a type that varies the farthest
    /// of its variations' along each; none for no body.
    pub(crate) fn reach(&self, angle: Num) -> Option<[Num; 2]> {
        let reach = |collision: &CollisionData| {
            let shape = collision.shape;
            if let Some(radius) = shape.circle_radius() {
                return [radius; 2];
            }
            let size = shape.box_size().expect("a shape is a circle or a box");
            let body = BodyBox::new(size, angle);
            body.expect("a box's size alone decides whether it is one")
                .extent()
        };
        let unit = self.unit()?;
        let varied = unit.variations.iter().flat_map(|variations| &variations.0);
        let bodies = unit
            .collision
            .iter()
            .chain(varied.map(|variation| &variation.collision));
        bodies
            .map(reach)
            .reduce(|far, reach| [0, 1].map(|axis| far[axis].max(reach[axis])))
    }

    /// Whether it flies, hovering or on wings.
    pub(crate) fn flies(&self) -> bool {
        self.unit().is_some_and(|unit| unit.flight.is_some())
    }

    /// Whether it flies on wings, as a jet and a delivery's transport do.
    pub(crate) fn flies_on_wings(&self) -> bool {
        let flight = self.unit().and_then(|unit| unit.flight);
        flight.and_then(|flight| flight.wings()).is_some()
    }

    /// Its sortie, of a jet an airfield parks.
    pub(crate) fn sortie(&self) -> Option<&SortieData> {
        self.unit()?.sortie.as_ref()
    }

    /// Whether its units walk: it drives, so it has a `move_speed`.
    pub(crate) fn walks(&self) -> bool {
        self.unit().is_some_and(|unit| unit.stats.walks())
    }

    /// Whether it has a body, a box or a circle, which a build places, of its own or of each
    /// variation.
    pub(crate) fn has_body(&self) -> bool {
        let body = |unit: &ImportedUnit| unit.collision.is_some() || unit.variations.is_some();
        self.unit().is_some_and(body)
    }

    /// Its speed in meters a second, when it drives.
    pub(crate) fn move_speed(&self) -> Option<Num> {
        let speed = self
            .unit()?
            .stats
            .value(&Stat::Engine(EngineStat::MoveSpeed));
        speed.map(|speed| speed.base)
    }
}

/// `value` exactly as a `Num`; an error for one that is not finite, or past what a `Num` holds.
fn num(value: f32) -> Result<Num, TypeError> {
    game_float::to_num(value).map_err(|_| TypeError::Number)
}

#[cfg(test)]
pub(crate) mod reach_in {
    use campfire_combat::CombatPatch;
    use campfire_stats::StatsData;

    use crate::zero_hour::types::imported_type::{ImportedType, ImportedUnit};

    impl ImportedType {
        /// The stats of a unit's type.
        pub(crate) fn stats(&self) -> &StatsData {
            &self.unit().expect("a unit's type").stats
        }

        /// Its parts, of a unit's type.
        pub(crate) fn into_unit(self) -> ImportedUnit {
            match self {
                Self::Unit(unit) => *unit,
                Self::Leader(_) | Self::Projectile { .. } => panic!("a unit's type"),
            }
        }

        /// The combat of a unit's type, of one that lives.
        pub(crate) fn combat(&self) -> Option<&CombatPatch> {
            self.unit()?.combat.as_ref()
        }
    }
}

#[cfg(test)]
mod tests;
