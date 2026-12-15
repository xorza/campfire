use std::collections::{BTreeMap, BTreeSet};
use std::num::{NonZeroI32, NonZeroU8};

use campfire_actions::{ActionKeys, Targeting};
use campfire_airfields::{RunEdge, RunOpenData};
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::Number;

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::creation_list_ini::CreationNugget;
use crate::zero_hour::format::ini::deliver_payload_ini::IniDeliverPayload;
use crate::zero_hour::format::ini::object_ini::ini_contain::ContainClass;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::set_condition::SetConditions;
use crate::zero_hour::format::ini::weapon_ini::ShotDelay;
use crate::zero_hour::looks::object_flight::ObjectFlight;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::combat_import::CombatImport;
use crate::zero_hour::stages::production_import::bomb_end::{BombEnd, EndDoes};
use crate::zero_hour::stages::production_import::power_strike::{
    StrafeShot, StrikeDive, StrikeDrop, StrikeMissile, StrikeParadrop, StrikeRun, StrikeStrafe,
    StrikeTransport,
};
use crate::zero_hour::stages::production_import::{ImportedAction, MadeSection};
use crate::zero_hour::types::additions::Additions;
use crate::zero_hour::types::import_names::{PlannedType, ProductionNames};

/// A list of a strike power as its conversion plans it, before it types anything: a run of each
/// of its `DeliverPayload` nuggets, in their order, as `ObjectCreationList::create` runs each
/// nugget (09-zero-hour.md, A strike power is a cast of a run).
#[derive(Debug)]
pub(crate) struct StrikeList<'r> {
    runs: Vec<PlannedRun<'r>>,
}

/// Where a strike's list is made and aimed: the play area's edge its runs enter at, and how far
/// their aim moves to ground their riders may stand on at most, none for none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StrikeAim {
    pub(crate) edge: RunEdge,
    pub(crate) open_within: Option<Num>,
}

/// A run of a strike's list as its conversion plans it: the run, its drop's id, its transport's
/// type, what its drops deliver, its strafe's action, whose id its run's dive holds, and what it
/// loses.
#[derive(Debug)]
struct PlannedRun<'r> {
    run: StrikeRun,
    drop: DeclaredName,
    flier: PlannedType<'r>,
    payload: PlannedPayload<'r>,
    shot: Option<StrafeShot>,
    losses: Vec<PowerDropCause>,
}

/// A run's dive as its conversion plans it: the dive, and its strafe's action, of a dive that
/// strafes.
#[derive(Debug)]
struct PlannedDive {
    dive: StrikeDive,
    shot: Option<StrafeShot>,
}

/// The ids of a run's actions: its drop's and its strafe's.
#[derive(Debug)]
struct RunActions {
    drop: DeclaredName,
    strafe: DeclaredName,
}

/// What a run's drop delivers, as its conversion plans it: a bomb, its drop action, its falling
/// projectile type and what it does as it dies beside its death weapons, if anything; a rider in a parachute, its drop
/// action and the types of both; or missiles, its drop action and their projectile type.
#[derive(Debug)]
enum PlannedPayload<'r> {
    Bomb {
        drop: StrikeDrop,
        falls: PlannedType<'r>,
        end: Option<Box<BombEnd<'r>>>,
    },
    Parachute {
        drop: StrikeParadrop,
        rider: PlannedType<'r>,
        parachute: PlannedType<'r>,
    },
    Missile {
        drop: StrikeMissile,
        missile: PlannedType<'r>,
    },
}

/// A strike's list once its types are made: its runs, the actions they deliver by, their drops
/// and their bombs' deaths, by their ids, the modifiers its areas apply, by their names, and what
/// it loses.
#[derive(Debug, Default)]
pub(crate) struct StrikeMade {
    pub(crate) runs: Vec<StrikeRun>,
    pub(crate) actions: BTreeMap<DeclaredName, ImportedAction>,
    pub(crate) modifiers: BTreeMap<DeclaredName, ImportedModifier>,
    pub(crate) losses: BTreeSet<PowerDropCause>,
}

