use bevy_ecs::system::ResMut;
use bevy_ecs::world::Mut;
use campfire_codec::Toml;
use campfire_declarations::Role;
use campfire_progression::{Experience, PlayerExperience, PlayerPerks, PlayerPoints, Points};
use campfire_sim::{OnAny, SimComponent};
use campfire_states::SentOnChange;
use campfire_units::{AudienceAll, UnitState};
use campfire_values::{PlayerView, TeamSet};
use campfire_visibility::ModeVisibility;
use serde::{Deserialize, Serialize};

use super::*;
use crate::sim_server::viewer::Watching;

/// A state type of `progression` that no scope holds.
#[derive(Component, Debug, Serialize, Deserialize)]
struct Stray;

impl SimComponent for Stray {
    const NAME: &'static str = "test.stray";
    type Host = OnAny;

    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for Stray {
    const KIND: DataKind = DataKind::Progression;
    type Sending = SentOnChange;
}

/// How many times a filter of `progression` was inserted.
#[derive(Resource, Debug, Default)]
struct Writes(u32);

/// The components of `S` as replicon registers them in `app`, as the text of their mask,
/// which replicon gives no other way to compare.
fn mask<S: FilterScope>(app: &mut App) -> String {
    let world = app.world_mut();
    world.init_resource::<ReplicationRegistry>();
    world.resource_scope(|world, mut registry: Mut<'_, ReplicationRegistry>| {
        let VisibilityScope::Components(mask) = S::visibility_scope(world, &mut registry) else {
            unreachable!("a components scope");
        };
        format!("{mask:?}")
    })
}

#[test]
fn each_filtered_kinds_scope_holds_the_types_the_lists_give_it() {
    // Progression's kind holds the experience and the points of units and of players, and the
    // players' perks; that of a
    // unit's script state fields of `audience = "all"`, their one component alone.
    let mut app = App::new();
    let progression = mask::<KindScope<ProgressionKind>>(&mut app);
    assert_eq!(
        progression,
        mask::<(
            Experience,
            Points,
            PlayerExperience,
            PlayerPoints,
            PlayerPerks
        )>(&mut app)
    );
    let all = mask::<KindScope<UnitStateAllKind>>(&mut app);
    assert_ne!(all, progression);
    assert_eq!(
        all,
        mask::<SingleComponent<UnitState<AudienceAll>>>(&mut app)
    );
    // Every kind is filtered once but the four the dispatch names as unfiltered.
    for kind in DataKind::ALL {
        let filters = FILTERED
            .iter()
            .filter(|&&filtered| filtered == kind)
            .count();
        let unfiltered = matches!(
            kind,
            DataKind::Unit | DataKind::Match | DataKind::PublicTimers | DataKind::Server
        );
        assert_eq!(filters, usize::from(!unfiltered), "{kind:?}");
    }
}

#[test]
fn a_kinds_filter_follows_its_entitys_owner_and_team() {
    // `Stray`, of `progression`: its filter holds the owner and team the entity has as it
    // gains it, each it changes to, and none of one once it loses it; a despawn changes
    // nothing.
    let mut app = App::new();
    app.insert_resource(MatchFacts {
        set: CapabilitySet::CORE,
        role: Role::Rules,
        visibility: Visibility::DEFAULT,
    });
    DataFilter::<ProgressionKind>::keep(&mut app);
    DataFilter::<ProgressionKind>::required_by::<Stray>(&mut app);
    DataFilters::follow(&mut app);
    app.init_resource::<Writes>();
    app.add_observer(
        |_: On<'_, '_, Insert<DataFilter<ProgressionKind>>>, mut writes: ResMut<'_, Writes>| {
            writes.0 += 1;
        },
    );
    let world = app.world_mut();
    // The writes of the filter since the last read: replicon asks it again for every client at
    // each.
    let writes = |world: &mut World| core::mem::take(&mut world.resource_mut::<Writes>().0);
    let held = |world: &World, entity| {
        world
            .get::<DataFilter<ProgressionKind>>(entity)
            .map(|filter| (filter.owner, filter.team))
    };
    let (player_slot, team) = (PlayerSlot::new, Team::new);
    let hero = world
        .spawn((Owner::new(player_slot(1)), team(0), Stray))
        .id();
    world.flush();
    assert_eq!(
        held(world, hero),
        Some((Some(player_slot(1)), Some(team(0))))
    );
    // A spawn writes the filter twice, closed and then as its owner and team give it, though
    // its hook and the inserts of its owner and its team each settle it; and an owner or a team
    // inserted again as it is writes nothing.
    assert_eq!(writes(world), 2);
    world
        .entity_mut(hero)
        .insert((Owner::new(player_slot(1)), team(0)));
    world.flush();
    assert_eq!(writes(world), 0);
    world.entity_mut(hero).insert(Owner::new(player_slot(2)));
    world.flush();
    assert_eq!(
        held(world, hero),
        Some((Some(player_slot(2)), Some(team(0))))
    );
    assert_eq!(writes(world), 1);
    world.entity_mut(hero).insert(team(1));
    world.flush();
    assert_eq!(
        held(world, hero),
        Some((Some(player_slot(2)), Some(team(1))))
    );
    world.entity_mut(hero).remove::<Owner>();
    world.flush();
    assert_eq!(held(world, hero), Some((None, Some(team(1)))));
    world.entity_mut(hero).insert(Owner::new(player_slot(2)));
    world.entity_mut(hero).remove::<Team>();
    world.flush();
    assert_eq!(held(world, hero), Some((Some(player_slot(2)), None)));
    // A unit no player owns, as a creep; and one that holds no type of the kind.
    let creep = world.spawn((team(1), Stray)).id();
    let tower = world.spawn((Owner::new(player_slot(1)), team(0))).id();
    world.flush();
    assert_eq!(held(world, creep), Some((None, Some(team(1)))));
    assert_eq!(held(world, tower), None);
    // The tower's owner and team settle no filter, and none comes to it.
    world.entity_mut(tower).insert(team(1));
    world.flush();
    assert_eq!(held(world, tower), None);
    // A unit the server holds disabled, as a rider, follows its owner and team as any other.
    world.entity_mut(creep).insert(Disabled);
    world
        .entity_mut(creep)
        .insert((Owner::new(player_slot(2)), team(0)));
    world.flush();
    assert_eq!(
        held(world, creep),
        Some((Some(player_slot(2)), Some(team(0))))
    );
    world.entity_mut(creep).remove::<Owner>();
    world.flush();
    assert_eq!(held(world, creep), Some((None, Some(team(0)))));
    // A player's own entity: its player slot is its owner, through each change of its team.
    let own = world
        .spawn((Player::new(player_slot(3)), team(0), Stray))
        .id();
    world.flush();
    assert_eq!(
        held(world, own),
        Some((Some(player_slot(3)), Some(team(0))))
    );
    world.entity_mut(own).remove::<Team>();
    world.flush();
    assert_eq!(held(world, own), Some((Some(player_slot(3)), None)));
    world
        .entity_mut(own)
        .insert((Owner::new(player_slot(4)), team(1)));
    world.entity_mut(own).remove::<Owner>();
    world.flush();
    assert_eq!(
        held(world, own),
        Some((Some(player_slot(3)), Some(team(1))))
    );
    world.entity_mut(hero).insert(Owner::new(player_slot(1)));
    world.flush();
    world.despawn(hero);
    world.flush();
    assert!(world.get_entity(hero).is_err());
}

