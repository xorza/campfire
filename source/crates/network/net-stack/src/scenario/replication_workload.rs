use std::collections::BTreeMap;

use bevy::prelude::*;
use bevy_replicon::prelude::Remote;
use campfire_net_connection::NetworkTarget;
use campfire_net_interpolation::internals::CompFull;
use campfire_net_prediction::internals::CompPredictionOnly;
use campfire_net_replication::internals::{CompA, CompS};
use campfire_net_replication::{
    ConfirmedHistory, InterpolationTarget, PredictionTarget, Replicate,
};

/// The server's side of a scenario's replication: eight entities at the first frame it runs,
/// one of them updated every ten frames, and two despawned at frame 100, and one entity each
/// client predicts and one each interpolates, both updated every seven frames, while `running`.
#[derive(Resource, Debug)]
pub(crate) struct ReplicationWorkload {
    pub(crate) running: bool,
    frame: u32,
    entities: Vec<Entity>,
}

/// The name a state holds the predicted entity's value by, and the interpolated one's.
const PREDICTED: &str = "predicted";
const INTERPOLATED: &str = "interpolated";

impl ReplicationWorkload {
    const ENTITIES: usize = 8;

    /// A workload that spawns its entities on its first frame.
    pub(crate) const fn running() -> Self {
        Self {
            running: true,
            frame: 0,
            entities: Vec::new(),
        }
    }

    pub(crate) fn step(
        mut workload: ResMut<'_, Self>,
        mut values: Query<'_, '_, &mut CompA>,
        mut predicted: Query<'_, '_, &mut CompPredictionOnly>,
        mut interpolated: Query<'_, '_, &mut CompFull>,
        mut commands: Commands<'_, '_>,
    ) {
        if !workload.running {
            return;
        }
        if workload.entities.is_empty() {
            let everyone = || Replicate::to_clients(NetworkTarget::All);
            commands.spawn((
                CompPredictionOnly(0.0),
                everyone(),
                PredictionTarget::to_clients(NetworkTarget::All),
            ));
            commands.spawn((
                CompFull(0.0),
                everyone(),
                InterpolationTarget::to_clients(NetworkTarget::All),
            ));
            workload.entities = (0..Self::ENTITIES)
                .map(|i| {
                    commands
                        .spawn((
                            CompS(format!("e{i}")),
                            CompA(0.0),
                            Replicate::to_clients(NetworkTarget::All),
                        ))
                        .id()
                })
                .collect();
        }
        workload.frame += 1;
        let frame = workload.frame;
        if frame.is_multiple_of(10) {
            let entity = workload.entities[usize::try_from(frame / 10).unwrap() % Self::ENTITIES];
            if let Ok(mut value) = values.get_mut(entity) {
                value.0 = frame as f32;
            }
        }
        if frame.is_multiple_of(7) {
            for mut value in &mut predicted {
                value.0 = frame as f32;
            }
            for mut value in &mut interpolated {
                value.0 = -(frame as f32);
            }
        }
        if frame == 100 {
            for &entity in &workload.entities[..2] {
                commands.entity(entity).despawn();
            }
        }
    }

    /// Each replicated entity's name and value on the server, the predicted and the
    /// interpolated one by their kind.
    pub(crate) fn server_state(world: &mut World) -> BTreeMap<String, f32> {
        let mut state: BTreeMap<String, f32> = world
            .query_filtered::<(&CompS, &CompA), With<Replicate>>()
            .iter(world)
            .map(|(name, value)| (name.0.clone(), value.0))
            .collect();
        Self::extend(
            &mut state,
            world,
            PREDICTED,
            |value: &CompPredictionOnly| Some(value.0),
        );
        Self::extend(&mut state, world, INTERPOLATED, |value: &CompFull| {
            Some(value.0)
        });
        state
    }

    /// Each replicated entity's name and value on a client, where replicon marks it `Remote`;
    /// of the predicted and the interpolated entity the newest value the client's history
    /// holds confirmed, as what it shows of them is its own prediction and interpolation.
    pub(crate) fn client_state(world: &mut World) -> BTreeMap<String, f32> {
        let mut state: BTreeMap<String, f32> = world
            .query_filtered::<(&CompS, &CompA), With<Remote>>()
            .iter(world)
            .map(|(name, value)| (name.0.clone(), value.0))
            .collect();
        Self::extend(
            &mut state,
            world,
            PREDICTED,
            |history: &ConfirmedHistory<CompPredictionOnly>| {
                history.newest_present().map(|newest| newest.value.0)
            },
        );
        Self::extend(
            &mut state,
            world,
            INTERPOLATED,
            |history: &ConfirmedHistory<CompFull>| {
                history.newest_present().map(|newest| newest.value.0)
            },
        );
        state
    }

    /// Adds to `state`, under `name`, the value `read` gives of each `C` of `world`.
    fn extend<C: Component>(
        state: &mut BTreeMap<String, f32>,
        world: &mut World,
        name: &str,
        read: impl Fn(&C) -> Option<f32>,
    ) {
        let mut parts = world.query::<&C>();
        let values = parts.iter(world).filter_map(read);
        state.extend(values.map(|value| (name.to_owned(), value)));
    }
}
