use std::fmt::{self, Debug};
use std::marker::PhantomData;

use bevy_app::App;
use bevy_ecs::component::{Component, ComponentId, Immutable, Mutable};
use bevy_ecs::entity::Entity;
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::event::{EntityEvent, EventPattern};
use bevy_ecs::lifecycle::{HookContext, Insert, Remove};
use bevy_ecs::observer::On;
use bevy_ecs::query::Allow;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Commands, Query, Res};
use bevy_ecs::world::{DeferredWorld, EntityRef, EntityWorldMut, World};
use bevy_replicon::prelude::{AppVisibilityExt, FilterScope, SingleComponent, VisibilityFilter};
use bevy_replicon::shared::replication::registry::ReplicationRegistry;
use bevy_replicon::shared::replication::registry::receive_fns::MutWrite;
use bevy_replicon::shared::replication::visibility::VisibilityScope;
use campfire_capabilities::Release;
use campfire_common::PlayerSlot;
use campfire_declarations::{CapabilitySet, MatchFacts};
use campfire_net_replication::{RoomPlugin, STACK_FILTER_SCOPES};
use campfire_players::Player;
use campfire_sim::SimResource;
use campfire_states::{Declared, Replication, Sending, SendingWays, StateTypes};
use campfire_units::Owner;
use campfire_values::Team;
use campfire_visibility::{DataKind, Recipients, Visibility};

use crate::sim_server::viewer::Viewer;

/// A kind of state whose audience a mode may set, or that the owner alone receives, whose filter
/// hides the kind's types from every client outside its audience in the match.
pub(crate) trait FilteredKind: Send + Sync + Debug + 'static {
    const KIND: DataKind;
}

