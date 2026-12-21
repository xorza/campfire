use proc_macro2::Ident;
use syn::punctuated::Punctuated;
use syn::visit::{self, Visit};
use syn::{Expr, ExprCall, ExprMethodCall, ExprPath, Macro, Token};

use crate::capabilities::{NamedFile, Naming, capability, in_capability, named_files};
use crate::examined::Examined;
use crate::parsed_code::ParsedCode;
use crate::workspace::Workspace;

/// The bots' crate, whose scripts name unit types, beside the capability crates.
const BOTS: &str = "crates/session/bots";

/// Every lookup by name that the production code of the capability crates and the bots' crate
/// calls, by file: a method or function whose last segment ends in `named`, with its generic
/// arguments or none, as each lookup of an id by its name is spelled, a table's `named` the most.
/// Each runs in a script call, which resolves the names it is given once, as its arguments' types
/// take them, in the load, which resolves the packages' names once, or as a bot starts. The test
/// fails when a lookup appears and when one listed here is gone.
const LOOKUPS: [(&str, &str); 171] = [
    // The load, each module's books by their builders.
    ("abilities/recharge_effect_data.rs", "try_named"),
    ("actions/action_book.rs", "named"),
    ("actions/action_load.rs", "named"),
    ("actions/action_names.rs", "named"),
    ("actions/action_names.rs", "try_named"),
    ("actions/action_parts.rs", "cost_target_named"),
    ("actions/action_parts.rs", "try_named"),
    ("actions/action_parts.rs", "type_named"),
    ("actions/action_rules.rs", "named"),
    ("actions/action_slots/mod.rs", "try_named"),
    ("actions/amount.rs", "param_named"),
    ("actions/cost_target.rs", "named"),
    ("actions/effect_names.rs", "try_named"),
    ("actions/end_tethered_effect_data.rs", "try_named"),
    ("actions/listed_effect/effect_data.rs", "named"),
    ("actions/loaded_action.rs", "named"),
    ("actions/player_bars.rs", "try_named"),
    ("actions/slot_claims.rs", "named"),
    ("actions/slot_kinds.rs", "named"),
    ("actions/replace_effect_data.rs", "try_named"),
    ("actions/spawn_effect_data.rs", "try_named"),
    ("areas/area_spec.rs", "try_named"),
    ("areas/land_effect_data.rs", "try_named"),
    ("books/load_names.rs", "named"),
    ("combat/ability_target_book.rs", "try_named"),
    ("combat/armor_book.rs", "named"),
    ("combat/assists.rs", "try_named"),
    ("combat/attack_effect_data.rs", "try_named"),
    ("combat/barrels/mod.rs", "try_named"),
    ("combat/combat_book/mod.rs", "named"),
    ("combat/combat_book/mod.rs", "try_named"),
    ("combat/damage_effect_data.rs", "try_named"),
    ("combat/death_actions.rs", "named"),
    ("combat/death_actions.rs", "try_named"),
    ("combat/deploy.rs", "try_named"),
    ("combat/detonate_effect_data.rs", "named"),
    ("combat/detonate_effect_data.rs", "try_named"),
    ("combat/mine_spec.rs", "named"),
    ("combat/mine_spec.rs", "try_named"),
    ("combat/mode_combat_data.rs", "try_named"),
    ("combat/on_death/mod.rs", "named"),
    ("combat/pulses.rs", "named"),
    ("combat/pulses.rs", "try_named"),
    ("combat/respond_effect_data.rs", "try_named"),
    ("combat/responses.rs", "named"),
    ("combat/responses.rs", "try_named"),
    ("combat/second_life.rs", "try_named"),
    ("combat/undying.rs", "try_named"),
    ("combat/target_modifier_book.rs", "try_named"),
    ("combat/type_struck.rs", "named"),
    ("combat/turret/mod.rs", "try_named"),
    ("combat/weapon_names.rs", "named"),
    ("declarations/book_cx/mod.rs", "named"),
    ("interaction/capture_effect_data.rs", "try_named"),
    ("interaction/enter_spec.rs", "named"),
    ("interaction/enter_spec.rs", "type_named"),
    ("interaction/enter_spec.rs", "try_named"),
    ("interaction/interaction_rules.rs", "type_named"),
    ("interaction/pickup_spec.rs", "try_named"),
    ("interaction/use_slot.rs", "try_named"),
    ("interaction/use_spec.rs", "try_named"),
    ("items/inventory.rs", "try_named"),
    ("items/item_book.rs", "try_named"),
    ("items/items_rules.rs", "named"),
    ("items/shop.rs", "try_named"),
    ("mode/game_map.rs", "named"),
    ("mode/host_picks.rs", "named"),
    ("mode/mode_data.rs", "named"),
    ("mode/mode_map/mod.rs", "named"),
    ("mode/mode_map/mod.rs", "type_named"),
    ("mode/mode_units.rs", "named"),
    ("mode/resource_effect_data.rs", "try_named"),
    ("mode/steal_effect_data.rs", "try_named"),
    ("mode/tally_book.rs", "try_named"),
    ("navigation/crowd_book.rs", "named"),
    ("navigation/crush_spec.rs", "try_named"),
    ("navigation/deck_book.rs", "named"),
    ("navigation/footing.rs", "named"),
    ("navigation/navigation_books.rs", "named"),
    ("navigation/rail/railcar_spec.rs", "try_named"),
    ("navigation/remains_data.rs", "named"),
    ("orders/beacon_book.rs", "type_named"),
    ("orders/stance_id.rs", "named"),
    ("production/book_builders.rs", "named"),
    ("production/book_builders.rs", "type_named"),
    ("production/gather_spec.rs", "named"),
    ("production/power_book.rs", "try_named"),
    ("production/build_book.rs", "type_named"),
    ("production/requirement_book.rs", "named"),
    ("production/requirement_book.rs", "type_named"),
    ("production/queued_spec.rs", "type_named"),
    ("production/rebuild_spec.rs", "type_named"),
    ("production/research_spec.rs", "named"),
    ("progression/experience_book.rs", "try_named"),
    ("progression/perk_book/mod.rs", "named"),
    ("progression/perk_effect_data.rs", "try_named"),
    ("progression/track_modifier_book.rs", "try_named"),
    ("progression/tracks/track_book.rs", "named"),
    ("progression/tracks/type_tracks.rs", "try_named"),
    ("progression/xp_effect_data.rs", "try_named"),
    ("projectiles/decoy_spec.rs", "type_named"),
    ("values/names.rs", "named"),
    (
        "script/scripts/script_facts/function_scopes.rs",
        "hook_named",
    ),
    ("stats/action_params.rs", "named"),
    ("stats/modifier_actions.rs", "named"),
    ("stats/modifier_book.rs", "named"),
    ("stats/modifier_book.rs", "try_named"),
    ("stats/modifier_effect_data.rs", "try_named"),
    ("stats/modifier_spec.rs", "named"),
    ("stats/modifiers_data.rs", "named"),
    ("stats/param_book.rs", "named"),
    ("stats/purge_effect_data.rs", "try_named"),
    ("stats/restore_effect_data.rs", "try_named"),
    ("stats/stat_book.rs", "named"),
    ("stats/stat_book.rs", "try_named"),
    ("stats/type_passive.rs", "named"),
    ("stats/type_pools.rs", "named"),
    ("stats/type_upgrades.rs", "named"),
    ("stats/type_upgrades.rs", "try_named"),
    ("units/bodies/collision_data.rs", "named"),
    ("units/contracts/pool_id.rs", "named"),
    ("units/types/declared_tags.rs", "named"),
    ("units/types/unit_types.rs", "named"),
    ("units/units_rules.rs", "named"),
    ("values/stat.rs", "named"),
    ("vision/detected_tag.rs", "try_named"),
    // The load of a sortie's stranded loss, its damage kind by name.
    ("airfields/run_effect_data.rs", "try_named"),
    ("airfields/sortie_data.rs", "named"),
    // The load, and the host's settings as the server starts.
    ("visibility/mode_visibility.rs", "named"),
    ("visibility/setting/mod.rs", "named"),
    // A bot's script, each unit type it names resolved once as its bot starts, and each action
    // a think's order names, by the action book's index of names.
    ("bots/bot_script/bot_names.rs", "actions_named"),
    ("bots/bot_script/bot_names.rs", "named"),
    ("bots/bot_script/bot_names.rs", "try_named"),
    // `ctx.cost` and a bot's `ctx.aim`, script calls, the action each names by the action book's
    // index.
    ("actions/actions_column.rs", "actions_named"),
    ("bot/bot_api.rs", "named"),
    // A mode's order of a region, a script call, the region its marker names.
    ("order/mode_refs.rs", "named"),
    // The load, and a filter a script names.
    ("names/filter.rs", "named"),
    ("names/match_names.rs", "named"),
    ("names/kind_names.rs", "named"),
    ("values/filter_data.rs", "named"),
    // A probe's unit type, as a command line or a test names it.
    ("match_probe/probe_spec.rs", "named"),
    // Script calls, each argument by its type, and the mode inputs, whose names enter with the
    // players' inputs.
    ("actions/slot_kind.rs", "named"),
    ("mode/bounty_book.rs", "try_named"),
    ("mode/caption_id.rs", "named"),
    ("mode/choice_id.rs", "named"),
    ("mode/marker_tag.rs", "named"),
    ("mode/mode_api.rs", "loadout_ability_named"),
    ("mode/mode_api.rs", "offer_named"),
    ("mode/mode_call.rs", "param_named"),
    ("mode/mode_core.rs", "named"),
    ("mode/mode_hooks.rs", "input_type_named"),
    ("mode/mode_music_id.rs", "named"),
    ("mode/mode_schema.rs", "named"),
    ("mode/mode_script.rs", "named"),
    ("mode/mode_sound_id.rs", "named"),
    ("mode/roster.rs", "named"),
    ("mode/tally_id.rs", "named"),
    ("mode/timer_id.rs", "named"),
    ("mode/type_income.rs", "try_named"),
    ("mode/victory.rs", "try_named"),
    ("script/scripts/id_args.rs", "named"),
    ("script/scripts/script_api/api_builder.rs", "named"),
    ("script/scripts/script_api/mod.rs", "hook_named"),
    ("script/scripts/state_decl/state_schema.rs", "named"),
    ("script/scripts/view_api.rs", "param_named"),
    ("names/tag_names.rs", "named"),
    ("names/tag_names.rs", "try_named"),
    ("stats/param_table.rs", "named"),
    ("stats/stats_call.rs", "named"),
    ("units/contracts/stat_id.rs", "named"),
    ("values/name_table.rs", "named"),
];

