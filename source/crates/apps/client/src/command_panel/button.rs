use std::cmp::Ordering;
use std::f32::consts::TAU;
use std::fmt::Write as _;

use bevy::color::Color;
use bevy::ui::AngularColorStop;

use campfire_actions::{
    Action, ActionBook, ActionSlots, ActionTarget, BarredOrder, PlayerBars, PlayerCooldowns, Price,
    SlotTime,
};
use campfire_capabilities::Order;
use campfire_client_files::{Chord, GridCell, Key, PanelCommand};
use campfire_common::{Tick, Ticks};
use campfire_declarations::ById;
use campfire_math::Num;
use campfire_names::Filter;
use campfire_orders::{GuardTargets, OrdersDirective};
use campfire_players::ResourceAmount;
use campfire_production::{
    BuildBook, HeadTimes, HeldPlaces, ProductionDirective, QueuedSpec, RequirementBook,
    ResearchHolder, ResearchSpec, SellSpec, Site, TrainQueue,
};
use campfire_sim::StableId;
use campfire_values::{ActionId, ModifierId, TagSet, UnitType};

use crate::command_panel::aimed_command::{AimedCommand, PointCommand};
use crate::command_panel::panel_looks::PanelLooks;
use crate::command_panel::upgrade_conflicts::UpgradeConflicts;
use crate::engine_text::{EngineArg, EngineMessage, EngineText};
use crate::name_texts::NameTexts;
use crate::orders::cast_takes::CastTakes;
use crate::placing::Placing;
use crate::selection::Selection;

/// A button of the panel: its cell of the grid, what it does, and its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Button {
    pub(super) cell: GridCell,
    pub(super) does: Does,
    pub(super) key: Option<Key>,
}

/// What a button does: start an action of its unit's slot, order a command, or let a rider of
/// its unit, a container, out, the button showing the rider's type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Does {
    Action {
        slot: u8,
        action: ActionId,
        making: Makes,
    },
    Command(PanelCommand),
    Exit {
        rider: StableId,
        unit_type: UnitType,
    },
}

/// What a button's action makes: a unit the unit trains, a building of a type it builds, a
/// modifier it researches, or a cast, aimed as its action takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Makes {
    Train,
    Build(UnitType),
    Research(ResearchSpec),
    Cast(CastTakes),
}

/// The books the panel tells a train, a build and a research apart by, a build's building, and a
/// research's modifier, of what each queued action makes; and the sales.
#[derive(Debug, Clone, Copy)]
pub(super) struct MakingBooks<'a> {
    pub(super) actions: &'a ActionBook,
    pub(super) builds: &'a BuildBook,
    pub(super) queued: &'a ById<ActionId, QueuedSpec>,
    pub(super) sales: &'a ById<UnitType, SellSpec>,
}

/// What the panel reads of a unit: its type, its slots, what its player is barred from, its train
/// queue, its site, its tags, and its riders' ids and types, in the order they entered, of a
/// container.
#[derive(Debug, Clone, Copy)]
pub(super) struct PanelUnit<'a> {
    pub(super) unit_type: UnitType,
    pub(super) slots: Option<&'a ActionSlots>,
    pub(super) bars: Option<&'a PlayerBars>,
    pub(super) queue: Option<&'a TrainQueue>,
    pub(super) site: Option<&'a Site>,
    pub(super) tags: TagSet,
    pub(super) riders: &'a [(StableId, UnitType)],
}

/// What a button's cost shows: its action's cost at its player's price and its time in whole
/// seconds, rounded up; that its research is held; or nothing, for an action its unit has not
/// learned and a command.
#[derive(Debug, Clone, Copy)]
pub(super) enum ButtonValue<'a> {
    Costs {
        costs: &'a [ResourceAmount],
        price: Price,
        seconds: u64,
    },
    /// A cast on its cooldown, ready in whole seconds, rounded up, and the share of its
    /// cooldown run, in whole percent rounded down.
    Cooling {
        seconds: u64,
        percent: u64,
    },
    Done,
    Nothing,
}

/// What a press of a button does: send an order, place a build, or aim a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Pressed {
    Order(Order),
    Place(Placing),
    Aim(AimedCommand),
}

/// A button's tooltip: its name, its key, its cost, and its description.
#[derive(Debug, Clone, Copy)]
pub(super) struct ButtonTip<'a> {
    pub(super) name: &'a str,
    pub(super) key: Option<Key>,
    pub(super) value: ButtonValue<'a>,
    pub(super) description: Option<&'a str>,
}

impl PanelUnit<'_> {
    /// Whether its player is barred from `order` of it.
    pub(super) fn barred(self, order: BarredOrder) -> bool {
        self.bars
            .is_some_and(|bars| bars.bars(self.unit_type, order))
    }
}

