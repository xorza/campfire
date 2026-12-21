use campfire_actions::{ActionData, BarChange};
use campfire_codec::StructFields;
use campfire_common::PlayerSlot;
use campfire_math::Num;
use campfire_names::Filter;
use campfire_script::{
    ApiBuilder, ApiHolder, ApiVersion, CapabilityRefusal, Checked, Ctx, MemberDecl, PlayerHandle,
    Status, Unit,
};
use campfire_values::{Block, RelationSet, TagProperty, UnitType};
use campfire_visibility::DataKind;

use crate::build_data::BuildData;
use crate::drop_off_data::DropOffData;
use crate::error::ProductionRefusal;
use crate::gather_data::GatherData;
use crate::mode_power_data::{ModePowerData, PowerSpeedData};
use crate::mode_supply_data::ModeSupplyData;
use crate::node_data::NodeData;
use crate::production_column::ProductionColumn;
use crate::production_data::ProductionData;
use crate::production_effect::ProductionEffect;
use crate::requires_data::RequiresData;
use crate::supply_data::SupplyData;
use crate::train_data::TrainData;

/// What `production` gives scripts: what a unit carries, builds, trains and holds, and each
/// player's supply and power; and the data of `production` the release runs: a train's unit type
/// and requirements, a unit type's queue and supply, and the mode's supply and power rules.
#[derive(Debug)]
pub struct ProductionApi;

/// A count of a player's supply: what its units and trains use, or its cap.
#[derive(Debug, Clone, Copy)]
enum SupplyCount {
    Used,
    Cap,
}

/// A count of a player's power: what its units give, or what they take.
#[derive(Debug, Clone, Copy)]
enum PowerCount {
    Given,
    Used,
}

impl ProductionApi {
    pub(crate) fn register(api: &mut ApiBuilder<'_>) {
        let mut kinds: Vec<&'static str> = Vec::new();
        let sections = [
            StructFields::of::<TrainData>(),
            StructFields::of::<BuildData>(),
            StructFields::of::<GatherData>(),
        ];
        for field in sections.into_iter().flatten() {
            if !kinds.contains(field) {
                kinds.push(field);
            }
        }
        api.fields(ActionData::TABLE, ApiVersion::FIRST, kinds)
            .data::<ProductionData>(&[])
            .data::<SupplyData>(&[])
            .data::<ModeSupplyData>(&[])
            .data::<ModePowerData>(&[])
            .data::<PowerSpeedData>(&[])
            .data::<RequiresData>(&[])
            .tag_property(
                TagProperty::Blocks(Block::Produce),
                Status::Runs(ApiVersion::FIRST),
            )
            .tag_property(TagProperty::Cleared, Status::Runs(ApiVersion::FIRST))
            .data::<NodeData>(&[])
            .data::<DropOffData>(&[])
            .bind(
                MemberDecl::field(
                    ApiHolder::of::<Unit>(),
                    "load",
                    "the amount it carries, 0 with none",
                ),
                |unit: &mut Unit| ProductionColumn::load(unit),
            )
            .bind(
                MemberDecl::field(
                    ApiHolder::of::<Unit>(),
                    "site_progress",
                    "the share of its build's time its site reached, from 0 to 1, `()` when it is \
                     no site",
                ),
                |unit: &mut Unit| ProductionColumn::site_progress(unit),
            )
            .bind(
                MemberDecl::field(
                    ApiHolder::of::<Unit>(),
                    "queue",
                    "the unit types its queue trains, first the one under way, none with no queue",
                ),
                |unit: &mut Unit| ProductionColumn::queue(unit),
            )
            .bind(
                MemberDecl::field(
                    ApiHolder::of::<Unit>(),
                    "node_amount",
                    "the amount it holds as a node, `()` when it is no node",
                ),
                |unit: &mut Unit| ProductionColumn::node_amount(unit),
            )
            .bind(
                MemberDecl::field(
                    ApiHolder::of::<PlayerHandle>(),
                    "supply_used",
                    "what its living units and queued trains use of its supply",
                ),
                |ctx: &Ctx, player: &mut PlayerHandle| {
                    Self::supply(ctx, player.player_slot(), SupplyCount::Used)
                },
            )
            .bind(
                MemberDecl::field(
                    ApiHolder::of::<PlayerHandle>(),
                    "supply_cap",
                    "what its living, complete units give of supply, at most the mode's `max`",
                ),
                |ctx: &Ctx, player: &mut PlayerHandle| {
                    Self::supply(ctx, player.player_slot(), SupplyCount::Cap)
                },
            )
            .bind(
                MemberDecl::field(
                    ApiHolder::of::<PlayerHandle>(),
                    "power_given",
                    "what its living, complete units give of power",
                ),
                |ctx: &Ctx, player: &mut PlayerHandle| {
                    Self::power(ctx, player.player_slot(), PowerCount::Given)
                },
            )
            .bind(
                MemberDecl::field(
                    ApiHolder::of::<PlayerHandle>(),
                    "power_used",
                    "what its living, complete units take of power",
                ),
                |ctx: &Ctx, player: &mut PlayerHandle| {
                    Self::power(ctx, player.player_slot(), PowerCount::Used)
                },
            )
            .call(
                MemberDecl::mode_call(
                    "unit_count",
                    &[&["player", "type"]],
                    "how many living, complete units of the unit type `type` `player` owns, those \
                     inside a container among them, as the tick's start counted them, or its \
                     trains' start since",
                ),
                |ctx: &mut Ctx, player: PlayerSlot, unit_type: UnitType| -> Checked<i64> {
                    let count = ProductionColumn::unit_count(ctx.view(), player, unit_type);
                    Ok(i64::from(count))
                },
            )
            .call(
                MemberDecl::mode_call(
                    "set_node_amount",
                    &[&["unit", "amount"]],
                    "sets what the node `unit` holds to `amount`, a whole number from 0, as the \
                     call ends; nothing for a unit that is no node",
                ),
                |ctx: &mut Ctx, unit: Unit, amount: i64| Self::set_node_amount(ctx, &unit, amount),
            )
            .call(
                MemberDecl::mode_call(
                    "bar_making",
                    &[&["player", "filter"]],
                    "`player` may not order a train or a build of a unit type whose own tags \
                     `filter`, of the relations `all`, selects, until the filter is allowed; the \
                     mode's own orders it may",
                ),
                |ctx: &mut Ctx, player: PlayerSlot, filter: Filter| {
                    Self::making(ctx, player, filter, BarChange::Bar)
                },
            )
            .call(
                MemberDecl::mode_call(
                    "allow_making",
                    &[&["player", "filter"]],
                    "`player` may order the trains and builds `filter` barred again",
                ),
                |ctx: &mut Ctx, player: PlayerSlot, filter: Filter| {
                    Self::making(ctx, player, filter, BarChange::Allow)
                },
            )
            .call(
                MemberDecl::mode_call(
                    "cancel_trains",
                    &[&["player", "filter"]],
                    "cancels each train `player`'s units queue of a unit type whose own tags \
                     `filter`, of the relations `all`, selects, as the call ends, each giving back \
                     what it paid as a cancel does",
                ),
                |ctx: &mut Ctx, player: PlayerSlot, filter: Filter| {
                    let filter = Self::tags_alone(filter)?;
                    ctx.queue(ProductionEffect::CancelTrains { player, filter })
                },
            );
    }

