use crate::bans::TICK_CRATES;
use crate::examined::Examined;
use crate::workspace::Workspace;
use crate::wrapped_name::WrappedName;

/// What a system of the crates a tick runs keeps in a `Local`: a scratch it clears or refills
/// each run, as the state registry restores no `Local` and a restored match would read another
/// value. Each scratch struct is named here, as a source cannot show that a type's contents last
/// no longer than a run.
const SCRATCH: [&str; 16] = [
    "Vec",
    "Ordered",
    "QueryState",
    "SystemState",
    "Blocking",
    "Broadphase",
    "CarriedRiders",
    "DamageScratch",
    "Network",
    "OrderGroup",
    // A mode's queue of events, which `ModeHooks::answer` swaps back each run.
    "Q",
    "RefreshScratch",
    "RoomScratch",
    "RouteAsks",
    "SelectWork",
    "Steering",
];

/// Each `Local` of `named`, a file's at `path`, whose type is no scratch: by its path, its line
/// and its type.
fn kept_locals(path: &str, named: &[WrappedName]) -> Vec<String> {
    (named.iter())
        .filter(|named| !SCRATCH.contains(&named.name.as_str()))
        .map(|named| format!("{path}:{} {}", named.line, named.name))
        .collect()
}

pub(crate) fn a_tick_systems_local_is_scratch(workspace: &Workspace) -> Examined {
    let mut found = Vec::new();
    let mut examined = 0;
    for file in workspace.sources() {
        if TICK_CRATES.iter().any(|dir| file.path.starts_with(dir)) {
            examined += 1;
            found.extend(kept_locals(&file.path, &file.findings().local_names));
        }
    }
    assert_eq!(found, Vec::<String>::new());
    Examined(examined)
}

#[test]
fn the_local_rule_finds_each_local_of_no_scratch() {
    let named =
        [("Vec", 1), ("Ordered", 2), ("u64", 3), ("Sprite", 4)].map(|(name, line)| WrappedName {
            line,
            name: name.to_owned(),
        });
    assert_eq!(kept_locals("a.rs", &named), ["a.rs:3 u64", "a.rs:4 Sprite"]);
}
