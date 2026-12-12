use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_capabilities::{Directive, Order};
use campfire_harness::MatchUnits;
use campfire_math::{Num, Vec3};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_players::OrderUnits;
use campfire_progression::{PerkBook, ProgressionDirective};
use campfire_sim::StableId;
use campfire_stats::{Modifiers, Stats};
use campfire_units::{GroundPoint, Units};
use campfire_values::{ModifierId, PackageIndex, TagSet, UnitTags, UnitType};

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools, PlayWalk, STEP_LIMIT};
use crate::pins::{PoisonStrike, ToxinSteps};

/// America's Rangers, GLA's Toxin Tractor, and its Scud Launcher, the arms dealer that trains it,
/// its train, the science that lets it, its switch to its toxin warhead and the field it leaves.
const RANGER: &str = "americainfantryranger";
const TRACTOR: &str = "glavehicletoxintruck";
const SCUD: &str = "glavehiclescudlauncher";
const DEALER: &str = "glaarmsdealer";
const TRAIN: &str = "train_glavehiclescudlauncher";
const SCIENCE: &str = "science_scudlauncher";
const TO_TOXIN: &str = "switch_secondary_glavehiclescudlauncher";
const FIELD: &str = "poisonfieldmedium";

/// The tag of a unit whose secondary weapon is locked, and the modifiers a toxin's hit and the
/// field's apply.
const LOCKED: &str = "weapon_lock_secondary";
const STREAM_POISON: &str = "poisoned_10";
const FIELD_POISON: &str = "poisoned_2";

/// The players' slots in the play's match.
const AMERICA: u32 = 0;
const GLA: u32 = 1;

/// How far from the second Ranger toward GLA the Scud aims: past the outer ring of its warhead's
/// splash, 60, and within the reach of its field's pulse, 80.
const AIM_APART: i64 = 70;
/// How far from the second Ranger toward GLA the Scud stands before it aims: past its reach of
/// 350, so it fires at nothing before it is ordered, and the Tractor, past its reach of 100.
const SCUD_APART: i64 = 500;
const TRACTOR_APART: i64 = 600;
/// How far from the first Ranger toward GLA the Tractor stands before it is ordered to spray it:
/// past its reach, so its strike starts with the play's watch.
const SPRAY_APART: i64 = 200;

/// The toxin play on Tournament Desert (09-zero-hour.md, A poison is its hit's modifier;
/// 04-capabilities/combat.md, A weapon's end may run a list; 04-capabilities/combat.md, A type
/// may fire at its place): player 1, America, and player 2, GLA, each from its base start, ordered
/// nothing but the play's orders. GLA learns the Scud Launcher's science and its arms dealer trains
/// one, while its Toxin Tractor sprays a Ranger in the middle of the map until it dies; then a
/// second Ranger stands there, and the Scud, switched to its toxin warhead, fires at the ground
/// beside it, out of its splash and within the field the warhead leaves, which kills it.
#[derive(Debug)]
pub(crate) struct ToxinPlay;

/// The slots the play orders: the arms dealer's train and the Scud's switch.
#[derive(Debug, Clone, Copy)]
struct ToxinSlots {
    train: u8,
    to_toxin: u8,
}

/// The play's units at its start: the two Rangers, the Tractor and the arms dealer.
#[derive(Debug, Clone, Copy)]
struct ToxinUnits {
    rangers: [StableId; 2],
    tractor: StableId,
    dealer: StableId,
}

