use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_capabilities::Order;
use campfire_common::Tick;
use campfire_harness::MatchUnits;
use campfire_math::{Num, Vec3};
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_sim::StableId;
use campfire_units::GroundPoint;
use campfire_values::{TagSet, UnitTags};

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools, PlayWalk};
use crate::pins::{RangerWeapon, SetsSteps};

/// America's units and research the play orders, and China's.
const RANGER: &str = "americainfantryranger";
const BARRACKS: &str = "americabarracks";
const CRAWLER: &str = "chinavehicletroopcrawler";
const FLASH_BANG: &str = "research_upgrade_americarangerflashbanggrenade";
const TO_FLASH_BANG: &str = "switch_secondary_americainfantryranger";
const TO_RIFLE: &str = "switch_primary_americainfantryranger";
const RIFLE_WEAPON: &str = "weapon_rangeradvancedcombatrifle_if_nls_nlt_clear";
const FLASH_BANG_WEAPON: &str = "weapon_rangerflashbanggrenadeweapon_if_u_ls_clear";

/// The tags the play reads: the flash bang's upgrade's and its switch's lock.
const UPGRADED: &str = "weapon_upgrade";
const LOCKED: &str = "weapon_lock_secondary";

/// The players' slots in the play's match.
const AMERICA: u32 = 0;
const CHINA: u32 = 1;

/// How far from a unit the play fires at the ground: within a Red Guard's and a Ranger's reach,
/// and past the flash bang's least.
const AIM: i64 = 50;

/// The sets play on Tournament Desert (09-zero-hour.md, A horde is auras; 09-zero-hour.md, A lock
/// is a tag of a slot; 09-zero-hour.md, A switch is an action; 09-zero-hour.md, A button needs its
/// upgrade by a tag): player 1, America, and player 2, China, each from its base start, ordered
/// nothing but the play's orders. A Ranger is ordered to switch to its flash bang before its
/// upgrade, which it refuses, as its barracks researches the upgrade; China's first Troop Crawler
/// lets its 8 Red Guards out, which walk together, a horde, one of whom fires at the ground, and
/// another, walked to the middle of the map alone, fires too. Once the upgrade holds, the Ranger fires at the ground, then
/// switches to its flash bang and fires, then back to its rifle and fires.
#[derive(Debug)]
pub(crate) struct SetsPlay;

/// The slots the play orders, of the mode's types: the flash bang's research, the Ranger's
/// switches, and its weapons, by which it tells the one that fired.
#[derive(Debug, Clone, Copy)]
struct SetsSlots {
    research: u8,
    to_flash_bang: u8,
    to_rifle: u8,
    rifle: u8,
    flash_bang: u8,
}

/// The units the play orders, of their players' base starts.
#[derive(Debug, Clone, Copy)]
struct SetsUnits {
    ranger: StableId,
    barracks: StableId,
    crawler: StableId,
}