impl<'r> StrikeList<'r> {
    /// The list `list` of `rules`, made and aimed at `aim`, each nugget a run of a transport that
    /// flies on wings and drops one payload, as `PlannedRun::of` converts it, its
    /// drop's id `drop_<list>` and its strafe's `strafe_<list>`, `drop<n>_<list>` and
    /// `strafe<n>_<list>` for its `n`th nugget past the first. The cause as an error for a list
    /// it does not convert.
    pub(crate) fn plan(
        rules: &'r ZeroHourRules,
        list: &str,
        aim: StrikeAim,
    ) -> Result<Self, PowerDropCause> {
        let nuggets = rules.creation_lists.lists().get(list);
        let nuggets = nuggets.filter(|nuggets| !nuggets.is_empty());
        let nuggets = nuggets.ok_or(PowerDropCause::NoDelivery)?;
        let runs = nuggets.iter().enumerate().map(|(at, nugget)| {
            let CreationNugget::Deliver(deliver) = nugget else {
                return Err(PowerDropCause::NoDelivery);
            };
            let id = |kind: &str| {
                let kind = match at {
                    0 => kind.to_owned(),
                    at => format!("{kind}{}", at + 1),
                };
                let id = ImportName::latin(list).id(&kind);
                id.map_err(|_| PowerDropCause::LongName)
            };
            let actions = RunActions {
                drop: id("drop")?,
                strafe: id("strafe")?,
            };
            PlannedRun::of(rules, deliver, actions, aim)
        });
        Ok(Self {
            runs: runs.collect::<Result<_, _>>()?,
        })
    }

