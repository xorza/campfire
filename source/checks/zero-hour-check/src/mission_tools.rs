use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_capabilities::Order;
use campfire_common::PlayerSlot;
use campfire_harness::{FixedSession, MatchUnits};
use campfire_mode::{
    MapPlays, MatchEnd, MatchResult, MatchStage, ModeParam, ModeWorld, OptionPicks, OptionValue,
};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_production::TrainQueue;
use campfire_sim::StableId;
use campfire_units::{MapRegion, RegionBook, UnitsWorld};
use campfire_values::{NameId, RegionId};

use crate::failure::CheckFailure;
use crate::match_play::{self, MatchPlay, PlayTools, STEP_LIMIT};
use crate::pins::{HZ, MissionSteps};

/// What a play of a mission does as its person would, shared by the plays of each mission: it
/// waits out the scripts' scenes, trains an army and clears ground of foes
/// (campaign.md, A mission ends by its scripts).
#[derive(Debug, Clone, Copy)]
pub(crate) struct MissionTools {
    /// The person's side.
    pub(crate) person: u32,
}

/// Units the person trains at the first of its buildings of a type until it holds `count` of
/// theirs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Training {
    pub(crate) building: &'static str,
    pub(crate) action: &'static str,
    pub(crate) unit: &'static str,
    pub(crate) count: usize,
}

impl MissionTools {
    /// The option of the easy level, which each mission plays at.
    const EASY: &str = "difficulty=0";

    /// Plays the mission of `packages` at its easy level at `rate` ticks a second by `steps`:
    /// what they measured, or none, with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
        steps: impl FnOnce(&mut MatchPlay<'_>, &ModePackages) -> Result<MissionSteps, CheckFailure>,
    ) -> Option<MissionSteps> {
        let picked: OptionValue = Self::EASY.parse().expect("a play's option");
        let picks = OptionPicks::named(&packages.data().options, &[picked])
            .map_err(|error| failures.push(CheckFailure::Options(error)))
            .ok()?;
        let session = FixedSession::of_map(packages)
            .rate(rate)
            .picked(picks.places());
        let played = MatchPlay::play(&session, tools, steps);
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The tools of the person of the map of `packages`; a failure for a map of none.
    pub(crate) fn of(packages: &ModePackages) -> Result<Self, CheckFailure> {
        let players = &packages.map().players;
        let person = players
            .iter()
            .position(|player| player.plays == MapPlays::Person);
        let person = person.ok_or(CheckFailure::NoStep("the person's side"))?;
        Ok(Self {
            person: u32::try_from(person).expect("a slot fits u32"),
        })
    }

    /// The side `name` among the players of the map of `packages`; a failure for a side the map
    /// lacks.
    pub(crate) fn side(packages: &ModePackages, name: &'static str) -> Result<u32, CheckFailure> {
        let players = &packages.map().players;
        let side = players.iter().position(|player| player.name == name);
        let side = side.ok_or(CheckFailure::NoStep(name))?;
        Ok(u32::try_from(side).expect("a slot fits u32"))
    }

    /// Marks `step` in `steps` as reached at `play`'s tick.
    pub(crate) fn mark(play: &MatchPlay<'_>, steps: &mut MissionSteps, step: &str) {
        steps.push(step, play.tick().get() * 1000 / HZ);
    }

    /// Whether a scene of the scripts holds the person's input.
    pub(crate) fn input_held(play: &MatchPlay<'_>) -> bool {
        let world = play.game();
        let stage = (world.match_entity()).and_then(|entity| world.get::<MatchStage>(entity));
        stage.expect("a match has its stage").input_held
    }

    /// Steps until the scripts end the mission, marked `won` in `steps`; a failure for an end
    /// other than the person's victory.
    pub(crate) fn win(
        self,
        play: &mut MatchPlay<'_>,
        mut steps: MissionSteps,
    ) -> Result<MissionSteps, CheckFailure> {
        let team = play.game().team_of(PlayerSlot::new(self.person));
        let won = team.map(MatchResult::Won);
        play.step_until("the mission's end", |play| {
            play.game().match_end().is_some()
        })?;
        if play.game().match_end().map(MatchEnd::result) != won {
            return Err(CheckFailure::NoStep("the player's victory"));
        }
        Self::mark(play, &mut steps, "won");
        Ok(steps)
    }

    /// Trains each of `trainings`, one unit in each building at a time.
    pub(crate) fn train(
        self,
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
        trainings: &[Training],
    ) -> Result<(), CheckFailure> {
        for _ in 0..STEP_LIMIT {
            if self.train_step(play, packages, trainings)? {
                return Ok(());
            }
            play.step();
        }
        Err(CheckFailure::NoStep("the army's training"))
    }

    /// Orders the next unit of each of `trainings` short of its count at its idle building:
    /// whether each holds its count.
    pub(crate) fn train_step(
        self,
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
        trainings: &[Training],
    ) -> Result<bool, CheckFailure> {
        let mut whole = true;
        let mut asked: Vec<StableId> = Vec::new();
        for training in trainings {
            if play.owned(training.unit, self.person)?.len() >= training.count {
                continue;
            }
            whole = false;
            let Some(&building) = play.owned(training.building, self.person)?.first() else {
                continue;
            };
            let units = MatchUnits::of(play.game());
            let queue = units.unit(building).get::<TrainQueue>();
            let idle = queue.is_none_or(|queue| queue.entries().is_empty());
            if idle && !asked.contains(&building) {
                asked.push(building);
                let train = OrdersDirective::Slot {
                    slot: match_play::slot(packages, training.building, training.action)?,
                    target: ActionTarget::None,
                };
                play.order_as(self.person, &[Order::one(building, train)]);
            }
        }
        Ok(whole)
    }

    /// Orders each of `units` on its own, as a group spread over the map would keep its offsets
    /// at its goal, so many orders to an input as one input holds.
    pub(crate) fn order(
        self,
        play: &mut MatchPlay<'_>,
        units: &[StableId],
        directive: OrdersDirective,
    ) {
        const ORDERS_PER_INPUT: usize = 16;
        for part in units.chunks(ORDERS_PER_INPUT) {
            let orders: Vec<Order> = (part.iter())
                .map(|&unit| Order::one(unit, directive))
                .collect();
            play.order_as(self.person, &orders);
        }
    }

    /// The person's living units of `types` that ride nothing.
    pub(crate) fn army(
        self,
        play: &MatchPlay<'_>,
        types: &[&'static str],
    ) -> Result<Vec<StableId>, CheckFailure> {
        let mut army = Vec::new();
        for name in types {
            army.extend(play.owned(name, self.person)?);
        }
        army.retain(|&unit| !play.riding(unit));
        Ok(army)
    }

    /// The region of the map's area `area`, the first its scripts name so; a failure for an area
    /// the map lacks.
    pub(crate) fn region(
        play: &MatchPlay<'_>,
        packages: &ModePackages,
        area: &'static str,
    ) -> Result<MapRegion, CheckFailure> {
        let mut regions = (packages.map().markers.iter()).filter(|marker| marker.region.is_some());
        let at = regions.position(|marker| {
            let name = (marker.params.iter()).find(|(param, _)| param.as_str() == "name");
            matches!(name, Some((_, ModeParam::Text(name))) if name == area)
        });
        let region = at.map(RegionId::at);
        let region = region.and_then(|id| play.game().resource::<RegionBook>().get(id));
        region.cloned().ok_or(CheckFailure::NoStep(area))
    }
}
