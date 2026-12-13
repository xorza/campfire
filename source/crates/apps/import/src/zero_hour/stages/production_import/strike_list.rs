use std::collections::{BTreeMap, BTreeSet};

use campfire_actions::{ActionKeys, Targeting};
use campfire_common::DeclaredName;

use crate::zero_hour::format::ini::creation_list_ini::{Creation, CreationNugget, Disposition};
use crate::zero_hour::format::ini::death_type::DeathTypes;
use crate::zero_hour::format::ini::deliver_payload_ini::IniDeliverPayload;
use crate::zero_hour::format::ini::object_ini::ini_contain::ContainClass;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::production_import::power_strike::{
    StrikeDrop, StrikeGas, StrikeParadrop, StrikeRun, StrikeTransport,
};
use crate::zero_hour::stages::production_import::{ImportedAction, MadeSection};
use crate::zero_hour::types::additions::Additions;
use crate::zero_hour::types::import_names::{PlannedType, ProductionNames};

/// A list of a strike power as its conversion plans it, before it types anything: a run of each
/// of its `DeliverPayload` nuggets, in their order, as `ObjectCreationList::create` runs each
/// nugget (strikes-from-the-air.md, A strike power is a cast of a run).
#[derive(Debug)]
pub(crate) struct StrikeList<'r> {
    runs: Vec<PlannedRun<'r>>,
}

/// A run of a strike's list as its conversion plans it: the run, its drop's id, its transport's
/// type, what its drops deliver, and what it loses.
#[derive(Debug)]
struct PlannedRun<'r> {
    run: StrikeRun,
    drop: DeclaredName,
    flier: PlannedType<'r>,
    payload: PlannedPayload<'r>,
    losses: Vec<PowerDropCause>,
}

