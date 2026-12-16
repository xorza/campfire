use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::{Tick, Ticks};
use campfire_math::{Num, Rounding, Vec3};
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentPredicted};
use campfire_units::{Facing, FlightGoal, ForcedStep, UnitEntity};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::sortie_data::SortieSpec;

/// Where a unit an airfield parks stands in its sortie (04-capabilities/airfields.md, A jet takes
/// off and lands on its runway; 04-capabilities/airfields.md, A jet goes home): in the air, idle
/// since a tick; at its place; waiting there for its runway; taxiing to its prep point, then to its
/// runway's start; waiting there until `until`; rolling down its runway and climbing out to its
/// approach, `step` meters a tick; flying home to its runway's approach; circling there for its
/// runway; sinking to its runway's end; rolling to its start; taxiing to its prep point, then to
/// its place; reloading there from `from` until `until`; or circling `at`, where its airfield
/// stood as it went home to none.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sortie {
    Flying { idle_since: Option<Tick> },
    Parked,
    Waiting,
    ToPrep,
    ToStart,
    Pause { until: Tick },
    Roll { step: ForcedStep },
    Home,
    Approach,
    Descent,
    Landing,
    BackToPrep,
    BackToPlace,
    Reload { from: Tick, until: Tick },
    Stranded { at: Vec3 },
}

/// What a sortie's step reads of its unit and its home, as plain values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SortieInputs {
    pub now: Tick,
    pub at: Vec3,
    /// Whether a forced move carries it.
    pub moving: bool,
    /// Whether it holds an attack's target.
    pub aims: bool,
    /// Where it is ordered to walk.
    pub going: Option<Vec3>,
    /// Whether it is ordered to dock at its airfield to heal.
    pub docks: bool,
    /// Whether it has clips that refill at home, all of them empty.
    pub empty: bool,
    /// Its own step a tick; none for a unit slowed to no step.
    pub move_step: Option<ForcedStep>,
    /// The longest time a clip of its that refills at home takes for the share it lacks.
    pub reload: Ticks,
    pub home: Home,
}

/// The airfield a unit of a sortie goes home to, with what its sortie reads of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Home {
    /// Its airfield stands: its prep point and its place with the facing it parks at, its
    /// runway's start and end, the runway's approach on the ground and the height it flies at
    /// there, its climb a tick, the step it lands at, none for a unit slowed to no step, and
    /// whether no other unit holds its runway.
    Field {
        prep: Vec3,
        parked: Vec3,
        parked_facing: Facing,
        start: Vec3,
        end: Vec3,
        approach: Vec3,
        approach_height: Num,
        climb: Num,
        landing: Option<ForcedStep>,
        runway_free: bool,
    },
    /// No airfield lives for it, its last one stood at `stood` on the ground, or it stands over
    /// `stood` for one it never had.
    Gone { stood: Vec3 },
    /// Its producer lives and has no runways.
    NoRunways,
}

/// A straight move a sortie's step starts: to `to`, `step` a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Taxi {
    pub to: Vec3,
    pub step: ForcedStep,
}

/// What a sortie's step asks of its runway.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunwayAsk {
    Take,
    Release,
}

/// What a tick makes of a sortie: its next state, and what its unit and its airfield take with
/// it, each none where the step leaves it as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SortieStep {
    pub next: Sortie,
    pub runway: Option<RunwayAsk>,
    pub dash: Option<Taxi>,
    pub facing: Option<Facing>,
    pub goal: Option<FlightGoal>,
    pub route_to: Option<Vec3>,
    /// Whether it drops the target of its attack.
    pub drop_target: bool,
}

impl SortieStep {
    /// The step to `next` that changes nothing else.
    pub(crate) const fn to(next: Sortie) -> Self {
        Self {
            next,
            runway: None,
            dash: None,
            facing: None,
            goal: None,
            route_to: None,
            drop_target: false,
        }
    }
}

impl Sortie {
    /// In the air, idle since no tick.
    pub const FLYING: Self = Self::Flying { idle_since: None };

    /// Whether its airfield holds it, from its runway's approach as it lands to its runway's end
    /// as it takes off: its walk and its attacks blocked, so an order waits for the air, as Zero
    /// Hour holds a command while a jet lands or takes off (`JetAIUpdate::aiDoCommand`).
    pub const fn held(self) -> bool {
        !self.flies()
    }

    /// Whether its afterburners burn, from its pause at its runway's start through its roll and its
    /// climb out, as `JetPauseBeforeTakeoffState` lights them and the takeoff's state puts them out
    /// as it ends (04-capabilities/airfields.md, A jet's exhaust and afterburners are tags).
    pub const fn burns(self) -> bool {
        matches!(self, Self::Pause { .. } | Self::Roll { .. })
    }

    /// Whether it flies home: on its way to its approach, circling there, or stranded, as Zero
    /// Hour's jet flies `RETURNING_FOR_LANDING` and its states for a dead airfield.
    pub const fn goes_home(self) -> bool {
        matches!(self, Self::Home | Self::Approach | Self::Stranded { .. })
    }

