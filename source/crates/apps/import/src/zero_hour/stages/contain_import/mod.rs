use std::collections::BTreeMap;
use std::num::NonZeroU32;

use campfire_actions::{ActionKeys, ActionRange, RangeField, Targeting};
use campfire_codec::TomlTable;
use campfire_common::DeclaredName;
use campfire_interaction::{
    ChangeData, EnterActionData, EnterData, ExitPathData, FireData, PayloadData, RiderCount,
    RidesData, WorkData,
};
use campfire_math::{Num, Rounding};
use campfire_values::{
    FilterData, FilterTag, Number, Ranked, RelationSet, Scalar, Share, TagFilterData,
};

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::error::FloatError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::game_data_ini::GarrisonBonus;
use crate::zero_hour::format::ini::object_ini::geometry::Geometry;
use crate::zero_hour::format::ini::object_ini::ini_contain::{ContainClass, IniContain};
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_module::UpgradeEffect;
use crate::zero_hour::format::ini::object_ini::object_kinds::{ObjectKind, ObjectKinds};
use crate::zero_hour::format::ini::object_ini::set_condition::SetKind;
use crate::zero_hour::looks::axes;
use crate::zero_hour::looks::portable_structure;
use crate::zero_hour::loss::contain_drop_cause::ContainDropCause;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::ModifierSource;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::supply_import::DOCK_RANGE;
use crate::zero_hour::types::additions::Additions;
use crate::zero_hour::types::exit_bones::ExitBones;
use crate::zero_hour::types::import_names::{NamedType, ProjectileNames};
use crate::zero_hour::types::stores::Stores;

/// Zero Hour's transports, garrisons, heal containers and parachutes, of the unit types the
/// import makes (04-capabilities/interaction.md, A container says who rides;
/// 04-capabilities/combat.md, A container may let its riders fire; 04-capabilities/interaction.md,
/// A garrison's riders see from it; 04-capabilities/combat.md, A container's modifier holds on its
/// riders; 04-capabilities/interaction.md, A container may heal its riders whole): the entry the
/// containers name. It gives each type of a contain module it converts its `enter`, and each type
/// that walks and takes room of a transport its `rides`, as additions, gives
/// the mode the garrison's modifier of `GameData.ini`'s `GARRISONED` bonuses, and writes what it
/// drops to the losses.
#[derive(Debug, Default)]
pub(crate) struct ContainImport {
    pub(crate) entries: BTreeMap<DeclaredName, ActionKeys>,
}

/// What the containers are converted from: the game's rules, the names of the types the import
/// makes, and the hack of each hacker's type, by its name, which an Internet Center's riders work
/// (04-capabilities/interaction.md, A rider may work inside).
#[derive(Debug, Clone, Copy)]
pub(crate) struct ContainSources<'a, 'n> {
    pub(crate) rules: &'a ZeroHourRules,
    pub(crate) names: &'a ProjectileNames<'n>,
    pub(crate) hackers: &'a BTreeMap<DeclaredName, DeclaredName>,
}

/// A container's riders, of its object's `contain`, as `of` converts them: the import's riders,
/// the types whose additions hold their `rides`, and each one's kinds, which a container's
/// filters are tested on.
#[derive(Debug, Clone, Copy)]
struct RiderTypes<'a> {
    rides: &'a Additions,
    kinds: &'a [ObjectKinds],
}