pub(crate) fn a_name_is_looked_up_only_by_a_script_call_or_the_load(
    workspace: &Workspace,
) -> Examined {
    // The capability crates, and the bots' crate, whose scripts name unit types.
    let sources = named_files(workspace, |krate| {
        let bots = krate.path == BOTS;
        capability(krate).or_else(|| bots.then(|| Naming::Under("bots".to_owned())))
    });
    let examined = Examined(sources.len());
    let mut found = Vec::new();
    for NamedFile { path, file } in sources {
        found.extend((file.findings().lookups.iter()).map(|lookup| (path.clone(), lookup.clone())));
    }
    found.sort();
    found.dedup();
    let mut known: Vec<(String, String)> = LOOKUPS
        .iter()
        .map(|&(file, lookup)| (file.to_owned(), lookup.to_owned()))
        .collect();
    known.sort();
    assert_eq!(found, known, "lookups by name");
    examined
}

/// The lookups `production`, the production code of the file at `path`, a capability crate's or
/// the bots' crate's, calls: each method and each function whose last segment ends in `named`,
/// with its generic arguments or none, as `syn` parses the calls; none of another file.
pub(crate) fn lookups(path: &str, production: &ParsedCode<'_>) -> Vec<String> {
    let bots = path
        .strip_prefix(BOTS)
        .is_some_and(|rest| rest.starts_with('/'));
    // A file that names no lookup calls none, and its parse is skipped.
    if !(in_capability(path) || bots) || !production.code.contains("named") {
        return Vec::new();
    }
    let mut calls = Lookups::default();
    calls.visit_file(production.file());
    calls.0
}

