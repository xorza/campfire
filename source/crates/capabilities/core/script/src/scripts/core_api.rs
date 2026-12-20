use std::num::{NonZeroU64, NonZeroUsize};

use campfire_math::Num;
use campfire_values::{Block, TagProperty};

use crate::scripts::api_holder::ApiHolder;
use crate::scripts::api_version::ApiVersion;
use crate::scripts::ctx::{Ctx, Params};
use crate::scripts::data_tree::DataNode;
use crate::scripts::error::{ApiError, Checked};
use crate::scripts::frame::Frame;
use crate::scripts::member_decl::MemberDecl;
use crate::scripts::player_handle::PlayerHandle;
use crate::scripts::role_set::RoleSet;
use crate::scripts::script_api::api_builder::ApiBuilder;
use crate::scripts::script_call::ScriptCall;
use crate::scripts::script_text::ScriptText;
use crate::scripts::script_value::ScriptValue;
use crate::scripts::script_value::script_list::ScriptList;
use crate::scripts::status::Status;

/// The script API of the core: `ctx` itself, `ctx.params`, a data file's `Data`, the `Player`
/// handle's slot and comparisons, and the core's and the movement calls the script API plans.
#[derive(Debug)]
pub struct CoreApi;

impl CoreApi {
    pub fn register(api: &mut ApiBuilder<'_>) {
        let chance = MemberDecl::call(
            "chance",
            &[&["p"]],
            "true with probability `p`, from 0 to 1, from the secret stream",
        );
        api.ty::<Ctx>()
            .call(
                MemberDecl::value(
                    "params",
                    "the params: an ability's at its rank, a modifier's then its ability's, the mode's, or a bot's then the mode's",
                )
                .roles(RoleSet::SIM.and(RoleSet::BOT)),
                |ctx: &mut Ctx| Ok(Params(ctx.clone())),
            )
            .call(chance, |ctx: &mut Ctx, p: Num| Self::chance(ctx, p))
            .call(
                MemberDecl::call(
                    "pick",
                    &[&["list"]],
                    "an entry of `list`, each as likely, from the secret stream",
                ),
                |ctx: &mut Ctx, list: ScriptList| Self::pick(ctx, &list),
            )
            .call(
                MemberDecl::call(
                    "random_int",
                    &[&["min", "max"]],
                    "a whole number from `min` to `max`, both possible, each as likely, from the \
                     secret stream",
                ),
                |ctx: &mut Ctx, min: i64, max: i64| Self::random_int(ctx, min, max),
            );
        api.tag_property(
            TagProperty::Blocks(Block::Move),
            Status::Runs(ApiVersion::FIRST),
        )
        .tag_property(
            TagProperty::Blocks(Block::Use),
            Status::Runs(ApiVersion::FIRST),
        )
        .tag_property(TagProperty::Unselectable, Status::Runs(ApiVersion::FIRST))
        .tag_property(TagProperty::Attackable, Status::Runs(ApiVersion::FIRST));
        api.ty::<Params>()
            .index(|_, params: &mut Params, name: &str| params.get(name));
        let data = |name, forms, description| {
            MemberDecl::method(ApiHolder::of::<DataNode>(), name, forms, description)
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
        let player = ApiHolder::of::<PlayerHandle>();
        api.ty::<PlayerHandle>()
            .bind(
                MemberDecl::field(player, "player_slot", "its player slot's place, from 0"),
                |player: &mut PlayerHandle| i64::from(player.player_slot().get()),
            )
            .method(
                MemberDecl::operator(player, "==", "whether the two are one player"),
                |a: PlayerHandle, b: PlayerHandle| Ok(a == b),
            )
            .method(
                MemberDecl::operator(player, "!=", "whether the two are two players"),
                |a: PlayerHandle, b: PlayerHandle| Ok(a != b),
            );
    }

    /// Draws whether a chance of `p` comes true, on the running call's sequence.
    fn chance(ctx: &Ctx, p: Num) -> Checked<bool> {
        if !(Num::ZERO..=Num::ONE).contains(&p) {
            return Err(ApiError::NotAProbability.fail().into());
        }
        let mut frame = ctx.drawing()?;
        Ok(Self::draws(&mut frame).chance(p))
    }

    /// Draws an entry of `list`, each as likely, on the running call's sequence.
    fn pick(ctx: &Ctx, list: &[ScriptValue]) -> Checked<ScriptValue> {
        let Some(len) = NonZeroUsize::new(list.len()) else {
            return Err(ApiError::EmptyPick.fail().into());
        };
        let mut frame = ctx.drawing()?;
        let at = Self::draws(&mut frame).pick(len);
        Ok(list[at].clone())
    }

    /// Draws a whole number from `min` to `max`, each as likely, on the running call's sequence.
    fn random_int(ctx: &Ctx, min: i64, max: i64) -> Checked<i64> {
        let span = max
            .checked_sub(min)
            .and_then(|span| u64::try_from(span).ok())
            .and_then(|span| span.checked_add(1))
            .and_then(NonZeroU64::new)
            .ok_or_else(|| ApiError::NotARange.fail())?;
        let mut frame = ctx.drawing()?;
        let offset = Self::draws(&mut frame).below(span);
        Ok(min.wrapping_add_unsigned(offset))
    }

    fn draws(frame: &mut Frame) -> &mut ScriptCall {
        frame
            .extension_mut::<ScriptCall>()
            .expect("every match with scripts draws")
    }
}
