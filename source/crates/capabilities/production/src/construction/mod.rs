use bevy_ecs::bundle::{Bundle, NoBundleEffect};
use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Added, QueryState, Without};
use bevy_ecs::system::{Commands, Local, ParamSet, Query, Res, ResMut, SystemState};
use bevy_ecs::world::{EntityMut, Mut, World};
use campfire_actions::{
    ActionBook, ActionKind, ActionSlots, Cooldowns, Payer, PlayerCooldowns, SlotCommit, SlotTimes,
};
use campfire_common::Tick;
use campfire_declarations::{ById, RoleForm};
use campfire_geometry::Placed;
use campfire_math::Num;
use campfire_players::{PlayerResources, PlayerRows, PlayersWorld, ResourceAmount};
use campfire_sim::{
    DueIndex, DueUnit, EntityIndex, IdAllocator, Keyed, Ordered, Position, SimTick, StableId,
    UnitDues,
};
use campfire_stats::{StatsWorld, UnitPools};
use campfire_units::{
    Body, BodyForm, BuildTarget, Dead, GridBuild, Life, MapBook, MatchGround, Owner, SpawnAt,
    Spawner, StatusTags, TimedDeath, Unfinished, UnitsWorld, Walk,
};
use campfire_values::{ActionId, Allegiance, Rank, Team, UnitTags, UnitType};
use campfire_vision::TeamSight;

use crate::Production;
use crate::build_book::{BuildBook, Style};
use crate::builder::{BuildOrder, Builder};
use crate::completed_sites::CompletedSites;
use crate::construction::build_view::{BuildFootprint, BuildView};
use crate::construction::building_at::BuildingAt;
use crate::construction::step::{StartingBuild, Step};
use crate::flattens::Flattens;
use crate::kept_spawns::KeptSpawns;
use crate::made_units::MadeUnits;
use crate::order_dues;
use crate::player_power::PlayerPower;
use crate::power_book::PowerBook;
use crate::producer_spec::ProducerSpec;
use crate::site::{Site, SiteProgress, SiteStart};
use crate::spawn_spec::SpawnSpec;
use crate::train_exit::TrainExit;

pub(crate) mod build_view;
pub(crate) mod building_at;
pub(crate) mod step;

/// The systems of construction: a build order checked as it applies, builds that start in order
/// of their builders' stable ids, and sites that grow and complete.
#[derive(Debug)]
pub struct Construction;

/// A site a build places: its build's action and rank, what the build paid, and its builder.
#[derive(Debug, Clone, Copy)]
pub(crate) struct NewSite<'a> {
    pub(crate) action: ActionId,
    pub(crate) rank: Rank,
    pub(crate) paid: &'a [ResourceAmount],
    pub(crate) builder: StableId,
}

/// The parts of a new site: its site, its status, its timed death for a build of a life, and the
/// life its start takes of its type's most.
#[derive(Debug)]
struct PlacedParts {
    site: Site,
    status: StatusTags,
    dies: Option<TimedDeath>,
    gain: Num,
}

