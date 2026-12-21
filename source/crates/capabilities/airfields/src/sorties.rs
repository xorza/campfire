use std::num::NonZeroI64;

use bevy_ecs::change_detection::{DetectChangesMut, Mut};
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Added, Changed, Has, Or, With, Without};
use bevy_ecs::system::{Commands, Local, Query, Res};
use bevy_ecs::world::World;
use campfire_actions::{ActionProgress, ActionSlots, ProgressIndexes};
use campfire_combat::{
    ClipShots, Damage, DamageCause, DamagePass, Heal, HealCause, HomeReload, PassEntry, Weapon,
};
use campfire_common::{Tick, Ticks};
use campfire_declarations::ById;
use campfire_math::{Num, Rounding, Vec3};
use campfire_navigation::FlightData;
use campfire_players::OnMatch;
use campfire_production::{
    Doors, FramePoint, HeldPlaces, MadeAt, ProducerPlaces, ProducerSpec, Rehome, Sold,
};
use campfire_projectiles::Decoys;
use campfire_sim::{EntityIndex, Keyed, MatchRate, Ordered, Position, SimTick, SimWorld, StableId};
use campfire_units::{
    AimOffset, DashTo, Dead, Destination, DriveSet, Facing, FlightGoal, ForcedMove, ForcedStep,
    LeaveCause, Life, MoveStep, Owner, StatusTags, Unfinished, UnitsWorld,
};
use campfire_values::{ActionId, Allegiance, Relation, Relations, Team, UnitType};

use crate::Airfields;
use crate::airfield_spec::AirfieldSpec;
use crate::field_dock::FieldDock;
use crate::home_at::HomeAt;
use crate::last_aim::LastAim;
use crate::runways::Runways;
use crate::sortie::{Home, RunwayAsk, Sortie, SortieInputs, Taxi};
use crate::sortie_data::SortieSpec;

/// The sorties of the units airfields park: each one's way from its place, along its runway, into
/// the air, and back.
#[derive(Debug)]
pub(crate) struct Sorties;

/// The parts of an airfield a sortie reads and writes: its id, place, facing, type, team, runways
/// and places; of one that stands built and unsold, as Zero Hour's `findSuitableAirfield` refuses
/// one under construction or sold.
type Fields<'w, 's> = Query<
    'w,
    's,
    (
        (
            &'static StableId,
            &'static Position,
            Option<&'static Facing>,
        ),
        (&'static UnitType, &'static Team),
        (
            &'static mut Runways,
            &'static mut HeldPlaces,
            Option<&'static mut Doors>,
        ),
    ),
    (
        Without<Dead>,
        Without<Sortie>,
        Without<Unfinished>,
        Without<Sold>,
    ),
>;