impl ContainImport {
    /// The containers and the riders of the types of `sources`' names, by the names, the
    /// thresholds and the bonuses of its rules, a garrison's fire points those the additions of
    /// `stores` hold, each type's `enter` and `rides` given it there and the garrison's modifier
    /// to its modifiers; an error for a garrison's bonus that is no number the engine holds.
    pub(crate) fn of(
        sources: ContainSources<'_, '_>,
        stores: &mut Stores,
    ) -> Result<Self, ZeroHourError> {
        let ContainSources {
            rules,
            names,
            hackers,
        } = sources;
        let Stores {
            additions,
            modifiers,
            losses,
        } = stores;
        let types: Vec<NamedType<'_, '_>> = names.types().collect();
        let names = &rules.names;
        let mut import = Self::default();
        let mut kinds = Vec::new();
        for typed in &types {
            if typed.imported.is_projectile() {
                continue;
            }
            let room = u32::try_from(typed.object.transport_slots()).ok();
            let room = room.and_then(NonZeroU32::new);
            // A unit a parachute takes rides it though it does not walk, as `ParachuteContain`
            // takes its rider by its kinds alone, the supply drop zone's crate one of a room
            // (04-capabilities/interaction.md, A parachute is a flying container).
            let size = if typed.imported.walks() {
                room
            } else if typed.object.kinds().holds(ObjectKind::Parachutable) {
                Some(room.unwrap_or(NonZeroU32::MIN))
            } else {
                None
            };
            let Some(size) = size else {
                continue;
            };
            additions.type_mut(typed.name).rides = Some(RidesData { size });
            kinds.push(typed.object.kinds());
        }
        let mut by_object = BTreeMap::new();
        for typed in &types {
            by_object.insert(typed.object.name.as_str(), typed.name);
        }
        let riders = RiderTypes {
            rides: additions,
            kinds: &kinds,
        };
        let mut enters = BTreeMap::new();
        for typed in &types {
            let object = typed.object;
            let Some(contain) = object.contain() else {
                continue;
            };
            let points = additions
                .get(typed.name)
                .map(|added| &added.fire_points)
                .filter(|points| !points.is_empty());
            let mut drop = |cause| losses.drop(Dropped::of(&object.name, cause));
            // An Overlord's riders are its battle bunker's, which its upgrade makes inside it,
            // open once it holds the upgrade's tag (04-capabilities/interaction.md, A bunker is an
            // entry a tag opens).
            let bunker = (contain.class == ContainClass::Overlord)
                .then(|| {
                    object.upgrades().iter().find_map(|module| {
                        let carried = portable_structure::transport(rules, module)?;
                        let contain = carried.contain()?;
                        (!module.triggers.is_empty()).then_some((carried, contain, module))
                    })
                })
                .flatten();
            // An Overlord of no bunker holds its payload folded, and no rider of its own
            // (09-zero-hour.md, A payload's portable structure is a part of its carrier).
            if bunker.is_none() && portable_structure::payload(rules, object).is_some() {
                continue;
            }
            let carries = bunker.is_some();
            let (entered, contain, open) = match bunker {
                Some((carried, carried_contain, module)) => {
                    let tag = portable_structure::tag(module)?.expect("a module of a trigger");
                    let opened = FilterTag {
                        name: tag,
                        negated: false,
                    };
                    (carried, carried_contain, Some(TagFilterData::new([opened])))
                }
                None => (object, contain, None),
            };
            let mut enter = match Self::enter(entered, contain, rules, riders, points, &mut drop) {
                Ok(enter) => EnterData { open, ..enter },
                Err(cause) => {
                    drop(cause);
                    continue;
                }
            };
            // A container lets its riders out by its model's exit path, as `OpenContain`'s
            // `exitObjectViaDoor` does, but a garrison, a parachute and an Overlord, which send
            // them out their own way (04-capabilities/interaction.md, A rider leaves by its
            // container's exit path).
            let unboned = ExitBones::default();
            let bones = additions
                .get(typed.name)
                .map_or(&unboned, |added| &added.exit_bones);
            let own_way = matches!(
                contain.class,
                ContainClass::Garrison | ContainClass::Parachute
            );
            if !carries && !own_way {
                let paths = bones.paths(contain.exit_paths).unwrap_or_else(|| {
                    drop(ContainDropCause::ExitPaths);
                    &[]
                });
                let paths = paths.iter().map(|path| {
                    let [start, end] = Self::points(path)?[..] else {
                        unreachable!("a path converts its two points")
                    };
                    Some(ExitPathData {
                        start,
                        end,
                        when: None,
                    })
                });
                match paths.collect() {
                    Some(paths) => enter.exit_paths = paths,
                    None => drop(ContainDropCause::BadNumber),
                }
            }
            // A train's car lets its riders out to the side a script chose, if one did
            // (campaign.md, A car's side is a modifier).
            if object.railroad().is_some() && contain.class == ContainClass::Garrison {
                match Self::sides(object.geometry(), names) {
                    Some(paths) => enter.exit_paths = paths,
                    None => drop(ContainDropCause::BadNumber),
                }
            }
            // A container that heals its riders holds its heal on them, a modifier of its own
            // (04-capabilities/stats.md, A rider regenerates): a heal container's or a tunnel's
            // whole life over its time, which a heal container lives by (09-zero-hour.md, A
            // tunnel heals by its riders' modifier), and a transport's share a second, which it
            // may lose.
            let whole = enter.heals || (enter.network && contain.full_heal_ms > 0.0);
            let share = match (whole, contain.heal > 0.0) {
                (true, _) => Some(Self::full_heal(contain.full_heal_ms)),
                (false, true) => Some(game_float::to_num(contain.heal / 100.0).ok()),
                (false, false) => None,
            };
            if let Some(share) = share {
                let heal = share.and_then(|share| Self::rider_heal(typed.name, share, names));
                match heal {
                    Some((name, heal)) if enter.modifier.is_none() => {
                        modifiers.insert(ModifierSource::Heal, name.clone(), heal)?;
                        enter.modifier = Some(name);
                    }
                    _ if enter.heals => {
                        drop(ContainDropCause::BadNumber);
                        continue;
                    }
                    _ => drop(ContainDropCause::RiderHeal),
                }
            }
            // A transport whose riders fire by an upgrade lets its infantry fire while it holds
            // the upgrade's tag, as `PassengersFireUpgrade` does (04-capabilities/interaction.md, A
            // rider's fire follows its container's tags).
            let upgraded = object.upgrades().iter().find(|module| {
                module.effect == UpgradeEffect::PassengersFire && !module.triggers.is_empty()
            });
            if let Some(module) = upgraded.filter(|_| enter.fire == FireData::None) {
                let tag = portable_structure::fire_tag(module)?.expect("a module of a trigger");
                let tagged = |name: &DeclaredName| {
                    TagFilterData::new([FilterTag {
                        name: name.clone(),
                        negated: false,
                    }])
                };
                enter.fire = FireData::Center(tagged(&names.infantry));
                enter.fire_when = Some(tagged(&tag));
            }
            // A rider change holds the tag of its rider's weapon set, which its looks test too,
            // and falls once its rider got off (04-capabilities/interaction.md, A rider may change
            // its container; 04-capabilities/interaction.md, An empty container may fall).
            if contain.class == ContainClass::RiderChange {
                for change in &contain.changes {
                    let rider = by_object.get(change.object.as_str()).copied();
                    let rides = rider.filter(|&rider| {
                        riders
                            .rides
                            .get(rider)
                            .is_some_and(|added| added.rides.is_some())
                    });
                    let condition = change.weapon.filter(|condition| {
                        condition
                            .model_name()
                            .is_some_and(|model| model.eq_ignore_ascii_case(&change.model))
                    });
                    let (Some(rider), Some(condition)) = (rides, condition) else {
                        drop(ContainDropCause::RiderChange);
                        continue;
                    };
                    let tag = names.set_condition(SetKind::Weapon, condition).clone();
                    modifiers.insert(
                        ModifierSource::Rider,
                        tag.clone(),
                        ImportedModifier::tagged(&tag),
                    )?;
                    enter.changes.push(ChangeData {
                        unit: rider.declared().clone(),
                        modifier: tag,
                    });
                }
                let scuttle = game_time::of_duration(contain.scuttle_ms)
                    .ok()
                    .and_then(|ms| u32::try_from(ms).ok());
                let Some(scuttle) = scuttle else {
                    drop(ContainDropCause::BadNumber);
                    continue;
                };
                enter.scuttle_ms = Some(scuttle);
            }
            // An Internet Center's riders hack inside, each by its type's hack, as
            // `InternetHackContain` orders them to (04-capabilities/interaction.md, A rider may
            // work inside).
            if contain.class == ContainClass::InternetHack {
                let takes = |kinds: ObjectKinds| {
                    kinds.any_of(contain.allow.kinds) && !kinds.any_of(contain.forbid.kinds)
                };
                let working = types.iter().filter(|rider| takes(rider.object.kinds()));
                enter.work = working
                    .filter_map(|rider| {
                        let action = hackers.get(rider.name.declared())?;
                        Some(WorkData {
                            unit: rider.name.declared().clone(),
                            action: action.clone(),
                        })
                    })
                    .collect();
            }
            // A payload of no rider makes none, as `createPayload` counts up to it.
            let payload = contain.payload.as_ref();
            if let Some(payload) = payload.filter(|payload| payload.count > 0) {
                let fits = by_object
                    .get(payload.name.as_str())
                    .and_then(|&rider| Self::payload(&enter, rider, payload.count, riders));
                match fits {
                    Some(payload) => enter.payload = vec![payload],
                    None => drop(ContainDropCause::Payload),
                }
            }
            enters.insert(typed.name.clone(), enter);
        }
        if !enters.is_empty() {
            import.entries.insert(names.enter.clone(), Self::entry());
        }
        for (name, enter) in enters {
            additions.type_mut(&name).enter = Some(enter);
        }
        let garrison = Self::garrison(rules.game_data.garrison, names)
            .map_err(|_| ZeroHourError::GarrisonBonus)?;
        modifiers.insert(ModifierSource::Garrison, names.garrisoned.clone(), garrison)?;
        Ok(import)
    }