/// What a run's drop delivers, as its conversion plans it: a bomb, its drop action, its falling
/// projectile type and the gas it makes as it dies, if any; or a rider in a parachute, its drop
/// action and the types of both.
#[derive(Debug)]
enum PlannedPayload<'r> {
    Bomb {
        drop: StrikeDrop,
        falls: PlannedType<'r>,
        gas: Option<PlannedGas<'r>>,
    },
    Parachute {
        drop: StrikeParadrop,
        rider: PlannedType<'r>,
        parachute: PlannedType<'r>,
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

/// A strike's list once its types are made: its runs, the actions they deliver by, their drops
/// and their bombs' deaths, by their ids, and what it loses.
#[derive(Debug, Default)]
pub(crate) struct StrikeMade {
    pub(crate) runs: Vec<StrikeRun>,
    pub(crate) actions: BTreeMap<DeclaredName, ImportedAction>,
    pub(crate) losses: BTreeSet<PowerDropCause>,
}

impl<'r> StrikeList<'r> {
    /// The list `list` of `rules`, each nugget a run of a transport that flies on wings and drops
    /// one payload, as `PlannedRun::of` converts it, its drop's id `drop_<list>`,
    /// `drop<n>_<list>` for its `n`th nugget past the first. The cause as an error for a list it
    /// does not convert.
    pub(crate) fn plan(rules: &'r ZeroHourRules, list: &str) -> Result<Self, PowerDropCause> {
        let nuggets = rules.creation_lists.lists().get(list);
        let nuggets = nuggets.filter(|nuggets| !nuggets.is_empty());
        let nuggets = nuggets.ok_or(PowerDropCause::NoDelivery)?;
        let runs = nuggets.iter().enumerate().map(|(at, nugget)| {
            let CreationNugget::Deliver(deliver) = nugget else {
                return Err(PowerDropCause::NoDelivery);
            };
            let kind = match at {
                0 => "drop".to_owned(),
                at => format!("drop{}", at + 1),
            };
            let drop = ImportName::latin(list).id(&kind);
            let drop = drop.map_err(|_| PowerDropCause::LongName)?;
            PlannedRun::of(rules, deliver, drop)
        });
        Ok(Self {
            runs: runs.collect::<Result<_, _>>()?,
        })
    }

    /// Makes its transports', its bombs' and their gases', its riders' and its parachutes' types
    /// in `names`, and gives each bomb of a gas its death action in `additions`, once;
    /// `Transport`, `Bomb` or `Payload` for one that another object took the name of, a bomb or a
    /// gas another stage typed as a unit, which falls as none, a rider another typed as a
    /// projectile, or a parachute another typed as no flier.
    pub(crate) fn typed(
        self,
        names: &mut ProductionNames<'r>,
        additions: &mut Additions,
    ) -> Result<StrikeMade, PowerDropCause> {
        let mut typed = StrikeMade::default();
        for planned in self.runs {
            let made = match planned.payload {
                PlannedPayload::Bomb { drop, falls, gas } => {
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
            };
            names
                .admit(planned.flier)
                .map_err(|_| PowerDropCause::Transport)?;
            let action = ImportedAction {
                keys: ActionKeys::new(Targeting::Point),
                made,
            };
            typed.actions.insert(planned.drop, action);
            typed.runs.push(planned.run);
            typed.losses.extend(planned.losses);
        }
        Ok(typed)
    }
}

impl<'r> PlannedRun<'r> {
    /// The run of `deliver`, of `rules`, whose drop action is `drop`: of one payload, of bombs as
    /// `PlannedPayload::bomb` plans them, or in a parachute as `PlannedPayload::parachute` does.
    /// Its losses: a drop's offset and variance, a transport that starts below its height or
    /// speed, and its payload's.
    fn of(
        rules: &'r ZeroHourRules,
        deliver: &IniDeliverPayload,
        drop: DeclaredName,
    ) -> Result<Self, PowerDropCause> {
        let transport = deliver.transport.as_deref();
        let transport = transport.and_then(|name| rules.objects.named(name));
        let transport = transport.ok_or(PowerDropCause::Transport)?;
        let door_ms = transport
            .fight()
            .delivery
            .ok_or(PowerDropCause::Transport)?;
        let [payload] = deliver.payloads.as_slice() else {
            return Err(PowerDropCause::Payload);
        };
        let visible = deliver.visible_payload.is_some() || deliver.visible_per_drop > 0;
        let dives = deliver.dive != [0.0; 2] || deliver.strafe_slot.is_some();
        if visible || dives || deliver.inherits_velocity {
            return Err(PowerDropCause::Payload);
        }
        let mut losses = Vec::new();
        let planned = match deliver.container.as_deref() {
            Some(container) => {
                PlannedPayload::parachute(rules, deliver, &payload.object, container, &mut losses)?
            }
            None => PlannedPayload::bomb(rules, &payload.object, &mut losses)?,
        };
        let flier = PlannedType::of(transport, rules).map_err(|_| PowerDropCause::Transport)?;
        if !flier.imported().flies_on_wings() {
            return Err(PowerDropCause::Transport);
        }
        let run = StrikeRun::of(
            deliver,
            payload,
            StrikeTransport {
                unit_type: flier.name().declared().clone(),
                door_ms,
                drop: drop.clone(),
            },
        )?;
        if deliver.drop_offset != [0.0; 3] || deliver.drop_variance != [0.0; 3] {
            losses.push(PowerDropCause::DropScatter);
        }
        if !deliver.starts_at_height || !deliver.starts_at_speed {
            losses.push(PowerDropCause::Start);
        }
        Ok(Self {
            run,
            drop,
            flier,
            payload: planned,
            losses,
        })
    }
}

impl<'r> PlannedPayload<'r> {
    /// The bombs `object` of `rules`, which fall by themselves and fire a weapon as they die, or
    /// make a gas that does as `PlannedGas::of` converts it, each of the bomb's projectile type;
    /// `losses` takes a bomb's height that counts structures, its homing and its gas's losses.
    /// `Bomb` for an object it does not drop.
    fn bomb(
        rules: &'r ZeroHourRules,
        object: &str,
        losses: &mut Vec<PowerDropCause>,
    ) -> Result<Self, PowerDropCause> {
        let bomb = rules.objects.named(object).ok_or(PowerDropCause::Bomb)?;
        let gas = PlannedGas::of(bomb, rules, losses)?;
        if bomb.death_weapons().is_empty() && gas.is_none() {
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
        })
    }

    /// The rider `object` of `rules`, each in a new `container` of a `ParachuteContain`, which
    /// sinks to the run's target of `deliver`'s `ParachuteDirectly`, as `DeliverPayloadNugget`
    /// puts each item in a new `PutInContainer` object (strikes-from-the-air.md, A parachute is a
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