/// Declares a filtered kind of each name, of its `DataKind`; the registration of every filter;
/// the dispatch of a state type to its kind's filter, whose match is exhaustive, so a new
/// `DataKind` is filtered or named as unfiltered; and the test's list of the kinds.
macro_rules! filtered_kinds {
    ($($(#[$doc:meta])* $name:ident: $kind:ident;)+) => {
        $(
            $(#[$doc])*
            #[derive(Debug)]
            pub(crate) struct $name;

            impl FilteredKind for $name {
                const KIND: DataKind = DataKind::$kind;
            }
        )+

        impl DataFilters {
            /// How many kinds are filtered, each of one of Replicon's scopes.
            const KINDS: usize = [$(DataKind::$kind),+].len();

            /// Registers the filter of each filtered kind.
            fn register_kinds(app: &mut App) {
                $(DataFilter::<$name>::register_kind(app);)+
            }
        }

        impl FilterRequirements<'_> {
            /// Makes `C` require the filter of its kind, when its kind has one.
            fn require<C: Replication>(&mut self) {
                match C::KIND {
                    $(DataKind::$kind => DataFilter::<$name>::required_by::<C>(self.0),)+
                    // Every client that holds the entity receives these, and vision decides who
                    // holds it; the server's kind is never sent.
                    DataKind::Unit | DataKind::Match | DataKind::PublicTimers | DataKind::Server => {
                        debug_assert_eq!(C::KIND.settable(), Recipients::NONE);
                    }
                }
            }
        }

        /// The filtered kinds, in the order of their declaration.
        #[cfg(test)]
        const FILTERED: &[DataKind] = &[$(DataKind::$kind),+];
    };
}

filtered_kinds! {
    /// A unit's life pool.
    LifeKind: Life;
    /// A unit's pools other than its life.
    PoolsKind: Pools;
    /// A unit's modifiers.
    ModifiersKind: Modifiers;
    /// A unit's player slots' ready ticks, charges and toggles.
    CooldownsKind: Cooldowns;
    /// A unit's or a player's experience and points.
    ProgressionKind: Progression;
    /// A unit's inventory.
    InventoryKind: Inventory;
    /// The mode's script state fields of `audience = "all"`.
    ModeStateKind: ModeState;
    /// A player's resources.
    ResourcesKind: Resources;
    /// A player's supply and power.
    SupplyKind: Supply;
    /// A producer's train queue.
    QueuesKind: Queues;
    /// The modifiers a player holds for its units.
    PlayerModifiersKind: PlayerModifiers;
    /// What only the owner's prediction reads.
    PredictionKind: Prediction;
    /// A unit's script state fields of `audience = "owner"`.
    UnitStateOwnerKind: UnitStateOwner;
    /// A unit's script state fields of `audience = "team"`.
    UnitStateTeamKind: UnitStateTeam;
    /// A unit's script state fields of `audience = "all"`.
    UnitStateAllKind: UnitStateAll;
    /// A player's script state fields of `audience = "owner"`.
    PlayerStateOwnerKind: PlayerStateOwner;
    /// A player's script state fields of `audience = "team"`.
    PlayerStateTeamKind: PlayerStateTeam;
    /// A player's script state fields of `audience = "all"`.
    PlayerStateAllKind: PlayerStateAll;
    /// The units a player's orders command.
    CommandedKind: Commanded;
    /// The cells a player's team sees and explored.
    SightKind: Sight;
    /// The ready ticks of the actions whose cooldown a player keeps.
    PlayerCooldownsKind: PlayerCooldowns;
    /// A container's riders.
    RidersKind: Riders;
    /// What a player may not order of its units.
    PlayerBarsKind: PlayerBars;
}

/// The types of `K`'s kind in the state lists of every capability of the release, as one scope,
/// which the filter of `K` hides together. The lists give it, so no type of the kind goes to a
/// client outside its audience.
#[derive(Debug)]
pub(crate) struct KindScope<K>(PhantomData<K>);

impl<K: FilteredKind> FilterScope for KindScope<K> {
    fn visibility_scope(world: &mut World, registry: &mut ReplicationRegistry) -> VisibilityScope {
        let mut scope = ScopeTypes {
            kind: K::KIND,
            world,
            registry,
            scope: None,
        };
        Release::state_types(Release::capabilities(), &mut scope);
        scope
            .scope
            .expect("the release's lists give each filtered kind a type")
    }
}

/// Reads the capabilities' lists for `KindScope`: each sent type of `kind` joins `scope`.
struct ScopeTypes<'a> {
    kind: DataKind,
    world: &'a mut World,
    registry: &'a mut ReplicationRegistry,
    /// The components of the types read so far; none before the first.
    scope: Option<VisibilityScope>,
}

impl Debug for ScopeTypes<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ScopeTypes")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

impl ScopeTypes<'_> {
    /// Adds `C` to the scope when it is of its kind.
    fn add<C: Replication + Component<Mutability: MutWrite<C>>>(&mut self) {
        if C::KIND != self.kind {
            return;
        }
        let one = SingleComponent::<C>::visibility_scope(self.world, self.registry);
        match (&mut self.scope, one) {
            (None, one) => self.scope = Some(one),
            (Some(VisibilityScope::Components(held)), VisibilityScope::Components(mask)) => {
                *held |= &mask;
            }
            _ => unreachable!("a component's scope holds components"),
        }
    }
}

impl StateTypes for ScopeTypes<'_> {
    fn component<C: Replication>(&mut self) {
        <C::Sending as Sending<C>>::visit(self);
    }

    fn derived<C: Component>(&mut self) {}

    fn derived_sent<C: Replication + Component<Mutability = Mutable>>(&mut self) {
        self.add::<C>();
    }

    fn resource<R: SimResource + Default>(&mut self) {}

    fn sim_component<C: Replication>(&mut self) {
        self.component::<C>();
    }
}

impl SendingWays for ScopeTypes<'_> {
    fn once<C: Replication + Component<Mutability = Immutable>>(&mut self, _: Declared) {
        self.add::<C>();
    }

    fn on_insert<C: Replication + Component<Mutability = Immutable>>(&mut self, _: Declared) {
        self.add::<C>();
    }

    fn on_change<C: Replication + Component<Mutability = Mutable>>(&mut self, _: Declared) {
        self.add::<C>();
    }

    fn predicted<C: Replication + Component<Mutability = Mutable> + Clone + PartialEq + Debug>(
        &mut self,
        _: Declared,
    ) {
        self.add::<C>();
    }

    // No client receives it, so no filter hides it.
    fn server<C: Replication>(&mut self, _: Declared) {}
}