    /// The `enter` of `object`'s `contain`, its payload left out, by the names and the threshold
    /// of `rules`, which takes those of `riders` its kinds take, by tags that take each as its
    /// masks do (09-zero-hour.md, The import says who rides by tags, or drops the container), and
    /// fires from `points`, or from its place of none or of no enclosing (09-zero-hour.md, A
    /// garrison that encloses no rider fires from its place), each part it drops given to `drop`;
    /// the cause as an error for a contain module it does not convert.
    fn enter(
        object: &IniObject,
        contain: &IniContain,
        rules: &ZeroHourRules,
        riders: RiderTypes<'_>,
        points: Option<&Vec<[f32; 2]>>,
        drop: &mut impl FnMut(ContainDropCause),
    ) -> Result<EnterData, ContainDropCause> {
        let names = &rules.names;
        if let Some(cause) = Self::lost(contain.class) {
            return Err(cause);
        }
        let garrison = contain.class == ContainClass::Garrison;
        // A tunnel's riders are its player's network's, its capacity the game's for the network
        // (09-zero-hour.md, The network's capacity is its containers'); a parachute holds one
        // rider, as `ParachuteContain::isValidContainerFor` takes none past it.
        let network = contain.class == ContainClass::Tunnel;
        let parachute = contain.class == ContainClass::Parachute;
        let capacity = if network {
            Some(rules.game_data.tunnel_capacity)
        } else if parachute {
            Some(1)
        } else {
            u32::try_from(contain.capacity).ok()
        };
        let Some(capacity) = capacity.filter(|&room| room > 0) else {
            return Err(ContainDropCause::NoRoom);
        };
        let relations = match (garrison, contain.allies, contain.enemies, contain.neutral) {
            // A transport takes its own player's units alone, which are its allies.
            (false, true, _, _) | (true, true, true, true) => RelationSet::All,
            (true, true, false, false) => RelationSet::Allies,
            (true, false, false, true) => RelationSet::Neutrals,
            _ => return Err(ContainDropCause::Relations),
        };
        let mut forbid = contain.forbid;
        if garrison {
            forbid.kinds = forbid.kinds.with(ObjectKind::NoGarrison);
        }
        if contain.allow.unread || forbid.unread {
            return Err(ContainDropCause::Kinds);
        }
        let tags = names.kind_tags();
        let tagged = ObjectKinds::of(&tags.map(|(kind, _)| kind));
        let [allow, forbid] = [contain.allow.kinds, forbid.kinds];
        let takes = |kinds: ObjectKinds, allow: ObjectKinds, forbid: ObjectKinds| {
            kinds.any_of(allow) && !kinds.any_of(forbid)
        };
        // Every kind is a filter of no kind it takes, which the tags say whole.
        let allow_tagged = if allow == ObjectKinds::EVERY {
            allow
        } else {
            allow.intersection(tagged)
        };
        let forbid_tagged = forbid.intersection(tagged);
        let exact = riders
            .kinds
            .iter()
            .all(|&kinds| takes(kinds, allow, forbid) == takes(kinds, allow_tagged, forbid_tagged));
        if !exact {
            return Err(ContainDropCause::Kinds);
        }
        if !riders
            .kinds
            .iter()
            .any(|&kinds| takes(kinds, allow, forbid))
        {
            return Err(ContainDropCause::NoRider);
        }
        let refused = tags.iter().filter(|(kind, _)| forbid.holds(*kind));
        let refused: Vec<FilterTag> = refused
            .map(|(_, tag)| FilterTag {
                name: (*tag).clone(),
                negated: true,
            })
            .collect();
        // A container of every kind takes by the kinds it refuses alone.
        let every = (allow == ObjectKinds::EVERY).then(|| FilterData {
            relations,
            tags: refused.clone(),
        });
        let filters = tags
            .iter()
            .filter(|(kind, _)| allow != ObjectKinds::EVERY && allow.holds(*kind))
            .map(|(_, tag)| {
                let taken = FilterTag {
                    name: (*tag).clone(),
                    negated: false,
                };
                FilterData {
                    relations,
                    tags: [taken].into_iter().chain(refused.iter().cloned()).collect(),
                }
            })
            .chain(every);
        let share = |value: f32| game_float::to_share(value).ok_or(ContainDropCause::BadNumber);
        let damage = share(contain.damage)?;
        let lasts = object.kinds().holds(ObjectKind::GarrisonableUntilDestroyed);
        let full = (garrison && !lasts)
            .then(|| share(rules.game_data.really_damaged_threshold))
            .transpose()?
            .unwrap_or(Share::NONE);
        let exit_ms = game_time::of_duration(contain.exit_ms as f32)
            .ok()
            .and_then(|ms| u32::try_from(ms).ok())
            .ok_or(ContainDropCause::BadNumber)?;
        let every = || TagFilterData::new([]);
        let fire = match (garrison, contain.enclosing) {
            (false, _) if contain.fire => {
                let infantry = FilterTag {
                    name: names.infantry.clone(),
                    negated: false,
                };
                FireData::Center(TagFilterData::new([infantry]))
            }
            (false, _) => FireData::None,
            (true, true) => match points.map(|points| Self::points(points)) {
                Some(Some(points)) => FireData::Points(points),
                Some(None) => return Err(ContainDropCause::BadNumber),
                None => FireData::Center(every()),
            },
            (true, false) => {
                drop(ContainDropCause::StationPoints);
                FireData::Center(every())
            }
        };
        let heals = contain.class == ContainClass::Heal;
        Ok(EnterData {
            action: names.enter.clone(),
            capacity,
            // A transport counts its riders' slots, and every other container each rider, as
            // `OpenContain`'s `ContainMax` and `TunnelTracker`'s count do.
            counts: if garrison || heals || network || parachute {
                RiderCount::One
            } else {
                RiderCount::Size
            },
            riders: filters.collect(),
            exit_ms,
            damage,
            full,
            capture: garrison && !object.kinds().faction(),
            payload: Vec::new(),
            fire,
            fire_when: None,
            sight: garrison,
            modifier: garrison.then(|| names.garrisoned.clone()),
            open: None,
            assault: object
                .fight()
                .assault
                .map(|ratio| game_float::to_share(ratio).ok_or(ContainDropCause::BadNumber))
                .transpose()?,
            heals,
            network,
            changes: Vec::new(),
            // A parachute lets its rider out as it lands and goes once empty, as
            // `ParachuteContain::onCollide` does (04-capabilities/interaction.md, A parachute is a
            // flying container).
            scuttle_ms: parachute.then_some(0),
            work: Vec::new(),
            exit_paths: Vec::new(),
            lands: parachute,
        })
    }

