//! Every rule the workspace keeps, run as one test over one read of it, as Rust's `tidy` runs
//! the compiler's checks in one process: nextest runs each test in a process of its own, so a
//! test of each rule read and parsed the workspace once for each rule (02-engine-core.md, The
//! rules are one test).

use std::any::Any;
use std::panic::{self, AssertUnwindSafe};
use std::thread;

use campfire_threads::Parallel;

use crate::examined::Examined;
use crate::workspace::Workspace;
use crate::{
    bans, books, capabilities, citations, cycles, dev_dependencies, errors, layers, locals,
    manifests, nextest_filters, patches, platform, re_exports, replicon_importers, source_files,
    suffixes, test_homes, test_modules, test_support, trait_defaults, type_names, world,
};

/// A rule: its name, which is the path of its check, and the check, which panics on what breaks
/// it and gives what it examined.
#[derive(Debug, Clone, Copy)]
struct Rule {
    name: &'static str,
    check: fn(&Workspace) -> Examined,
}

/// Each of `checks`, named by its path.
macro_rules! rules {
    ($($check:path),* $(,)?) => {
        [$(Rule { name: stringify!($check), check: $check }),*]
    };
}

const RULES: [Rule; 60] = rules![
    bans::each_banned_call_goes_through_its_proxy_alone,
    bans::a_crates_clippy_toml_is_the_workspaces_with_its_own_entries,
    bans::no_tick_reads_removals_that_age_with_the_app,
    bans::no_capability_despawns_a_unit_past_its_removal,
    bans::each_crate_a_match_runs_on_bans_floats,
    bans::no_crate_a_match_runs_on_reads_the_wall_clock,
    bans::no_drawing_of_the_match_reads_the_frames_time,
    books::a_book_is_read_beside_its_world_by_reference,
    capabilities::genre_words::no_capability_names_a_genres_words,
    capabilities::genre_words::no_crate_names_a_game_outside_its_module,
    capabilities::lookups::a_name_is_looked_up_only_by_a_script_call_or_the_load,
    capabilities::part_names::a_parts_name_takes_its_declaring_modules_prefix,
    capabilities::roles::each_role_of_a_module_takes_the_modules_name,
    capabilities::sets::a_module_names_another_modules_sets_only_where_its_sets_run,
    citations::a_citation_names_a_decision_its_document_holds,
    citations::a_documents_link_names_a_file,
    cycles::no_crates_modules_import_each_other_in_a_cycle,
    cycles::no_production_path_starts_at_super,
    dev_dependencies::a_dev_dependency_adds_only_test_support,
    errors::every_error_the_workspace_writes_goes_through_its_report,
    layers::each_crate_requires_only_its_own_layer_or_lower,
    locals::a_tick_systems_local_is_scratch,
    manifests::common_and_each_proxy_depend_on_their_listed_crates_alone,
    manifests::only_common_names_the_crate_of_its_derives,
    manifests::only_a_proxy_depends_on_the_crates_it_proxies,
    manifests::the_design_marks_built_exactly_the_crates_of_the_workspace_with_their_kinds,
    manifests::each_crate_keeps_the_rule_of_its_kind,
    manifests::the_sim_reads_no_file_and_logs_nothing_and_the_protocol_reads_no_file,
    manifests::each_crate_takes_the_workspaces_lints,
    manifests::a_version_is_the_workspaces_and_a_feature_its_users,
    manifests::no_manifest_turns_on_a_refused_feature,
    manifests::each_crates_dir_is_its_package_name_without_the_prefix,
    manifests::a_test_build_turns_internals_on_and_code_has_one_gate_for_it,
    manifests::a_required_dependency_is_named_by_production_code,
    manifests::a_dev_dependency_is_named_by_its_crates_code,
    manifests::a_dev_dependency_turns_on_internals_that_gate_code,
    manifests::the_default_members_are_the_build_that_ships,
    manifests::each_optional_dependency_is_named_by_dep_and_has_no_implicit_feature,
    manifests::an_optional_dependency_is_named_by_library_code,
    nextest_filters::each_nextest_filter_names_a_test,
    patches::the_patch_table_holds_the_listed_patches_alone,
    platform::only_the_platform_module_names_an_os,
    re_exports::no_crate_re_exports_another_crate,
    re_exports::no_module_re_exports_its_own_crates_item,
    re_exports::no_module_names_a_sibling_by_the_roots_re_export,
    replicon_importers::only_the_listed_crates_import_replicon,
    source_files::a_files_imports_go_std_then_other_crates_then_its_own,
    source_files::a_module_is_gated_by_a_bare_cfg_of_test_or_internals,
    suffixes::a_declared_name_keeps_its_suffix,
    suffixes::a_package_data_struct_refuses_a_field_it_does_not_hold,
    test_homes::a_test_lives_in_the_lowest_crate_that_can_hold_it,
    test_modules::no_test_gate_holds_a_module_named_internals,
    test_modules::an_inline_test_module_holds_at_most_150_lines_and_40_percent_of_its_file,
    test_support::a_crate_has_one_bench_target_and_its_cases_live_in_bench_files,
    trait_defaults::a_declaration_trait_has_no_default_method,
    type_names::a_type_name_keeps_one_meaning,
    type_names::a_stack_feature_names_no_campfire_crate,
    world::a_free_function_that_takes_a_world_first_is_a_system,
    world::no_trait_is_a_test_trait_on_the_world_or_a_modules_trait_on_a_match,
    world::no_crate_names_another_crates_own_world_trait,
];

/// What breaks the rule `name` whose check `ran`: its panic, or that it examined nothing; none
/// for a rule kept.
fn verdict(name: &str, ran: thread::Result<Examined>) -> Option<String> {
    match ran {
        Ok(Examined(0)) => Some(format!("{name}: examined nothing")),
        Ok(Examined(_)) => None,
        Err(panic) => Some(format!("{name}: {}", message(&*panic))),
    }
}

/// What a check's panic says.
fn message(panic: &(dyn Any + Send)) -> &str {
    panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("a panic of no message")
}

#[test]
fn the_workspace_keeps_every_rule() {
    let workspace = Workspace::read();
    // The pass over each file, which every rule's check reads, runs before the checks, so a file
    // that does not parse fails once.
    workspace.sources();
    let broken: Vec<String> = Parallel::map(RULES.len(), |at| {
        let Rule { name, check } = RULES[at];
        verdict(
            name,
            panic::catch_unwind(AssertUnwindSafe(|| check(&workspace))),
        )
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(broken.is_empty(), "{}", broken.join("\n\n"));
}

#[test]
fn a_rule_that_examined_nothing_breaks_as_one_that_panicked() {
    assert_eq!(verdict("r", Ok(Examined(3))), None);
    assert_eq!(
        verdict("r", Ok(Examined(0))),
        Some("r: examined nothing".to_owned())
    );
    let panicked = panic::catch_unwind(|| -> Examined { panic!("a breach") });
    assert_eq!(verdict("r", panicked), Some("r: a breach".to_owned()));
}
