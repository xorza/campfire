use std::num::NonZeroU128;
use std::sync::Arc;

use campfire_actions::Aim;
use campfire_codec::TomlValue;
use campfire_common::{DeclaredName, PlayerSlot};
use campfire_mode::InputData;
use campfire_script::{
    ApiBuilder, ApiError, ApiHolder, Checked, Ctx, HookDecl, MemberDecl, PlayerHandle, RoleSet,
    ScriptList, ScriptMap, ScriptRole, ScriptText, ScriptValue, Unit,
};
use campfire_sim::Capability;
use campfire_values::{ResourceId, UnitType};

use crate::bot::bot_call::{BotCall, ThinkInput, ThinkOrder};
use crate::bot::data_tree::DataNode;
use crate::order::directive::Directive;
use crate::order::named_refs::NamedRefs;

/// The script API of a bot's think, which only a bot's calls use: its own player, its own units,
/// and its orders; a bot reads the rest through the calls the sim's roles share with it
/// (03-game-scripting.md, A bot is a Rhai script of its game, which the server's bot driver runs).
#[derive(Debug)]
pub(crate) struct BotApi;

/// `on_bot_think(ctx)`: a bot's think, which its driver calls every `think_ms` of its bot.
#[derive(Debug)]
pub struct OnBotThink;

impl HookDecl for OnBotThink {
    const NAME: &'static str = "on_bot_think";
    const ROLE: ScriptRole = ScriptRole::Bot;
    const PARAMS: &'static [&'static str] = &["ctx"];
    type Args = (Ctx,);
}

impl BotApi {
    pub(crate) fn register(api: &mut ApiBuilder<'_>) {
        let bot = |decl: MemberDecl| decl.roles(RoleSet::BOT).capability(Capability::Orders);
        let data = |name, forms, description| {
            MemberDecl::method(ApiHolder::of::<DataNode>(), name, forms, description)
                .capability(Capability::Orders)
        };
        api.ty::<DataNode>()
            .method(
                data(
                    "get",
                    &[&["key"]],
                    "the value of its table's entry `key`, a table or a list as a `Data`; `()` \
                         for a key it lacks, or of a list",
                ),
                |node: DataNode, key: ScriptText| Ok(node.get(key.as_str())),
            )
            .method(
                data(
                    "at",
                    &[&["index"]],
                    "the value of its list's item at `index`, from 0, a table or a list as a \
                         `Data`; `()` past its items, or of a table",
                ),
                |node: DataNode, index: i64| Ok(node.at(index)),
            )
            .method(
                data(
                    "text_at",
                    &[&["index"]],
                    "its list's item at `index` when it is a text; `()` for any other value, past \
                         its items, or of a table",
                ),
                |node: DataNode, index: i64| Ok(node.text_at(index)),
            )
            .method(
                data(
                    "len",
                    &[&[]],
                    "the count of its table's entries or its list's items",
                ),
                |node: DataNode| Ok(node.len()),
            )
            .method(
                data("keys", &[&[]], "its table's keys, in order; none of a list"),
                |node: DataNode| Ok(node.keys()),
            );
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
                let frame = ctx.frame();
                let call = frame
                    .extension::<BotCall>()
                    .expect("a bot's think runs in a frame of its call");
                let word = call.aim(action.as_str()).map(|aim| match aim {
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
            bot(MemberDecl::call(
                "cost",
                &[&["action", "resource"]],
                "what the action `action`, of any package, the first of its name, costs of the \
                     player resource `resource` at its first rank, 0 when it costs none of it; \
                     `()` for a name no package gives an action",
            )),
            |ctx: &mut Ctx, action: ScriptText, resource: ResourceId| -> Checked<ScriptValue> {
                let frame = ctx.frame();
                let call = frame
                    .extension::<BotCall>()
                    .expect("a bot's think runs in a frame of its call");
                let cost = call.cost(action.as_str(), resource);
                Ok(cost.map_or(ScriptValue::UNIT, ScriptValue::of))
            },
        )
        .call(
            bot(MemberDecl::call(
                "can_start",
                &[&["unit", "action"]],
                "whether `unit`, the bot's own, may start the train, the build or the cast of \
                     its slot that holds the action `action`, of any package, as the think \
                     began, as the order's own checks find it; a build's place and a cast's \
                     point or unit its order finds, so a cast at a unit is ready but for its \
                     target",
            )),
            |ctx: &mut Ctx, unit: Unit, action: ScriptText| Self::can_start(ctx, &unit, &action),
        )
        .call(
            bot(MemberDecl::call(
                "is_idle",
                &[&["unit"]],
                "whether `unit`, the bot's own, stood idle as the think began: no action \
                     under way, no target, nowhere to walk, no gather, no build and no guard",
            )),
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
            bot(MemberDecl::call(
                "order",
                &[&["units", "directive"]],
                "gives `units`, a list of the bot's own, the order `directive`, a table as an \
                     order script's `directive` writes it, once the think returns",
            )),
            |ctx: &mut Ctx, units: ScriptList, directive: ScriptMap| -> Checked<()> {
                Self::order(ctx, &units, directive)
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

    /// Whether the bot's own `unit` may start the action named `action`; one not its own fails.
    fn can_start(ctx: &Ctx, unit: &Unit, action: &ScriptText) -> Checked<bool> {
        Self::own(ctx, unit)?;
        let names = ctx.view().names();
        let frame = ctx.frame();
        let call = frame
            .extension::<BotCall>()
            .expect("a bot's think runs in a frame of its call");
        let mut startable = call.startable(unit.id);
        Ok(startable.any(|held| ScriptText::from(names.name(held)) == *action))
    }

    /// Whether the bot's own `unit` stood idle; one not its own fails.
    fn is_idle(ctx: &Ctx, unit: &Unit) -> Checked<bool> {
        Self::own(ctx, unit)?;
        let frame = ctx.frame();
        let call = frame
            .extension::<BotCall>()
            .expect("a bot's think runs in a frame of its call");
        Ok(call.idle(unit.id))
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
        let payer = ctx.frame().payer();
        payer.ok_or_else(|| ApiError::NotForRole.fail().into())
    }

    /// Queues the order `directive` to `units`; a list with a value that is no unit, a unit that
    /// is not the bot's own, as `can_start` and `is_idle` refuse one, or a table that reads as no
    /// directive, fails the call.
    fn order(ctx: &Ctx, units: &ScriptList, directive: ScriptMap) -> Checked<()> {
        let units = units
            .iter()
            .map(|value| value.clone().try_cast::<Unit>())
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| ApiError::NotAUnit.fail())?;
        for unit in &units {
            Self::own(ctx, unit)?;
        }
        let units = units.iter().map(|unit| unit.id).collect();
        let value = ScriptValue::of(directive);
        let directive = TomlValue::try_of(&value)
            .ok()
            .and_then(|value| value.read::<Directive<NamedRefs>>().ok())
            .ok_or_else(|| ApiError::NotADirective.fail())?;
        let mut frame = ctx.frame();
        let call = frame
            .extension_mut::<BotCall>()
            .expect("a bot's think runs in a frame of its call");
        call.give(ThinkOrder { units, directive });
        Ok(())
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
