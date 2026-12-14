use std::collections::{BTreeMap, BTreeSet};
use std::num::{NonZeroI32, NonZeroU8};

use campfire_actions::{ActionKeys, Targeting};
use campfire_airfields::RunEdge;
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::Number;

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::creation_list_ini::{Creation, CreationNugget, Disposition};
use crate::zero_hour::format::ini::death_type::DeathTypes;
use crate::zero_hour::format::ini::deliver_payload_ini::IniDeliverPayload;
use crate::zero_hour::format::ini::object_ini::ini_contain::ContainClass;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::set_condition::SetConditions;
use crate::zero_hour::format::ini::weapon_ini::ShotDelay;
use crate::zero_hour::looks::object_flight::ObjectFlight;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::combat_import::CombatImport;
use crate::zero_hour::stages::laid_field::LaidField;
use crate::zero_hour::stages::production_import::power_strike::{
    StrafeShot, StrikeDive, StrikeDrop, StrikeGas, StrikeMissile, StrikeParadrop, StrikeRun,
    StrikeStrafe, StrikeTransport,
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
/// projectile type and the gas it makes as it dies, if any; a rider in a parachute, its drop
/// action and the types of both; or missiles, its drop action and their projectile type.
#[derive(Debug)]
enum PlannedPayload<'r> {
    Bomb {
        drop: StrikeDrop,
        falls: PlannedType<'r>,
        gas: Option<PlannedGas<'r>>,
        field: Option<Box<PlannedField<'r>>>,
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

/// What a strike's bomb makes as it dies, as its conversion plans it: the death action of its
/// bomb by its id, which delivers the gas, and the gas's falling projectile type.
#[derive(Debug)]
struct PlannedGas<'r> {
    death: DeclaredName,
    action: StrikeGas,
    falls: PlannedType<'r>,
}

/// The field a strike's bomb lays as it dies, as its conversion plans it: the death action of its
/// bomb by its id, which lays it, the field, and its mine's type.
#[derive(Debug)]
struct PlannedField<'r> {
    death: DeclaredName,
    laid: LaidField,
    mine: PlannedType<'r>,
}

/// A strike's list once its types are made: its runs, the actions they deliver by, their drops
/// and their bombs' deaths, by their ids, and what it loses.
#[derive(Debug, Default)]
pub(crate) struct StrikeMade {
    pub(crate) runs: Vec<StrikeRun>,
    pub(crate) actions: BTreeMap<DeclaredName, ImportedAction>,
    pub(crate) losses: BTreeSet<PowerDropCause>,
}

