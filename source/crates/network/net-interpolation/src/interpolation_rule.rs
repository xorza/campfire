use core::fmt;

use bevy_app::App;
use bevy_curve::Ease;
use bevy_ecs::component::Component;
use bevy_ecs::query::ArchetypeFilter;
use campfire_net_frame_interpolation::{RuleFilter, linear_lerp};
use campfire_net_replication::HistoryComponent;

use crate::interpolate::install_component_interpolation;
use crate::interpolation_fn::{InterpolationFn, IntoCxLerpFn, IntoLerpFn};
use crate::interpolation_mode;
use crate::interpolation_registry::{self, InterpolationRegistry};

/// An interpolation rule a caller registers: the work the stack does for its target `S`, a
/// component or a bundle of them, and the priority it takes among the rules that match an
/// archetype.
///
/// Rules are evaluated per interpolated archetype and component type. If multiple rules match
/// the same archetype, priority is resolved independently for history and apply behavior.
/// Histories can represent temporarily absent members, while apply requires every live member.
/// A bundle may therefore maintain `(A, B)` histories while a standalone rule applies `A` until
/// `B` becomes live again.
pub struct InterpolationRule<S> {
    pub(crate) work: RuleWork<S>,
    pub(crate) priority: Option<usize>,
}

/// The work a rule holds: one choice, which says both whether it keeps its members' histories
/// and what it writes with.
pub(crate) enum RuleWork<S> {
    /// Keeps the histories, and writes the live members with the fn.
    Apply(InterpolationFn<S>),
    /// Keeps the histories, and writes nothing.
    HistoryOnly,
    /// Keeps nothing and writes nothing.
    Disabled,
}

impl<S> RuleWork<S> {
    /// Whether the rule keeps its members' confirmed histories.
    pub(crate) const fn holds_history(&self) -> bool {
        matches!(self, Self::Apply(_) | Self::HistoryOnly)
    }
}

impl<S> InterpolationRule<S> {
    const fn of(work: RuleWork<S>) -> Self {
        Self {
            work,
            priority: None,
        }
    }

    /// The full delayed pipeline, with a fn of a fraction: the stack stores received values in
    /// each member's [`ConfirmedHistory`](campfire_net_replication::ConfirmedHistory), prepares
    /// it every frame, samples it at the interpolation timeline and writes the live members with
    /// `interpolation`. A bundle's members each keep a history of their own before the tuple's
    /// fn is called.
    pub fn with<M>(interpolation: impl IntoLerpFn<S, M>) -> Self {
        Self::of(RuleWork::Apply(interpolation.into_interpolation_fn()))
    }

    /// The full delayed pipeline, with a fn that receives the sample's interval, as a Hermite
    /// curve needs, whose endpoint derivatives scale by the duration between the sampled states.
    pub fn with_cx<M>(interpolation: impl IntoCxLerpFn<S, M>) -> Self {
        Self::of(RuleWork::Apply(interpolation.into_interpolation_fn()))
    }

    /// The full pipeline, with a linear [`Ease`] interpolation.
    pub fn linear() -> Self
    where
        S: Component + Ease + Clone,
    {
        Self::with(linear_lerp::<S>)
    }

    /// Stores and prepares the histories, and writes no live member: a system of the app's own
    /// samples them, as one that reads several histories and writes a render-only component.
    pub const fn history_only() -> Self {
        Self::of(RuleWork::HistoryOnly)
    }

    /// Does no work on the archetypes it wins, which no rule of a lower priority then takes: a
    /// filtered rule of a high priority keeps the entities it matches out of a broader one, as
    /// those that snap, that a visual system of the app's own drives, or that sit a mode change
    /// out.
    pub const fn disabled() -> Self {
        Self::of(RuleWork::Disabled)
    }

    /// The priority used to choose between matching interpolation rules: higher values are
    /// selected first, and matching rules with the same priority use registration order, with
    /// earlier registrations selected first.
    ///
    /// The default is the number of components the rule targets, so a default
    /// `(Position, Rotation)` rule wins over default single-component rules on the same
    /// archetype.
    #[must_use]
    pub const fn priority(mut self, priority: usize) -> Self {
        self.priority = Some(priority);
        self
    }
}

impl<C: HistoryComponent> InterpolationRule<C> {
    /// Registers the rule of the component `C` on the archetypes `F` matches, at `priority`,
    /// built when the app finishes its plugins: its member's history as the registry builds a
    /// rule's, and the system that writes it where the app runs the delayed pipeline.
    pub(crate) fn register<F: ArchetypeFilter + 'static>(self, app: &mut App, priority: usize) {
        let filter = RuleFilter::of::<F>(app.world_mut());
        interpolation_registry::open(app).defer(move |app: &mut App| {
            let member = interpolation_mode::member::<C>(app, self.work.holds_history());
            let rule_id = InterpolationRegistry::build_rule(app, vec![member], filter, priority);
            if let RuleWork::Apply(interpolation) = self.work
                && InterpolationRegistry::runs_pipeline(app)
            {
                install_component_interpolation::<C>(app, rule_id, interpolation);
            }
        });
    }
}

impl<S> fmt::Debug for InterpolationRule<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let work = match self.work {
            RuleWork::Apply(_) => "Apply",
            RuleWork::HistoryOnly => "HistoryOnly",
            RuleWork::Disabled => "Disabled",
        };
        f.debug_struct("InterpolationRule")
            .field("work", &work)
            .field("priority", &self.priority)
            .finish()
    }
}