    /// Whether it flies by its own wings: in the air, on its way home, or stranded.
    pub const fn flies(self) -> bool {
        matches!(
            self,
            Self::Flying { .. } | Self::Home | Self::Stranded { .. }
        )
    }

    /// Whether it rests at its airfield off its runway, from its taxi off the runway as it lands
    /// to its roll as it takes off, where its airfield heals it, as Zero Hour heals a jet that
    /// may not fly (`JetAIUpdate::update`, `ParkingPlaceBehavior::setHealee`).
    pub const fn rests(self) -> bool {
        matches!(
            self,
            Self::BackToPrep
                | Self::BackToPlace
                | Self::Reload { .. }
                | Self::Parked
                | Self::Waiting
                | Self::ToPrep
                | Self::ToStart
                | Self::Pause { .. }
        )
    }

    /// What a tick makes of it, for a unit of `spec` that stands as `inputs` say: the sortie's
    /// whole rule, over plain values (04-capabilities/airfields.md, A jet takes off and lands on
    /// its runway; 04-capabilities/airfields.md, A jet goes home; 04-capabilities/airfields.md,
    /// An order waits for the air; 04-capabilities/airfields.md, A jet takes off as a jet). A
    /// step that needs what it does not have, as its runway or a step a tick, keeps its state.
    pub(crate) fn next(self, spec: &SortieSpec, inputs: &SortieInputs) -> SortieStep {
        let &SortieInputs {
            now,
            at,
            moving,
            aims,
            going,
            docks,
            empty,
            move_step,
            reload,
            home,
        } = inputs;
        let ordered = going.is_some() || aims;
        let idle_since = match self {
            Self::Flying { .. } if ordered => None,
            Self::Flying { idle_since } => idle_since.or(Some(now)),
            _ => None,
        };
        let idled = spec
            .idle
            .zip(idle_since)
            .is_some_and(|(idle, since)| now >= since.after(idle));
        let to = SortieStep::to;
        let Home::Field {
            prep,
            parked,
            parked_facing,
            start,
            end,
            approach,
            approach_height,
            climb,
            landing,
            runway_free,
        } = home
        else {
            // With no airfield to go to, one that goes home flies to where its airfield stood and
            // circles there, losing life, as Zero Hour's jet flies to its dead airfield and circles
            // it (`JetOrHeliReturningToDeadAirfieldState`, `JetOrHeliCirclingDeadAirfieldState`;
            // 04-capabilities/airfields.md, A stranded jet circles where its airfield stood); one
            // of a living producer of no runways flies on, or circles where it stands on its way
            // home.
            let (circled, gone) = match home {
                Home::Gone { stood } => (stood, true),
                _ => (at.ground(), false),
            };
            let strand = SortieStep {
                drop_target: true,
                route_to: Some(circled),
                ..to(Self::Stranded { at: circled })
            };
            return match self {
                Self::Flying { .. } if gone && (empty || idled) => strand,
                Self::Home => strand,
                // An order takes one that still holds a shot back to the air; one whose clips
                // are empty circles on where it stands.
                Self::Stranded { at: circled } => {
                    let away = aims || going.is_some_and(|to| to != circled);
                    match (away, empty) {
                        (false, _) => to(self),
                        (true, false) => to(Self::FLYING),
                        (true, true) => strand,
                    }
                }
                Self::Flying { .. } => to(Self::Flying { idle_since }),
                held => to(held),
            };
        };
        let climbing = |lift: Num| FlightGoal::Toward {
            height: approach_height,
            climb: climb * lift,
        };
        let taxi = |to: Vec3| {
            Some(Taxi {
                to,
                step: spec.taxi_step,
            })
        };
        let go_home = SortieStep {
            drop_target: true,
            route_to: Some(approach),
            ..to(Self::Home)
        };
        match self {
            Self::Flying { .. } if !empty && !idled && !docks => to(Self::Flying { idle_since }),
            // One empty, idle or ordered to dock goes home, as Zero Hour's jet ordered to its
            // airfield to heal lands there (04-capabilities/airfields.md, A hurt aircraft lands at
            // its airfield to heal), and so does one stranded that has a home again.
            Self::Flying { .. } | Self::Stranded { .. } => go_home,
            // On its way home, an order takes one that still holds a shot back to the air, as
            // Zero Hour's jet takes a command on its return (`JetAIUpdate::aiDoCommand`); one
            // whose clips are empty heeds none and flies on to its approach, where it arrives
            // as its walk there ends; one ordered to dock flies to the approach of the airfield
            // it docks at.
            Self::Home => {
                let away = aims || going.is_some_and(|to| to != approach);
                match going {
                    _ if docks => go_home,
                    _ if away && !empty => to(Self::FLYING),
                    None => SortieStep {
                        goal: Some(climbing(Num::ONE)),
                        ..to(Self::Approach)
                    },
                    Some(to) if to == approach => SortieStep::to(self),
                    Some(_) => go_home,
                }
            }
            // From the approach, once it holds its runway and has sunk to the approach's height, it
            // glides to the runway's end at its least speed, sinking to reach the ground there,
            // then rolls to the runway's start, as Zero Hour's landing path runs from the
            // approach's height (04-capabilities/airfields.md, A jet glides in from its approach's
            // height).
            Self::Approach
                if let Some(landing) = landing
                    && runway_free
                    && at.y <= approach_height =>
            {
                // A height over a way of a bit passes a number: it sinks at the most a climb
                // may be.
                let along = at.ground_offset(end).length();
                let sink = if along > Num::ZERO {
                    at.y.checked_mul_div(landing.get(), along, Rounding::Ceiling)
                        .unwrap_or(Vec3::BOUND)
                } else {
                    at.y
                };
                let goal = FlightGoal::Toward {
                    height: Num::ZERO,
                    climb: sink.min(Vec3::BOUND),
                };
                SortieStep {
                    runway: Some(RunwayAsk::Take),
                    goal: Some(goal),
                    dash: Some(Taxi {
                        to: end,
                        step: landing,
                    }),
                    ..to(Self::Descent)
                }
            }
            Self::Descent if !moving && let Some(landing) = landing => SortieStep {
                goal: Some(FlightGoal::Ground),
                dash: Some(Taxi {
                    to: start,
                    step: landing,
                }),
                ..to(Self::Landing)
            },
            Self::Landing if !moving => SortieStep {
                runway: Some(RunwayAsk::Release),
                dash: taxi(prep),
                ..to(Self::BackToPrep)
            },
            Self::BackToPrep if !moving => SortieStep {
                dash: taxi(parked),
                ..to(Self::BackToPlace)
            },
            Self::BackToPlace if !moving => {
                let next = if reload == Ticks::ZERO {
                    Self::Parked
                } else {
                    Self::Reload {
                        from: now,
                        until: now.after(reload),
                    }
                };
                SortieStep {
                    facing: Some(parked_facing),
                    ..to(next)
                }
            }
            Self::Reload { until, .. } if now >= until => to(Self::Parked),
            Self::Parked if ordered => to(Self::Waiting),
            Self::Waiting if runway_free => SortieStep {
                runway: Some(RunwayAsk::Take),
                dash: taxi(prep),
                ..to(Self::ToPrep)
            },
            Self::ToPrep if !moving => SortieStep {
                dash: taxi(start),
                ..to(Self::ToStart)
            },
            Self::ToStart if !moving => SortieStep {
                facing: Facing::along([end.x - start.x, end.z - start.z]),
                ..to(Self::Pause {
                    until: now.after(spec.pause),
                })
            },
            // It rolls from a stop, gaining its acceleration a tick to its speed, toward the
            // approach past the runway's end, lifting more as it nears the end, and lets the
            // runway go once past it, as Zero Hour's takeoff path runs.
            Self::Pause { until }
                if now >= until
                    && let Some(own_step) = move_step =>
            {
                let rolled = spec.acceleration.min(own_step);
                SortieStep {
                    goal: Some(climbing(Self::lift(at, start, end))),
                    dash: Some(Taxi {
                        to: approach,
                        step: rolled,
                    }),
                    ..to(Self::Roll { step: rolled })
                }
            }
            Self::Roll { step: rolled } => {
                let past = start.ground_offset(end).dot(end.ground_offset(at)) >= Num::ZERO;
                let runway = (past || !moving).then_some(RunwayAsk::Release);
                if moving {
                    let rolled = move_step.map_or(rolled, |own_step| {
                        rolled.sped_up(spec.acceleration, own_step)
                    });
                    SortieStep {
                        runway,
                        goal: Some(climbing(Self::lift(at, start, end))),
                        dash: Some(Taxi {
                            to: approach,
                            step: rolled,
                        }),
                        ..to(Self::Roll { step: rolled })
                    }
                } else {
                    SortieStep {
                        runway,
                        goal: Some(FlightGoal::Height),
                        ..to(Self::FLYING)
                    }
                }
            }
            held => to(held),
        }
    }

    /// The share of its climb a jet at `at` lifts by as it rolls down the runway from `start` to
    /// `end`: `(1 − d / L)²`, `d` its distance to the end and `L` the runway's length, from none at
    /// the start to all at the end, as `JetTakeoffOrLandingState::update` sets its lift.
    fn lift(at: Vec3, start: Vec3, end: Vec3) -> Num {
        let length = start.ground_offset(end).length();
        if length == Num::ZERO {
            return Num::ONE;
        }
        let left = at
            .ground_offset(end)
            .length()
            .checked_div(length, Rounding::NearestEven)
            .expect("a distance over a runway's length fits");
        let share = (Num::ONE - left).clamp(Num::ZERO, Num::ONE);
        share * share
    }
}

impl SimComponent for Sortie {
    const NAME: &'static str = "airfields.sortie";
    type Host = UnitEntity;

    // A roll's step is checked as it decodes.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for Sortie {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}

#[cfg(test)]
mod tests;