    /// The entry of every container, which a rider runs from within the pathfinder's cell of its
    /// body (09-zero-hour.md, The import's entry reaches the pathfinder's cell), and which sets off
    /// the traps on it, as `OpenContain::addToContain` calls `checkAndDetonateBoobyTrap`
    /// (04-capabilities/actions.md, A booby trap goes off as its building is used).
    fn entry() -> ActionKeys {
        let range = RangeField::Range(ActionRange::meters(DOCK_RANGE));
        ActionKeys {
            range: Some(Ranked::One(range)),
            trips: true,
            ..ActionKeys::new(Targeting::Unit(vec![FilterData::all()]))
        }
    }

    /// Its entries' tables under `[actions]`.
    pub(crate) fn entry_tables(&self) -> impl Iterator<Item = (&DeclaredName, TomlTable)> {
        let section = EnterActionData::default();
        self.entries
            .iter()
            .map(move |(id, keys)| (id, keys.table(&section)))
    }

    /// The payload of `count` of the type `rider`, above 0, in a container of `enter`; none past
    /// its room or of a type that does not ride.
    fn payload(
        enter: &EnterData,
        rider: &TypeName,
        count: i32,
        riders: RiderTypes<'_>,
    ) -> Option<PayloadData> {
        let count = u32::try_from(count).ok()?;
        let size = riders.rides.get(rider)?.rides.as_ref()?.size.get();
        let each = match enter.counts {
            RiderCount::Size => size,
            RiderCount::One => 1,
        };
        let room = u64::from(each) * u64::from(count);
        (room <= u64::from(enter.capacity)).then(|| PayloadData {
            unit: rider.declared().clone(),
            count,
        })
    }

