use std::collections::{BTreeMap, BTreeSet};

use campfire_actions::{ActionKeys, Targeting};
use campfire_common::DeclaredName;

use crate::zero_hour::format::ini::creation_list_ini::CreationNugget;
use crate::zero_hour::format::ini::deliver_payload_ini::IniDeliverPayload;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::production_import::power_strike::{
    StrikeDrop, StrikeRun, StrikeTransport,
};
use crate::zero_hour::stages::production_import::{ImportedAction, MadeSection};
use crate::zero_hour::types::import_names::{PlannedType, ProductionNames};

/// A list of a strike power as its conversion plans it, before it types anything: a run of each
/// of its `DeliverPayload` nuggets, in their order, as `ObjectCreationList::create` runs each
/// nugget (strikes-from-the-air.md, A strike power is a cast of a run).
#[derive(Debug)]
pub(crate) struct StrikeList<'r> {
    runs: Vec<PlannedRun<'r>>,
}

/// A run of a strike's list as its conversion plans it: the run, its drop's id and action, the
/// types of its transport and its bomb, and what it loses.
#[derive(Debug)]
struct PlannedRun<'r> {
    run: StrikeRun,
    drop: DeclaredName,
    bomb: StrikeDrop,
    flier: PlannedType<'r>,
    falls: PlannedType<'r>,
    losses: Vec<PowerDropCause>,
}

/// A strike's list once its types are made: its runs, their drop actions by their ids, and what
/// it loses.
#[derive(Debug, Default)]
pub(crate) struct StrikeMade {
    pub(crate) runs: Vec<StrikeRun>,
    pub(crate) drops: BTreeMap<DeclaredName, ImportedAction>,
    pub(crate) losses: BTreeSet<PowerDropCause>,
}

impl<'r> StrikeList<'r> {
    /// The list `list` of `rules`, each nugget a run of a transport that flies on wings and drops
    /// one payload of bombs that fall by themselves and fire a weapon as they die, each the
    /// bomb's projectile type, its drop's id `drop_<list>`, `drop<n>_<list>` for its `n`th nugget
    /// past the first. Its losses: a drop's offset and variance, a transport that starts below
    /// its height or speed, a bomb's height that counts structures and its homing. The cause
    /// as an error for a list it does not convert.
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

    /// Makes its transports' and its bombs' types in `names`; `Transport` or `Bomb` for one that
    /// another object took the name of, or a bomb another stage typed as a unit, which falls as
    /// none.
    pub(crate) fn typed(
        self,
        names: &mut ProductionNames<'r>,
    ) -> Result<StrikeMade, PowerDropCause> {
        let mut typed = StrikeMade::default();
        for planned in self.runs {
            let fell = names
                .admit(planned.falls)
                .map_err(|_| PowerDropCause::Bomb)?;
            if !fell.imported.is_projectile() {
                return Err(PowerDropCause::Bomb);
            }
            names
                .admit(planned.flier)
                .map_err(|_| PowerDropCause::Transport)?;
            let action = ImportedAction {
                keys: ActionKeys::new(Targeting::Point),
                made: MadeSection::Drop(planned.bomb),
            };
            typed.drops.insert(planned.drop, action);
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
        if bomb.death_weapons().is_empty() {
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
        let mut losses = Vec::new();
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
            losses,
        })
    }
}