impl Button {
    /// Its name: its action's, as `names` names it, or its command's.
    pub(super) fn name<'a>(self, looks: &'a PanelLooks, names: &'a NameTexts<ActionId>) -> &'a str {
        match self.does {
            Does::Action { action, .. } => names.of(action),
            Does::Command(command) => &looks.command(command).name,
            Does::Exit { .. } => &looks.command(PanelCommand::Exit).name,
        }
    }

    /// Its description, as its action's or its command's look gives it; none of a look of none.
    pub(super) fn description(self, looks: &PanelLooks) -> Option<&str> {
        match self.does {
            Does::Action { action, .. } => looks.description(action),
            Does::Command(command) => looks.command(command).description.as_deref(),
            Does::Exit { .. } => looks.command(PanelCommand::Exit).description.as_deref(),
        }
    }

    /// Whether its player holds the modifiers its action requires, as `requirements` gives them
    /// and `holds` says of a modifier; a command needs none.
    pub(super) fn meets(
        self,
        requirements: &RequirementBook,
        holds: impl Fn(ModifierId) -> bool,
    ) -> bool {
        match self.does {
            Does::Action { action, .. } => requirements
                .of(action)
                .is_none_or(|required| required.modifiers.iter().all(|&held| holds(held))),
            Does::Command(_) | Does::Exit { .. } => true,
        }
    }

    /// Whether its action, if it does one, is within its player's limits, as `admits` says
    /// (04-capabilities/production.md, A type may be limited).
    pub(super) fn within(self, admits: impl Fn(ActionId) -> bool) -> bool {
        match self.does {
            Does::Action { action, .. } => admits(action),
            Does::Command(_) | Does::Exit { .. } => true,
        }
    }

    /// Whether its unit, of `places` and `queue`, has a place free for its train at a place, as
    /// `queued` says it is one; any other button needs none (04-capabilities/production.md, A train
    /// at a place reserves it as it queues).
    pub(super) fn has_place(
        self,
        queued: &ById<ActionId, QueuedSpec>,
        places: Option<&HeldPlaces>,
        queue: Option<&TrainQueue>,
    ) -> bool {
        let Does::Action {
            action,
            making: Makes::Train,
            ..
        } = self.does
        else {
            return true;
        };
        match (places, queue) {
            (Some(places), Some(queue)) => places.admits(action, queue, queued),
            _ => true,
        }
    }

    /// Whether its player may press it, its cost `value`, as `affords` says of a cost at its
    /// price: a command always; an action its player can pay, not a research held or an action
    /// unlearned.
    pub(super) fn enabled(
        self,
        value: ButtonValue<'_>,
        affords: impl Fn(&[ResourceAmount]) -> bool,
    ) -> bool {
        match (self.does, value) {
            (Does::Command(_) | Does::Exit { .. }, _) => true,
            (Does::Action { .. }, ButtonValue::Costs { costs, price, .. }) => {
                costs.iter().all(|&cost| affords(&[price.of(cost)]))
            }
            (
                Does::Action { .. },
                ButtonValue::Cooling { .. } | ButtonValue::Done | ButtonValue::Nothing,
            ) => false,
        }
    }

    /// What a press of it, a button of `unit`'s, does with `selection`, a build's building at the
    /// angle `angle` gives: a train, a research or a cast that takes no target orders the unit; a
    /// cast that takes one aims at it; a build places its building; a sale and a stop order the
    /// selection, none for an empty one; an attack move, a rally and a guard aim.
    pub(super) fn pressed(
        self,
        unit: StableId,
        selection: &Selection,
        angle: impl Fn(UnitType) -> Num,
    ) -> Option<Pressed> {
        Some(match self.does {
            Does::Action {
                slot,
                making: Makes::Train | Makes::Research(_),
                ..
            } => {
                let target = ActionTarget::None;
                Pressed::Order(Order::one(unit, OrdersDirective::Slot { slot, target }))
            }
            Does::Action {
                slot,
                action,
                making: Makes::Cast(takes),
            } => Pressed::cast(unit, slot, action, takes),
            Does::Action {
                slot,
                action,
                making: Makes::Build(building),
            } => Pressed::Place(Placing {
                builder: unit,
                slot,
                action,
                building,
                angle: angle(building),
            }),
            Does::Command(PanelCommand::Sell) => {
                Pressed::Order(selection.order(ProductionDirective::Sell)?)
            }
            Does::Command(PanelCommand::Stop) => {
                Pressed::Order(selection.order(OrdersDirective::Stop)?)
            }
            Does::Command(PanelCommand::AttackMove) => {
                Pressed::Aim(AimedCommand::Point(PointCommand::AttackMove))
            }
            Does::Command(PanelCommand::Rally) => {
                Pressed::Aim(AimedCommand::Point(PointCommand::Rally))
            }
            Does::Command(PanelCommand::Guard) => {
                Pressed::Aim(AimedCommand::Point(PointCommand::Guard(GuardTargets::All)))
            }
            Does::Command(PanelCommand::GuardAir) => {
                Pressed::Aim(AimedCommand::Point(PointCommand::Guard(GuardTargets::Air)))
            }
            Does::Command(PanelCommand::Evacuate) => {
                Pressed::Order(selection.order(OrdersDirective::Evacuate)?)
            }
            Does::Command(PanelCommand::Exit) => {
                unreachable!("an exit place lays a rider's button, or none")
            }
            Does::Exit { rider, .. } => {
                Pressed::Order(Order::one(unit, OrdersDirective::Exit { rider }))
            }
        })
    }
}

