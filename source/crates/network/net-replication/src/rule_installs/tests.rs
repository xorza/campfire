use bevy_app::App;
use bevy_ecs::resource::Resource;

use crate::rule_installs::RuleInstalls;

#[derive(Resource, Debug, Default, PartialEq, Eq)]
struct Ran(Vec<u8>);

/// The installs run in the order they were queued, each once, and a registry that sealed
/// keeps what it holds to run.
#[test]
fn installs_run_in_their_order_and_once() {
    let mut installs = RuleInstalls::default();
    for index in [1, 2] {
        installs.defer("test registry", move |app: &mut App| {
            app.world_mut().resource_mut::<Ran>().0.push(index);
        });
    }
    assert!(!installs.is_sealed());
    installs.seal("test registry");
    assert!(installs.is_sealed());
    let mut app = App::new();
    app.init_resource::<Ran>();
    installs.take().run(&mut app);
    installs.take().run(&mut app);
    assert_eq!(app.world().resource::<Ran>().0, [1, 2]);
}

#[test]
#[should_panic(
    expected = "the test registry takes a registration after its plugin finished, which sealed it"
)]
fn a_sealed_registry_defers_no_install() {
    let mut installs = RuleInstalls::default();
    installs.seal("test registry");
    installs.defer("test registry", |_: &mut App| {});
}