    /// Bars `player` from making what `filter` selects, or allows it again, as `change` says.
    fn making(ctx: &Ctx, player: PlayerSlot, filter: Filter, change: BarChange) -> Checked<()> {
        let filter = Self::tags_alone(filter)?;
        ctx.queue(ProductionEffect::Making {
            player,
            filter,
            change,
        })
    }

    /// `filter`, one of tags alone; one of other relations fails the call.
    fn tags_alone(filter: Filter) -> Checked<Filter> {
        if filter.relations() == RelationSet::All {
            Ok(filter)
        } else {
            Err(ProductionRefusal::NotTagsAlone.fail().into())
        }
    }

    /// Sets what the node `unit` holds to `amount`; an amount below 0 or past a node's most fails
    /// the call.
    fn set_node_amount(ctx: &Ctx, unit: &Unit, amount: i64) -> Checked<()> {
        let amount = u32::try_from(amount).map_err(|_| ProductionRefusal::NotAnAmount.fail())?;
        ctx.queue(ProductionEffect::NodeAmount {
            unit: unit.id,
            amount,
        })
    }

    /// `player`'s supply as the view read the match: the count `count` names.
    fn supply(ctx: &Ctx, player: PlayerSlot, count: SupplyCount) -> Checked<i64> {
        ctx.view().admit_player(player, DataKind::Supply)?;
        let view = ctx.view();
        let supply = ProductionColumn::supply(view, player)
            .ok_or_else(|| ProductionRefusal::NoSupply.fail())?;
        let count = match count {
            SupplyCount::Used => supply.used(),
            SupplyCount::Cap => supply.cap(),
        };
        Ok(i64::try_from(count).expect("a supply count fits an integer"))
    }

    /// `player`'s power as the view read the match: the count `count` names.
    fn power(ctx: &Ctx, player: PlayerSlot, count: PowerCount) -> Checked<Num> {
        ctx.view().admit_player(player, DataKind::Supply)?;
        let power = ProductionColumn::power(ctx.view(), player)
            .ok_or_else(|| ProductionRefusal::NoPower.fail())?;
        Ok(match count {
            PowerCount::Given => power.given(),
            PowerCount::Used => power.used(),
        })
    }
}