impl Makes {
    /// Whether it is a research held already, as its player or its unit, `unit`, holds it: a
    /// player's research by the player, as `player_holds` says of a modifier; a producer's by the
    /// unit from itself, as `unit_holds` says of a modifier and its source
    /// (04-capabilities/production.md, An upgrade is a modifier).
    pub(super) fn done(
        self,
        unit: StableId,
        player_holds: impl Fn(ModifierId) -> bool,
        unit_holds: impl Fn(ModifierId, StableId) -> bool,
    ) -> bool {
        let Self::Research(spec) = self else {
            return false;
        };
        match spec.holder {
            ResearchHolder::Player => player_holds(spec.modifier),
            ResearchHolder::Producer => unit_holds(spec.modifier, unit),
        }
    }

    /// Whether it is a research an upgrade's conflict holds back, by `conflicts`, of its unit's
    /// type `unit_type`, as the server refuses it: an upgrade it withholds whose trigger `held`
    /// says its holder holds or queues, or an upgrade it triggers whose conflict `held` says either
    /// holder holds or queues, as the upgrade reads the player's modifiers and the unit's alike
    /// (04-capabilities/production.md, A conflict holds back both of its sides).
    pub(super) fn held_back(
        self,
        conflicts: &UpgradeConflicts,
        unit_type: UnitType,
        held: impl Fn(ResearchSpec) -> bool,
    ) -> bool {
        let Self::Research(spec) = self else {
            return false;
        };
        let Some(conflict) = conflicts.of(unit_type, spec.modifier) else {
            return false;
        };
        let holders = [ResearchHolder::Player, ResearchHolder::Producer];
        let withheld = |&modifier: &ModifierId| held(ResearchSpec { modifier, ..spec });
        let withholding = |&modifier: &ModifierId| {
            holders
                .into_iter()
                .any(|holder| held(ResearchSpec { modifier, holder }))
        };
        conflict.withheld.iter().any(withheld) || conflict.withholding.iter().any(withholding)
    }

    /// A cast's button, of an action that takes `takes`, while its unit's `tags` pass the
    /// action's `when`; none, hidden, while they do not.
    pub(super) fn cast(when: Option<Filter>, takes: CastTakes, tags: TagSet) -> Option<Self> {
        when.is_none_or(|when| when.selects_tags(tags))
            .then_some(Self::Cast(takes))
    }
}

impl Pressed {
    /// What a press of the cast of `unit`'s `slot`, of its action `action` that takes `takes`,
    /// does: a cast that takes no target orders the unit, and one that takes one aims at it.
    pub(super) fn cast(unit: StableId, slot: u8, action: ActionId, takes: CastTakes) -> Self {
        if let Some(aimed) = AimedCommand::cast(unit, slot, action, takes) {
            Self::Aim(aimed)
        } else {
            let target = ActionTarget::None;
            Self::Order(Order::one(unit, OrdersDirective::Slot { slot, target }))
        }
    }
}

impl ButtonValue<'_> {
    /// Appends to `out` each cost's amount at its price, then the seconds; a cooling cast's time
    /// until it is ready; that its research is held; or nothing, in `text`'s words.
    pub(super) fn write(self, text: &EngineText, out: &mut String) {
        match self {
            Self::Costs {
                costs,
                price,
                seconds,
            } => {
                for &cost in costs {
                    let paid = price.of(cost).amount;
                    write!(out, "{paid}  ").expect("a String takes any text");
                }
                let seconds = [("seconds", EngineArg::Count(seconds))];
                text.write(EngineMessage::Seconds, &seconds, out);
            }
            Self::Cooling { seconds, .. } => {
                let seconds = [("seconds", EngineArg::Count(seconds))];
                text.write(EngineMessage::ReadyIn, &seconds, out);
            }
            Self::Done => text.write(EngineMessage::Done, &[], out),
            Self::Nothing => {}
        }
    }
}

