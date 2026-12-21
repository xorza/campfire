//! An endpoint on a client's or a server's entity: its packet sessions, its IO, and the driver that
//! runs its pass, the IO thread on the OS clock or the frame on a driven one.

use core::fmt;
use core::net::SocketAddr;
use std::sync::{Arc, Weak};

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::observer::On;
use bevy_ecs::query::Without;
use bevy_ecs::system::{Commands, Query, Res, SystemParam};
use bevy_ecs::world::DeferredWorld;
use bevy_platform::cell::SyncCell;
use campfire_net_core::Instant;
use campfire_net_link::{Link, LinkOf, LinkStart, Linked, Linking, RemoteAddress, Unlink};
use campfire_net_packets::{
    ClosePacketSession, DatagramIo, EndpointPieces, EndpointRuntime, Host, IoPass, OpenedSession,
};
use campfire_net_payload::{AppCode, PacketSessionQueues, UnlinkReason};
use campfire_net_timeline::Clock;
use campfire_threads::{Job, Worker};

use crate::endpoint_vitals_source::EndpointVitalsSource;
use crate::frame_wake::FrameWake;
use crate::link_binding::LinkBinding;
use crate::packet_session_link::PacketSessionLink;

/// What runs the endpoint's pass (11-net-stack/packet-session.md, The frame holds the pass until
/// a thread takes it).
enum Driver<Io> {
    /// The frame, which holds the pass: at each of its two steps on a driven clock, and until its
    /// first on the OS's. The cell makes the component `Sync`, as the pass is reached by `&mut`
    /// alone, and the box keeps it a pointer wide, as its entity moves between archetypes with
    /// each state of its link.
    Frame(SyncCell<Box<IoPass<Io>>>),
    /// A thread of its own, on the OS clock, which owns the pass and which the endpoint's drop
    /// joins.
    Thread(Worker),
}

impl<Io> fmt::Debug for Driver<Io> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Frame(_) => f.write_str("Frame"),
            Self::Thread(worker) => f.debug_tuple("Thread").field(worker).finish(),
        }
    }
}

/// An endpoint: on a client's entity, its one packet session, which the entity carries; on a
/// server's, a packet session for each peer, each carried by a `LinkOf` it spawns. A `LinkStart`
/// opens it. Its drop closes every packet session with `AppCode::DROPPED` and joins its thread
/// (11-net-stack/packet-session.md, The endpoint is generic over its IO, and the establishment and
/// the seal are trait objects).
#[derive(Component, Debug)]
#[component(on_insert = Self::on_insert, on_discard = Self::on_discard)]
pub struct Endpoint<Io: DatagramIo> {
    runtime: Arc<EndpointRuntime<Io, Entity>>,
    /// None only while the pass moves from the frame to its thread.
    driver: Option<Driver<Io>>,
}

impl<Io: DatagramIo> From<EndpointPieces<Io>> for Endpoint<Io> {
    fn from(pieces: EndpointPieces<Io>) -> Self {
        let (runtime, pass) = EndpointRuntime::new(pieces);
        Self {
            runtime: Arc::new(runtime),
            driver: Some(Driver::Frame(SyncCell::new(Box::new(pass)))),
        }
    }
}

impl<Io: DatagramIo> Endpoint<Io> {
    /// The handle of the endpoint's IO, through which a caller reaches what its kind offers, as
    /// an emulated network's server takes each client's wire.
    pub fn handle(&self) -> &Io::Handle {
        self.runtime.handle()
    }

    /// Runs the pass at `now`, where the frame holds it.
    fn pass(&mut self, now: Instant) {
        if let Some(Driver::Frame(pass)) = &mut self.driver {
            self.runtime.pass(now, pass.get());
        }
    }

    /// Sends what the frame's steps sealed, where the frame holds the pass; its thread, which
    /// each step that seals wakes, sends it elsewhere.
    fn flush(&mut self) {
        if let Some(Driver::Frame(pass)) = &mut self.driver {
            self.runtime.flush(pass.get());
        }
    }

    /// A `LinkStart` opens the endpoint: a client connects and links once its packet session opens,
    /// and a server accepts and is linked at once. An endpoint that is linked or linking already
    /// keeps its packet sessions (11-net-stack/packet-session.md, A start of an endpoint that is
    /// linked or linking keeps its packet sessions).
    pub(crate) fn link_start(
        start: On<'_, '_, LinkStart>,
        mut endpoints: Query<'_, '_, &mut Self, (Without<Linked>, Without<Linking>)>,
        clock: Res<'_, Clock>,
        mut commands: Commands<'_, '_>,
    ) {
        let entity = start.entity;
        let Ok(mut endpoint) = endpoints.get_mut(entity) else {
            return;
        };
        let now = clock.now();
        endpoint.runtime.start(now, entity);
        endpoint.pass(now);
        if endpoint.runtime.is_client() {
            commands.entity(entity).insert(Linking);
        } else {
            commands.entity(entity).insert(Linked);
        }
    }