/// Whether each of `viewers` holds what `filter` filters, as replicon asks it for `client`.
fn held<K: FilteredKind>(
    filter: &DataFilter<K>,
    viewers: &[Option<Viewer>],
    client: Entity,
) -> Vec<bool> {
    viewers
        .iter()
        .map(|viewer| filter.is_visible(client, viewer.as_ref()))
        .collect()
}

#[test]
fn only_the_kinds_audience_in_the_match_holds_a_filtered_kind() {
    let player = |player_slot, team| {
        Some(Viewer::Player(PlayerView {
            player_slot: PlayerSlot::new(player_slot),
            team: Team::new(team),
            out: false,
        }))
    };
    let spectator = Some(Viewer::Spectator(Watching::Teams(TeamSet::ALL)));
    let client = Entity::PLACEHOLDER;
    let (owner, team) = (Owner::new(PlayerSlot::new(1)), Team::new(0));
    // The owner of team 0's unit, an ally, an enemy, a spectator, and a link with no player slot.
    let viewers = [player(1, 0), player(0, 0), player(2, 1), spectator, None];
    // The defaults: prediction to the owner alone; a team field to its team; life to all.
    let defaults = Visibility::DEFAULT;
    let prediction = DataFilter::<PredictionKind>::new(Some(&owner), Some(&team), &defaults);
    let team_state = DataFilter::<UnitStateTeamKind>::new(Some(&owner), Some(&team), &defaults);
    let life = DataFilter::<LifeKind>::new(Some(&owner), Some(&team), &defaults);
    assert_eq!(
        held(&prediction, &viewers, client),
        [true, false, false, false, false]
    );
    assert_eq!(
        held(&team_state, &viewers, client),
        [true, true, false, false, false]
    );
    assert_eq!(
        held(&life, &viewers, client),
        [true, true, true, true, false]
    );

    // A mode that keeps life from enemies, and shows the inventory to spectators: the
    // owner and its allies hold life still.
    let mode: ModeVisibility = Toml::parse(
        r#"
life = ["spectators"]
inventory = ["spectators"]
"#,
    )
    .unwrap();
    let set = *mode.settings();
    let life = DataFilter::<LifeKind>::new(Some(&owner), Some(&team), &set);
    let inventory = DataFilter::<InventoryKind>::new(Some(&owner), Some(&team), &set);
    assert_eq!(
        held(&life, &viewers, client),
        [true, true, false, true, false]
    );
    assert_eq!(
        held(&inventory, &viewers, client),
        [true, false, false, true, false]
    );
    // A unit no player owns, as a creep: its team's kind to its team, and nothing of the
    // owner's to anyone.
    let creep = DataFilter::<PredictionKind>::new(None, Some(&team), &defaults);
    assert_eq!(
        held(&creep, &viewers, client),
        [false, false, false, false, false]
    );
    let creep = DataFilter::<UnitStateTeamKind>::new(None, Some(&team), &defaults);
    assert_eq!(
        held(&creep, &viewers, client),
        [true, true, false, false, false]
    );
}