    /// Makes its transports', its bombs' and their gases', mines' and areas', its riders', its
    /// parachutes' and its missiles' types in `names`, writes each area's section and gives each
    /// bomb of an end its death action in `additions`, once, and the modifier `emp` of `rules`
    /// to its areas; `Transport`, `Bomb`, `Payload` or `Missile` for one that another object took
    /// the name of, a bomb, a gas or a missile another stage typed as a unit, which flies as none,
    /// an area another typed as a projectile, a rider another typed as a projectile, or a
    /// parachute another typed as no flier.
    pub(crate) fn typed(
        self,
        (names, rules): (&mut ProductionNames<'r>, &RulesNames),
        additions: &mut Additions,
    ) -> Result<StrikeMade, PowerDropCause> {
        let mut typed = StrikeMade::default();
        for planned in self.runs {
            let made = match planned.payload {
                PlannedPayload::Bomb { drop, falls, end } => {
                    let fell = names.admit(falls).map_err(|_| PowerDropCause::Bomb)?;
                    if !fell.imported.is_projectile() {
                        return Err(PowerDropCause::Bomb);
                    }
                    let bomb = fell.name.clone();
                    if let Some(BombEnd { death, does }) = end.map(|end| *end) {
                        let made = match does {
                            EndDoes::Gas { action, falls } => {
                                let fell = names.admit(falls);
                                let fell = fell.map_err(|_| PowerDropCause::Bomb)?;
                                if !fell.imported.is_projectile() {
                                    return Err(PowerDropCause::Bomb);
                                }
                                MadeSection::Gas(action)
                            }
                            EndDoes::Field { laid, mine } => {
                                names.admit(mine).map_err(|_| PowerDropCause::Bomb)?;
                                MadeSection::Field(laid)
                            }
                            EndDoes::Disable { area, unit } => {
                                let landed = names.admit(unit);
                                let landed = landed.map_err(|_| PowerDropCause::Bomb)?;
                                if landed.imported.is_projectile() {
                                    return Err(PowerDropCause::Bomb);
                                }
                                let landed = landed.name.clone();
                                additions.type_mut(&landed).area = Some(area.write);
                                (typed.modifiers.entry(rules.emp.clone()))
                                    .or_insert_with(|| ImportedModifier::tagged(&rules.disabled));
                                MadeSection::Disable(area.landing)
                            }
                        };
                        let deaths = &mut additions.type_mut(&bomb).deaths;
                        if !deaths.contains(&death) {
                            deaths.push(death.clone());
                        }
                        let action = ImportedAction {
                            keys: ActionKeys::new(Targeting::None),
                            made,
                        };
                        typed.actions.insert(death, action);
                    }
                    MadeSection::Drop(drop)
                }
                PlannedPayload::Parachute {
                    drop,
                    rider,
                    parachute,
                } => {
                    let rode = names.admit(rider).map_err(|_| PowerDropCause::Payload)?;
                    if rode.imported.is_projectile() {
                        return Err(PowerDropCause::Payload);
                    }
                    let sank = names.admit(parachute);
                    let sank = sank.map_err(|_| PowerDropCause::Payload)?;
                    if sank.imported.is_projectile() || !sank.imported.flies() {
                        return Err(PowerDropCause::Payload);
                    }
                    MadeSection::Paradrop(drop)
                }
                PlannedPayload::Missile { drop, missile } => {
                    let flew = names.admit(missile).map_err(|_| PowerDropCause::Missile)?;
                    if !flew.imported.is_projectile() {
                        return Err(PowerDropCause::Missile);
                    }
                    MadeSection::Missile(drop)
                }
            };
            names
                .admit(planned.flier)
                .map_err(|_| PowerDropCause::Transport)?;
            let action = ImportedAction {
                keys: ActionKeys::new(Targeting::Point),
                made,
            };
            typed.actions.insert(planned.drop, action);
            let strafe = planned
                .run
                .dive
                .as_ref()
                .and_then(|dive| dive.strafe.as_ref());
            if let Some((strafe, shot)) = strafe.zip(planned.shot) {
                let action = ImportedAction {
                    keys: ActionKeys::new(Targeting::Point),
                    made: MadeSection::Strafe(shot),
                };
                typed.actions.insert(strafe.action.clone(), action);
            }
            typed.runs.push(planned.run);
            typed.losses.extend(planned.losses);
        }
        Ok(typed)
    }
}

impl<'r> PlannedRun<'r> {
    /// The run of `deliver`, of `rules`, made and aimed at `aim`, whose drop action is
    /// `drop`: of one payload, of bombs as `PlannedPayload::bomb` plans them, or in a parachute as
    /// `PlannedPayload::parachute` does, a drop for each item; or of visible items alone, as
    /// `PlannedPayload::missile` plans them; and its dive, as `PlannedRun::dive` plans it. Its
    /// losses: a drop's offset and variance, a transport that starts below its height or speed,
    /// its strafe's effect, and its payload's. `Payload` for a nugget of both, of other payloads,
    /// or of contained items that take the transport's velocity.
    fn of(
        rules: &'r ZeroHourRules,
        deliver: &IniDeliverPayload,
        actions: RunActions,
        aim: StrikeAim,
    ) -> Result<Self, PowerDropCause> {
        let RunActions { drop, strafe } = actions;
        let transport = deliver.transport.as_deref();
        let transport = transport.and_then(|name| rules.objects.named(name));
        let transport = transport.ok_or(PowerDropCause::Transport)?;
        let door_ms = transport
            .fight()
            .delivery
            .ok_or(PowerDropCause::Transport)?;
        let planned_dive = Self::dive(rules, deliver, transport, strafe)?;
        let visible = deliver.visible_payload.is_some() || deliver.visible_per_drop > 0;
        let mut losses = Vec::new();
        let (planned, count) = match (deliver.payloads.as_slice(), visible) {
            ([], true) if deliver.container.is_none() => {
                let planned = PlannedPayload::missile(rules, deliver, &mut losses)?;
                (planned, deliver.visible_bones / deliver.visible_per_drop)
            }
            ([payload], false) if !deliver.inherits_velocity => {
                let planned = match deliver.container.as_deref() {
                    Some(container) => PlannedPayload::parachute(
                        rules,
                        deliver,
                        &payload.object,
                        container,
                        &mut losses,
                    )?,
                    None => PlannedPayload::bomb(rules, &payload.object, &mut losses)?,
                };
                (planned, payload.count)
            }
            _ => return Err(PowerDropCause::Payload),
        };
        // A run's aim moves to ground its riders may stand on, so a run of none keeps it
        // (09-zero-hour.md, A power's aim moves to passable ground).
        let open = match (&planned, aim.open_within) {
            (PlannedPayload::Parachute { rider, .. }, Some(within)) => Some(RunOpenData {
                within,
                unit_type: rider.name().declared().clone(),
            }),
            (_, Some(_)) => {
                losses.push(PowerDropCause::OpenAim);
                None
            }
            (_, None) => None,
        };
        let flier = PlannedType::of(transport, rules).map_err(|_| PowerDropCause::Transport)?;
        if !flier.imported().flies_on_wings() {
            return Err(PowerDropCause::Transport);
        }
        let transport = StrikeTransport {
            unit_type: flier.name().declared().clone(),
            door_ms,
            drop: drop.clone(),
        };
        let mut run = StrikeRun::of(deliver, count, transport, aim.edge)?;
        run.open = open;
        let shot = planned_dive.and_then(|planned| {
            run.dive = Some(planned.dive);
            planned.shot
        });
        if deliver.drop_offset != [0.0; 3] || deliver.drop_variance != [0.0; 3] {
            losses.push(PowerDropCause::DropScatter);
        }
        if !deliver.starts_at_height || !deliver.starts_at_speed {
            losses.push(PowerDropCause::Start);
        }
        if deliver.strafe_effect && shot.is_some() {
            losses.push(PowerDropCause::StrafeEffect);
        }
        Ok(Self {
            run,
            drop,
            flier,
            payload: planned,
            shot,
            losses,
        })
    }

