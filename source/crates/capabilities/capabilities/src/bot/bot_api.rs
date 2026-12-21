use std::num::NonZeroU128;
use std::sync::Arc;

use campfire_actions::{ActionsColumn, Aim};
use campfire_codec::TomlValue;
use campfire_common::{DeclaredName, PlayerSlot};
use campfire_mode::InputData;
use campfire_players::PlayersCall;
use campfire_production::{ProductionColumn, StartCost};
use campfire_script::{
    ApiBuilder, ApiError, Checked, Ctx, DataNode, HookAnswer, HookDecl, MemberDecl, PlayerHandle,
    RoleSet, ScriptList, ScriptMap, ScriptRole, ScriptText, ScriptValue, Unit,
};
use campfire_sim::Capability;
use campfire_values::{ResourceId, UnitType};

use crate::bot::bot_call::{BotCall, ThinkInput, ThinkOrder};
use crate::bot::bot_column::BotColumn;
use crate::order::directive::Directive;
use crate::order::named_refs::NamedRefs;
use crate::order::order_effect::OrderEffect;

/// The script API of a bot's think, which only a bot's calls use: its own player, its own units,
/// and its orders, which the mode gives too; a bot reads the rest through the calls the sim's
/// roles share with it (03-game-scripting.md, A bot is a Rhai script of its game, which the
/// server's bot driver runs).
#[derive(Debug)]
pub(crate) struct BotApi;

/// `on_bot_think(ctx)`: a bot's think, which its driver calls every `think_ms` of its bot.
#[derive(Debug)]
pub struct OnBotThink;

impl HookDecl for OnBotThink {
    const NAME: &'static str = "on_bot_think";
    const ANSWERS: HookAnswer = HookAnswer::Event;
    const ROLE: ScriptRole = ScriptRole::Bot;
    const PARAMS: &'static [&'static str] = &["ctx"];
    type Args = (Ctx,);
}