    /// The paths a car of `geometry` lets its riders out by on the side a script chose: along its
    /// length at four places, each from beside it to ten times its half width off, as
    /// `GarrisonContain::exitObjectViaDoor` draws a place of its length and walks a rider so far to
    /// its left, its frame's north, or its right; none past the engine's numbers.
    fn sides(geometry: Geometry, names: &RulesNames) -> Option<Vec<ExitPathData>> {
        let sides = names.evacuates.iter().zip([1.0, -1.0]);
        let paths = sides.flat_map(|(tag, side)| {
            [-0.75, 0.25, -0.25, 0.75].map(|along: f32| {
                let x = along * geometry.major;
                let y = |halves: f32| side * halves * geometry.minor;
                let [start, end] = Self::points(&[[x, y(1.25)], [x, y(10.0)]])?[..] else {
                    unreachable!("a path converts its two points")
                };
                let held = FilterTag {
                    name: tag.clone(),
                    negated: false,
                };
                Some(ExitPathData {
                    start,
                    end,
                    when: Some(TagFilterData::new([held])),
                })
            })
        });
        paths.collect()
    }

    /// The fire points `points`, the game's axes, on the engine's; none past what it holds.
    fn points(points: &[[f32; 2]]) -> Option<Vec<[Num; 2]>> {
        points
            .iter()
            .map(|&[x, y]| {
                let [x, y] = [x, y].map(|axis| game_float::to_num(axis).ok());
                axes::ground([x?, y?])
            })
            .collect()
    }

