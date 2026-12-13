use std::num::NonZeroU32;

use campfire_capabilities::Order;
use campfire_harness::MatchUnits;
use campfire_math::{Num, Vec3};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::StableId;

use crate::failure::CheckFailure;
use crate::match_play::{BaseStarts, BuildingDozer, MatchPlay, PlannedBuilding, PlayTools};
use crate::pins::TunnelSteps;

/// GLA's worker, which builds the tunnels and rides through them.
const WORKER: &str = "glainfantryworker";

/// GLA's player slot in the play's match.
const GLA: u32 = 0;

/// The tunnel play on Tournament Desert (04-capabilities/interaction.md, A container may share its
/// riders with its player's others; 04-capabilities/interaction.md, A rider leaves by its
/// container's exit path): player 1, GLA, and player 2, America, each from its standard start, ordered nothing but
/// the play's orders. GLA's worker builds a barracks and two tunnel networks by its start, walks into the first
/// and leaves by the second.
#[derive(Debug)]
pub(crate) struct TunnelPlay;

impl TunnelPlay {
    /// GLA's barracks, which a tunnel needs, and its two tunnels, by player 1's start, where the
    /// steal play's power plant and supply center and the defense play's Stinger site stand.
    const BARRACKS: PlannedBuilding = PlannedBuilding {
        unit: "glabarracks",
        action: "build_glabarracks",
        at: [855, -584, -45],
    };
    const TUNNELS: [PlannedBuilding; 2] = [
        PlannedBuilding {
            unit: "glatunnelnetwork",
            action: "build_glatunnelnetwork",
            at: [855, -724, -45],
        },
        PlannedBuilding {
            unit: "glatunnelnetwork",
            action: "build_glatunnelnetwork",
            at: [1005, -800, -45],
        },
    ];

    /// Plays the tunnels in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<TunnelSteps> {
        let played = BaseStarts::STANDARD_GLA_AMERICA.play(packages, rate, tools, Self::steps);
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play` of `packages`, from its start's tick.
    fn steps(
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
    ) -> Result<TunnelSteps, CheckFailure> {
        play.step();
        let worker = play.first_owned(WORKER, GLA)?;
        let builder = BuildingDozer {
            unit: WORKER,
            id: worker,
        };
        let [first, second] = Self::TUNNELS;
        play.build(packages, builder, Self::BARRACKS)?;
        play.build_of(packages, builder, first, 1)?;
        play.build_of(packages, builder, second, 2)?;
        let tunnels = play.owned(first.unit, GLA)?;
        let at = |play: &MatchPlay<'_>, unit| MatchUnits::of(play.game()).position(unit);
        // Each tunnel is the one nearest where its plan put it.
        let [entry, exit] = [first, second].map(|planned| {
            let [x, z, _] = planned.at.map(Num::int);
            let point = Vec3::new(x, Num::ZERO, z);
            let from = |&tunnel: &StableId| (at(play, tunnel) - point).ground().length();
            tunnels.iter().copied().min_by_key(from)
        });
        let (Some(entry), Some(exit)) = (entry, exit) else {
            return Err(CheckFailure::NoStep(
                "the two tunnels where they were planned",
            ));
        };
        if entry == exit {
            return Err(CheckFailure::NoStep(
                "the two tunnels where they were planned",
            ));
        }
        play.order_as(
            GLA,
            &[Order::one(worker, OrdersDirective::Enter { target: entry })],
        );
        play.step_until("the worker's entry", |play| play.riding(worker))?;
        let leave = OrdersDirective::Exit { rider: worker };
        play.order_as(GLA, &[Order::one(exit, leave)]);
        play.step_until("the worker's exit", |play| {
            !play.riding(worker) && play.destination(worker).is_none()
        })?;
        let stands = at(play, worker);
        let from = |tunnel| (at(play, tunnel) - stands).ground().length();
        Ok(TunnelSteps {
            out_by_second: from(exit) < from(entry),
        })
    }
}
