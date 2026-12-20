use bevy_app::Update;
use bevy_ecs::component::Component;
use bevy_ecs::query::ArchetypeFilter;
use bevy_replicon::client::confirm_history::ConfirmHistory;
use bevy_replicon::prelude::EntityDiffExt;
use bevy_replicon::prelude::{RepliconTick, RuleFns};
use bevy_replicon::shared::replication::registry::FnsId;
use bevy_replicon::shared::replication::registry::ReplicationRegistry;
use bevy_replicon::shared::replication::registry::test_fns::TestFnsEntityExt;
use campfire_net_connection::NetworkTarget;
use campfire_net_core::NetTick;
use campfire_net_core::TickInstant;
use campfire_net_replication::internals::*;
use campfire_net_replication::{
    AppComponentExt, ConfirmedHistory, ConfirmedTickMap, FullReplicated, HistoryState,
    Interpolated, InterpolatedSend, InterpolationTarget, Replicate,
};
use campfire_net_stepper::StepperSetup;
use campfire_net_stepper::{StepOrder, Stepper};
use serde::{Deserialize, Serialize};

use super::*;
use crate::app_interpolation_ext::AppInterpolationExt;
use crate::fixtures::delayed_app::DelayedApp;
use crate::fixtures::interpolation_layer::InterpolationStack;
use crate::fixtures::protocol::*;
use crate::interpolate::sample_history_with_interpolation;
use crate::interpolation_holders::{InterpolationHolders, ResolvedRule};
use crate::interpolation_mode::InterpolationMode;
use crate::interpolation_phase_systems::InterpolationPhaseSystems;
use crate::interpolation_registration_ext::InterpolationRegistrationExt;
use crate::interpolation_rule::{InterpolationRule, RuleWork};
use crate::interpolation_timeline::InterpolationTimeline;

#[derive(Component, Clone, Debug, Deserialize, PartialEq, Serialize)]
struct TestComp(f32);

#[derive(Component, Clone, Debug, PartialEq)]
struct TestComp2(f32);

#[derive(Debug, Component)]
struct Opted;

fn lerp(start: &TestComp, end: &TestComp, t: f32) -> TestComp {
    TestComp(start.0 + (end.0 - start.0) * t)
}

fn diff_lerp(start: &CompRepliconDiff, end: &CompRepliconDiff, t: f32) -> CompRepliconDiff {
    if t < 0.5 { start.clone() } else { end.clone() }
}

/// What a member of `C` writes its confirmed history with, from whole values.
fn full<C: HistoryComponent>() -> Option<HistoryFns> {
    let mut registry = InterpolationRegistry::default();
    <FullReplicated as InterpolationMode<C>>::record(&mut registry);
    match registry.member_mode(ComponentTypeId::of::<C>()) {
        Some(MemberMode::Replicated(fns)) => Some(fns),
        _ => None,
    }
}

/// The rule of one component `C`, which holds its history, filtered by `F`, as the registry
/// resolves it.
fn component_rule<C: HistoryComponent, F: ArchetypeFilter + 'static>(
    world: &mut World,
    priority: usize,
) -> RegisteredRule {
    RegisteredRule {
        members: vec![RuleMember::of::<C>(world, full::<C>())],
        priority,
        filter: RuleFilter::of::<F>(world),
    }
}

/// `history` sampled with `lerp`, as the component rule of `TestComp` samples it.
fn sample_for_rule(
    history: &ConfirmedHistory<TestComp>,
    interpolation_tick: NetTick,
    interpolation_overstep: f32,
) -> Option<HistoryState<TestComp>> {
    let RuleWork::Apply(interpolation) = InterpolationRule::with(lerp).work else {
        unreachable!("a rule made with a fn applies it");
    };
    sample_history_with_interpolation(
        interpolation.component(),
        history,
        interpolation_tick,
        interpolation_overstep,
        None,
    )
    .map(|state| match state {
        HistoryState::Updated(value) => HistoryState::Updated(value.into_owned()),
        HistoryState::Removed => HistoryState::Removed,
    })
}

fn setup_interpolation_diff_app() -> (App, FnsId) {
    let mut app = DelayedApp::at(NetTick::new(0)).build();
    app.register_component::<CompRepliconDiff>()
        .replicate_diff()
        .interpolate(InterpolationRule::history_only());
    app.finish();

    let fns_id =
        app.world_mut()
            .resource_scope(|world, mut registry: Mut<'_, ReplicationRegistry>| {
                let (_, fns_id) =
                    registry.register_rule_fns(world, RuleFns::<CompRepliconDiff>::new_diff());
                fns_id
            });
    (app, fns_id)
}

