use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_capabilities::{Directive, Order};
use campfire_harness::MatchUnits;
use campfire_math::{Num, Vec3};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_players::OrderUnits;
use campfire_progression::{PerkBook, ProgressionDirective};
use campfire_projectiles::{Flight, Projectile};
use campfire_sim::StableId;
use campfire_units::{Dead, GroundPoint};

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools, PlayWalk, STEP_LIMIT};
use crate::pins::{ShieldSteps, ShotDown};

/// America's defenders, the Crusader they cover, and the war factory that trains the Paladin by its
/// science; China's Tank Hunter.
const AVENGER: &str = "americatankavenger";
const PALADIN: &str = "americatankpaladin";
const CRUSADER: &str = "americatankcrusader";
const FACTORY: &str = "americawarfactory";
const TRAIN: &str = "train_americatankpaladin";
const SCIENCE: &str = "science_paladintank";
const HUNTER: &str = "chinainfantrytankhunter";

/// The players' slots in the play's match.
const AMERICA: u32 = 0;
const CHINA: u32 = 1;

/// The missiles a defender faces: the Tank Hunter's first launches at the Crusader.
const VOLLEY: usize = 4;

/// The shield play on Tournament Desert (04-capabilities/combat.md, A type may defend with
/// a weapon of its own; 04-capabilities/actions.md, A projectile type may have life):
/// player 1, America, and player 2, China, each from its base start, ordered nothing but the
/// play's orders. America learns the Paladin's science and its war factory trains one; its
/// Crusader stands in the middle of the map with its Avenger beside it, and China's Tank Hunter, staged
/// beyond every weapon's range, walks within its own and fires its missiles at the Crusader, which
/// the Avenger shoots down; then the hunter goes back, the Paladin takes the Avenger's place,
/// which goes, and the hunter comes to fire again.
#[derive(Debug)]
pub(crate) struct ShieldPlay;

impl ShieldPlay {
    /// Plays the shield in a match of `packages` at `rate` ticks a second: how many of the
    /// hunter's missiles each defender shot down, or none, with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<ShieldSteps> {
        let train = match_play::slot(&packages, FACTORY, TRAIN)
            .map_err(|failure| failures.push(failure))
            .ok()?;
        let played =
            BaseStarts::AMERICA_CHINA.play(packages, rate, tools, |play| Self::steps(play, train));
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick, the war factory training the Paladin by
    /// its slot `train`.
    fn steps(play: &mut MatchPlay<'_>, train: u8) -> Result<ShieldSteps, CheckFailure> {
        play.step();
        let first = |play: &MatchPlay<'_>, unit, player_slot| {
            let owned = play.owned(unit, player_slot)?;
            (owned.first().copied()).ok_or(CheckFailure::NoStartUnit { player_slot, unit })
        };
        let avenger = first(play, AVENGER, AMERICA)?;
        let crusader = first(play, CRUSADER, AMERICA)?;
        let factory = first(play, FACTORY, AMERICA)?;
        let hunter = first(play, HUNTER, CHINA)?;
        let paladin = Self::paladin(play, factory, train)?;
        let (one, two) = (play.start(1)?, play.start(2)?);
        let middle = GroundPoint {
            x: (one.x + two.x) / Num::int(2),
            z: (one.z + two.z) / Num::int(2),
        };
        // A share of the way from the middle toward a start, America's or China's.
        let toward = |start: Vec3, share: i64| GroundPoint {
            x: middle.x + (start.x - middle.x) / Num::int(share),
            z: middle.z + (start.z - middle.z) / Num::int(share),
        };
        let beside = toward(one, 50);
        let away = toward(one, 2);
        let staged = toward(two, 2);
        play.walk(&[
            PlayWalk {
                player_slot: AMERICA,
                unit: crusader,
                to: middle,
            },
            PlayWalk {
                player_slot: AMERICA,
                unit: avenger,
                to: beside,
            },
            PlayWalk {
                player_slot: AMERICA,
                unit: paladin,
                to: away,
            },
            PlayWalk {
                player_slot: CHINA,
                unit: hunter,
                to: staged,
            },
        ])?;
        let avenger_shots = Self::volley(play, hunter, crusader)?;
        play.walk(&[
            PlayWalk {
                player_slot: AMERICA,
                unit: avenger,
                to: away,
            },
            PlayWalk {
                player_slot: AMERICA,
                unit: paladin,
                to: beside,
            },
            PlayWalk {
                player_slot: CHINA,
                unit: hunter,
                to: staged,
            },
        ])?;
        let paladin_shots = Self::volley(play, hunter, crusader)?;
        Ok(ShieldSteps {
            avenger: avenger_shots,
            paladin: paladin_shots,
        })
    }

    /// The Paladin the war factory `factory` trains by its slot `train` once America learns its
    /// science.
    fn paladin(
        play: &mut MatchPlay<'_>,
        factory: StableId,
        train: u8,
    ) -> Result<StableId, CheckFailure> {
        let perk = play
            .game()
            .get_resource::<PerkBook>()
            .and_then(|book| book.names().named(SCIENCE))
            .ok_or(CheckFailure::NoPerk(SCIENCE))?;
        let learn = Order {
            units: OrderUnits::NONE,
            directive: Directive::from(ProgressionDirective::LearnPerk { perk }),
        };
        play.order_as(AMERICA, &[learn]);
        play.step();
        let train = OrdersDirective::Slot {
            slot: train,
            target: ActionTarget::None,
        };
        play.until(factory, train, |play| {
            Ok(!play.owned(PALADIN, AMERICA)?.is_empty())
        })?;
        let paladin = play.owned(PALADIN, AMERICA)?;
        paladin
            .first()
            .copied()
            .ok_or(CheckFailure::ProductionStep(train))
    }

    /// Orders `hunter` to attack `crusader`, stops it once it launched `VOLLEY` steered missiles or
    /// the Crusader died, and counts its missiles, and those shot down, until none flies.
    fn volley(
        play: &mut MatchPlay<'_>,
        hunter: StableId,
        crusader: StableId,
    ) -> Result<ShotDown, CheckFailure> {
        play.order_as(
            CHINA,
            &[Order::one(
                hunter,
                OrdersDirective::Attack { target: crusader },
            )],
        );
        let mut launched: Vec<StableId> = Vec::with_capacity(VOLLEY + 2);
        let mut downed: Vec<StableId> = Vec::with_capacity(VOLLEY + 2);
        let mut stopped = false;
        for _ in 0..STEP_LIMIT {
            play.step();
            let mut flying = false;
            for (id, unit) in MatchUnits::of(play.game()).all() {
                let steered = unit.get::<Projectile>().is_some_and(|projectile| {
                    matches!(projectile.flight(), Flight::Steered { .. })
                });
                if !steered {
                    continue;
                }
                if !launched.contains(&id) {
                    launched.push(id);
                }
                if unit.contains::<Dead>() {
                    if !downed.contains(&id) {
                        downed.push(id);
                    }
                } else {
                    flying = true;
                }
            }
            if stopped && !flying {
                return Ok(ShotDown {
                    launched: launched.len(),
                    downed: downed.len(),
                });
            }
            if !stopped && (launched.len() >= VOLLEY || play.dead(crusader)) {
                play.order_as(CHINA, &[Order::one(hunter, OrdersDirective::Stop)]);
                stopped = true;
            }
        }
        Err(CheckFailure::NoStep("the hunter's volley"))
    }
}