impl BotApi {
    pub(crate) fn register(api: &mut ApiBuilder<'_>) {
        let bot = |decl: MemberDecl| decl.roles(RoleSet::BOT).capability(Capability::Orders);
        api.call(
            bot(MemberDecl::value("player", "the bot's own player")),
            |ctx: &mut Ctx| Ok(PlayerHandle::new(Self::player_slot(ctx)?)),
        )
        .call(
            bot(MemberDecl::value(
                "time_ms",
                "the match's time as the think began, in ms from its first tick, rounded down",
            )),
            |ctx: &mut Ctx| Ok(Self::time_ms(ctx)),
        )
        .call(
            bot(MemberDecl::value(
                "data",
                "the bot's data file, a table, `()` for a bot of none",
            )),
            |ctx: &mut Ctx| -> Checked<ScriptValue> {
                let frame = ctx.frame();
                let call = frame
                    .extension::<BotCall>()
                    .expect("a bot's think runs in a frame of its call");
                Ok(call.data().map_or(ScriptValue::UNIT, |tree| {
                    ScriptValue::of(DataNode::root(Arc::clone(tree)))
                }))
            },
        )
        .call(
            bot(MemberDecl::call(
                "own_units",
                &[&["type"]],
                "the bot's own living units of `type`, by stable id, its sites among them",
            )),
            |ctx: &mut Ctx, unit_type: UnitType| -> Checked<ScriptList> {
                let player_slot = Self::player_slot(ctx)?;
                Ok(ctx.view().units_where(|row| {
                    row.alive && row.owner == Some(player_slot) && row.unit_type == unit_type
                }))
            },
        )
        .call(
            bot(MemberDecl::call(
                "aim",
                &[&["action"]],
                "what the action `action`, of any package, the first of its name, aims at: \
                     \"none\", \"point\", \"direction\" or \"unit\"; `()` for a name no \
                     package gives an action",
            )),
            |ctx: &mut Ctx, action: ScriptText| -> Checked<ScriptValue> {
                let word = ActionsColumn::named(ctx.view(), &action, |action| match &action.aim {
                    Aim::None => "none",
                    Aim::Point { .. } => "point",
                    Aim::Direction => "direction",
                    Aim::Unit { .. } => "unit",
                });
                Ok(word.map_or(ScriptValue::UNIT, |word| {
                    ScriptValue::of(ScriptText::from(word))
                }))
            },
        )
        .call(
            MemberDecl::call(
                "cost",
                &[&["action", "resource"]],
                "what the action `action`, of any package, the first of its name, costs of the \
                     player resource `resource` at its first rank, 0 when it costs none of it; \
                     `()` for a name no package gives an action",
            )
            .roles(RoleSet::BOT.and(RoleSet::MODE))
            .capability(Capability::Orders),
            |ctx: &mut Ctx, action: ScriptText, resource: ResourceId| -> Checked<ScriptValue> {
                let cost = ActionsColumn::named(ctx.view(), &action, |action| {
                    ActionsColumn::first_cost(action, resource)
                });
                Ok(cost.map_or(ScriptValue::UNIT, ScriptValue::of))
            },
        )
        .call(
            MemberDecl::call(
                "can_start",
                &[&["unit", "action"]],
                "whether `unit` may start the train, the build or the cast of its slot that \
                     holds the action `action`, of any package, as the order's own checks find \
                     it: a bot's own, as the think began; of the mode, a unit of a player it plays, \
                     its trains, researches and builds alone, as the tick began; a build's \
                     place and a cast's point or unit its order finds, so a cast at a unit is \
                     ready but for its target",
            )
            .roles(RoleSet::of(&[ScriptRole::Bot, ScriptRole::Mode]))
            .capability(Capability::Orders),
            |ctx: &mut Ctx, unit: Unit, action: ScriptText| {
                let cost = Self::start_cost(ctx, &unit, &action)?;
                Ok(cost == Some(StartCost::Afforded))
            },
        )
        .call(
            MemberDecl::call(
                "can_start_unpaid",
                &[&["unit", "action"]],
                "whether `unit` may start the action `action` as `can_start` finds it, whatever \
                     its player's resources, as a computer side finds a factory for a team it \
                     trains as its money comes",
            )
            .roles(RoleSet::of(&[ScriptRole::Bot, ScriptRole::Mode]))
            .capability(Capability::Orders),
            |ctx: &mut Ctx, unit: Unit, action: ScriptText| {
                Ok(Self::start_cost(ctx, &unit, &action)?.is_some())
            },
        )
        .call(
            MemberDecl::call(
                "is_idle",
                &[&["unit"]],
                "whether `unit`, a bot's own, stood idle as the units were read: no action \
                     under way, no target, nowhere to walk, no gather, no build, no guard, no \
                     hunt and no wander",
            )
            .roles(RoleSet::of(&[ScriptRole::Bot, ScriptRole::Mode]))
            .capability(Capability::Orders),
            |ctx: &mut Ctx, unit: Unit| Self::is_idle(ctx, &unit),
        )
        .call(
            bot(MemberDecl::call(
                "begun",
                &[&["unit"]],
                "the name of the action `unit`, the bot's own, had begun as the think began: \
                     an attack, or a cast, a charge or a channel past its walk in range; `()` \
                     with none",
            )),
            |ctx: &mut Ctx, unit: Unit| Self::begun(ctx, &unit),
        )
        .call(
            MemberDecl::call(
                "order",
                &[&["units", "directive"]],
                "gives `units` the order `directive`, a table as an order script's `directive` \
                     writes it: a bot's to a list of its own, once the think returns; the mode's \
                     to each living unit of the list that a player owns, as its owner's command \
                     after the players' own at the next Inputs, its units named by id, its \
                     locations by their points and a slot by its action, of the package that \
                     names the script, as each unit holds it",
            )
            .roles(RoleSet::of(&[ScriptRole::Bot, ScriptRole::Mode]))
            .capability(Capability::Orders),
            |ctx: &mut Ctx, units: ScriptList, directive: ScriptMap| -> Checked<()> {
                let units = Self::units(&units)?;
                let directive = Self::directive(directive)?;
                if ctx.frame().running().role() == ScriptRole::Mode {
                    OrderEffect::give(ctx, units.iter().map(|unit| unit.id).collect(), directive)
                } else {
                    Self::order(ctx, &units, directive)
                }
            },
        )
        .call(
            bot(MemberDecl::call(
                "input",
                &[&["name", "value"]],
                "sends the mode input `name` of `value`, an integer, a text or a list of texts, \
                     as a player sends one, once the think returns; the mode declares its name \
                     and its value's type",
            )),
            |ctx: &mut Ctx, name: ScriptText, value: ScriptValue| -> Checked<()> {
                Self::input(ctx, &name, &value)
            },
        );
    }

    /// The time of the think's tick, `tick × 1000 / hz` ms rounded down, so a bot times what lasts
    /// across thinks, as its scripts' timers.
    fn time_ms(ctx: &Ctx) -> i64 {
        let view = ctx.view();
        let ms = u128::from(view.now().get()) * 1000 / NonZeroU128::from(view.rate().hz());
        i64::try_from(ms).expect("a match's time in ms fits an i64")
    }