#[test]
fn a_diff_interpolation_applies_its_registered_sampler() {
    let mut app = DelayedApp::at(NetTick::new(0)).build();
    app.register_component::<CompRepliconDiff>()
        .replicate_diff()
        .interpolate(InterpolationRule::with(diff_lerp));
    app.insert_resource(InterpolationTimeline::at(TickInstant::from(NetTick::new(
        15,
    ))));
    app.finish();

    let mut history = ConfirmedHistory::<CompRepliconDiff>::default();
    history.insert_present(NetTick::new(10), RepliconTick::new(10), CompRepliconDiff(0));
    history.insert_present(
        NetTick::new(20),
        RepliconTick::new(20),
        CompRepliconDiff(10),
    );
    let entity = app
        .world_mut()
        .spawn((Interpolated, CompRepliconDiff(99), history))
        .id();

    // Apply alone: the history pass would seed and advance the history first.
    app.configure_sets(Update, InterpolationPhaseSystems::History.run_if(|| false));
    app.world_mut().run_schedule(Update);

    assert_eq!(
        app.world().get::<CompRepliconDiff>(entity),
        Some(&CompRepliconDiff(10))
    );
}

/// Interpolation marker setup can be registered before replication metadata.
#[test]
fn the_marker_fns_can_come_before_the_replication_registration() {
    let mut app = DelayedApp::at(NetTick::new(0)).build();

    app.register_interpolation_rule::<TestComp, ()>(InterpolationRule::with(lerp));
    app.register_component::<TestComp>().replicate();
    app.finish();

    let registry = app.world().resource::<InterpolationRegistry>();
    let entry = registry.components.get(ComponentTypeId::of::<TestComp>());
    assert!(entry.is_some_and(|entry| entry.marker_fns));
}

#[test]
#[should_panic(
    expected = "the interpolation registry takes a registration after its plugin finished"
)]
fn a_sealed_registry_refuses_a_rule() {
    let mut registry = InterpolationRegistry::default();
    let mut world = World::new();
    let rule = component_rule::<TestComp, ()>(&mut world, 0);
    registry.installs.seal(InterpolationRegistry::NAME);
    registry.insert_rule(rule);
}

#[test]
fn a_sample_past_the_end_takes_the_newest_value() {
    let mut history = ConfirmedHistory::<TestComp>::default();
    history.insert_present(NetTick::new(10), RepliconTick::new(10), TestComp(0.0));
    history.insert_present(NetTick::new(20), RepliconTick::new(20), TestComp(10.0));

    assert_eq!(
        sample_for_rule(&history, NetTick::new(30), 0.0),
        Some(HistoryState::Updated(TestComp(10.0)))
    );
    assert_eq!(
        sample_for_rule(&history, NetTick::new(20), 0.5),
        Some(HistoryState::Updated(TestComp(10.0)))
    );
}

#[test]
fn a_sample_of_one_keyframe_takes_its_value() {
    let mut history = ConfirmedHistory::<TestComp>::default();
    history.insert_present(NetTick::new(10), RepliconTick::new(10), TestComp(42.0));

    assert_eq!(sample_for_rule(&history, NetTick::new(5), 0.0), None);
    assert_eq!(
        sample_for_rule(&history, NetTick::new(10), 0.0),
        Some(HistoryState::Updated(TestComp(42.0)))
    );
    assert_eq!(
        sample_for_rule(&history, NetTick::new(50), 0.5),
        Some(HistoryState::Updated(TestComp(42.0)))
    );
}