/// A filtered kind, as the observers that follow an entity's owner and team read it.
#[derive(Debug, Clone, Copy)]
struct FilterKind {
    /// The kind's `DataFilter`.
    filter: ComponentId,
    /// `DataFilter::settle` of the kind.
    settle: fn(&mut EntityWorldMut<'_>, &Visibility),
}

/// The filtered kinds a server registered, in the order of their registration: one list for the
/// two observers that follow an entity's owner and team, where each kind had four of its own
/// (10-replication-audiences.md, A filter is written once as its entity's owner or team changes).
#[derive(Resource, Debug, Default)]
struct FilterKinds(Vec<FilterKind>);

/// On each entity that holds a type of kind `K`: the player slot that owns it, if one does, a
/// player's entity its own player slot, its team, if it has one, and the recipients beside the
/// owner that receive the kind in the match. Replicon reads it to send the kind's types to them
/// alone. Immutable, as replicon requires: a change of owner or team inserts a new one. Each type
/// of the kind requires it, so it comes in the move that gives an entity the type, closed, to no
/// recipient, until the hook of its addition puts its value in place.
#[derive(Component, Debug)]
#[component(immutable)]
pub(crate) struct DataFilter<K: FilteredKind> {
    owner: Option<PlayerSlot>,
    team: Option<Team>,
    audience: Recipients,
    kind: PhantomData<K>,
}

impl<K: FilteredKind> Default for DataFilter<K> {
    fn default() -> Self {
        Self {
            owner: None,
            team: None,
            audience: Recipients::NONE,
            kind: PhantomData,
        }
    }
}

impl<K: FilteredKind> PartialEq for DataFilter<K> {
    fn eq(&self, other: &Self) -> bool {
        (self.owner, self.team, self.audience) == (other.owner, other.team, other.audience)
    }
}

impl<K: FilteredKind> DataFilter<K> {
    const fn new(owner: Option<&Owner>, team: Option<&Team>, visibility: &Visibility) -> Self {
        Self {
            owner: match owner {
                Some(owner) => Some(owner.player_slot()),
                None => None,
            },
            team: team.copied(),
            audience: visibility.audience(K::KIND),
            kind: PhantomData,
        }
    }

    /// The filter of an entity of `owner` or, a player's entity, of `player`, and of `team`.
    fn of(
        owner: Option<&Owner>,
        player: Option<&Player>,
        team: Option<&Team>,
        visibility: &Visibility,
    ) -> Self {
        let owner = owner
            .copied()
            .or_else(|| player.map(|player| Owner::new(player.player_slot())));
        Self::new(owner.as_ref(), team, visibility)
    }

    /// The filter of `K`, as replicon reads it and as `keep` keeps it.
    fn register_kind(app: &mut App) {
        app.add_visibility_filter::<Self>();
        Self::keep(app);
    }

    /// The hook that gives a new filter of `K` its value, and its place among the kinds whose
    /// filters follow their entity's owner and team.
    fn keep(app: &mut App) {
        let world = app.world_mut();
        world.register_component_hooks::<Self>().on_add(Self::fill);
        let kind = FilterKind {
            filter: world.register_component::<Self>(),
            settle: Self::settle,
        };
        world.get_resource_or_init::<FilterKinds>().0.push(kind);
    }

    /// Makes `C`, one of `K`'s types, require the filter of `K`.
    fn required_by<C: Replication>(app: &mut App) {
        assert_eq!(C::KIND, K::KIND, "{} is of its filter's kind", C::NAME);
        app.world_mut().register_required_components::<C, Self>();
    }

    /// The hook that settles a filter as it comes, closed, with a type of its kind: a filter is
    /// immutable, so a hook cannot write it, and its insert replaces it in place, with no move
    /// between archetypes, before replicon next reads it.
    fn fill(mut world: DeferredWorld<'_>, context: HookContext) {
        let settle = |mut entity: EntityWorldMut<'_>| {
            let visibility = entity.resource::<MatchFacts>().visibility;
            Self::settle(&mut entity, &visibility);
        };
        world
            .commands()
            .entity(context.entity)
            .queue_silenced(settle);
    }