    /// An `Unlink` of the endpoint's entity stops it: a client's connect and a server's pending
    /// handshakes end, so none links after it, and a server takes no new peer; the stack unlinks
    /// each of a server's links, which closes their packet sessions (11-net-stack/connection.md,
    /// Each IO closes its end on a local `Unlink`; 11-net-stack/connection.md, An unlink abandons
    /// an establishment, by a trait method with no default).
    pub(crate) fn unlink(
        unlink: On<'_, '_, Unlink>,
        mut endpoints: Query<'_, '_, &mut Self>,
        clock: Res<'_, Clock>,
    ) {
        let Ok(mut endpoint) = endpoints.get_mut(unlink.entity) else {
            return;
        };
        endpoint
            .runtime
            .stop(clock.now(), unlink.reason.close_code());
        endpoint.flush();
    }

    /// The frame's first step: where the frame holds the pass it runs here; each carried packet
    /// session then hands its link's queues what it has, and the news link and unlink entities
    /// (11-net-stack/packet-session.md, A server's endpoint spawns each link, and links it in a
    /// later command).
    pub(crate) fn receive(
        mut endpoints: Query<'_, '_, (Entity, &mut Self)>,
        mut links: LinkWorld<'_, '_>,
        clock: Res<'_, Clock>,
        wake: Res<'_, FrameWake>,
    ) {
        for (entity, mut endpoint) in &mut endpoints {
            endpoint.drive(&clock, &wake);
            let mut host = EndpointHost {
                endpoint: entity,
                runtime: &endpoint.runtime,
                links: &mut links,
            };
            endpoint.runtime.frame_start(clock.now(), &mut host);
        }
    }

    /// The frame's second step: each carried packet session takes its link's queues and seals
    /// what goes out, which the pass sends: here, where the frame holds it, and on its thread,
    /// which the step wakes, elsewhere.
    pub(crate) fn send(
        mut endpoints: Query<'_, '_, (Entity, &mut Self)>,
        mut links: LinkWorld<'_, '_>,
        clock: Res<'_, Clock>,
    ) {
        let now = clock.now();
        for (entity, mut endpoint) in &mut endpoints {
            let mut host = EndpointHost {
                endpoint: entity,
                runtime: &endpoint.runtime,
                links: &mut links,
            };
            endpoint.runtime.frame_end(now, &mut host);
            endpoint.pass(now);
        }
    }

    /// Runs the frame's pass where the frame holds it, and moves it to a thread of its own at
    /// the first frame of a clock that reads the OS (11-net-stack/time.md, A real-socket IO runs
    /// on `Os`).
    fn drive(&mut self, clock: &Clock, wake: &FrameWake) {
        let driver = self
            .driver
            .as_mut()
            .expect("an endpoint holds its driver between its frames");
        match (driver, clock.os_origin()) {
            (Driver::Frame(pass), None) => self.runtime.pass(clock.now(), pass.get()),
            (Driver::Frame(_), Some(origin)) => {
                let Some(Driver::Frame(pass)) = self.driver.take() else {
                    unreachable!("the frame holds the pass")
                };
                let pass = SyncCell::to_inner(pass);
                let runtime = Arc::clone(&self.runtime);
                let wake = wake.signal();
                let job = if self.runtime.is_client() {
                    Job::ClientEndpoint
                } else {
                    Job::ServerEndpoint
                };
                self.driver = Some(Driver::Thread(Worker::start(job, move || {
                    runtime.run(origin, *pass, &wake);
                })));
            }
            // An IO thread ends as its endpoint does, as the IO failed or the endpoint closed: only
            // a thread that ends while its endpoint runs is one that panicked.
            (Driver::Thread(worker), _) => {
                if !self.runtime.is_ended() {
                    worker.check();
                }
            }
        }
    }

    /// Gives the endpoint's entity the reader of its vitals.
    fn on_insert(mut world: DeferredWorld<'_>, context: HookContext) {
        let entity = context.entity;
        let reader = (world.get::<Self>(entity))
            .expect("the hook runs as the endpoint is inserted")
            .runtime
            .vitals_reader();
        world
            .commands()
            .entity(entity)
            .insert(EndpointVitalsSource(reader));
    }