#[test]
fn a_later_interpolated_marker_inserts_the_history_of_a_replicated_component() {
    let mut app = DelayedApp::at(NetTick::new(0)).build();
    app.register_component::<TestComp>()
        .replicate()
        .interpolate(InterpolationRule::history_only());
    app.finish();

    let replicon_tick = RepliconTick::new(11);
    app.world_mut()
        .resource_mut::<ConfirmedTickMap>()
        .bridge_record(replicon_tick, NetTick::new(42));

    let entity = app
        .world_mut()
        .spawn((TestComp(2.0), ConfirmHistory::new(replicon_tick)))
        .id();
    app.world_mut().run_schedule(Update);
    assert!(
        app.world()
            .get::<ConfirmedHistory<TestComp>>(entity)
            .is_none()
    );

    app.world_mut().entity_mut(entity).insert(Interpolated);
    app.world_mut().run_schedule(Update);

    let history = app
        .world()
        .entity(entity)
        .get::<ConfirmedHistory<TestComp>>()
        .unwrap();
    assert_eq!(
        history
            .start_present()
            .map(|entry| (entry.tick, entry.value.clone())),
        Some((NetTick::new(42), TestComp(2.0)))
    );
    assert!(
        !app.world().entity(entity).contains::<TestComp>(),
        "live interpolated component should be removed until the interpolation timeline reaches the history start tick"
    );
}

/// A winning disabled rule prevents lower-rule history initialization.
#[test]
fn a_winning_disabled_rule_initializes_no_lower_rule_history() {
    let mut app = DelayedApp::at(NetTick::new(0)).build();
    app.register_component::<TestComp>()
        .replicate()
        .interpolate(InterpolationRule::with(lerp));
    app.register_interpolation_rule::<TestComp, With<Opted>>(
        InterpolationRule::disabled().priority(100),
    );
    app.finish();

    let replicon_tick = record_confirmed_tick(&mut app, 42);
    let entity = app
        .world_mut()
        .spawn((TestComp(2.0), Opted, ConfirmHistory::new(replicon_tick)))
        .id();
    app.world_mut().entity_mut(entity).insert(Interpolated);
    app.world_mut().run_schedule(Update);

    assert_eq!(app.world().get::<TestComp>(entity), Some(&TestComp(2.0)));
    assert!(
        !app.world()
            .entity(entity)
            .contains::<ConfirmedHistory<TestComp>>()
    );
}

/// History and apply holding for every live/history presence combination.
#[test]
fn the_resolved_rules_hold_each_mix_of_live_and_history_members() {
    let mut world = World::new();
    let mut registry = InterpolationRegistry::default();

    let first_rule = registry.insert_rule(component_rule::<TestComp, ()>(&mut world, 1));
    let second_rule = registry.insert_rule(component_rule::<TestComp2, ()>(&mut world, 1));

    let bundle_rule = registry.insert_rule(RegisteredRule {
        members: vec![
            RuleMember::of::<TestComp>(&mut world, full::<TestComp>()),
            RuleMember::of::<TestComp2>(&mut world, full::<TestComp2>()),
        ],
        priority: 2,
        filter: RuleFilter::of::<()>(&mut world),
    });

    let both_live_no_history = world.spawn((TestComp(0.0), TestComp2(0.0))).id();
    let both_live_first_history = world
        .spawn((
            TestComp(0.0),
            TestComp2(0.0),
            ConfirmedHistory::<TestComp>::default(),
        ))
        .id();
    // This archetype represents both delayed insertion of TestComp2 before
    // its insertion tick and delayed removal after its removal tick.
    let only_first_both_histories = world
        .spawn((
            TestComp(0.0),
            ConfirmedHistory::<TestComp>::default(),
            ConfirmedHistory::<TestComp2>::default(),
        ))
        .id();
    let only_second_both_histories = world
        .spawn((
            TestComp2(0.0),
            ConfirmedHistory::<TestComp>::default(),
            ConfirmedHistory::<TestComp2>::default(),
        ))
        .id();
    let only_first_own_history = world
        .spawn((TestComp(0.0), ConfirmedHistory::<TestComp>::default()))
        .id();
    let only_second_own_history = world
        .spawn((TestComp2(0.0), ConfirmedHistory::<TestComp2>::default()))
        .id();
    let histories_only = world
        .spawn((
            ConfirmedHistory::<TestComp>::default(),
            ConfirmedHistory::<TestComp2>::default(),
        ))
        .id();
    let no_live_or_history = world.spawn_empty().id();

    let holding = |rule_id, holds_history, holds_apply| ResolvedRule {
        rule_id,
        holds_history,
        holds_apply,
    };
    let cases = std::vec![
        (
            "both live, no history yet",
            both_live_no_history,
            std::vec![holding(bundle_rule, true, true)],
        ),
        (
            "both live, one history missing",
            both_live_first_history,
            std::vec![holding(bundle_rule, true, true)],
        ),
        (
            "delayed insertion/removal of second member",
            only_first_both_histories,
            std::vec![
                holding(bundle_rule, true, false),
                holding(first_rule, false, true),
            ],
        ),
        (
            "delayed insertion/removal of first member",
            only_second_both_histories,
            std::vec![
                holding(bundle_rule, true, false),
                holding(second_rule, false, true),
            ],
        ),
        (
            "second member and its history absent",
            only_first_own_history,
            std::vec![holding(first_rule, true, true)],
        ),
        (
            "first member and its history absent",
            only_second_own_history,
            std::vec![holding(second_rule, true, true)],
        ),
        (
            "both histories retained, both live members absent",
            histories_only,
            std::vec![holding(bundle_rule, true, false)],
        ),
        (
            "no live members or histories",
            no_live_or_history,
            std::vec![],
        ),
    ];

    // History contents and change status deliberately do not appear in
    // this matrix. Holding depends only on archetype presence; sampling
    // and history maintenance interpret Updated/Removed entries later.
    let mut holders = InterpolationHolders::from_world(&mut world);
    for (name, entity, expected) in &cases {
        let entity_ref = world.entity(*entity);
        let archetype = entity_ref.archetype();
        let actual = holders.resolve(&registry, world.components(), archetype);
        assert_eq!(actual, expected.as_slice(), "unexpected holding for {name}");
    }
}