    /// Whether `unit` may start the action named `action` whatever its cost, and what it costs:
    /// a bot's of one not its own, and the mode's of a unit of a player it plays not, fail
    /// (04-capabilities/production.md, A computer side's team waits for its money).
    fn start_cost(ctx: &Ctx, unit: &Unit, action: &ScriptText) -> Checked<Option<StartCost>> {
        let names = ctx.view().names();
        if ctx.frame().running().role() == ScriptRole::Mode {
            let owner = unit.read(|row| row.owner)?;
            let frame = ctx.frame();
            let players = frame.extension::<PlayersCall>();
            let played = owner.and_then(|owner| players?.is_played(owner));
            if played != Some(true) {
                return Err(ApiError::NotForRole.fail().into());
            }
            let named = |held| ScriptText::from(names.name(held)) == *action;
            return Ok(ProductionColumn::may_start(ctx.view(), unit.id, named));
        }
        Self::own(ctx, unit)?;
        let frame = ctx.frame();
        let call = frame
            .extension::<BotCall>()
            .expect("a bot's think runs in a frame of its call");
        let startable = call.startable(unit.id);
        let named = startable.filter(|&(held, _)| ScriptText::from(names.name(held)) == *action);
        Ok(named.map(|(_, cost)| cost).min())
    }

    /// Whether `unit` stood idle; a bot's of one not its own fails.
    fn is_idle(ctx: &Ctx, unit: &Unit) -> Checked<bool> {
        if ctx.frame().running().role() == ScriptRole::Bot {
            Self::own(ctx, unit)?;
        }
        BotColumn::idle(ctx.view(), unit)
    }

    /// The name of the action the bot's own `unit` had begun, `()` with none; one not its own
    /// fails.
    fn begun(ctx: &Ctx, unit: &Unit) -> Checked<ScriptValue> {
        Self::own(ctx, unit)?;
        let names = ctx.view().names();
        let frame = ctx.frame();
        let call = frame
            .extension::<BotCall>()
            .expect("a bot's think runs in a frame of its call");
        Ok(call.begun(unit.id).map_or(ScriptValue::UNIT, |action| {
            ScriptValue::of(ScriptText::from(names.name(action)))
        }))
    }

    /// Fails unless `unit` is the bot's own.
    fn own(ctx: &Ctx, unit: &Unit) -> Checked<()> {
        let player_slot = Self::player_slot(ctx)?;
        if unit.read(|row| row.owner)? != Some(player_slot) {
            return Err(ApiError::NotForRole.fail().into());
        }
        Ok(())
    }

    /// The player slot of the bot whose think runs.
    fn player_slot(ctx: &Ctx) -> Checked<PlayerSlot> {
        let payer = ctx.frame().running().payer();
        payer.ok_or_else(|| ApiError::NotForRole.fail().into())
    }

    /// Queues the order `directive` to `units`; a unit that is not the bot's own, as `can_start`
    /// and `is_idle` refuse one, fails the call.
    fn order(ctx: &Ctx, units: &[Unit], directive: Directive<NamedRefs>) -> Checked<()> {
        for unit in units {
            Self::own(ctx, unit)?;
        }
        let units = units.iter().map(|unit| unit.id).collect();
        let mut frame = ctx.frame();
        let call = frame
            .extension_mut::<BotCall>()
            .expect("a bot's think runs in a frame of its call");
        call.give(ThinkOrder { units, directive });
        Ok(())
    }

    /// The units of `units`; a value that is no unit fails the call.
    fn units(units: &ScriptList) -> Checked<Vec<Unit>> {
        let units = units.iter().map(|value| value.clone().try_cast::<Unit>());
        Ok(units
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| ApiError::NotAUnit.fail())?)
    }

    /// The directive `directive` reads as, as an order script's `directive` does; a table that
    /// reads as none fails the call.
    fn directive(directive: ScriptMap) -> Checked<Directive<NamedRefs>> {
        let value = ScriptValue::of(directive);
        let directive = TomlValue::try_of(&value)
            .ok()
            .and_then(|value| value.read::<Directive<NamedRefs>>().ok());
        Ok(directive.ok_or_else(|| ApiError::NotADirective.fail())?)
    }

    fn input(ctx: &Ctx, name: &ScriptText, value: &ScriptValue) -> Checked<()> {
        let name = DeclaredName::new(name.as_str()).ok_or_else(|| ApiError::NotAnInput.fail())?;
        let value = TomlValue::try_of(value)
            .ok()
            .and_then(|value| value.read::<InputData>().ok())
            .ok_or_else(|| ApiError::NotAnInput.fail())?;
        let mut frame = ctx.frame();
        let call = frame
            .extension_mut::<BotCall>()
            .expect("a bot's think runs in a frame of its call");
        call.send(ThinkInput { name, value });
        Ok(())
    }
}
