use bevy_ecs::query::Without;
use bevy_ecs::system::{Local, Query, Res, ResMut};
use campfire_actions::{ActionProgress, AttackAim, ProgressIndexes};
use campfire_declarations::ById;
use campfire_math::RngStream;
use campfire_sim::{DueIndex, DueUnit, EntityIndex, Position, SimRng, SimTick, UnitDues};
use campfire_units::{AtWork, Dead, Destination, Life, Tethered, Walk};
use campfire_values::UnitType;

use crate::activity::{Activity, ActivityParts};
use crate::follow_spec::{FollowAt, FollowSpec, FollowStep};
use crate::follower::Follower;
use crate::repairer::{RepairOrder, Repairer};

/// The system of the followers: each one's look at its maker as its period comes
/// (04-capabilities/production.md, A tied unit may follow its maker).
#[derive(Debug)]
pub(crate) struct Followers;

/// The stream of a follower's wander and guard offsets.
const FOLLOW_STREAM: RngStream = RngStream::new("production.follow");

/// The living followers, with their types, places, ties and what their steps change.
type FollowerParts<'w, 's> = Query<
    'w,
    's,
    (
        &'static UnitType,
        &'static Position,
        &'static Tethered,
        &'static mut Follower,
        Option<&'static mut ActionProgress>,
        Option<Walk>,
        Option<&'static mut Repairer>,
        Option<&'static AtWork>,
    ),
    Without<Dead>,
>;

/// The living makers of followers: where each stands, what it attacks, where it walks and its
/// life. A follower follows no follower.
type Makers<'w, 's> = Query<
    'w,
    's,
    (
        &'static Position,
        Option<&'static ActionProgress>,
        Option<&'static Destination>,
        Option<&'static Life>,
    ),
    (Without<Follower>, Without<Dead>),
>;

impl Followers {
    /// Steps each follower whose period came, in stable-id order, as its type's follow says, and
    /// sets its next look a period on; one of a maker dead or gone waits, as its tie ends it. A
    /// step that walks ends the follower's repair order and its attack target, so it fights by its
    /// turret as it goes, as the original's drone moves under `SlavedUpdate` and fires from its
    /// turret; a mend gives it its maker to repair, which repair's own run walks and heals
    /// (04-capabilities/production.md, A tied unit may follow its maker;
    /// 04-capabilities/production.md, A follower mends its maker).
    pub(crate) fn run(
        (tick, rng, units, specs): (
            Res<'_, SimTick>,
            Res<'_, SimRng>,
            Res<'_, EntityIndex>,
            Res<'_, ById<UnitType, FollowSpec>>,
        ),
        (mut followers, makers, places): (
            FollowerParts<'_, '_>,
            Makers<'_, '_>,
            Query<'_, '_, &Position>,
        ),
        (mut index, mut repairs, mut progresses): (
            ResMut<'_, DueIndex<Follower>>,
            ResMut<'_, DueIndex<Repairer>>,
            ProgressIndexes<'_>,
        ),
        mut due: Local<'_, Vec<DueUnit>>,
    ) {
        let now = tick.start();
        due.clear();
        index.take_due(now, &mut due);
        for &DueUnit { id, entity } in &*due {
            let Ok((
                &unit_type,
                at,
                tethered,
                mut follower,
                mut progress,
                mut walk,
                repairer,
                at_work,
            )) = followers.get_mut(entity)
            else {
                continue;
            };
            let spec = specs
                .get(unit_type)
                .expect("a follower's type has its follow");
            follower.wait(now.after(spec.period));
            UnitDues::new(&mut index, id, entity).push(Some(follower.next()));
            let maker = tethered.maker();
            let Some((maker_at, maker_progress, maker_goal, life)) =
                units.get(maker).and_then(|maker| makers.get(maker).ok())
            else {
                continue;
            };
            let place = |unit| Some(places.get(units.get(unit)?).ok()?.get());
            let victim = maker_progress
                .and_then(ActionProgress::attack_target)
                .and_then(AttackAim::unit)
                .and_then(place);
            let parts = ActivityParts {
                progress: progress.as_deref(),
                at_work,
                repairer: repairer.as_deref(),
                ..ActivityParts::default()
            };
            let walks = walk.as_ref().is_some_and(|walk| walk.goal().is_some());
            let follow = FollowAt {
                follower: at.get(),
                idle: !walks && parts.activity() == Activity::Idle,
                maker: maker_at.get(),
                victim,
                goal: maker_goal.and_then(|goal| goal.get()),
                life: life.copied(),
                offset: follower.offset(),
            };
            let mut draws = None;
            let step = spec.step(&follow, || {
                draws
                    .get_or_insert_with(|| rng.open(FOLLOW_STREAM, id))
                    .fraction()
            });
            let to = match step {
                FollowStep::Stay => continue,
                FollowStep::Mend => None,
                FollowStep::Go(to) => Some(to),
                FollowStep::Guard(offset) => {
                    follower.guard(offset);
                    Some(maker_at.get() + offset)
                }
            };
            if let Some(progress) = &mut progress
                && progress.attack_target().is_some()
            {
                progress.set_attack_target(None, &mut progresses.of(id, entity));
            }
            let mut repairs = UnitDues::new(&mut repairs, id, entity);
            match (to, repairer) {
                (None, Some(mut repairer)) => {
                    if repairer.order().is_none_or(|order| order.target != maker) {
                        let order = RepairOrder {
                            target: maker,
                            holds: false,
                        };
                        repairer.set(Some(order), &mut repairs);
                    }
                }
                (None, None) => unreachable!("the book lets only a repairer mend"),
                (Some(to), repairer) => {
                    if let Some(mut repairer) =
                        repairer.filter(|repairer| repairer.order().is_some())
                    {
                        repairer.set(None, &mut repairs);
                    }
                    if let Some(walk) = &mut walk {
                        walk.to(Some(to));
                    }
                }
            }
        }
    }
}