/// The parts of a unit of a sortie its sortie reads and writes.
type Sortied<'w, 's> = Query<
    'w,
    's,
    (
        (Entity, &'static StableId, &'static UnitType, &'static Team),
        (&'static Position, &'static MoveStep),
        (
            &'static mut Sortie,
            &'static mut MadeAt,
            &'static mut Facing,
            &'static mut FlightGoal,
            &'static mut StatusTags,
        ),
        (
            &'static mut Destination,
            Option<&'static mut ActionProgress>,
            Has<ForcedMove>,
        ),
        (
            Option<&'static ActionSlots>,
            Option<&'static mut ClipShots>,
            (
                Option<&'static mut LastAim>,
                Option<&'static mut AimOffset>,
                &'static mut HomeAt,
                &'static mut FieldDock,
            ),
        ),
    ),
    (Without<Dead>, Without<Runways>),
>;

/// The living units of a sortie whose sortie changed this tick, with their decoys.
type SortieDecoys<'w, 's> =
    Query<'w, 's, (&'static Sortie, &'static mut Decoys), (Changed<Sortie>, Without<Dead>)>;

/// The units of a sortie that died this tick, with where they were made.
type DeadSorties<'w, 's> =
    Query<'w, 's, (&'static StableId, &'static MadeAt), (Added<Dead>, With<Sortie>)>;

/// The airfields that died this tick, or whose sale started in it.
type EndedFields<'w, 's> =
    Query<'w, 's, &'static StableId, (Or<(Added<Dead>, Added<Sold>)>, With<Runways>)>;

/// The units of a sortie their airfields keep: each one's id, type, sortie, airfield and life.
type KeptUnits<'w, 's> = Query<
    'w,
    's,
    (
        &'static StableId,
        &'static UnitType,
        &'static Sortie,
        &'static MadeAt,
        &'static Life,
    ),
    Without<Dead>,
>;

/// The living fliers of no sortie that dock at airfields: each one's id, dock, place, flight goal
/// and life.
type DockedFliers<'w, 's> = Query<
    'w,
    's,
    (
        &'static StableId,
        &'static FieldDock,
        &'static Position,
        &'static FlightGoal,
        &'static Life,
    ),
    (Without<Sortie>, Without<Dead>),
>;

/// The books a sortie reads: the airfields', the sorties', the producers' places, the flights and
/// the weapons.
type SortieBooks<'w> = (
    Res<'w, ById<UnitType, AirfieldSpec>>,
    Res<'w, ById<UnitType, SortieSpec>>,
    Res<'w, ById<UnitType, ProducerSpec>>,
    Res<'w, ById<UnitType, FlightData>>,
    Option<Res<'w, ById<ActionId, Weapon>>>,
);

/// The producers that hold places and live, whose units are not of a gone airfield.
type LivingFields<'w, 's> = Query<'w, 's, (), (With<HeldPlaces>, Without<Dead>)>;

/// Where a sortie's airfield stands: its place and facing, and its airfield's own points.
#[derive(Debug, Clone, Copy)]
struct Field {
    at: Vec3,
    angle: Num,
}

impl Field {
    /// `frame`'s point in the world.
    fn point(self, frame: FramePoint) -> Vec3 {
        frame.placed(self.at, self.angle)
    }
}

impl Sorties {
    /// Parks a unit of a sortie its airfield made at one of its places, as it spawns: on the
    /// ground, grounded, until it is ordered away (04-capabilities/production.md, A jet holds a
    /// place); one made at its place's exit taxis from there to its place first, as Zero Hour's jet
    /// leaves its hangar (04-capabilities/production.md, A hangar is a jet's start). One made at a
    /// place of a producer of no runways flies from there, as nothing would take it off.
    pub(crate) fn park(world: &mut World, entities: &[Entity]) {
        for &entity in entities {
            let Some(&made) = world.get::<MadeAt>(entity) else {
                continue;
            };
            let (producer, place) = (made.producer(), made.place());
            let Some(producer) = world.resource::<EntityIndex>().get(producer) else {
                continue;
            };
            let field = world.entity(producer);
            if !field.contains::<Runways>() {
                continue;
            }
            let field = Field {
                at: field.get::<Position>().expect("an airfield stands").get(),
                angle: field
                    .get::<Facing>()
                    .map_or(Num::ZERO, |facing| facing.degrees()),
            };
            let field_type = *world
                .get::<UnitType>(producer)
                .expect("an airfield has a type");
            let unit_type = *world.get::<UnitType>(entity).expect("a unit has a type");
            let parked = world
                .resource::<ById<UnitType, ProducerSpec>>()
                .get(field_type)
                .expect("an airfield produces")
                .places[usize::from(place)];
            let taxi = parked.exit.zip(
                world
                    .resource::<ById<UnitType, SortieSpec>>()
                    .get(unit_type)
                    .map(|spec| spec.taxi_step),
            );
            let mut unit = world.entity_mut(entity);
            let Some(mut sortie) = unit.get_mut::<Sortie>() else {
                continue;
            };
            *sortie = if taxi.is_some() {
                Sortie::BackToPlace
            } else {
                Sortie::Parked
            };
            if let Some((exit, step)) = taxi {
                let mut facing = unit.get_mut::<Facing>().expect("a unit of a sortie faces");
                let dash = Self::dash(&mut facing, field.point(exit), field.point(parked.at), step);
                unit.insert(dash);
            }
            if let Some(mut goal) = unit.get_mut::<FlightGoal>() {
                *goal = FlightGoal::Ground;
            }
            if let Some(mut status) = unit.get_mut::<StatusTags>() {
                *status = status.turned(Airfields::HELD, true);
            }
        }
    }