    /// Writes the filter that the owner and team of `entity` give now, in a match of
    /// `visibility`, unless it holds that one, or none: each write makes replicon ask the filter
    /// again for every client.
    fn settle(entity: &mut EntityWorldMut<'_>, visibility: &Visibility) {
        let filter = Self::of(
            entity.get::<Owner>(),
            entity.get::<Player>(),
            entity.get::<Team>(),
            visibility,
        );
        if entity.get::<Self>().is_some_and(|held| *held != filter) {
            entity.insert(filter);
        }
    }
}

impl<K: FilteredKind> VisibilityFilter for DataFilter<K> {
    type ClientComponent = Viewer;
    type Scope = KindScope<K>;

    fn is_visible(&self, _client: Entity, viewer: Option<&Viewer>) -> bool {
        viewer.is_some_and(|viewer| {
            let recipient = viewer.recipient(self.owner, self.team);
            self.audience.contains(recipient)
        })
    }
}

/// The filters of the kinds whose audience a mode may set, or that only their owner receives.
#[derive(Debug)]
pub(crate) struct DataFilters;

/// Replicon numbers a server's filter scopes in a `u32`, and panics at the 33rd with neither
/// count: the kinds', the stack's own and the rooms' are the sim server's
/// (11-net-stack/replication.md, The stack takes three of Replicon's 32 scopes and each optional
/// plugin its own).
const _: () = assert!(
    DataFilters::KINDS + STACK_FILTER_SCOPES + RoomPlugin::FILTER_SCOPES <= u32::BITS as usize,
    "the filtered kinds, the stack's scopes and the rooms' pass Replicon's 32 filter scopes: \
     merge two kinds a mode never sets apart"
);

impl DataFilters {
    /// Registers the filter of every kind whose audience a mode may set or that only its owner
    /// receives, and makes each type the lists of `set` give such a kind require its filter: no
    /// system adds a filter, so none can forget one, and a filter comes with the type it hides.
    pub(crate) fn register(app: &mut App, set: CapabilitySet) {
        Self::register_kinds(app);
        Self::follow(app);
        Release::state_types(set, &mut FilterRequirements(app));
    }

    /// Settles each filter an entity holds as its owner or its team is inserted or removed. A
    /// settle reads the entity as its command applies, so after a removal, and after the last of
    /// the changes of one flush.
    fn follow(app: &mut App) {
        app.add_observer(Self::settle_on::<Insert<(Owner, Team)>>);
        app.add_observer(Self::settle_on::<Remove<(Owner, Team)>>);
    }

    /// Queues the settle of each filter the entity of `event` holds, one the server holds
    /// disabled, as a rider, among them; none for an entity that holds no filter, as most that
    /// take an owner or a team.
    fn settle_on<P: EventPattern<Event: EntityEvent>>(
        event: On<'_, '_, P>,
        kinds: Res<'_, FilterKinds>,
        entities: Query<'_, '_, EntityRef<'_>, Allow<Disabled>>,
        mut commands: Commands<'_, '_>,
    ) {
        let entity = event.event_target();
        let holds_one = entities
            .get(entity)
            .is_ok_and(|entity| kinds.0.iter().any(|kind| entity.contains_id(kind.filter)));
        if holds_one {
            commands.entity(entity).queue_silenced(Self::settle);
        }
    }

    /// Settles each filter `entity` holds, of the kinds in the order of their registration.
    fn settle(mut entity: EntityWorldMut<'_>) {
        let visibility = entity.resource::<MatchFacts>().visibility;
        let kinds = entity.resource::<FilterKinds>().0.len();
        for kind in 0..kinds {
            let kind = entity.resource::<FilterKinds>().0[kind];
            if entity.contains_id(kind.filter) {
                (kind.settle)(&mut entity, &visibility);
            }
        }
    }
}

/// Reads the capabilities' lists for `DataFilters::register`: each type of a kind with a filter
/// requires its data filter.
#[derive(Debug)]
struct FilterRequirements<'a>(&'a mut App);

impl StateTypes for FilterRequirements<'_> {
    fn component<C: Replication>(&mut self) {
        self.require::<C>();
    }

    fn derived<C: Component>(&mut self) {}

    fn derived_sent<C: Replication + Component<Mutability = Mutable>>(&mut self) {
        self.require::<C>();
    }

    fn resource<R: SimResource + Default>(&mut self) {}

    fn sim_component<C: Replication>(&mut self) {
        self.component::<C>();
    }
}

#[cfg(test)]
mod tests;