impl ToxinPlay {
    /// Plays the toxin in a match of `packages` at `rate` ticks a second: its steps, or none,
    /// with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<ToxinSteps> {
        let played = ToxinSlots::of(&packages).and_then(|slots| {
            BaseStarts::AMERICA_GLA.play(packages, rate, tools, |play, _| Self::steps(play, slots))
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick, ordering by `slots`.
    fn steps(play: &mut MatchPlay<'_>, slots: ToxinSlots) -> Result<ToxinSteps, CheckFailure> {
        play.step();
        let units = ToxinUnits::of(play)?;
        let modifier = |name| {
            Stats::modifier(play.game(), PackageIndex::MODE, name)
                .ok_or(CheckFailure::NoModifier(name))
        };
        let (stream_poison, field_poison) = (modifier(STREAM_POISON)?, modifier(FIELD_POISON)?);
        let perk = play.game().get_resource::<PerkBook>();
        let perk = perk.and_then(|book| book.names().named(SCIENCE));
        let perk = perk.ok_or(CheckFailure::NoPerk(SCIENCE))?;
        let learn = Order {
            units: OrderUnits::NONE,
            directive: Directive::from(ProgressionDirective::LearnPerk { perk }),
        };
        play.order_as(GLA, &[learn]);
        play.step();
        let train = OrdersDirective::Slot {
            slot: slots.train,
            target: ActionTarget::None,
        };
        play.order_as(GLA, &[Order::one(units.dealer, train)]);

        let (one, two) = (play.start(1)?, play.start(2)?);
        let middle = Vec3::new(
            (one.x + two.x) / Num::int(2),
            Num::ZERO,
            (one.z + two.z) / Num::int(2),
        );
        let toward_gla = |apart| ground(middle.step_toward(two.ground(), Num::int(apart)));
        let [first, second] = units.rangers;
        play.walk(&[
            PlayWalk {
                player_slot: AMERICA,
                unit: first,
                to: ground(middle),
            },
            PlayWalk {
                player_slot: GLA,
                unit: units.tractor,
                to: toward_gla(SPRAY_APART),
            },
        ])?;
        let spray = OrdersDirective::Attack { target: first };
        play.order_as(GLA, &[Order::one(units.tractor, spray)]);
        let stream = Self::strike(play, first, stream_poison);
        play.walk(&[PlayWalk {
            player_slot: GLA,
            unit: units.tractor,
            to: toward_gla(TRACTOR_APART),
        }])?;

        play.step_until("the Scud's train", |play| {
            play.owned(SCUD, GLA).is_ok_and(|owned| !owned.is_empty())
        })?;
        let scud = play.owned(SCUD, GLA)?[0];
        play.walk(&[
            PlayWalk {
                player_slot: AMERICA,
                unit: second,
                to: ground(middle),
            },
            PlayWalk {
                player_slot: GLA,
                unit: scud,
                to: toward_gla(SCUD_APART),
            },
        ])?;
        let to_toxin = OrdersDirective::Slot {
            slot: slots.to_toxin,
            target: ActionTarget::None,
        };
        play.order_as(GLA, &[Order::one(scud, to_toxin)]);
        play.step_until("the switch to the toxin warhead", |play| {
            Self::holds(play, scud, LOCKED)
        })?;
        let aim = OrdersDirective::AttackGround {
            at: toward_gla(AIM_APART),
        };
        play.order_as(GLA, &[Order::one(scud, aim)]);
        play.step_until("the toxin field", |play| Self::fields(play) > 0)?;
        let fields = Self::fields(play);
        let life = play.life(second).and_then(Num::to_int);
        let field = Self::strike(play, second, field_poison);
        Ok(ToxinSteps {
            stream,
            fields,
            life,
            field,
        })
    }

    /// Runs ticks until `ranger` dies, at most `STEP_LIMIT`: whether it held `poison` on the way,
    /// and whether it died.
    fn strike(play: &mut MatchPlay<'_>, ranger: StableId, poison: ModifierId) -> PoisonStrike {
        let held = |play: &MatchPlay<'_>| {
            let units = MatchUnits::of(play.game());
            let modifiers = units.unit(ranger).get::<Modifiers>();
            modifiers.is_some_and(|modifiers| modifiers.stacked().any(|held| held == poison))
        };
        let mut poisoned = held(play);
        for _ in 0..STEP_LIMIT {
            if play.dead(ranger) {
                return PoisonStrike {
                    poisoned,
                    killed: true,
                };
            }
            play.step();
            poisoned |= held(play);
        }
        PoisonStrike {
            poisoned,
            killed: false,
        }
    }

    /// Whether `unit`, which the match holds, holds the tag `name`.
    fn holds(play: &MatchPlay<'_>, unit: StableId, name: &str) -> bool {
        let units = MatchUnits::of(play.game());
        let tags = units.unit(unit).get::<UnitTags>();
        let tags = tags.map_or(TagSet::NONE, |tags| tags.tags);
        units.tag(name).is_some_and(|tag| tags.contains(tag))
    }

    /// The toxin fields the match holds.
    fn fields(play: &MatchPlay<'_>) -> usize {
        let world = play.game();
        let Some(field) = Units::type_named(world, FIELD) else {
            return 0;
        };
        let units = MatchUnits::of(world).all();
        units
            .filter(|(_, unit)| unit.get::<UnitType>() == Some(&field))
            .count()
    }
}

impl ToxinSlots {
    /// The slots of `packages`' arms dealer and Scud; a failure when the mode lacks one.
    fn of(packages: &ModePackages) -> Result<Self, CheckFailure> {
        Ok(Self {
            train: match_play::slot(packages, DEALER, TRAIN)?,
            to_toxin: match_play::slot(packages, SCUD, TO_TOXIN)?,
        })
    }
}

impl ToxinUnits {
    /// The units of `play` at its start; a failure when a base start lacks one.
    fn of(play: &MatchPlay<'_>) -> Result<Self, CheckFailure> {
        let first = |unit, player_slot| {
            let owned = play.owned(unit, player_slot)?;
            let missing = CheckFailure::NoStartUnit { player_slot, unit };
            owned.first().copied().ok_or(missing)
        };
        let rangers = match play.owned(RANGER, AMERICA)?[..] {
            [one, two, ..] => [one, two],
            _ => {
                return Err(CheckFailure::NoStartUnit {
                    player_slot: AMERICA,
                    unit: RANGER,
                });
            }
        };
        Ok(Self {
            rangers,
            tractor: first(TRACTOR, GLA)?,
            dealer: first(DEALER, GLA)?,
        })
    }
}

/// The point of the ground under `at`.
const fn ground(at: Vec3) -> GroundPoint {
    GroundPoint { x: at.x, z: at.z }
}