/// The lookups a walk of one file found.
#[derive(Debug, Default)]
struct Lookups(Vec<String>);

impl Lookups {
    fn take(&mut self, name: &Ident) {
        let name = name.to_string();
        if name.ends_with("named") {
            self.0.push(name);
        }
    }
}

impl<'ast> Visit<'ast> for Lookups {
    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        self.take(&call.method);
        visit::visit_expr_method_call(self, call);
    }

    /// A macro's arguments, where they parse as expressions, as a script argument's lookup is
    /// written in one.
    fn visit_macro(&mut self, mac: &'ast Macro) {
        if let Ok(args) = mac.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated) {
            let mut inner = Self::default();
            for arg in &args {
                inner.visit_expr(arg);
            }
            self.0.extend(inner.0);
        }
    }

    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if let Expr::Path(ExprPath { path, .. }) = &*call.func
            && let Some(last) = path.segments.last()
        {
            self.take(&last.ident);
        }
        visit::visit_expr_call(self, call);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lookup_is_each_call_whose_last_segment_ends_in_named() {
        // A method, a turbofish's, a path's, and a wrapper of another name than `named` are each
        // a lookup; a function's own name, and a call of no such name, are none.
        let code = "fn named(x: u8) { a.named(\"x\"); b.named::<T>(\"y\"); Names::type_named(c); \
                    d.unit_type(e); f(named); arg!(Id, |ctx, name| ctx.param_named(name)); }";
        assert_eq!(
            lookups(
                "crates/session/bots/src/a.rs",
                &ParsedCode::new("a.rs", code)
            ),
            ["named", "named", "type_named", "param_named"]
        );
    }
}