/// A bundle cannot list the same component type more than once.
#[test]
#[should_panic(expected = "interpolation bundle rules cannot contain duplicate component types")]
fn a_bundle_rule_refuses_a_component_type_twice() {
    let mut app = App::new();
    app.register_bundle_interpolation_rule::<(TestComp, TestComp), ()>(
        InterpolationRule::disabled(),
    );
    finish(&mut app, false);
}

#[test]
fn a_diff_interpolation_buffers_a_newer_diff_until_its_older_base_arrives() {
    let (mut app, fns_id) = setup_interpolation_diff_app();
    // Each message's userdata names its tick as the message starts to apply.
    let tick0 = record_confirmed_tick(&mut app, 0);

    let entity = app.world_mut().spawn(Interpolated).id();

    app.world_mut().entity_mut(entity).apply_write(
        diff_snapshot(0, &CompRepliconDiff(0)),
        fns_id,
        tick0,
    );

    let tick5 = record_confirmed_tick(&mut app, 5);
    app.world_mut()
        .entity_mut(entity)
        .apply_write(diff_message(5, &[4, 5]), fns_id, tick5);
    {
        let entity_ref = app.world().entity(entity);
        let history = entity_ref
            .get::<ConfirmedHistory<CompRepliconDiff>>()
            .unwrap();
        assert!(history.get_state_at(NetTick::new(5)).is_none());
    }

    let tick3 = record_confirmed_tick(&mut app, 3);
    app.world_mut()
        .entity_mut(entity)
        .apply_write(diff_message(3, &[1, 2, 3]), fns_id, tick3);

    let entity_ref = app.world().entity(entity);
    let history = entity_ref
        .get::<ConfirmedHistory<CompRepliconDiff>>()
        .unwrap();
    assert_eq!(
        history
            .get_state_at(NetTick::new(3))
            .and_then(HistoryState::value),
        Some(&CompRepliconDiff(3))
    );
    assert_eq!(
        history
            .get_state_at(NetTick::new(5))
            .and_then(HistoryState::value),
        Some(&CompRepliconDiff(5))
    );
}

/// A component's default rule takes the lowest priority, so a filtered rule registered after it,
/// at its default priority of 1, wins on the archetypes its filter matches, and the default rule
/// on the others (11-net-stack/api.md, A component's `.interpolate` is its default rule).
#[test]
fn a_filtered_rule_wins_over_the_default_rule_registered_before_it() {
    #[derive(Component)]
    struct Filtered;

    let mut app = DelayedApp::at(NetTick::new(0)).build();
    app.register_component::<TestComp>()
        .replicate()
        .interpolate(InterpolationRule::with(lerp));
    app.register_interpolation_rule::<TestComp, With<Filtered>>(InterpolationRule::with(lerp));
    app.finish();
    let world = app.world_mut();
    let filtered = world.spawn((TestComp(0.0), Filtered, Interpolated)).id();
    let plain = world.spawn((TestComp(0.0), Interpolated)).id();
    let mut holders = InterpolationHolders::from_world(world);
    let world = app.world();
    let registry = world.resource::<InterpolationRegistry>();
    let mut winner = |entity: Entity| {
        let entity = world.entity(entity);
        let resolved = holders.resolve(registry, world.components(), entity.archetype());
        resolved.first().map(|resolved| resolved.rule_id)
    };
    // The default rule is the first registered, 0; the filtered one 1.
    assert_eq!(winner(filtered), Some(InterpolationRuleId(1)));
    assert_eq!(winner(plain), Some(InterpolationRuleId(0)));
}