    /// Why a contain module of `class` is dropped; none for one the import converts.
    const fn lost(class: ContainClass) -> Option<ContainDropCause> {
        Some(match class {
            ContainClass::Transport
            | ContainClass::Garrison
            | ContainClass::Helix
            | ContainClass::Heal
            | ContainClass::Tunnel
            | ContainClass::RiderChange
            | ContainClass::InternetHack
            | ContainClass::Parachute => return None,
            ContainClass::Open => ContainDropCause::Open,
            ContainClass::Cave => ContainDropCause::Cave,
            ContainClass::RailedTransport => ContainDropCause::RailedTransport,
            ContainClass::MobNexus => ContainDropCause::MobNexus,
            ContainClass::Overlord => ContainDropCause::Overlord,
        })
    }

    /// The heal of the riders of the type of `name`, `share` of their most life a second, as
    /// `TransportContain::update` heals each its most life × its percent ÷ 100 a frame's share and
    /// `HealContain::doHeal` its most life over its time's frames, by its name, its type's, in
    /// `names`' stats; none for a name the engine does not hold.
    fn rider_heal(
        name: &TypeName,
        share: Num,
        names: &RulesNames,
    ) -> Option<(DeclaredName, ImportedModifier)> {
        let named = ImportName::of(name.declared().as_str().as_bytes()).suffixed("riders_heal");
        let heal =
            ImportedModifier::adding([(names.life_regen_share.clone(), Number::from(share))]);
        Some((named.ok()?, heal))
    }

    /// The share of a rider's most life a heal container of `full_heal_ms` heals a second, a whole
    /// life over the milliseconds of its frames; none for a time of no frame or past the game's.
    fn full_heal(full_heal_ms: f32) -> Option<Num> {
        let ms = game_time::of_duration(full_heal_ms).ok()?;
        let ms = i64::try_from(ms).ok().filter(|&ms| ms > 0)?;
        Num::ONE.checked_mul_div_int(1000, ms, Rounding::NearestEven)
    }

    /// The modifier of `bonus`: what it adds to the range and the damage of every weapon of a
    /// rider, its bonus less 1, and none of a bonus of 1, in `names`' stats.
    fn garrison(bonus: GarrisonBonus, names: &RulesNames) -> Result<ImportedModifier, FloatError> {
        let stats = [
            (&names.garrison_range, bonus.range),
            (&names.garrison_damage, bonus.damage),
        ];
        let mut added = BTreeMap::new();
        for (stat, factor) in stats {
            if let Some(value) = game_float::less_one(factor)? {
                added.insert(stat.clone(), Number::Value(Scalar::Decimal(value)));
            }
        }
        Ok(ImportedModifier::adding(added))
    }
}

#[cfg(test)]
mod tests;
