use campfire_net_replication::ComponentRegistrator;
use campfire_net_replication::HistoryComponent;

use crate::interpolation_mode::InterpolationMode;
use crate::interpolation_registry::{self, DEFAULT_RULE_PRIORITY};
use crate::interpolation_rule::InterpolationRule;

/// Interpolation on a component's registration, which takes its mode from the registration's
/// replication kind.
#[expect(
    clippy::return_self_not_must_use,
    reason = "the call registers on the app; the returned registration only chains further calls"
)]
pub trait InterpolationRegistrationExt<'a, C, M>: ComponentRegistrator<'a, C, M> {
    /// Registers `rule` as the component's default interpolation rule, priority 0, the lowest,
    /// with no filter, from whole values or diffs as the component replicates, so any rule
    /// registered for it beside wins on the archetypes it matches. A bundle, a filter or another
    /// priority goes through `AppInterpolationExt` (11-net-stack/api.md, A component's
    /// `.interpolate` is its default rule).
    ///
    /// It also records the component's mode for every rule it is a member of, as
    /// [`InterpolationRegistrationExt::interpolate_in_rules`] does.
    ///
    /// # Panics
    ///
    /// When `rule` gives a priority, which a default rule takes none of.
    fn interpolate(self, rule: InterpolationRule<C>) -> Self
    where
        C: HistoryComponent,
        M: InterpolationMode<C>;

    /// Records the component's mode, whole values or diffs as it replicates, for the rules it is
    /// a member of, and registers no rule of its own: a component that replicates as diffs and
    /// interpolates only within a bundle records it so.
    fn interpolate_in_rules(self) -> Self
    where
        C: HistoryComponent,
        M: InterpolationMode<C>;
}

impl<'a, C, M, R> InterpolationRegistrationExt<'a, C, M> for R
where
    R: ComponentRegistrator<'a, C, M>,
{
    fn interpolate(self, rule: InterpolationRule<C>) -> Self
    where
        C: HistoryComponent,
        M: InterpolationMode<C>,
    {
        assert!(
            rule.priority.is_none(),
            "the default rule of {} takes no priority: a rule of another goes through \
             `AppInterpolationExt`",
            core::any::type_name::<C>()
        );
        let registration = self.into_component_registration();
        M::record(&mut interpolation_registry::open(registration.app));
        rule.register::<()>(registration.app, DEFAULT_RULE_PRIORITY);
        Self::from_component_registration(registration)
    }

    fn interpolate_in_rules(self) -> Self
    where
        C: HistoryComponent,
        M: InterpolationMode<C>,
    {
        let registration = self.into_component_registration();
        M::record(&mut interpolation_registry::open(registration.app));
        Self::from_component_registration(registration)
    }
}