    /// Steps each unit of a sortie, by stable id, before the units move
    /// (04-capabilities/airfields.md, A jet takes off and lands on its runway;
    /// 04-capabilities/airfields.md, A jet goes home; 04-capabilities/airfields.md, An order waits
    /// for the air; 04-capabilities/airfields.md, A jet takes off as a jet). One ordered away from
    /// its place waits for its runway, holds it, taxis to its prep point and its start at its taxi
    /// speed, waits its pause, rolls from a stop toward its airfield's approach past the runway's
    /// end, lifting toward the approach's height, lets the runway go once past its end, and climbs
    /// from the approach, its orders its own. In the air, one whose clips that refill at home are
    /// all empty, or that stood idle its idle time, drops its attack and flies home to the
    /// approach; an order on the way takes one that still holds a shot back to the air. At the
    /// approach it sinks toward the approach's height and circles until it holds the runway, glides
    /// to its end at its least speed, rolls to its start, lets it go, taxis back to its place and
    /// reloads its clips, all in the longest time a clip's reload takes for the share it lacks, its
    /// shots back as the time goes. One whose airfield is gone takes the nearest airfield of a team
    /// its own regards as friendly, its own among them, with a free place; with none, as it goes home it circles where it stands, stranded,
    /// until one takes it. It is held, its walk and its attacks blocked, from its runway's approach
    /// to the approach as it takes off.
    pub(crate) fn step(
        (tick, rate, index): (Res<'_, SimTick>, Res<'_, MatchRate>, Res<'_, EntityIndex>),
        books: SortieBooks<'_>,
        mut units: Sortied<'_, '_>,
        mut fields: Fields<'_, '_>,
        (living, relations): (LivingFields<'_, '_>, OnMatch<'_, '_, Relations>),
        (mut indexes, mut commands, mut order): (
            ProgressIndexes<'_>,
            Commands<'_, '_>,
            Local<'_, Ordered>,
        ),
    ) {
        let now = tick.start();
        let (airfields, sorties, producers, flights, weapons) = books;
        let hz = NonZeroI64::from(rate.hz()).get();
        let relations = relations.get();
        let ordered = units
            .iter()
            .map(|((entity, &id, ..), ..)| Keyed { id, entity });
        for &Keyed { entity, .. } in order.sort(ordered) {
            let (
                (entity, &id, &unit_type, &team),
                (&at, step),
                (mut sortie, mut made, mut facing, mut goal, mut status),
                (mut destination, mut progress, moving),
                (slots, mut clips, (last_aim, aim_offset, mut home_at, mut dock)),
            ) = units.get_mut(entity).expect("a sortie in the order");
            let at = at.get();
            let spec = sorties
                .get(unit_type)
                .expect("a sortie's type has its sortie");
            let home_clips = || {
                let clips = clips.as_deref().zip(slots).zip(weapons.as_deref());
                clips
                    .into_iter()
                    .flat_map(|((clips, slots), weapons)| clips.at_home(slots, weapons))
            };
            let empty = {
                let mut at_home = home_clips().peekable();
                at_home.peek().is_some() && at_home.all(|home| home.fired >= home.clip.shots.get())
            };
            let reload = home_clips()
                .map(|home| home.reload_ticks())
                .max()
                .unwrap_or(Ticks::ZERO);
            let producer = index.get(made.producer());
            // An airfield of a team its own does not regard as friendly is no home: one that flies
            // takes another, as `findSuitableAirfield` takes one of `ALLOW_ALLIES`.
            let allied = |of: Team| relations.between(team, of) == Relation::Friendly;
            let ours = |field: Entity| fields.get(field).is_ok_and(|(_, (_, &of), _)| allied(of));
            let mut field = producer.filter(|&field| ours(field));
            // The airfield whose place it holds, which frees that place as it takes another.
            let left = producer.filter(|&producer| fields.contains(producer));
            // A unit of a gone airfield that flies takes another of a friendly team with a free place;
            // one of a living producer of no runways keeps its place there.
            let gone = producer.is_none_or(|producer| {
                !living.contains(producer) || fields.contains(producer) && !ours(producer)
            });
            // One ordered to dock at another airfield of a friendly team takes a free place there and
            // lets its own go, as Zero Hour's `doLandingCommand` reserves a place and releases the
            // old (04-capabilities/airfields.md, A hurt aircraft lands at its airfield to heal).
            let docks = dock.get().filter(|_| sortie.flies());
            if let Some(target) = docks.filter(|&target| target != made.producer())
                && let Some(entity) = index.get(target)
                && let Ok((_, (_, &of), (_, held, _))) = fields.get(entity)
                && allied(of)
                && let Some(place) = held.free()
            {
                Self::take_place(
                    &mut fields,
                    &producers,
                    (entity, place, left),
                    (id, &mut made),
                    now,
                );
                field = Some(entity);
            }
            if field.is_none() && gone && sortie.flies() {
                let free =
                    fields
                        .iter()
                        .filter_map(|((&field, &place, _), (_, &of), (_, held, _))| {
                            let free = held.free().filter(|_| allied(of))?;
                            Some((place.get().ground_offset(at).length(), field, free))
                        });
                if let Some((_, taken, place)) = free.min() {
                    let entity = index.get(taken).expect("a living airfield is indexed");
                    Self::take_place(
                        &mut fields,
                        &producers,
                        (entity, place, left),
                        (id, &mut made),
                        now,
                    );
                    field = Some(entity);
                }
            }
            // What moves it down its runway is a step, and a unit slowed to none has none: it
            // waits where its sortie stands until it has one.
            let move_step = ForcedStep::new(step.get());
            let (home, runway) = match field {
                Some(field) => {
                    let ((_, &field_at, field_facing), (&field_type, _), (runways, ..)) =
                        fields.get(field).expect("a sortie's airfield");
                    let stands = Field {
                        at: field_at.get(),
                        angle: field_facing.map_or(Num::ZERO, |facing| facing.degrees()),
                    };
                    let airfield = airfields
                        .get(field_type)
                        .expect("an airfield's type has its airfield");
                    home_at.set_if_neq(HomeAt::at(stands.at));
                    let place = airfield.places[usize::from(made.place())];
                    let strip = airfield.runways[usize::from(place.runway)];
                    let parked = producers
                        .get(field_type)
                        .expect("an airfield produces")
                        .places[usize::from(made.place())];
                    let flight = flights.get(unit_type).expect("a sortie's type flies");
                    let home = Home::Field {
                        prep: stands.point(place.prep),
                        parked: stands.point(parked.at),
                        parked_facing: Facing::of(stands.angle + parked.angle),
                        start: stands.point(strip.start),
                        end: stands.point(strip.end),
                        approach: stands.point(strip.approach).ground(),
                        approach_height: airfield.approach_height,
                        climb: flight
                            .climb()
                            .checked_div_int(hz, Rounding::NearestEven)
                            .expect("a climb over a rate fits"),
                        // A jet lands at its least speed (`JetTakeoffOrLandingState::onEnter`).
                        landing: match flight.wings() {
                            Some(wings) => ForcedStep::of_speed(wings.least_speed(), *rate),
                            None => move_step,
                        },
                        runway_free: runways
                            .holder(place.runway)
                            .is_none_or(|holder| holder == id),
                    };
                    (home, Some((field, place.runway)))
                }
                None if gone => {
                    let stood = home_at.get().unwrap_or_else(|| at.ground());
                    (Home::Gone { stood }, None)
                }
                None => (Home::NoRunways, None),
            };
            // Its clips take their shots back as its reload goes: combat's part, which the
            // sortie's rule does not write.
            if let Sortie::Reload { from, until } = *sortie
                && runway.is_some()
                && let (Some(clips), Some(slots), Some(weapons)) =
                    (clips.as_deref_mut(), slots, weapons.as_deref())
            {
                let total = until.since(from).expect("a reload ends after it starts");
                let passed = now.since(from).unwrap_or(Ticks::ZERO).min(total);
                clips.reload_at_home(slots, weapons, HomeReload { passed, total });
            }
            let inputs = SortieInputs {
                now,
                at,
                moving,
                aims: progress
                    .as_ref()
                    .is_some_and(|progress| progress.attack_target().is_some()),
                going: destination.get(),
                docks: docks.is_some_and(|target| made.producer() == target),
                empty,
                move_step,
                reload,
                home,
            };
            let flew = sortie.flies();
            let stepped = sortie.next(spec, &inputs);
            if stepped.drop_target
                && let Some(progress) = progress.as_mut()
            {
                progress.set_attack_target(None, &mut indexes.of(id, entity));
            }
            if let Some(to) = stepped.route_to {
                Destination::route_to(&mut destination, Some(to));
            }
            if let Some(ask) = stepped.runway {
                let (field, strip) = runway.expect("a sortie asks a runway of its airfield");
                let (.., (mut runways, ..)) = fields.get_mut(field).expect("a sortie's airfield");
                match ask {
                    RunwayAsk::Take => {
                        let taken = runways.take(strip, id);
                        debug_assert!(taken, "a sortie takes a runway that is free");
                    }
                    // Each tick of a roll past its runway's end asks, and the first frees it.
                    RunwayAsk::Release if runways.holder(strip) == Some(id) => {
                        runways.release(strip, id);
                    }
                    RunwayAsk::Release => {}
                }
            }
            if let Some(turned) = stepped.facing {
                facing.set_if_neq(turned);
            }
            if let Some(Taxi { to, step }) = stepped.dash {
                let dash = Self::dash(&mut facing, at, to, step);
                commands.entity(entity).insert(dash);
            }
            if let Some(flight) = stepped.goal {
                goal.set_if_neq(flight);
            }
            sortie.set_if_neq(stepped.next);
            dock.set_if_neq(FieldDock::NONE);
            // It drives by its attack's locomotor as it aims in the air and its persist after, as
            // Zero Hour's jet attacks only once it flies, and by its way home's as it flies home
            // empty (04-capabilities/navigation.md, A mover may drive by its sortie's locomotor);
            // shots at it aim behind it as long (04-capabilities/combat.md, A shot at an attacking
            // jet aims behind it).
            let last_aim = last_aim.map(|mut last| {
                if inputs.aims && flew {
                    last.set_if_neq(LastAim::aimed(now));
                }
                *last
            });
            let within = |persist| last_aim.is_some_and(|last| last.within(now, persist));
            let attack = spec.attack_drive.is_some_and(within);
            if let (Some(aim), Some(mut offset)) = (spec.aim_offset, aim_offset) {
                let missed = within(aim.persist).then(|| AimOffset::along(aim.along));
                offset.set_if_neq(missed.unwrap_or(AimOffset::NONE));
            }
            let home = spec.home_drive && empty && stepped.next.goes_home();
            let tags = status
                .turned(Airfields::HELD, stepped.next.held())
                .turned(Airfields::AFTERBURNER, stepped.next.burns())
                .turned(DriveSet::ATTACK, attack)
                .turned(DriveSet::HOME, home);
            status.set_if_neq(tags);
        }
    }

    /// Makes the unit `unit`, made at `made`, the airfield of `field`'s at its free `place`, and
    /// holds its door open (04-capabilities/airfields.md, A jet goes home).
    fn take_place(
        fields: &mut Fields<'_, '_>,
        producers: &ById<UnitType, ProducerSpec>,
        (field, place, left): (Entity, u8, Option<Entity>),
        (unit, made): (StableId, &mut Mut<'_, MadeAt>),
        now: Tick,
    ) {
        let mut rehome = |producer: StableId,
                          field_type: UnitType,
                          held: &mut HeldPlaces,
                          doors: Option<&mut Doors>,
                          left: Option<ProducerPlaces<'_>>| {
            let times = producers.get(field_type).and_then(|spec| spec.doors);
            Rehome {
                unit,
                made,
                producer,
                place,
                held,
                doors: doors.zip(times),
                now,
            }
            .apply(left);
        };
        if let Some(left) = left.filter(|&left| left != field) {
            let [mut old, new] = fields.get_many_mut([left, field]).expect("two airfields");
            let ((&producer, ..), (&field_type, _), (_, mut held, mut doors)) = new;
            let (_, _, (_, old_held, old_doors)) = &mut old;
            let left = ProducerPlaces::new(old_held, old_doors.as_deref_mut());
            rehome(
                producer,
                field_type,
                &mut held,
                doors.as_deref_mut(),
                Some(left),
            );
        } else {
            let ((&producer, ..), (&field_type, _), (_, mut held, mut doors)) =
                fields.get_mut(field).expect("an airfield");
            rehome(producer, field_type, &mut held, doors.as_deref_mut(), None);
        }
    }

    /// Frees the runway each unit of a sortie that died held, as it dies, so the next unit of its
    /// airfield takes it (04-capabilities/airfields.md, A jet takes off and lands on its runway).
    pub(crate) fn free_runways(
        (index, airfields): (Res<'_, EntityIndex>, Res<'_, ById<UnitType, AirfieldSpec>>),
        dead: DeadSorties<'_, '_>,
        mut fields: Query<'_, '_, (&UnitType, &mut Runways)>,
    ) {
        for (&unit, made) in &dead {
            let (producer, place) = (made.producer(), made.place());
            let field = index
                .get(producer)
                .and_then(|producer| fields.get_mut(producer).ok());
            let Some((&field_type, runways)) = field else {
                continue;
            };
            let airfield = airfields
                .get(field_type)
                .expect("an airfield's type has its airfield");
            let runway = airfield.places[usize::from(place)].runway;
            Self::let_go(runways, runway, unit);
        }
    }

    /// Frees `runway` of `unit`, when it holds it; a runway it does not hold, as one a unit that
    /// died let go before it left, is not marked changed.
    fn let_go(mut runways: Mut<'_, Runways>, runway: u8, unit: StableId) {
        if runways.holder(runway) == Some(unit) {
            runways.release(runway, unit);
        }
    }

    /// Refills the decoys of each unit that comes back to its place, as it starts its reload or
    /// parks, as Zero Hour's `JetOrHeliTaxiState` reloads a jet's countermeasures as it taxis to
    /// its place: the projectiles' part, which the sortie's rule does not write, and the server's
    /// alone, as decoys are (04-capabilities/actions.md, A type may throw decoys).
    pub(crate) fn refill_decoys(mut units: SortieDecoys<'_, '_>) {
        for (sortie, mut decoys) in &mut units {
            if matches!(sortie, Sortie::Reload { .. } | Sortie::Parked) && decoys.spent() {
                decoys.refill();
            }
        }
    }

    /// Kills each unit an airfield held as it died or as its sale started, from its runway's
    /// approach as it lands to its runway's end as it takes off, with no killer, as Zero Hour's
    /// airfield kills the jets parked at it, landing or taking off, at its death and as it is
    /// sold (`ParkingPlaceBehavior::onDie`, `BuildAssistant::sellObject`;
    /// 04-capabilities/airfields.md, A jet goes home).
    pub(crate) fn kill_held(
        ended: EndedFields<'_, '_>,
        units: Query<'_, '_, (&StableId, &MadeAt, &Sortie), Without<Dead>>,
        mut commands: Commands<'_, '_>,
    ) {
        for &field in &ended {
            for (&unit, made, sortie) in &units {
                if made.producer() == field && sortie.held() {
                    commands.queue(move |world: &mut World| world.drain_life(unit));
                }
            }
        }
    }

    /// Airfields' leave callback, for the units of `entities` that leave the match, by a death or
    /// with none: a unit of a sortie lets go the runway it holds, as one that dies does, and the
    /// units an airfield holds die as it goes, as they do at its death, so none stays held by an
    /// airfield that is gone (04-capabilities/airfields.md, A jet goes home). An airfield whose
    /// side changes gives its side to the units it holds on the ground, as `Sorties::defect`
    /// says.
    pub(crate) fn leave(world: &mut World, entities: &[Entity], cause: LeaveCause) {
        if let LeaveCause::Owner(to) = cause {
            for &entity in entities {
                Self::defect(world, entity, to);
            }
            return;
        }
        for &entity in entities {
            Self::kill_held_by(world, entity);
            let Ok(unit) = world.get_entity(entity) else {
                continue;
            };
            let (Some(&id), Some(&made), true) = (
                unit.get::<StableId>(),
                unit.get::<MadeAt>(),
                unit.contains::<Sortie>(),
            ) else {
                continue;
            };
            let (producer, place) = (made.producer(), made.place());
            let Some(producer) = world.entity_of(producer) else {
                continue;
            };
            let runway = (world.get::<UnitType>(producer))
                .and_then(|&field| world.resource::<ById<UnitType, AirfieldSpec>>().get(field))
                .map(|airfield| airfield.places[usize::from(place)].runway);
            let Some(runway) = runway else {
                continue;
            };
            let runways = world
                .get_mut::<Runways>(producer)
                .expect("an airfield's runways");
            Self::let_go(runways, runway, id);
        }
    }

    /// Gives the side `to` to each unit the airfield of `field` holds on the ground, or that takes
    /// off or lands; one in the air of another player than `to`'s lets go its place and its
    /// runway, and keeps its side, so it takes another airfield of its team, as Zero Hour's
    /// airfield defects its parked jets and lets its flying ones go
    /// (`ParkingPlaceBehavior::defectAllParkedUnits`; 04-capabilities/airfields.md, A captured
    /// airfield keeps its grounded jets); nothing for a unit that is no airfield.
    fn defect(world: &mut World, field: Entity, to: Allegiance) {
        let places = (world.get::<UnitType>(field))
            .filter(|_| world.get::<Runways>(field).is_some())
            .and_then(|&field| world.resource::<ById<UnitType, AirfieldSpec>>().get(field))
            .map(|airfield| airfield.places.clone());
        let Some(places) = places else {
            return;
        };
        for (place, at) in (0..=u8::MAX).zip(&*places) {
            let holder = (world.get::<HeldPlaces>(field)).and_then(|held| held.holder(place));
            let Some((id, unit)) = holder.and_then(|id| Some((id, world.entity_of(id)?))) else {
                continue;
            };
            let held = world.entity(unit);
            let (Some(&sortie), false) = (held.get::<Sortie>(), held.contains::<Dead>()) else {
                continue;
            };
            let owner = held.get::<Owner>().map(|owner| owner.player_slot());
            if sortie.flies() && owner != to.owner {
                let now = world.resource::<SimTick>().end();
                let mut airfield = world.entity_mut(field);
                let (mut held, mut doors) = airfield
                    .get_components_mut::<(&mut HeldPlaces, Option<&mut Doors>)>()
                    .expect("an airfield's places, and its doors apart from them");
                ProducerPlaces::new(&mut held, doors.as_deref_mut()).release(place, id, now);
                let runways = world
                    .get_mut::<Runways>(field)
                    .expect("an airfield's runways");
                Self::let_go(runways, at.runway, id);
            } else {
                world.change_side(unit, to.owner.map(Owner::new), to.team);
            }
        }
    }

    /// Takes the life of each unit the airfield of `field` holds, of those that hold its places,
    /// as each unit an airfield holds holds one; nothing for a unit that is no airfield.
    fn kill_held_by(world: &mut World, field: Entity) {
        let places = (world.get::<UnitType>(field))
            .filter(|_| world.get::<Runways>(field).is_some())
            .and_then(|&field| world.resource::<ById<UnitType, AirfieldSpec>>().get(field))
            .map_or(0, |airfield| airfield.places.len());
        for place in (0..=u8::MAX).take(places) {
            let holder = (world.get::<HeldPlaces>(field)).and_then(|held| held.holder(place));
            let held = holder.filter(|&holder| {
                let sortie = world
                    .entity_of(holder)
                    .and_then(|unit| world.get::<Sortie>(unit));
                sortie.is_some_and(|sortie| sortie.held())
            });
            if let Some(unit) = held {
                world.drain_life(unit);
            }
        }
    }

    /// Heals each unit that rests at its airfield below its whole life by its airfield's heal, and
    /// so each flier landed on the ground at the airfield it docks at, and deals each stranded
    /// unit its sortie's stranded loss, a tick's share of each, through combat's pass, by the
    /// stable id of the unit each reaches (04-capabilities/airfields.md, A jet goes home;
    /// 04-capabilities/airfields.md, A hurt aircraft lands at its airfield to heal).
    pub(crate) fn upkeep(
        (rate, index): (Res<'_, MatchRate>, Res<'_, EntityIndex>),
        airfields: Res<'_, ById<UnitType, AirfieldSpec>>,
        sorties: Res<'_, ById<UnitType, SortieSpec>>,
        (units, docked): (KeptUnits<'_, '_>, DockedFliers<'_, '_>),
        fields: Query<'_, '_, &UnitType, (With<Runways>, Without<Dead>)>,
        (mut commands, mut kept): (Commands<'_, '_>, Local<'_, Vec<PassEntry>>),
    ) {
        let hz = NonZeroI64::from(rate.hz()).get();
        let tick_of = |per_second: Num| {
            per_second
                .checked_div_int(hz, Rounding::NearestEven)
                .expect("an amount over a rate fits")
        };
        // The heal of the airfield `field` a tick, on `target`, none for an airfield gone or of
        // no heal.
        let heal = |field: StableId, target: StableId| {
            let &field_type = fields.get(index.get(field)?).ok()?;
            let heal = airfields.get(field_type)?.heal?;
            Some(PassEntry::Heal(Heal {
                source: Some(field),
                target,
                amount: tick_of(heal),
                cause: HealCause::Upkeep,
                action: None,
                depth: 0,
            }))
        };
        kept.clear();
        kept.extend(units.iter().filter_map(
            |(&id, &unit_type, &sortie, made, life)| match sortie {
                Sortie::Stranded { .. } => {
                    let loss = sorties.get(unit_type)?.stranded?;
                    Some(PassEntry::Damage(Damage {
                        source: None,
                        target: id,
                        amount: tick_of(loss.share * life.max()),
                        kind: loss.kind,
                        cause: DamageCause::Upkeep,
                        action: None,
                        depth: 0,
                        hit: None,
                    }))
                }
                _ if sortie.rests() && life.current() < life.max() => heal(made.producer(), id),
                _ => None,
            },
        ));
        kept.extend(docked.iter().filter_map(|(&id, dock, at, goal, life)| {
            let field = dock.get()?;
            // On the ground, as its flight places a flier that landed at no height above it.
            let landed = goal.is_landing() && at.get().y <= Num::ZERO;
            (landed && life.current() < life.max())
                .then(|| heal(field, id))
                .flatten()
        }));
        kept.sort_unstable_by_key(|&entry| entry.target());
        for &entry in &*kept {
            commands.queue(move |world: &mut World| DamagePass::queue(world, entry));
        }
    }

    /// The dash of `step` a tick that sends a unit at `from` straight to `to`, which carries it as
    /// a forced move does, its `facing` turned along its way.
    fn dash(facing: &mut Mut<'_, Facing>, from: Vec3, to: Vec3, step: ForcedStep) -> ForcedMove {
        if let Some(way) = Facing::along([to.x - from.x, to.z - from.z]) {
            facing.set_if_neq(way);
        }
        ForcedMove::Dash {
            to: DashTo::Point(to),
            step,
        }
    }
}
