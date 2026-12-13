use std::collections::{BTreeMap, BTreeSet};

use campfire_actions::{ActionKeys, Targeting};
use campfire_common::DeclaredName;

use crate::zero_hour::format::ini::creation_list_ini::{Creation, CreationNugget, Disposition};
use crate::zero_hour::format::ini::death_type::DeathTypes;
use crate::zero_hour::format::ini::deliver_payload_ini::IniDeliverPayload;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::production_import::power_strike::{
    StrikeDrop, StrikeGas, StrikeRun, StrikeTransport,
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

/// A run of a strike's list as its conversion plans it: the run, its drop's id and action, the
/// types of its transport and its bomb, the gas its bomb makes as it dies, if any, and what it
/// loses.
#[derive(Debug)]
struct PlannedRun<'r> {
    run: StrikeRun,
    drop: DeclaredName,
    bomb: StrikeDrop,
    flier: PlannedType<'r>,
    falls: PlannedType<'r>,
    gas: Option<PlannedGas<'r>>,
    losses: Vec<PowerDropCause>,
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
    /// one payload of bombs that fall by themselves and fire a weapon as they die, or make a gas
    /// that does as `PlannedGas::of` converts it, each the bomb's projectile type, its drop's id
    /// `drop_<list>`, `drop<n>_<list>` for its `n`th nugget past the first. Its losses: a drop's
    /// offset and variance, a transport that starts below its height or speed, a bomb's height
    /// that counts structures and its homing, and the gas's losses. The cause as an error for a
    /// list it does not convert.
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

    /// Makes its transports', its bombs' and their gases' types in `names`, and gives each bomb of
    /// a gas its death action in `additions`, once; `Transport` or `Bomb` for one that another
    /// object took the name of, or a bomb or a gas another stage typed as a unit, which falls as
    /// none.
    pub(crate) fn typed(
        self,
        names: &mut ProductionNames<'r>,
        additions: &mut Additions,
    ) -> Result<StrikeMade, PowerDropCause> {
        let mut typed = StrikeMade::default();
        for planned in self.runs {
            let fell = names
                .admit(planned.falls)
                .map_err(|_| PowerDropCause::Bomb)?;
            if !fell.imported.is_projectile() {
                return Err(PowerDropCause::Bomb);
            }
            let bomb = fell.name.clone();
            if let Some(gas) = planned.gas {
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
            names
                .admit(planned.flier)
                .map_err(|_| PowerDropCause::Transport)?;
            let action = ImportedAction {
                keys: ActionKeys::new(Targeting::Point),
                made: MadeSection::Drop(planned.bomb),
            };
            typed.actions.insert(planned.drop, action);
            typed.runs.push(planned.run);
            typed.losses.extend(planned.losses);
        }
        Ok(typed)
    }
}

impl<'r> PlannedRun<'r> {
    /// The run of `deliver`, of `rules`, whose drop action is `drop`.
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
        if deliver.container.is_some() || visible || dives || deliver.inherits_velocity {
            return Err(PowerDropCause::Payload);
        }
        let bomb = rules.objects.named(&payload.object);
        let bomb = bomb.ok_or(PowerDropCause::Bomb)?;
        let mut losses = Vec::new();
        let gas = PlannedGas::of(bomb, rules, &mut losses)?;
        if bomb.death_weapons().is_empty() && gas.is_none() {
            return Err(PowerDropCause::Bomb);
        }
        let fall = StrikeDrop::fall(bomb, rules.game_data.gravity)?;
        let flier = PlannedType::of(transport, rules).map_err(|_| PowerDropCause::Transport)?;
        if !flier.imported().flies_on_wings() {
            return Err(PowerDropCause::Transport);
        }
        let falls = PlannedType::projectile(bomb, fall, rules);
        let falls = falls.map_err(|_| PowerDropCause::Bomb)?;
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
        if bomb.height_die().is_some_and(|die| die.counts_structures) {
            losses.push(PowerDropCause::StructureHeight);
        }
        if bomb.homes() {
            losses.push(PowerDropCause::BombHoming);
        }
        Ok(Self {
            run,
            drop,
            bomb: StrikeDrop {
                bomb: falls.name().declared().clone(),
            },
            flier,
            falls,
            gas,
            losses,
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
