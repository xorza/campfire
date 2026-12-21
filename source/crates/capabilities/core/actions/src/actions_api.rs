use campfire_common::PlayerSlot;
use campfire_declarations::ListedSet;
use campfire_script::{ApiBuilder, ApiVersion, Checked, Ctx, MemberDecl, Status};
use campfire_values::{ActionId, UnitType};

use crate::action_data::ActionData;
use crate::action_keys::ActionKeys;
use crate::actions_effect::ActionsEffect;
use crate::listed_effect::ListedEffects;
use crate::listed_effect::effect_data::EffectData;
use crate::planned_effect::PlannedEffect;
use crate::player_bars::{BarChange, BarredOrder, TypeBar, UnitCommand};

/// The script API of the action pipeline: what a unit's actions give it, and the fields of an
/// action's data that every kind reads.
#[derive(Debug)]
pub(crate) struct ActionsApi;

impl ActionsApi {
    pub(crate) fn register(api: &mut ApiBuilder<'_>) {
        api.fields(
            ActionData::TABLE,
            ApiVersion::FIRST,
            ActionKeys::pipeline_keys(),
        )
        .key(
            ListedEffects::TABLE,
            EffectData::TO,
            Status::Runs(ApiVersion::FIRST),
        );
        Self::register_bars(api);
        for planned in PlannedEffect::ALL {
            api.key(ListedEffects::TABLE, planned.name(), Status::Planned);
        }
    }

    /// The calls that bar a player from what it may order, and allow it again.
    fn register_bars(api: &mut ApiBuilder<'_>) {
        api.engine_enum::<UnitCommand>()
            .call(
                MemberDecl::mode_call(
                    "bar_action",
                    &[&["player", "type", "action"]],
                    "`player` may not order `action` of its units of `type`, until it is allowed",
                ),
                |ctx: &mut Ctx, player: PlayerSlot, unit_type: UnitType, action: ActionId| {
                    let order = BarredOrder::Action(action);
                    Self::bar(ctx, player, TypeBar { unit_type, order }, BarChange::Bar)
                },
            )
            .call(
                MemberDecl::mode_call(
                    "allow_action",
                    &[&["player", "type", "action"]],
                    "`player` may order `action` of its units of `type` again",
                ),
                |ctx: &mut Ctx, player: PlayerSlot, unit_type: UnitType, action: ActionId| {
                    let order = BarredOrder::Action(action);
                    Self::bar(ctx, player, TypeBar { unit_type, order }, BarChange::Allow)
                },
            )
            .call(
                MemberDecl::mode_call(
                    "bar_command",
                    &[&["player", "type", "command"]],
                    "`player` may not give its units of `type` the `UnitCommand` `command`, until \
                     it is allowed",
                ),
                |ctx: &mut Ctx, player: PlayerSlot, unit_type: UnitType, command: UnitCommand| {
                    let order = BarredOrder::Command(command);
                    Self::bar(ctx, player, TypeBar { unit_type, order }, BarChange::Bar)
                },
            )
            .call(
                MemberDecl::mode_call(
                    "allow_command",
                    &[&["player", "type", "command"]],
                    "`player` may give its units of `type` the `UnitCommand` `command` again",
                ),
                |ctx: &mut Ctx, player: PlayerSlot, unit_type: UnitType, command: UnitCommand| {
                    let order = BarredOrder::Command(command);
                    Self::bar(ctx, player, TypeBar { unit_type, order }, BarChange::Allow)
                },
            );
    }

    fn bar(ctx: &Ctx, player: PlayerSlot, bar: TypeBar, change: BarChange) -> Checked<()> {
        ctx.queue(ActionsEffect::Bar {
            player,
            bar,
            change,
        })
    }
}
