use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use campfire_net_packets::EndpointVitalsReader;

/// The reader of the vitals of the endpoint its entity holds, whatever the endpoint's IO, which
/// the endpoint's insert gives it, so a sample of the app reads each endpoint by one query
/// (02-engine-core.md, A section for each layer, composed by the app).
#[derive(Component, Debug)]
pub struct EndpointVitalsSource(pub EndpointVitalsReader<Entity>);
