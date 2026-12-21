use campfire_common::Tick;
use campfire_sim::IdAllocator;
use campfire_values::{ActionId, Allegiance, ModifierId, PackageIndex, PlayerView, Rank, Team};

use super::*;
use crate::scripts::call_start::{ActionCast, Spent};
use crate::scripts::mode_scripts::ListPlace;

#[test]
fn a_call_draws_from_its_payers_budget_and_only_a_call_no_player_causes_waits() {
    let now = Tick::new(3);
    let unit = IdAllocator::default().allocate();
    let slot = PlayerSlot::new(1);
    let package = PackageIndex::MODE;
    let cast = CastCall::of(ActionCast {
        action: ActionId::new(0),
        rank: Rank::FIRST,
        caster: unit,
        allegiance: Allegiance {
            team: Team::new(0),
            owner: None,
        },
        package,
    });
    let hook = ModifierCall::of(ModifierId::new(0), package, 0);
    let sourced = ModifierCall {
        source: Some(unit),
        ..hook
    };
    let payer = Some(slot);
    let cases = [
        // A cast by a player's unit, and one by a unit no player controls or that is gone.
        (
            CallStart::cast(CastCall { payer, ..cast }, now),
            Some(BudgetOf::Player(slot)),
            Spent::Fails,
        ),
        (
            CallStart::cast(cast, now),
            Some(BudgetOf::Think),
            Spent::Fails,
        ),
        // A modifier's hook from a player's unit, from another unit, and from no source.
        (
            CallStart::hook(ModifierCall { payer, ..sourced }, now),
            Some(BudgetOf::Player(slot)),
            Spent::Fails,
        ),
        (
            CallStart::hook(sourced, now),
            Some(BudgetOf::Think),
            Spent::Fails,
        ),
        (
            CallStart::hook(hook, now),
            Some(BudgetOf::Mode),
            Spent::Fails,
        ),
        // The mode's event, its answer to a player's input, and an event past its queue's bound,
        // which draws from none.
        (
            CallStart::mode(ModeScriptCall::UNLISTED, now),
            Some(BudgetOf::Mode),
            Spent::Waits,
        ),
        (
            CallStart::mode(
                ModeScriptCall {
                    payer,
                    ..ModeScriptCall::UNLISTED
                },
                now,
            ),
            Some(BudgetOf::Player(slot)),
            Spent::Fails,
        ),
        (
            CallStart::mode(
                ModeScriptCall {
                    draws_from: DrawsFrom::Nothing,
                    ..ModeScriptCall::listed(ListPlace::FIRST)
                },
                now,
            ),
            None,
            Spent::Waits,
        ),
        // A think, a pure hook and a bot's think, which reads, the last from its driver's budget.
        (
            CallStart::think(unit, PackageIndex::MODE, now),
            Some(BudgetOf::Think),
            Spent::Waits,
        ),
        (CallStart::pure(ListPlace::FIRST, now), None, Spent::Waits),
        (
            CallStart::bot(
                PlayerView {
                    player_slot: slot,
                    team: Team::new(0),
                    out: false,
                },
                now,
            ),
            None,
            Spent::Waits,
        ),
    ];
    for (start, budget, spent) in cases {
        assert_eq!(
            (BudgetOf::of_call(&start), start.when_spent()),
            (budget, spent),
            "{start:?}"
        );
    }
}