impl SetsPlay {
    /// Plays the horde and the switches in a match of `packages` at `rate` ticks a second: its
    /// steps, or none, with each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<SetsSteps> {
        let played = SetsSlots::of(&packages).and_then(|slots| {
            BaseStarts::AMERICA_CHINA
                .play(packages, rate, tools, |play, _| Self::steps(play, slots))
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick, of the slots `slots`.
    fn steps(play: &mut MatchPlay<'_>, slots: SetsSlots) -> Result<SetsSteps, CheckFailure> {
        play.step();
        let units = SetsUnits::of(play)?;
        let slot = |slot| OrdersDirective::Slot {
            slot,
            target: ActionTarget::None,
        };
        play.order_as(
            AMERICA,
            &[
                Order::one(units.ranger, slot(slots.to_flash_bang)),
                Order::one(units.barracks, slot(slots.research)),
            ],
        );

        let guards = play.riders(units.crawler);
        let [horde, .., lone] = guards[..] else {
            return Err(CheckFailure::NoStep("a crawler of two Red Guards or more"));
        };
        let evacuate = OrdersDirective::Evacuate;
        play.order_as(CHINA, &[Order::one(units.crawler, evacuate)]);
        play.step_until("the Red Guards' evacuation", |play| {
            guards
                .iter()
                .all(|&guard| !play.riding(guard) && play.destination(guard).is_none())
        })?;
        // The crawler's exits spread its riders round it, so the play walks them together to the
        // first's place for their horde (04-capabilities/interaction.md, A rider leaves by its
        // container's exit path).
        let at = MatchUnits::of(play.game()).position(horde);
        let together = GroundPoint { x: at.x, z: at.z };
        let gather: Vec<PlayWalk> = (guards.iter())
            .map(|&unit| PlayWalk {
                player_slot: CHINA,
                unit,
                to: together,
            })
            .collect();
        play.walk(&gather)?;
        let horde_period = Self::period(play, CHINA, horde)?;
        let (one, two) = (play.start(1)?, play.start(2)?);
        let middle = GroundPoint {
            x: (one.x + two.x) / Num::int(2),
            z: (one.z + two.z) / Num::int(2),
        };
        play.walk(&[PlayWalk {
            player_slot: CHINA,
            unit: lone,
            to: middle,
        }])?;
        let lone_period = Self::period(play, CHINA, lone)?;

        let holds = |play: &MatchPlay<'_>, name| {
            let units_of = MatchUnits::of(play.game());
            let tags = units_of.unit(units.ranger).get::<UnitTags>();
            let tags = tags.map_or(TagSet::NONE, |tags| tags.tags);
            units_of.tag(name).is_some_and(|tag| tags.contains(tag))
        };
        play.step_until("the flash bang's research", |play| holds(play, UPGRADED))?;
        let early = holds(play, LOCKED);
        let rifle = Self::fired(play, units.ranger, slots)?;
        play.order_as(
            AMERICA,
            &[Order::one(units.ranger, slot(slots.to_flash_bang))],
        );
        play.step_until("the switch to the flash bang", |play| holds(play, LOCKED))?;
        let flash_bang = Self::fired(play, units.ranger, slots)?;
        play.order_as(AMERICA, &[Order::one(units.ranger, slot(slots.to_rifle))]);
        play.step_until("the switch to the rifle", |play| !holds(play, LOCKED))?;
        let back = Self::fired(play, units.ranger, slots)?;
        Ok(SetsSteps {
            periods: [horde_period, lone_period],
            early,
            fired: [rifle, flash_bang, back],
        })
    }

    /// The ticks between two shots of `unit`, of `player_slot`, ordered to fire at the ground
    /// beside it, which it then stops.
    fn period(
        play: &mut MatchPlay<'_>,
        player_slot: u32,
        unit: StableId,
    ) -> Result<u64, CheckFailure> {
        let at = Self::aim(play, unit);
        play.order_as(player_slot, &[Order::one(unit, at)]);
        let mut shots = [0; 2];
        for shot in &mut shots {
            let before = Self::ready(play, unit);
            play.step_until("a shot at the ground", |play| {
                Self::ready(play, unit) != before
            })?;
            *shot = play.tick().get();
        }
        play.order_as(player_slot, &[Order::one(unit, OrdersDirective::Stop)]);
        Ok(shots[1] - shots[0])
    }

    /// The weapon of player 1's Ranger `ranger`, of `slots`, that fires first at the ground beside
    /// it once ordered, which it then stops; none for a slot of neither weapon.
    fn fired(
        play: &mut MatchPlay<'_>,
        ranger: StableId,
        slots: SetsSlots,
    ) -> Result<Option<RangerWeapon>, CheckFailure> {
        let before = Self::ready(play, ranger);
        let at = Self::aim(play, ranger);
        play.order_as(AMERICA, &[Order::one(ranger, at)]);
        play.step_until("the Ranger's shot", |play| {
            Self::ready(play, ranger) != before
        })?;
        let after = Self::ready(play, ranger);
        let slot = after.iter().zip(&before).position(|(now, was)| now != was);
        play.order_as(AMERICA, &[Order::one(ranger, OrdersDirective::Stop)]);
        Ok(slot.and_then(|slot| {
            let slot = u8::try_from(slot).expect("a unit's slots fit a u8");
            [
                (slots.rifle, RangerWeapon::Rifle),
                (slots.flash_bang, RangerWeapon::FlashBang),
            ]
            .into_iter()
            .find_map(|(held, weapon)| (held == slot).then_some(weapon))
        }))
    }

    /// The order to fire at the ground `AIM` from `unit` along x.
    fn aim(play: &MatchPlay<'_>, unit: StableId) -> OrdersDirective {
        let at: Vec3 = MatchUnits::of(play.game()).position(unit);
        OrdersDirective::AttackGround {
            at: GroundPoint {
                x: at.x + Num::int(AIM),
                z: at.z,
            },
        }
    }

    /// The ticks each slot of `unit` is ready again at.
    fn ready(play: &MatchPlay<'_>, unit: StableId) -> Vec<Tick> {
        play.times(unit).iter().map(|time| time.ready_at).collect()
    }
}

impl SetsSlots {
    /// The play's slots in `packages`; a failure when the mode lacks one.
    fn of(packages: &ModePackages) -> Result<Self, CheckFailure> {
        Ok(Self {
            research: match_play::slot(packages, BARRACKS, FLASH_BANG)?,
            to_flash_bang: match_play::slot(packages, RANGER, TO_FLASH_BANG)?,
            to_rifle: match_play::slot(packages, RANGER, TO_RIFLE)?,
            rifle: match_play::slot_in(packages, RANGER, "weapon", RIFLE_WEAPON)?,
            flash_bang: match_play::slot_in(packages, RANGER, "weapon", FLASH_BANG_WEAPON)?,
        })
    }
}

impl SetsUnits {
    /// The units of the base starts the play orders: America's first Ranger and barracks, and
    /// China's first Troop Crawler; a failure when a start lacks one.
    fn of(play: &MatchPlay<'_>) -> Result<Self, CheckFailure> {
        let first = |unit, player_slot| -> Result<StableId, CheckFailure> {
            let owned = play.owned(unit, player_slot)?;
            owned
                .first()
                .copied()
                .ok_or(CheckFailure::NoStartUnit { player_slot, unit })
        };
        Ok(Self {
            ranger: first(RANGER, AMERICA)?,
            barracks: first(BARRACKS, AMERICA)?,
            crawler: first(CRAWLER, CHINA)?,
        })
    }
}