impl ButtonTip<'_> {
    /// Appends to `out` its name, its key's cap in brackets, then its cost, each after two
    /// spaces, in `text`'s words, then its description on the lines under them, as Zero Hour's
    /// `ControlBarPopupDescription.wnd` shows it under its name and cost.
    pub(super) fn write(self, text: &EngineText, out: &mut String) {
        out.push_str(self.name);
        if let Some(key) = self.key {
            write!(out, "  [{}]", Chord::plain(key).label()).expect("a String takes any text");
        }
        if !matches!(self.value, ButtonValue::Nothing) {
            out.push_str("  ");
            self.value.write(text, out);
        }
        if let Some(description) = self.description {
            out.push('\n');
            out.push_str(description);
        }
    }
}

/// The share of its time at its pace a queue's head of `head` ran by `now`, in whole percent
/// rounded down, so 100 shows only once its time ends.
pub(super) fn head_percent(head: HeadTimes, now: Tick) -> u64 {
    let time = head.done().since(head.start()).map_or(0, Ticks::get);
    let left = head.done().since(now).map_or(0, Ticks::get);
    run_percent(left, time).unwrap_or(100)
}

/// The tick a cast of `action` may start again at `now`: its slot's of the times `time`, and its
/// player's of `player`, under the action its player keeps it under, where its player keeps it;
/// none for neither.
pub(super) fn cast_ready(
    action: &Action,
    time: Option<SlotTime>,
    player: Option<&PlayerCooldowns>,
    now: Tick,
) -> Option<Tick> {
    let unit = time.map(|time| time.ready_by(now));
    let player = (action.cooldown.kept())
        .zip(player)
        .map(|(kept, held)| held.ready_at(kept));
    unit.into_iter().chain(player).max()
}

/// The share of a cast's `cooldown` run with `left` ticks of it left, in whole percent rounded
/// down, as `SpecialPowerModule::getPercentReady` reads a power's reload; 0 for no cooldown, and
/// for more left than the cooldown, as its rank's shorter cooldown learned while it cools leaves
/// (12-client.md, A cast's clock is its cooldown's).
pub(super) fn ready_percent(left: u64, cooldown: Ticks) -> u64 {
    run_percent(left, cooldown.get()).unwrap_or(0)
}

/// The share of `time` run with `left` of it left, in whole percent rounded down, none of no
/// time.
fn run_percent(left: u64, time: u64) -> Option<u64> {
    (time > 0).then(|| (time - left.min(time)) * 100 / time)
}

/// The stops of the clock over a button whose work is `percent` done, in `color`, from twelve
/// o'clock round as the hand sweeps: clear up to the hand, then `color` to twelve again, so it
/// darkens what remains, the whole button at 0; all clear from 100 and for no work, as
/// `drawRemainingRectClock` draws nothing past 99 (12-client.md, A button's clock shows what
/// remains).
pub(super) fn clock_stops(percent: Option<u64>, color: Color) -> [AngularColorStop; 4] {
    let clear = Color::NONE;
    let Some(percent) = percent.filter(|&percent| percent < 100) else {
        return [0.0, 0.0, 0.0, TAU].map(|angle| AngularColorStop::new(clear, angle));
    };
    #[expect(
        clippy::cast_precision_loss,
        reason = "a share from 0 to 99 is exact in f32"
    )]
    let hand = TAU * percent as f32 / 100.0;
    [(clear, 0.0), (clear, hand), (color, hand), (color, TAU)]
        .map(|(color, angle)| AngularColorStop::new(color, angle))
}

/// The share of `time` that `progress` is, in whole percent rounded to the nearest, a tie to the
/// even, as Zero Hour's `%.0f` of a site's percent rounds it, from 0 to 100; 100 for a build of no
/// time. A site's progress is at most its time, as the sim's check of it holds.
pub(super) fn site_percent(progress: Num, time: Num) -> i64 {
    debug_assert!(
        Num::ZERO <= progress && progress <= time.max(Num::ZERO),
        "a site's progress is from 0 to its time"
    );
    let (progress, time) = (i128::from(progress.to_bits()), i128::from(time.to_bits()));
    if time <= 0 {
        return 100;
    }
    let (whole, left) = (progress * 100 / time, progress * 100 % time);
    let up = match (2 * left).cmp(&time) {
        Ordering::Greater => 1,
        Ordering::Equal => whole % 2,
        Ordering::Less => 0,
    };
    i64::try_from(whole + up).expect("a share from 0 to 100 fits")
}