/// A bundle member that replicates as diffs writes its confirmed history from diffs: the mode its
/// own registration recorded, which the bundle's generic code cannot name.
#[test]
fn a_diff_bundle_member_writes_history_from_diffs() {
    let mut app = DelayedApp::at(NetTick::new(0)).build();
    app.register_component::<TestComp>().replicate();
    app.register_component::<CompRepliconDiff>()
        .replicate_diff()
        .interpolate_in_rules();
    app.register_bundle_interpolation_rule::<(TestComp, CompRepliconDiff), ()>(
        InterpolationRule::history_only(),
    );
    app.finish();
    let fns_id =
        app.world_mut()
            .resource_scope(|world, mut registry: Mut<'_, ReplicationRegistry>| {
                let (_, fns_id) =
                    registry.register_rule_fns(world, RuleFns::<CompRepliconDiff>::new_diff());
                fns_id
            });
    let tick0 = record_confirmed_tick(&mut app, 0);

    let entity = app.world_mut().spawn(Interpolated).id();
    app.world_mut().entity_mut(entity).apply_write(
        diff_snapshot(0, &CompRepliconDiff(7)),
        fns_id,
        tick0,
    );
    let tick3 = record_confirmed_tick(&mut app, 3);
    app.world_mut()
        .entity_mut(entity)
        .apply_write(diff_message(2, &[8, 9]), fns_id, tick3);

    let history = app
        .world()
        .get::<ConfirmedHistory<CompRepliconDiff>>(entity)
        .unwrap();
    assert_eq!(
        history
            .get_state_at(NetTick::new(0))
            .and_then(HistoryState::value),
        Some(&CompRepliconDiff(7))
    );
    // Diffs 1 and 2 follow snapshot 0, and each replaces the value: 9 at tick 3.
    assert_eq!(
        history
            .get_state_at(NetTick::new(3))
            .and_then(HistoryState::value),
        Some(&CompRepliconDiff(9))
    );
}

#[test]
#[should_panic(expected = "replicates as diffs and takes part in an interpolation rule")]
fn a_diff_bundle_member_without_a_recorded_mode_panics() {
    let mut app = DelayedApp::at(NetTick::new(0)).build();
    app.register_component::<TestComp>().replicate();
    app.register_component::<CompRepliconDiff>()
        .replicate_diff();
    app.register_bundle_interpolation_rule::<(TestComp, CompRepliconDiff), ()>(
        InterpolationRule::history_only(),
    );
    app.finish();
}

#[test]
#[should_panic(expected = "which no network replicates")]
fn a_history_rule_on_an_unreplicated_component_panics() {
    let mut app = DelayedApp::at(NetTick::new(0)).build();
    app.register_interpolation_rule::<TestComp2, ()>(InterpolationRule::history_only());
    app.finish();
}

#[test]
#[should_panic(expected = "registers for interpolation in two modes")]
fn a_component_interpolates_one_way() {
    let mut app = DelayedApp::at(NetTick::new(0)).build();
    app.register_component::<CompRepliconDiff>()
        .replicate_diff()
        .interpolate_in_rules();
    app.register_component::<CompRepliconDiff>()
        .interpolate_in_rules();
}

#[test]
#[should_panic(
    expected = "the interpolation registry takes a registration after its plugin finished"
)]
fn a_rule_after_the_app_finishes_panics() {
    let mut app = DelayedApp::at(NetTick::new(0)).build();
    app.finish();
    app.register_interpolation_rule::<TestComp2, ()>(InterpolationRule::disabled());
}