    /// Ends the link of a started endpoint's entity as the endpoint leaves it, with the code its
    /// drop closes each packet session with.
    fn on_discard(mut world: DeferredWorld<'_>, context: HookContext) {
        let entity = context.entity;
        if world.get::<Linked>(entity).is_none() && world.get::<Linking>(entity).is_none() {
            return;
        }
        world.commands().trigger(Unlink {
            entity,
            reason: UnlinkReason::Closed(AppCode::DROPPED),
        });
    }
}

impl<Io: DatagramIo> Drop for Endpoint<Io> {
    fn drop(&mut self) {
        self.runtime.close_all();
        self.flush();
    }
}

/// What an endpoint's host reaches of the world: the queues of each link, and the commands that
/// link and unlink.
#[derive(SystemParam)]
pub(crate) struct LinkWorld<'w, 's> {
    links: Query<'w, 's, &'static mut Link>,
    commands: Commands<'w, 's>,
}

impl fmt::Debug for LinkWorld<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LinkWorld").finish_non_exhaustive()
    }
}

/// The engine's host of an endpoint's frame steps: each packet session is carried by an entity,
/// a client's by the endpoint's own and a server's by a `LinkOf` it spawns, whose `Link` holds
/// the queues.
#[derive(Debug)]
struct EndpointHost<'w, 's, 'a, Io: DatagramIo> {
    endpoint: Entity,
    runtime: &'a Arc<EndpointRuntime<Io, Entity>>,
    links: &'a mut LinkWorld<'w, 's>,
}

impl<Io: DatagramIo> Host<Entity> for EndpointHost<'_, '_, '_, Io> {
    fn linked(&mut self, opened: OpenedSession<'_, Entity>) {
        let runtime = Arc::downgrade(self.runtime);
        let closer: Weak<dyn ClosePacketSession> = runtime;
        let session = PacketSessionLink::new(closer, opened.key());
        let address = opened.address();
        let binding = opened.binding();
        let LinkWorld { links, commands } = &mut *self.links;
        let (carrier, ended) = if self.runtime.is_client() {
            let carrier = self.endpoint;
            let ended = if let Ok(mut link) = links.get_mut(carrier) {
                opened.carry(carrier, &mut link.packet_session)
            } else {
                let mut link = Link::default();
                let ended = opened.carry(carrier, &mut link.packet_session);
                commands.entity(carrier).insert(link);
                ended
            };
            commands
                .entity(carrier)
                .insert((RemoteAddress(address), session));
            (carrier, ended)
        } else {
            // The new link holds its packet session's budget and largest payload before it is
            // linked, as the transport sizes its fragments at `Linked`.
            let carrier = commands.spawn_empty().id();
            let mut link = Link::default();
            let ended = opened.carry(carrier, &mut link.packet_session);
            commands.entity(carrier).insert((
                LinkOf {
                    server: self.endpoint,
                },
                link,
                RemoteAddress(address),
                session,
            ));
            (carrier, ended)
        };
        // `Linked` goes in a command of its own, after what the link's spawn makes an app add to
        // it.
        if let Some(binding) = binding {
            commands.entity(carrier).insert(LinkBinding(binding));
        }
        commands.entity(carrier).insert(Linked);
        // A packet session that ended before the frame carried it unlinks the link it just made,
        // which no later news names.
        if let Some(reason) = ended {
            self.ended(carrier, reason);
        }
    }

    /// The link's `RemoteAddress` follows its peer; a link the frame already despawned has none.
    fn moved(&mut self, carrier: Entity, address: SocketAddr) {
        self.links
            .commands
            .entity(carrier)
            .try_insert(RemoteAddress(address));
    }

    fn ended(&mut self, carrier: Entity, reason: UnlinkReason) {
        self.links.commands.trigger(Unlink {
            entity: carrier,
            reason,
        });
    }

    fn queues(&mut self, carrier: Entity) -> Option<&mut PacketSessionQueues> {
        let link = self.links.links.get_mut(carrier).ok()?;
        Some(&mut link.into_inner().packet_session)
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use bevy_ecs::entity::Entity;
    use campfire_net_packets::{DatagramIo, PacketSessionSection};

    use crate::endpoint::Endpoint;

    impl<Io: DatagramIo> Endpoint<Io> {
        /// The vitals since it opened of the packet session that `carrier`, the endpoint's entity
        /// or one of its links, carries.
        pub fn packet_session_lifetime(&self, carrier: Entity) -> Option<PacketSessionSection> {
            self.runtime.packet_session_lifetime(carrier)
        }
    }
}

#[cfg(test)]
mod tests;
