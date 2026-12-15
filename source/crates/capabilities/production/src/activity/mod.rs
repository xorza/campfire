use bevy_ecs::world::EntityRef;
use campfire_actions::{ActionProgress, InProgress};
use campfire_common::NamedEnum;
use campfire_units::{AtWork, Destination};

use crate::builder::Builder;
use crate::docker::Docker;
use crate::gatherer::Gatherer;
use crate::repairer::Repairer;

/// What a unit does, as a match's probe, its console and a bot read it, one classifier for all:
/// it fights while it holds an attack target or attacks, acts while another action is under way,
/// works while its building goes on, walks while it has a destination, works too while a gather,
/// a build, a repair or a dock order waits, as at a blocked site or at a dock, and else stands
/// idle: a walker idle here is one steering takes as an idle friend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, NamedEnum)]
pub enum Activity {
    Idle,
    Walking,
    Working,
    Fighting,
    Acting,
}

/// The parts of a unit its activity reads, each none for a unit that holds none.
#[derive(Debug, Clone, Copy, Default)]
pub struct ActivityParts<'a> {
    pub progress: Option<&'a ActionProgress>,
    pub destination: Option<&'a Destination>,
    pub at_work: Option<&'a AtWork>,
    pub gatherer: Option<&'a Gatherer>,
    pub builder: Option<&'a Builder>,
    pub repairer: Option<&'a Repairer>,
    pub docker: Option<&'a Docker>,
}

/// The query of the parts a unit's activity reads, whose item is its `ActivityParts`.
pub type ActivityQuery = (
    Option<&'static ActionProgress>,
    Option<&'static Destination>,
    Option<&'static AtWork>,
    Option<&'static Gatherer>,
    Option<&'static Builder>,
    Option<&'static Repairer>,
    Option<&'static Docker>,
);

/// The parts an `ActivityQuery` read.
impl<'a>
    From<(
        Option<&'a ActionProgress>,
        Option<&'a Destination>,
        Option<&'a AtWork>,
        Option<&'a Gatherer>,
        Option<&'a Builder>,
        Option<&'a Repairer>,
        Option<&'a Docker>,
    )> for ActivityParts<'a>
{
    fn from(
        (progress, destination, at_work, gatherer, builder, repairer, docker): (
            Option<&'a ActionProgress>,
            Option<&'a Destination>,
            Option<&'a AtWork>,
            Option<&'a Gatherer>,
            Option<&'a Builder>,
            Option<&'a Repairer>,
            Option<&'a Docker>,
        ),
    ) -> Self {
        Self {
            progress,
            destination,
            at_work,
            gatherer,
            builder,
            repairer,
            docker,
        }
    }
}

impl<'a> ActivityParts<'a> {
    /// The parts `unit` holds.
    pub fn of(unit: &EntityRef<'a>) -> Self {
        Self {
            progress: unit.get(),
            destination: unit.get(),
            at_work: unit.get(),
            gatherer: unit.get(),
            builder: unit.get(),
            repairer: unit.get(),
            docker: unit.get(),
        }
    }

    pub fn activity(self) -> Activity {
        let underway = self.progress.and_then(ActionProgress::in_progress);
        let attacks = self
            .progress
            .and_then(ActionProgress::attack_target)
            .is_some()
            || matches!(underway, Some(InProgress::Attack { .. }));
        let walks = (self.destination).is_some_and(|destination| destination.get().is_some());
        let ordered = self
            .gatherer
            .is_some_and(|gatherer| gatherer.order().is_some())
            || self
                .builder
                .is_some_and(|builder| builder.order().is_some())
            || (self.repairer).is_some_and(|repairer| repairer.order().is_some())
            || (self.docker).is_some_and(|docker| docker.order().is_some());
        if attacks {
            Activity::Fighting
        } else if underway.is_some() {
            Activity::Acting
        } else if self.at_work.is_some_and(|at_work| at_work.stationed()) {
            Activity::Working
        } else if walks {
            Activity::Walking
        } else if ordered {
            Activity::Working
        } else {
            Activity::Idle
        }
    }
}

#[cfg(test)]
mod tests;