#[test]
fn a_history_only_component_gets_a_confirmed_history() {
    let mut stepper = Stepper::new(InterpolationStack::default(), StepperSetup::single());

    let server_entity = stepper
        .server_world_mut()
        .spawn((
            Replicate::to_clients(NetworkTarget::All),
            InterpolationTarget::to_clients(NetworkTarget::All),
            CompCustomInterp(1.0),
        ))
        .id();

    let server_entity_ref = stepper.server_world().entity(server_entity);
    assert!(server_entity_ref.contains::<InterpolatedSend>());
    assert!(
        !server_entity_ref.contains::<Interpolated>(),
        "an interpolation target must not mark the authoritative sender as interpolated"
    );

    stepper.frame_step(PROPAGATION_FRAMES);
    let client_entity = stepper.client_copy(0, server_entity).unwrap();
    {
        let client_entity_ref = stepper.client_world(0).entity(client_entity);
        assert!(
            client_entity_ref.get::<Interpolated>().is_some(),
            "entity should be interpolated on the client"
        );
        assert!(
            client_entity_ref.get::<InterpolatedSend>().is_none(),
            "the sender-only interpolation marker must not be materialized on the receiver"
        );
        let history = client_entity_ref
            .get::<ConfirmedHistory<CompCustomInterp>>()
            .expect("the initial component should be written directly to interpolation history");
        assert_eq!(
            history.newest_present().map(|entry| entry.value),
            Some(&CompCustomInterp(1.0)),
            "InterpolatedSend should select the history receive function in the initial update"
        );
    }

    stepper
        .server_world_mut()
        .entity_mut(server_entity)
        .insert(CompCustomInterp(2.0));
    stepper.step(2, stepper.frame_interval(), StepOrder::ServerFirst);

    let client_entity_ref = stepper.client_world(0).entity(client_entity);
    let history = client_entity_ref
        .get::<ConfirmedHistory<CompCustomInterp>>()
        .expect(
            "custom-interpolated components should get ConfirmedHistory on interpolated entities",
        );
    assert!(
        history.start_present().is_some(),
        "custom-interpolated history should contain at least one confirmed update"
    );
}

/// The end-to-end interpolation path for Replicon diff components:
/// server-side `apply_diff` produces diff replication, and the client stores
/// the materialized value in `ConfirmedHistory`.
#[test]
fn a_diff_interpolation_records_its_confirmed_history_from_replicon_diffs() {
    let mut stepper = Stepper::new(InterpolationStack::default(), StepperSetup::single());

    let server_entity = stepper
        .server_world_mut()
        .spawn((
            Replicate::to_clients(NetworkTarget::All),
            InterpolationTarget::to_clients(NetworkTarget::All),
            CompRepliconDiff(0),
        ))
        .id();
    stepper
        .server_world_mut()
        .entity_mut(server_entity)
        .apply_diff::<CompRepliconDiff>(0)
        .unwrap();

    stepper.step(1, stepper.frame_interval(), StepOrder::ServerFirst);
    let client_entity = stepper.client_copy(0, server_entity).unwrap();
    assert!(
        stepper
            .client_world(0)
            .entity(client_entity)
            .contains::<Interpolated>()
    );
    assert_eq!(
        newest_confirmed_value(stepper.client_app_mut(0), client_entity),
        Some(0)
    );

    stepper
        .server_world_mut()
        .entity_mut(server_entity)
        .apply_diff::<CompRepliconDiff>(1)
        .unwrap();
    stepper.step(1, stepper.frame_interval(), StepOrder::ServerFirst);

    assert_eq!(
        newest_confirmed_value(stepper.client_app_mut(0), client_entity),
        Some(1)
    );
}

/// A default rule takes no priority of its own.
#[test]
#[should_panic(expected = "TestComp takes no priority")]
fn a_default_rule_with_a_priority_panics() {
    let mut app = DelayedApp::at(NetTick::new(0)).build();
    app.register_component::<TestComp>()
        .replicate()
        .interpolate(InterpolationRule::with(lerp).priority(3));
}

/// The rules are kept by descending priority as each comes, the first registered first among
/// those of one priority: of the priorities 1, 5, 1, 5 and 0, the fives, the ones and the zero.
#[test]
fn the_rules_are_kept_by_priority_then_by_registration() {
    let mut world = World::new();
    let mut registry = InterpolationRegistry::default();
    for priority in [1, 5, 1, 5, 0] {
        registry.insert_rule(component_rule::<TestComp, ()>(&mut world, priority));
    }
    let order: Vec<usize> = registry.by_priority().map(|(id, _)| id.0).collect();
    assert_eq!(order, [1, 3, 0, 2, 4]);
}

impl InterpolationRegistry {
    pub(crate) const fn rule_count(&self) -> usize {
        self.rules.len()
    }
}