impl<'r> StrikeList<'r> {
    /// The list `list` of `rules`, made at the play area's `edge`, each nugget a run of a
    /// transport that flies on wings and drops one payload, as `PlannedRun::of` converts it, its
    /// drop's id `drop_<list>` and its strafe's `strafe_<list>`, `drop<n>_<list>` and
    /// `strafe<n>_<list>` for its `n`th nugget past the first. The cause as an error for a list
    /// it does not convert.
    pub(crate) fn plan(
        rules: &'r ZeroHourRules,
        list: &str,
        edge: RunEdge,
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
            PlannedRun::of(rules, deliver, actions, edge)
        });
        Ok(Self {
            runs: runs.collect::<Result<_, _>>()?,
        })
    }

    /// Makes its transports', its bombs' and their gases' and mines', its riders', its parachutes'
    /// and its missiles' types in `names`, and gives each bomb of a gas or a field its death
    /// action in `additions`, once; `Transport`, `Bomb`, `Payload` or `Missile` for one that
    /// another object took the name of, a bomb, a gas or a missile another stage typed as a unit,
    /// which flies as none, a rider another typed as a projectile, or a parachute another typed as
    /// no flier.
    pub(crate) fn typed(
        self,
        names: &mut ProductionNames<'r>,
        additions: &mut Additions,
    ) -> Result<StrikeMade, PowerDropCause> {
        let mut typed = StrikeMade::default();
        for planned in self.runs {
            let made = match planned.payload {
                PlannedPayload::Bomb {
                    drop,
                    falls,
                    gas,
                    field,
                } => {
                    let fell = names.admit(falls).map_err(|_| PowerDropCause::Bomb)?;
                    if !fell.imported.is_projectile() {
                        return Err(PowerDropCause::Bomb);
                    }
                    let bomb = fell.name.clone();
                    if let Some(gas) = gas {
                        let fell = names.admit(gas.falls).map_err(|_| PowerDropCause::Bomb)?;
                        if !fell.imported.is_projectile() {
                            return Err(PowerDropCause::Bomb);
                        }
                        let deaths = &mut additions.type_mut(&bomb).deaths;
                        if !deaths.contains(&gas.death) {
                            deaths.push(gas.death.clone());
                        }
                        let action = ImportedAction {
                            keys: ActionKeys::new(Targeting::None),
                            made: MadeSection::Gas(gas.action),
                        };
                        typed.actions.insert(gas.death, action);
                    }
                    if let Some(field) = field.map(|field| *field) {
                        names.admit(field.mine).map_err(|_| PowerDropCause::Bomb)?;
                        let deaths = &mut additions.type_mut(&bomb).deaths;
                        if !deaths.contains(&field.death) {
                            deaths.push(field.death.clone());
                        }
                        let action = ImportedAction {
                            keys: ActionKeys::new(Targeting::None),
                            made: MadeSection::Field(field.laid),
                        };
                        typed.actions.insert(field.death, action);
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
    /// The run of `deliver`, of `rules`, made at the play area's `edge`, whose drop action is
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
        edge: RunEdge,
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
        let flier = PlannedType::of(transport, rules).map_err(|_| PowerDropCause::Transport)?;
        if !flier.imported().flies_on_wings() {
            return Err(PowerDropCause::Transport);
        }
        let transport = StrikeTransport {
            unit_type: flier.name().declared().clone(),
            door_ms,
            drop: drop.clone(),
        };
        let mut run = StrikeRun::of(deliver, count, transport, edge)?;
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
    /// The bombs `object` of `rules`, which fall by themselves and fire a weapon as they die, make
    /// a gas that does as `PlannedGas::of` converts it, or lay a field as `PlannedField::of` does,
    /// each of the bomb's projectile type; `losses` takes a bomb's height that counts structures,
    /// its homing and its gas's and its field's losses.
    /// `Bomb` for an object it does not drop.
    fn bomb(
        rules: &'r ZeroHourRules,
        object: &str,
        losses: &mut Vec<PowerDropCause>,
    ) -> Result<Self, PowerDropCause> {
        let bomb = rules.objects.named(object).ok_or(PowerDropCause::Bomb)?;
        let gas = PlannedGas::of(bomb, rules, losses)?;
        let field = PlannedField::of(bomb, rules, losses)?.map(Box::new);
        if bomb.death_weapons().is_empty() && gas.is_none() && field.is_none() {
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
            gas,
            field,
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

impl<'r> PlannedGas<'r> {
    /// The gas `bomb`, of `rules`, makes as it dies, none of no `CreateObjectDie`: of one module,
    /// of every death, level and status, whose list makes one object `LIKE_EXISTING`, where the
    /// bomb dies and at rest, that falls by itself and fires a weapon as it dies, as
    /// `OCL_DaisyCutterExplode` makes the Daisy Cutter's gas, its death action's id
    /// `death_<list>`; `losses` takes the debris the list throws, and the gas's height that
    /// counts structures. `Bomb` for a bomb that makes other than that as it dies.
    fn of(
        bomb: &IniObject,
        rules: &'r ZeroHourRules,
        losses: &mut Vec<PowerDropCause>,
    ) -> Result<Option<Self>, PowerDropCause> {
        let [die] = bomb.create_dies() else {
            return if bomb.create_dies().is_empty() {
                Ok(None)
            } else {
                Err(PowerDropCause::Bomb)
            };
        };
        let list = die.list.as_deref().ok_or(PowerDropCause::Bomb)?;
        if die.deaths != DeathTypes::ALL || die.filtered {
            return Err(PowerDropCause::Bomb);
        }
        let nuggets = rules.creation_lists.lists().get(list);
        let nuggets = nuggets.ok_or(PowerDropCause::Bomb)?;
        let mut made = None;
        for nugget in nuggets {
            match nugget {
                CreationNugget::Objects(creation) if made.is_none() => made = Some(creation),
                CreationNugget::Debris(_) => losses.push(PowerDropCause::Debris),
                CreationNugget::Objects(_)
                | CreationNugget::Deliver(_)
                | CreationNugget::Attack(_)
                | CreationNugget::FireWeapon(_)
                | CreationNugget::Other(_) => return Err(PowerDropCause::Bomb),
            }
        }
        let like_existing = Disposition {
            like_existing: true,
            ..Disposition::default()
        };
        let gas = made.filter(|made| {
            made.offset == [0.0; 3]
                && made.count == 1
                && made.disposition == like_existing
                && !made.inside
        });
        let Some(Creation { names, .. }) = gas else {
            return Err(PowerDropCause::Bomb);
        };
        let [gas] = names.as_slice() else {
            return Err(PowerDropCause::Bomb);
        };
        let gas = rules.objects.named(gas).ok_or(PowerDropCause::Bomb)?;
        if gas.fired_at_death().next().is_none() || !gas.create_dies().is_empty() {
            return Err(PowerDropCause::Bomb);
        }
        let fall = StrikeDrop::fall(gas, rules.game_data.gravity)?;
        let falls = PlannedType::projectile(gas, fall, rules);
        let falls = falls.map_err(|_| PowerDropCause::Bomb)?;
        if gas.height_die().is_some_and(|die| die.counts_structures) {
            losses.push(PowerDropCause::StructureHeight);
        }
        let death = ImportName::latin(list).id("death");
        Ok(Some(Self {
            death: death.map_err(|_| PowerDropCause::LongName)?,
            action: StrikeGas {
                gas: falls.name().declared().clone(),
            },
            falls,
        }))
    }
}

impl<'r> PlannedField<'r> {
    /// The field `bomb`, of `rules`, lays as it dies, none of no `GenerateMinefieldBehavior`: of
    /// one module, `GenerateOnlyOnDeath`, of a smart border always circular, of a mine of a unit
    /// type and of no upgraded field, laid as `LaidField::of` lays it where the bomb died, its
    /// death action's id `death_<bomb>` (other-powers.md, A minefield may ring a point); `losses`
    /// takes its mine's scoot. `Bomb` for a bomb that lays other than that.
    fn of(
        bomb: &IniObject,
        rules: &'r ZeroHourRules,
        losses: &mut Vec<PowerDropCause>,
    ) -> Result<Option<Self>, PowerDropCause> {
        let mut fields = bomb.minefield_makers();
        let Some((_, field)) = fields.next() else {
            return Ok(None);
        };
        let shaped = field.on_death && field.smart_border && field.circular && !field.upgradable;
        if fields.next().is_some() || !shaped {
            return Err(PowerDropCause::Bomb);
        }
        let mine = field
            .mine
            .as_deref()
            .and_then(|mine| rules.objects.named(mine));
        let mine = mine.ok_or(PowerDropCause::Bomb)?;
        let planned = PlannedType::of(mine, rules).map_err(|_| PowerDropCause::Bomb)?;
        let unit_type = planned.name().declared().clone();
        let laid = LaidField::of(rules, field, (mine, unit_type)).ok_or(PowerDropCause::Bomb)?;
        if mine.minefield().is_some_and(|mine| mine.scoot_ms > 0.0) {
            losses.push(PowerDropCause::MineScoot);
        }
        let death = ImportName::latin(&bomb.name).id("death");
        Ok(Some(Self {
            death: death.map_err(|_| PowerDropCause::LongName)?,
            laid,
            mine: planned,
        }))
    }
}
