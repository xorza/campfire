use bevy_app::{App, Update};
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_replicon::shared::replication::diff::Diffable;
use campfire_net_replication::{ComponentRegistry, ComponentTypeId, HistoryComponent};
use campfire_net_replication::{DiffReplicated, FullReplicated, NotReplicated, ReplicationKind};

use crate::history_receive::{register_diff_marker_fns, register_marker_fns};
use crate::interpolate;
use crate::interpolation_phase_systems::InterpolationPhaseSystems;
use crate::interpolation_registry::InterpolationRegistry;
use crate::interpolation_registry::member_mode::{HistoryFns, MemberMode};
use crate::interpolation_registry::registered_rule::RuleMember;
use crate::pending_diffs::{Diffs, PendingDiffs, WholeValues};

/// How a component of a replication kind takes part in interpolation: from whole values, from
/// diffs, or, unreplicated, with no confirmed history.
pub trait InterpolationMode<C> {
    /// Records how the component's confirmed history is written, for each rule it is a member
    /// of.
    fn record(registry: &mut InterpolationRegistry);
}

impl<C: HistoryComponent> InterpolationMode<C> for NotReplicated {
    fn record(registry: &mut InterpolationRegistry) {
        registry.record_member::<C>(MemberMode::Local);
    }
}

impl<C: HistoryComponent> InterpolationMode<C> for FullReplicated {
    fn record(registry: &mut InterpolationRegistry) {
        let fns = HistoryFns {
            replication: ReplicationKind::Full,
            install_history: install_history::<C, WholeValues>,
            register_markers: register_marker_fns::<C>,
        };
        registry.record_member::<C>(MemberMode::Replicated(fns));
    }
}

impl<C: HistoryComponent + Diffable> InterpolationMode<C> for DiffReplicated {
    fn record(registry: &mut InterpolationRegistry) {
        let fns = HistoryFns {
            replication: ReplicationKind::Diff,
            install_history: install_history::<C, Diffs>,
            register_markers: register_diff_marker_fns::<C>,
        };
        registry.record_member::<C>(MemberMode::Replicated(fns));
    }
}

/// Installs the system that maintains the confirmed history of `C` from what `P` receives.
fn install_history<C: HistoryComponent, P: PendingDiffs<C> + 'static>(app: &mut App) {
    app.add_systems(
        Update,
        interpolate::update_confirmed_history::<C, P>.in_set(InterpolationPhaseSystems::History),
    );
}

/// Builds the member of `C` of a rule that `holds_history` or not, in the mode `C`'s registration
/// recorded, or else the one its replication gives: whole values for a member that registered
/// with `.replicate()` alone, and none for one no network replicates.
///
/// # Panics
///
/// When `C` replicates as diffs and recorded no mode, or the rule holds the history of a
/// component no network replicates.
pub(crate) fn member<C: HistoryComponent>(app: &mut App, holds_history: bool) -> RuleMember {
    let type_id = ComponentTypeId::of::<C>();
    let replication = app
        .world()
        .get_resource::<ComponentRegistry>()
        .and_then(|registry| registry.replication(&type_id));
    let mut registry = app.world_mut().resource_mut::<InterpolationRegistry>();
    if registry.member_mode(type_id).is_none() {
        match replication {
            Some(ReplicationKind::Full) => {
                <FullReplicated as InterpolationMode<C>>::record(&mut registry);
            }
            Some(ReplicationKind::Diff) => panic!(
                "{} replicates as diffs and takes part in an interpolation rule: its \
                 registration records its mode with `.interpolate(..)`",
                core::any::type_name::<C>()
            ),
            None => <NotReplicated as InterpolationMode<C>>::record(&mut registry),
        }
    }
    InterpolationRegistry::build_member::<C>(app, holds_history)
}
