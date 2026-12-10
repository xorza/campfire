use bevy_app::App;
use bevy_ecs::world::World;
use campfire_math::TickRate;

/// One layer of a stack under test, which a `Stepper` runs on each side: only what is its own
/// (11-net-stack/testing.md, A test stack is a flat list of layers). A stack is a tuple of
/// layers, each called in the tuple's order, a tuple among them in its own: what both sides
/// share, then a side's own, then the protocol.
///
/// A link's parts are required components of `Client` on a client and of `LinkOf` on a server,
/// which a layer registers with its side's plugins, so a link spawns with them.
pub trait StackLayer {
    /// Adds what both sides run, at `tick_rate`.
    fn shared(&self, app: &mut App, tick_rate: TickRate);

    /// Adds what remote client `client`, by its index, runs alone.
    fn client(&self, app: &mut App, client: usize);

    /// Adds what a server runs alone.
    fn server(&self, app: &mut App);

    /// Adds what both sides register once their plugins are in, as a test protocol.
    fn protocol(&self, app: &mut App);

    /// Whether a connected client's app is ready, which ends `Stepper::init`: `world` is the
    /// client's.
    fn is_ready(&self, world: &World) -> bool;
}

/// A layer of a test's own that only registers a protocol, on the stack before it.
#[derive(Debug, Clone, Copy)]
pub struct ProtocolLayer(pub fn(&mut App));

impl StackLayer for ProtocolLayer {
    fn shared(&self, _: &mut App, _: TickRate) {}

    fn client(&self, _: &mut App, _: usize) {}

    fn server(&self, _: &mut App) {}

    fn protocol(&self, app: &mut App) {
        (self.0)(app);
    }

    fn is_ready(&self, _: &World) -> bool {
        true
    }
}

/// A tuple of layers is the layers in its order, as `bevy_app` implements `Plugins`.
macro_rules! layers {
    ($($layer:ident),+) => {
        impl<$($layer: StackLayer),+> StackLayer for ($($layer,)+) {
            fn shared(&self, app: &mut App, tick_rate: TickRate) {
                #[expect(non_snake_case, reason = "a layer is bound by its type's name")]
                let ($($layer,)+) = self;
                $($layer.shared(app, tick_rate);)+
            }

            fn client(&self, app: &mut App, client: usize) {
                #[expect(non_snake_case, reason = "a layer is bound by its type's name")]
                let ($($layer,)+) = self;
                $($layer.client(app, client);)+
            }

            fn server(&self, app: &mut App) {
                #[expect(non_snake_case, reason = "a layer is bound by its type's name")]
                let ($($layer,)+) = self;
                $($layer.server(app);)+
            }

            fn protocol(&self, app: &mut App) {
                #[expect(non_snake_case, reason = "a layer is bound by its type's name")]
                let ($($layer,)+) = self;
                $($layer.protocol(app);)+
            }

            fn is_ready(&self, world: &World) -> bool {
                #[expect(non_snake_case, reason = "a layer is bound by its type's name")]
                let ($($layer,)+) = self;
                $($layer.is_ready(world))&&+
            }
        }
    };
}

layers!(A, B);
layers!(A, B, C);