    /// The meters a strafe walks along its transport's heading over its dive: `100 × (1 − 0.33)`,
    /// as `DeliverPayloadAIUpdate::update` scales its heading by the dive's share and 100, then
    /// takes 0.33 of it back, whatever its `StrafeLength`; its `f32` steps round each axis at a
    /// millionth of a meter, which the closed form leaves out.
    const STRAFE_WALK: Num = Num::int(67);

    /// The dive of `deliver`, none of a `DiveStartDistance` of none, as `DeliverPayloadAIUpdate`
    /// starts a transport past its dive then: from that distance to `DiveEndDistance`, and, of a
    /// `StrafingWeaponSlot`, a strafe `strafe` of the weapon `transport`'s weapon set of no
    /// condition holds there, a detonation of its attack every delay between its shots, walking
    /// `100 × (1 − 0.33)` along its heading, the length `DeliverPayloadAIUpdate::update` walks its
    /// strafe point whatever its `StrafeLength` (04-capabilities/airfields.md, A run may dive and
    /// strafe). `Strafe` for a dive that does not end within its start, a slot of no weapon, or a
    /// weapon of no file, of a clip, of a random delay, or of no attack the import makes;
    /// `StrikeNumber` for a distance the engine does not hold.
    fn dive(
        rules: &ZeroHourRules,
        deliver: &IniDeliverPayload,
        transport: &IniObject,
        strafe: DeclaredName,
    ) -> Result<Option<PlannedDive>, PowerDropCause> {
        let [start, end] = deliver.dive;
        if start <= 0.0 {
            return Ok(None);
        }
        let distance = |value: f32| {
            let value = game_float::to_num(value)
                .ok()
                .filter(|&value| value >= Num::ZERO);
            value.ok_or(PowerDropCause::StrikeNumber)
        };
        let [start, end] = [distance(start)?, distance(end)?];
        if end >= start {
            return Err(PowerDropCause::Strafe);
        }
        let Some(slot) = deliver.strafe_slot else {
            let dive = StrikeDive {
                start,
                end,
                strafe: None,
            };
            return Ok(Some(PlannedDive { dive, shot: None }));
        };
        let mut sets = transport.fight().weapon_sets.iter();
        let plain = sets.find(|set| set.conditions == SetConditions::NONE);
        let named = plain.and_then(|set| set.weapons[slot.index()].as_deref());
        let payload = named.ok_or(PowerDropCause::Strafe)?;
        let weapon = rules.weapons.get(payload).ok_or(PowerDropCause::Strafe)?;
        let ShotDelay::Fixed(every_ms) = weapon.delay else {
            return Err(PowerDropCause::Strafe);
        };
        if weapon.clip_size > 0 {
            return Err(PowerDropCause::Strafe);
        }
        let every_ms = game_time::of_ms(every_ms).map_err(|_| PowerDropCause::Strafe)?;
        let every_ms = i64::try_from(every_ms).expect("a time of an `Int` of frames fits");
        let id = CombatImport::payload_id(payload, rules).ok_or(PowerDropCause::Strafe)?;
        let dive = StrikeDive {
            start,
            end,
            strafe: Some(StrikeStrafe {
                action: strafe,
                every_ms: Number::from(every_ms),
                length: Self::STRAFE_WALK,
            }),
        };
        let shot = StrafeShot {
            weapon: id,
            payload: payload.to_owned(),
        };
        Ok(Some(PlannedDive {
            dive,
            shot: Some(shot),
        }))
    }
}

impl<'r> PlannedPayload<'r> {
    /// The bombs `object` of `rules`, which fall by themselves and fire a weapon as they die, or
    /// do what `BombEnd::of` converts, or both, each of the bomb's projectile type; `losses` takes
    /// a bomb's height that counts structures, its homing and its end's losses. `Bomb` for an
    /// object it does not drop.
    fn bomb(
        rules: &'r ZeroHourRules,
        object: &str,
        losses: &mut Vec<PowerDropCause>,
    ) -> Result<Self, PowerDropCause> {
        let bomb = rules.objects.named(object).ok_or(PowerDropCause::Bomb)?;
        let end = BombEnd::of(bomb, rules, losses)?.map(Box::new);
        if bomb.death_weapons().is_empty() && end.is_none() {
            return Err(PowerDropCause::Bomb);
        }
        let fall = StrikeDrop::fall(bomb, rules.game_data.gravity)?;
        let falls = PlannedType::projectile(bomb, fall, rules);
        let falls = falls.map_err(|_| PowerDropCause::Bomb)?;
        if bomb.height_die().is_some_and(|die| die.counts_structures) {
            losses.push(PowerDropCause::StructureHeight);
        }
        if bomb.homes() {
            losses.push(PowerDropCause::BombHoming);
        }
        Ok(Self::Bomb {
            drop: StrikeDrop {
                bomb: falls.name().declared().clone(),
            },
            falls,
            end,
        })
    }