impl Construction {
    /// Starts the cooldown of each action of the building of `entity` that starts cooling, as
    /// its site completes (04-capabilities/actions.md, An action may start cooling).
    fn start_cooling(world: &mut World, entity: Entity) {
        let now = world.resource::<SimTick>().start();
        world.resource_scope(|world, book: Mut<'_, ActionBook>| {
            Cooldowns::with(world, entity, |slots, mut cooldowns| {
                cooldowns.start(slots, &book, now);
            });
        });
    }

    /// Sends the free units of the producer of `entity` and the spawns its unit keeps, as it
    /// stands whole: the server's, as its site completes, or as the spawner spawns it whole.
    fn send(world: &mut World, entity: Entity) {
        let unit_type = *world.get::<UnitType>(entity).expect("a unit has a type");
        let producers = world.resource::<ById<UnitType, ProducerSpec>>();
        let frees = producers
            .get(unit_type)
            .is_some_and(|spec| !spec.free.is_empty());
        let spawns = world.get_resource::<ById<UnitType, SpawnSpec>>();
        let keeps = spawns.is_some_and(|spawns| spawns.get(unit_type).is_some());
        if frees {
            TrainExit::free_units(world, entity);
        }
        if keeps {
            KeptSpawns::send(world, entity);
        }
    }

    /// The spawn callback of production: a producer the spawner spawns whole, not as a site,
    /// sends its free units and its kept spawns at once, as a site does as it completes, and a
    /// restore, which spawns nothing through the spawner, sends none again
    /// (04-capabilities/production.md, A building that spawns whole frees its units).
    pub(crate) fn spawned(world: &mut World, entities: &[Entity]) {
        for &entity in entities {
            if !world.entity(entity).contains::<Site>() {
                Self::send(world, entity);
            }
        }
    }

    /// Checks each build order that changed since the last run, in Inputs, after the orders
    /// apply, as it applies: a point's build passes its action's checks, its requirements and
    /// its placement against the match as it stands, and a site's is a living site of the same
    /// building and player; one that fails ends, and pays nothing.
    pub(crate) fn check_builds<S: TeamSight>(
        mut parts: ParamSet<
            '_,
            '_,
            (
                BuildView<'_, '_, S>,
                Query<'_, '_, (&StableId, &mut Builder)>,
            ),
        >,
        mut changed: Local<'_, Vec<Entity>>,
        mut index: ResMut<'_, DueIndex<Builder>>,
    ) {
        changed.clear();
        {
            let mut view = parts.p0();
            changed.extend(view.changed.iter());
            if changed.is_empty() {
                return;
            }
            view.follow_holdings();
            changed.retain(|&entity| !view.applies(entity));
        }
        let mut builders = parts.p1();
        for &entity in &*changed {
            let (&id, mut builder) = builders.get_mut(entity).expect("a builder read this tick");
            builder.set(None, &mut UnitDues::new(&mut index, id, entity));
        }
    }

    /// Ends the build order of each builder that died since the last run: a dead unit takes no
    /// order, and starts no action.
    pub(crate) fn forget_dead_builds(
        mut builders: Query<'_, '_, (Entity, &StableId, &mut Builder), Added<Dead>>,
        mut index: ResMut<'_, DueIndex<Builder>>,
    ) {
        for (entity, &id, mut builder) in &mut builders {
            if builder.order().is_some() {
                builder.set(None, &mut UnitDues::new(&mut index, id, entity));
            }
        }
    }

    /// Runs each builder's build order, in Act, by stable id, as `BuildView::step` says; a
    /// builder in range stops its walk. A build that starts pays its whole cost, goes on
    /// cooldown, and spawns its building as a site, of the builder's team and player, through the
    /// mode's spawner, which moves each walker its box overlaps out to the nearest cell it may
    /// stand in, after it removes the units the build clears (04-capabilities/production.md, A
    /// build clears what its tag says); its life starts at `start_life` of its maximum, rounded
    /// down, at least the least amount above 0. Each build sees the sites the builds before it
    /// placed, in its placement and its limit. An `alone` build's order then ends; another's builds its site. On a predicting
    /// client, a build that starts spawns nothing, and its order ends until the server's comes
    /// back. The unit grid is built again before each build, as one may have spawned a site.
    pub(crate) fn start_builds<S: TeamSight>(
        world: &mut World,
        builders: &mut QueryState<&Builder, Without<Dead>>,
        (view, grid): (
            &mut SystemState<BuildView<'_, '_, S>>,
            &mut SystemState<GridBuild<'_, '_>>,
        ),
        (mut order, mut paid, mut held, mut cleared): (
            Local<'_, Ordered>,
            Local<'_, Vec<ResourceAmount>>,
            Local<'_, Vec<DueUnit>>,
            Local<'_, Vec<Entity>>,
        ),
    ) {
        order_dues::held::<Builder>(world, &mut held);
        let ordered = held.iter().filter(|unit| {
            let builder = builders.get(world, unit.entity);
            builder.is_ok_and(|builder| builder.order().is_some())
        });
        let due = order.sort(ordered.map(|&DueUnit { id, entity }| Keyed { id, entity }));
        if due.is_empty() {
            return;
        }
        view.get_mut(world)
            .expect("a build view is always valid")
            .follow_holdings();
        for &Keyed { entity, .. } in due {
            // A site the build before spawned stands in the grid this build's placement reads.
            grid.get_mut(world)
                .expect("a grid build is always valid")
                .refresh();
            let step = view
                .get_mut(world)
                .expect("a build view is always valid")
                .step(entity);
            match step {
                Step::Walk(goal) => Walk::go(world, entity, Some(goal)),
                Step::Build => Walk::go_to(world, entity, None),
                Step::Take(site) => {
                    Walk::go_to(world, entity, None);
                    let id = *world.get::<StableId>(entity).expect("a builder has an id");
                    let mut site_part = world.get_mut::<Site>(site).expect("a site to take");
                    site_part.hold(id);
                }
                Step::End => Builder::set_in(world, entity, None),
                Step::Start(start) => {
                    Walk::go_to(world, entity, None);
                    view.get_mut(world)
                        .expect("a build view is always valid")
                        .placement
                        .cleared(start.position, start.body, &mut cleared);
                    Self::spawn_site::<S>(world, entity, start, (&mut paid, &cleared));
                    // The next build counts the site against its limit.
                    view.get_mut(world)
                        .expect("a build view is always valid")
                        .follow_holdings();
                }
            }
        }
    }

    /// Starts the build `start` of the builder of `entity`: pays, goes on cooldown, removes the
    /// units it clears, `cleared`, and spawns the site, whose build's paid player resources `paid`
    /// holds for its cancel. A predicting client's form `F` goes on cooldown and ends the order
    /// alone, as the builder's pools, its player's resources, the cleared units and the site are
    /// the server's.
    fn spawn_site<F: RoleForm>(
        world: &mut World,
        entity: Entity,
        start: StartingBuild,
        (paid, cleared): (&mut Vec<ResourceAmount>, &[Entity]),
    ) {
        let now = world.resource::<SimTick>().start();
        let unit = world.entity(entity);
        let team = *unit.get::<Team>().expect("a builder has a team");
        let owner = unit.get::<Owner>().copied();
        let order = unit
            .get::<Builder>()
            .and_then(|builder| builder.order())
            .expect("a build that starts has its order");
        let action = unit
            .get::<ActionSlots>()
            .and_then(|slots| slots.slot(order.slot))
            .and_then(|slot| slot.action)
            .expect("a build's slot holds its action");
        let book = world.resource::<ActionBook>();
        let build = book.get(action).expect("a build in the book");
        let kept = build.cooldown.kept();
        start.price.of_all(build.resource_cost(start.rank), paid);
        let life = world.life_pool();
        let pay = |unit: &mut EntityMut<'_>, resources: Option<&mut PlayerResources>| {
            let pools = unit.get_components_mut::<UnitPools>();
            let pools = pools.expect("a builder's pools").of(life);
            Payer::of(pools, resources).pay(&start.cost, paid);
        };
        let player = owner.and_then(|owner| world.player_entity(owner.player_slot()));
        match (F::PREDICTS, player) {
            (true, _) => {}
            (false, Some(player)) => {
                let [mut unit, mut player] = world.entity_mut([entity, player]);
                let mut resources = player.get_mut::<PlayerResources>();
                pay(&mut unit, resources.as_deref_mut());
            }
            (false, None) => {
                let [mut unit] = world.entity_mut([entity]);
                pay(&mut unit, None);
            }
        }
        // A build whose player keeps its cooldown cools on the player too
        // (04-capabilities/production.md, A power that constructs is a build).
        let commit = SlotCommit {
            slot: order.slot,
            now,
            ready_at: now.after(start.cooldown),
            charges: start.charges,
            toggle: false,
            player: kept,
        };
        if let Some(player) = player.filter(|_| kept.is_some()) {
            let [mut unit, mut player] = world.entity_mut([entity, player]);
            let mut times = unit
                .get_mut::<SlotTimes>()
                .expect("a builder has slot times");
            let held = player.get_mut::<PlayerCooldowns>().map(Mut::into_inner);
            Cooldowns::of(&mut times, held).commit(commit);
        } else {
            let mut times = world
                .get_mut::<SlotTimes>(entity)
                .expect("a builder has slot times");
            Cooldowns::of(&mut times, None).commit(commit);
        }
        // The site is the server's, which a client predicts no spawn of: the order ends, so the
        // build starts once, and the server's, turned to the site, comes back by replication.
        if F::PREDICTS {
            Builder::set_in(world, entity, None);
            return;
        }
        world.remove_units(cleared);
        let id = world.resource_mut::<IdAllocator>().allocate();
        let at = SpawnAt {
            id,
            unit_type: start.unit_type,
            side: Allegiance {
                team,
                owner: owner.map(Owner::player_slot),
            },
            position: start.position,
            angle: start.angle,
            variation: None,
        };
        let stays = world
            .resource::<BuildBook>()
            .of(action)
            .is_some_and(|spec| !matches!(spec.style, Style::Alone));
        let builder = *world.get::<StableId>(entity).expect("a builder has an id");
        let site = NewSite {
            action,
            rank: start.rank,
            paid,
            builder,
        };
        Self::place_site(world, at, site, ());
        let next = stays.then_some(BuildOrder {
            slot: order.slot,
            target: BuildTarget::Site(id),
        });
        Builder::set_in(world, entity, next);
    }

    /// Spawns the site of `site`'s build as `at` says, through the mode's spawner, with `parts`, on
    /// the ground its type flattens under its body first when it flattens, so it stands on it
    /// (04-capabilities/00-overview.md, A building flattens the ground under it): its life starts
    /// at its build's `start_life` of the most its type's life holds, rounded down, at least the
    /// least amount above 0, and it is its builder's to hold alone for a build of one builder; it
    /// dies its build's life after it spawns, for a build of one.
    pub(crate) fn place_site(
        world: &mut World,
        at: SpawnAt,
        site: NewSite<'_>,
        parts: impl Bundle<Effect: NoBundleEffect>,
    ) -> Entity {
        if world
            .resource::<ById<UnitType, Flattens>>()
            .get(at.unit_type)
            .is_some()
        {
            let form = world
                .resource::<ById<UnitType, BodyForm>>()
                .get(at.unit_type)
                .copied()
                .expect("a type that flattens has a body, as its book checked");
            MatchGround::flatten(world, at.position, form.at(at.angle).shape());
        }
        let PlacedParts {
            site,
            status,
            dies,
            gain,
        } = Self::site_parts(world, at.unit_type, site);
        let placed = match dies {
            None => Spawner::spawn(world, at, (site, status, parts)),
            Some(dies) => Spawner::spawn(world, at, (site, status, dies, parts)),
        };
        if let Some(mut life) = world.get_mut::<Life>(placed) {
            life.take(gain);
        }
        placed
    }

    /// The parts a site of `site`'s build of `unit_type` spawns with, as `place_site` places it.
    fn site_parts(world: &World, unit_type: UnitType, site: NewSite<'_>) -> PlacedParts {
        let NewSite {
            action,
            rank,
            paid,
            builder,
        } = site;
        let spec = world
            .resource::<BuildBook>()
            .of(action)
            .expect("a build's spec is in the book");
        let time = world
            .resource::<ActionBook>()
            .get(action)
            .expect("a build in the book")
            .windup_ticks(rank)
            .expect("a build's time fits a Num");
        // The site's life starts at its share of the most its type's life holds, as it spawns; a
        // mode of no life pool has no book of lives, and its site no life.
        let full = world
            .get_resource::<ById<UnitType, Life>>()
            .and_then(|lives| lives.get(unit_type).copied());
        let gain = full.map_or(Num::ZERO, |full| {
            let max = full.max();
            let share = spec
                .start_life
                .expect("a building with life has its start life, as its book checked");
            max - share.of_num(max).max(Num::EPSILON).min(max)
        });
        let holder = matches!(spec.style, Style::Builder).then_some(builder);
        let site = Site::new(SiteStart {
            action,
            rank,
            time,
            gain,
            paid,
            holder,
        });
        let now = world.resource::<SimTick>().start();
        PlacedParts {
            site,
            status: StatusTags::from([Production::CONSTRUCTING]),
            dies: spec.life.map(|life| TimedDeath::at(now.after(life))),
            gain,
        }
    }

    /// Grows each site, in the Mode stage before the trains finish, by stable id: its progress
    /// adds its build's rate for the count of builders that build it, a `builder` site's the one
    /// that holds it alone, slowed by its player's power in a mode whose power slows builds,
    /// toward the build's time in ticks, and its life the gain of that
    /// progress, within its maximum; a site that grew holds the `being_built` tag until a tick it
    /// grows no more, as Zero Hour's dozer sets `ACTIVELY_BEING_CONSTRUCTED` while it builds
    /// (09-zero-hour.md, A condition is the game's name for a test). A builder builds a site
    /// while it lives, its order is to
    /// build it, its body is within its build's range of the site's, and no tag blocks its `use`
    /// group. A site that reaches its time completes: it loses its site and its `constructing`
    /// tag, its builders' orders end, and, on the server, its building frees its free units and
    /// joins the completed sites, whose `on_site_complete` the mode runs. A predicting client's
    /// form `F` grows and completes sites alike, and leaves their life, the free units and the
    /// hook to the server.
    pub(crate) fn progress_sites<F: RoleForm>(
        (index, book, builds, map, power, players): (
            Res<'_, EntityIndex>,
            Res<'_, ActionBook>,
            Res<'_, BuildBook>,
            Res<'_, MapBook>,
            Res<'_, PowerBook>,
            PlayerRows<'_, '_, PlayerPower>,
        ),
        mut sites: Query<
            '_,
            '_,
            (
                Entity,
                &StableId,
                &Position,
                &Body,
                (&Site, &mut SiteProgress, Option<&Owner>),
                Option<&mut Life>,
                &mut StatusTags,
            ),
            Without<Dead>,
        >,
        mut builders: Query<
            '_,
            '_,
            (
                &Position,
                Option<&Body>,
                &ActionSlots,
                &mut Builder,
                Option<&UnitTags>,
            ),
            Without<Dead>,
        >,
        mut commands: Commands<'_, '_>,
        (mut building, mut order, mut done): (
            Local<'_, Vec<BuildingAt>>,
            Local<'_, Ordered>,
            Local<'_, Vec<StableId>>,
        ),
        (mut builder_index, mut held): (ResMut<'_, DueIndex<Builder>>, Local<'_, Vec<DueUnit>>),
        (completed, made, tick): (
            Option<ResMut<'_, CompletedSites>>,
            Option<ResMut<'_, MadeUnits>>,
            Res<'_, SimTick>,
        ),
    ) {
        building.clear();
        held.clear();
        builder_index.peek_due(Tick::ZERO, &mut held);
        for &DueUnit {
            id: builder_id,
            entity,
        } in &*held
        {
            let Ok((&from, body, slots, builder, tags)) = builders.get(entity) else {
                continue;
            };
            let Some(BuildOrder {
                slot,
                target: BuildTarget::Site(site),
            }) = builder.order()
            else {
                continue;
            };
            let Some(Ok((_, _, &at, site_body, ..))) = index.get(site).map(|unit| sites.get(unit))
            else {
                continue;
            };
            let range = slots
                .range_in(&book, slot)
                .expect("a build order's slot is learned");
            let placed = BuildFootprint {
                position: at.get(),
                body: *site_body,
            };
            let builder = Placed::new(from.get(), Body::shape_of(body));
            let reaches = placed.reached_by(map.metric(), builder, range);
            if reaches
                && !tags.is_some_and(|tags| tags.properties.blocks(ActionKind::Build.block()))
            {
                building.push(BuildingAt {
                    site,
                    builder: builder_id,
                });
            }
        }
        building.sort_unstable();
        done.clear();
        let ordered = sites.iter().map(|(entity, &id, ..)| Keyed { id, entity });
        for &Keyed { entity, id } in order.sort(ordered) {
            let (.., (site, mut progress, owner), life, mut status) =
                sites.get_mut(entity).expect("a site in the order");
            let spec = builds
                .of(site.action())
                .expect("a site's build is in the book");
            let at_site = |builder| BuildingAt { site: id, builder };
            let builders = building.partition_point(|&at| at.site <= id)
                - building.partition_point(|&at| at.site < id);
            let count = match (spec.style, site.holder()) {
                (Style::Builder, Some(holder)) => {
                    usize::from(building.binary_search(&at_site(holder)).is_ok())
                }
                (Style::Builder, None) => 0,
                (Style::Alone | Style::Builders(_), _) => builders,
            };
            // A slowed build grows at its player's power (04-capabilities/production.md, A site
            // grows at the speed).
            let rate = spec.rate(count);
            let slowed = power.speed().filter(|speed| speed.slows(ActionKind::Build));
            let rate = match (slowed, players.of(owner)) {
                (Some(speed), Some(&held)) => speed.site_rate(rate, site.time(), held),
                (None, _) | (_, None) => rate,
            };
            // A site no builder grows changes neither its progress nor its life.
            let before = *progress;
            let progressed = progress.bypass_change_detection().grow(site, rate);
            let grew = *progress != before;
            if grew {
                progress.set_changed();
            }
            let status_now = status.turned(Production::BEING_BUILT, grew && !progressed.complete);
            if *status != status_now {
                *status = status_now;
            }
            // Life is sent on change and not predicted (10-replication-audiences.md, A client
            // writes only what it predicts or derives).
            if let Some(mut life) = life.filter(|_| !F::PREDICTS && progressed.life != Num::ZERO) {
                life.add(progressed.life);
            }
            if progressed.complete {
                commands
                    .entity(entity)
                    .remove::<(Site, SiteProgress, Unfinished)>();
                *status = status.turned(Production::CONSTRUCTING, false);
                done.push(id);
                commands.queue(move |world: &mut World| Self::start_cooling(world, entity));
                // A complete site sends what it frees and keeps, as `send` finds them.
                if !F::PREDICTS {
                    commands.queue(move |world: &mut World| Self::send(world, entity));
                }
            }
        }
        if done.is_empty() {
            return;
        }
        // A predicting client holds no state of the server's alone.
        debug_assert!(
            F::PREDICTS || completed.is_some(),
            "a server holds its completed sites"
        );
        if let Some(mut completed) = completed.filter(|_| !F::PREDICTS) {
            completed.0.extend(done.iter().copied());
        }
        if let Some(mut made) = made.filter(|_| !F::PREDICTS) {
            for &id in &*done {
                made.push(tick.start(), id);
            }
        }
        done.sort_unstable();
        for &DueUnit { id, entity } in &*held {
            let Ok((.., mut builder, _)) = builders.get_mut(entity) else {
                continue;
            };
            let ends = builder.order().is_some_and(|order| match order.target {
                BuildTarget::Site(site) => done.binary_search(&site).is_ok(),
                BuildTarget::Point { .. } => false,
            });
            if ends {
                builder.set(None, &mut UnitDues::new(&mut builder_index, id, entity));
            }
        }
    }
}
