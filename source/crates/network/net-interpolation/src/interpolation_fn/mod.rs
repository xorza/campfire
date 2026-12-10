//! A rule's interpolation fn and its constructors, one for each shape of fn, apart by a marker
//! type as Bevy's `IntoSystem<In, Out, Marker>` keeps its fn shapes apart.
use core::any::Any;
use core::fmt;
use core::marker::PhantomData;

use bevy_ecs::component::Component;
use campfire_net_frame_interpolation::InterpolationSampleCx;

/// The interpolation of a component rule, as the rule stores it.
pub(crate) type ComponentInterpolation<C> =
    dyn Fn(&C, &C, InterpolationSampleCx) -> C + Send + Sync;

/// Interpolation function stored by a rule: a component's, which reads each endpoint as `&C`, or
/// a bundle's, which reads it as a tuple of references to the members. A fn of a fraction alone
/// is stored as one that reads it from the sample's context. Its rule's system holds it, the one
/// holder it has.
pub struct InterpolationFn<S> {
    /// The boxed fn of the rule's shape.
    erased: Box<dyn Any + Send + Sync>,
    shape: PhantomData<fn(S)>,
}

impl<S> InterpolationFn<S> {
    /// `interpolation`, a boxed fn of the shape of `S`'s rule.
    pub(crate) fn erase<F: ?Sized + Send + Sync + 'static>(interpolation: Box<F>) -> Self {
        Self {
            erased: Box::new(interpolation),
            shape: PhantomData,
        }
    }

    /// The boxed fn, of the shape `F` of `S`'s rule.
    ///
    /// # Panics
    ///
    /// When `F` is not the shape the fn was erased with.
    pub(crate) fn typed<F: ?Sized + 'static>(&self) -> &F {
        self.erased
            .downcast_ref::<Box<F>>()
            .expect("a rule's interpolation fn has the shape of its rule")
    }
}

impl<S> fmt::Debug for InterpolationFn<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("InterpolationFn(..)")
    }
}

impl<C: Component> InterpolationFn<C> {
    /// Applies the interpolation function using the provided context.
    pub fn interpolate(&self, start: &C, other: &C, cx: InterpolationSampleCx) -> C {
        self.component()(start, other, cx)
    }

    /// The fn of a component rule, which its system takes once for each run.
    pub(crate) fn component(&self) -> &ComponentInterpolation<C> {
        self.typed::<ComponentInterpolation<C>>()
    }
}

/// A fn of a fraction that interpolates the rule's target `S`: `Fn(&C, &C, f32) -> C` for a
/// component, `Fn((&A, &B), (&A, &B), f32) -> (A, B)` for a bundle (11-net-stack/api.md, A rule's
/// fn goes through one generic constructor for each shape).
///
/// `M` tells the shapes apart, so a fn item, a fn pointer or a closure with typed parameters
/// infers it; a closure whose parameters are untyped needs their types.
pub trait IntoLerpFn<S, M>: Send + Sync + 'static {
    fn into_interpolation_fn(self) -> InterpolationFn<S>;
}

/// A fn of the sample's context that interpolates the rule's target `S`:
/// `Fn(&C, &C, InterpolationSampleCx) -> C` for a component, with a tuple of references for
/// a bundle, as [`IntoLerpFn`] takes them.
pub trait IntoCxLerpFn<S, M>: Send + Sync + 'static {
    fn into_interpolation_fn(self) -> InterpolationFn<S>;
}

/// The marker of a component's fn shape.
#[derive(Debug)]
pub struct ComponentShape;

impl<C: Component, F> IntoLerpFn<C, ComponentShape> for F
where
    F: Fn(&C, &C, f32) -> C + Send + Sync + 'static,
{
    fn into_interpolation_fn(self) -> InterpolationFn<C> {
        let interpolation: Box<ComponentInterpolation<C>> =
            Box::new(move |start: &C, other: &C, cx: InterpolationSampleCx| {
                self(start, other, cx.t)
            });
        InterpolationFn::erase(interpolation)
    }
}

impl<C: Component, F> IntoCxLerpFn<C, ComponentShape> for F
where
    F: Fn(&C, &C, InterpolationSampleCx) -> C + Send + Sync + 'static,
{
    fn into_interpolation_fn(self) -> InterpolationFn<C> {
        let interpolation: Box<ComponentInterpolation<C>> = Box::new(self);
        InterpolationFn::erase(interpolation)
    }
}

#[cfg(test)]
mod tests;