    /// The rider `object` of `rules`, each in a new `container` of a `ParachuteContain`, which
    /// sinks to the run's target of `deliver`'s `ParachuteDirectly`, as `DeliverPayloadNugget` puts
    /// each item in a new `PutInContainer` object (04-capabilities/interaction.md, A parachute is a
    /// flying container); `losses` takes its free fall and its drift. `Payload` for another
    /// container, or an object of no unit type.
    fn parachute(
        rules: &'r ZeroHourRules,
        deliver: &IniDeliverPayload,
        object: &str,
        container: &str,
        losses: &mut Vec<PowerDropCause>,
    ) -> Result<Self, PowerDropCause> {
        let rider = rules.objects.named(object).ok_or(PowerDropCause::Payload)?;
        let container = rules.objects.named(container);
        let container = container.ok_or(PowerDropCause::Payload)?;
        let contain = container
            .contain()
            .filter(|contain| contain.class == ContainClass::Parachute);
        let contain = contain.ok_or(PowerDropCause::Payload)?;
        let rider = PlannedType::of(rider, rules).map_err(|_| PowerDropCause::Payload)?;
        let parachute = PlannedType::of(container, rules);
        let parachute = parachute.map_err(|_| PowerDropCause::Payload)?;
        if contain.open_dist > 0.0 {
            losses.push(PowerDropCause::FreeFall);
        }
        if !deliver.parachute_directly {
            losses.push(PowerDropCause::Drift);
        }
        Ok(Self::Parachute {
            drop: StrikeParadrop {
                rider: rider.name().declared().clone(),
                parachute: parachute.name().declared().clone(),
                directly: deliver.parachute_directly,
            },
            rider,
            parachute,
        })
    }

    /// The visible items of `deliver`, of `rules`: missiles of `VisiblePayloadTemplateName`,
    /// `VisibleItemsDroppedPerInterval` a drop, which divides `VisibleNumBones`, each of the
    /// projectile type its object flies as the weapon `VisiblePayloadWeaponTemplate` fires it,
    /// whose end sets off that weapon's attack, as `DeliverPayloadAIUpdate` fires each at its
    /// target (09-zero-hour.md, A visible payload is the drop's missiles); `losses` takes the bones
    /// they leave from, and the transport's velocity they take. `StrikeNumber` for a count of none
    /// a drop, of more than 255, or that does not divide the count of bones; `Missile` for an
    /// object of no file or that flies as no projectile, or a weapon of no file or that its missile
    /// does not set off.
    fn missile(
        rules: &'r ZeroHourRules,
        deliver: &IniDeliverPayload,
        losses: &mut Vec<PowerDropCause>,
    ) -> Result<Self, PowerDropCause> {
        let per_drop = u8::try_from(deliver.visible_per_drop).ok();
        let per_drop = per_drop.and_then(NonZeroU8::new);
        let per_drop = per_drop.ok_or(PowerDropCause::StrikeNumber)?;
        let bones = deliver.visible_bones;
        let per = NonZeroI32::from(per_drop).get();
        if bones <= 0 || bones % per != 0 {
            return Err(PowerDropCause::StrikeNumber);
        }
        let object = deliver.visible_payload.as_deref();
        let object = object.and_then(|name| rules.objects.named(name));
        let object = object.ok_or(PowerDropCause::Missile)?;
        let payload = deliver.visible_weapon.as_deref();
        let payload = payload.ok_or(PowerDropCause::Missile)?;
        let weapon = rules.weapons.get(payload).ok_or(PowerDropCause::Missile)?;
        let flight = ObjectFlight::of(object, &rules.locomotors);
        let flight = flight.ok_or(PowerDropCause::Missile)?;
        let gravity = rules.game_data.gravity;
        let projectile = flight.projectile(weapon, object, &rules.names, gravity);
        let projectile = projectile.map_err(|_| PowerDropCause::Missile)?;
        let id = CombatImport::payload_id(payload, rules).ok_or(PowerDropCause::Missile)?;
        let missile = PlannedType::projectile(object, projectile, rules);
        let missile = missile.map_err(|_| PowerDropCause::Missile)?;
        if deliver.visible_bone.is_some() {
            losses.push(PowerDropCause::Bones);
        }
        if deliver.inherits_velocity {
            losses.push(PowerDropCause::Inherited);
        }
        let drop = StrikeMissile {
            missile: missile.name().declared().clone(),
            count: per_drop,
            weapon: id,
            payload: payload.to_owned(),
        };
        Ok(Self::Missile { drop, missile })
    }
}
