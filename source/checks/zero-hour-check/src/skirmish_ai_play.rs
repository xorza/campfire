use std::collections::BTreeMap;
use std::num::NonZeroU32;

use campfire_actions::{ActionProgress, AttackAim};
use campfire_capabilities::Order;
use campfire_harness::{FixedSession, MatchUnits};
use campfire_math::Vec3;
use campfire_mode::{OptionPicks, OptionValue, PlayerSlotPick};
use campfire_names::MatchNames;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_production::Site;
use campfire_projectiles::Projectile;
use campfire_protocol::PlayerSlotPlan;
use campfire_sim::{SimWorld, StableId};
use campfire_units::Life;
use campfire_units::Owner;
use campfire_values::UnitType;

use crate::failure::CheckFailure;
use crate::match_play::{MatchPlay, PlayTools, START_MONEY};
use crate::pins::{FirstWave, HZ, SkirmishAiBases};

/// The ticks the play's match runs: five minutes, past the first factory and the first defenses
/// of each faction's build list.
const SKIRMISH_AI_TICKS: u64 = HZ * 60 * 5;

/// The ticks the play runs past GLA's barracks rebuilt: a minute, past a second barracks' build.
const REBUILT_TICKS: u64 = HZ * 60;

/// GLA's barracks, and the units of its own that shoot it and its hole's site.
const BARRACKS: &str = "glabarracks";
const SHOOTERS: [&str; 2] = ["glainfantryrebel", "glainfantrystingersoldier"];

/// The skirmish AI at each level, each of another faction, on Tournament Tundra of `START_MONEY`,
/// each player its own team: America at `hard`, China at `medium` and GLA at `easy`, each from
/// its standard start (09-zero-hour.md, Three levels). The play pins the ms each bot's first wave
/// reached an enemy, what each holds after `SKIRMISH_AI_TICKS`, the most operations one think ran
/// and what each bot's orders dropped;
/// then GLA's own infantry force-attacks its barracks until it dies and then the site its hole
/// places, which holds the hole past the bot's rebuild delay of 30 s, and the play pins the time
/// from the barracks' death until GLA holds one whole again and what GLA holds `REBUILT_TICKS`
/// later: its hole's, which its rebuilder builds alone, and no second of its bot's
/// (09-zero-hour.md, A hole holds its entry).
#[derive(Debug)]
pub(crate) struct SkirmishAiPlay;

impl SkirmishAiPlay {
    /// The bots, by player slot: its level and its faction.
    const BOTS: [[&str; 2]; 3] = [["hard", "america"], ["medium", "china"], ["easy", "gla"]];

    /// Plays the match of `packages` at `rate` ticks a second: what it measured, or none, with
    /// each failure in `failures`.
    pub(crate) fn run(
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<SkirmishAiBases> {
        let played = Self::session(packages, rate, &Self::BOTS)
            .and_then(|session| MatchPlay::play(&session, tools, Self::steps));
        match played {
            Ok(end) => Some(end),
            Err(failure) => {
                failures.push(failure);
                None
            }
        }
    }

    /// The session of a play of `packages` at `rate` ticks a second, on Tournament Tundra of
    /// `START_MONEY`: a bot of each faction of `bots`, by player slot.
    pub(crate) fn session(
        packages: ModePackages,
        rate: NonZeroU32,
        bots: &[[&str; 2]; 3],
    ) -> Result<FixedSession, CheckFailure> {
        let start_money: OptionValue = START_MONEY.parse().expect("the play's option");
        let picks = OptionPicks::named(&packages.data().options, &[start_money])
            .map_err(CheckFailure::Options)?;
        let factions: Vec<PlayerSlotPick> = (bots.iter().zip(0..))
            .map(|([_, faction], slot)| format!("{slot}:faction={faction}"))
            .map(|pick| pick.parse().expect("a player slot's pick reads"))
            .collect();
        let session = FixedSession::planned(packages, [PlayerSlotPlan::Bot; 3])
            .rate(rate)
            .each_picked_in_order("start_place")
            .picked(picks.places())
            .player_slot_picked(&factions);
        Ok(session)
    }

    /// The bots driven from their starts for `SKIRMISH_AI_TICKS`, and what each holds then.
    fn steps(
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
    ) -> Result<SkirmishAiBases, CheckFailure> {
        Self::drive(play, packages, &Self::BOTS)?;
        let slots = 0..u32::try_from(Self::BOTS.len()).expect("three bots");
        let starts = (slots.clone())
            .map(|slot| play.start(slot + 1))
            .collect::<Result<Vec<_>, _>>()?;
        let mut first_waves = vec![FirstWave { ms: None }; starts.len()];
        while play.tick().get() < SKIRMISH_AI_TICKS {
            play.step();
            Self::note_waves(play, &starts, &mut first_waves);
        }
        let held = slots.clone().map(|slot| Self::held(play, slot)).collect();
        let think_ops = play.think_ops();
        let drops = slots.map(|slot| play.drops(slot)).collect();
        let gla = 2;
        let barracks = play.first_owned(BARRACKS, gla)?;
        let mut shooters = Vec::new();
        for name in SHOOTERS {
            shooters.extend(play.owned(name, gla)?);
        }
        Self::force_attack(play, &shooters, barracks);
        play.step_until("the barracks' death", |play| play.dead(barracks))?;
        let died = play.tick().get();
        play.step_until("the hole's site", |play| {
            (play.owned(BARRACKS, gla)).is_ok_and(|sites| !sites.is_empty())
        })?;
        let site = play.first_owned(BARRACKS, gla)?;
        Self::force_attack(play, &shooters, site);
        play.step_until("the site's death", |play| play.dead(site))?;
        play.step_until("the barracks rebuilt", |play| {
            Self::held(play, gla).contains_key(BARRACKS)
        })?;
        let rebuild_ms = (play.tick().get() - died) * 1000 / HZ;
        let rebuilt = play.tick().get();
        while play.tick().get() < rebuilt + REBUILT_TICKS {
            play.step();
        }
        Ok(SkirmishAiBases {
            first_waves,
            held,
            think_ops,
            drops,
            rebuild_ms,
            rebuilt: Self::held(play, gla),
        })
    }

    /// Drives the bot of each of `bots`, by player slot, at its level from its start.
    pub(crate) fn drive(
        play: &mut MatchPlay<'_>,
        packages: &ModePackages,
        bots: &[[&'static str; 2]; 3],
    ) -> Result<(), CheckFailure> {
        for ([level, _], slot) in bots.iter().zip(0..) {
            let home = play.start(slot + 1)?;
            play.drive_mode_bot(packages, slot, level, home)?;
        }
        Ok(())
    }

    /// Has GLA's bot order `shooters` to force-attack `target`, in the tick the play runs next.
    fn force_attack(play: &mut MatchPlay<'_>, shooters: &[StableId], target: StableId) {
        let attack = OrdersDirective::ForceAttack { target };
        let orders: Vec<Order> = (shooters.iter())
            .map(|&shooter| Order::one(shooter, attack))
            .collect();
        play.order_by_bot(2, &orders);
    }

    /// Notes in `first_waves`, for each player slot that has none, the ms of this tick when a unit
    /// of its own holds as its attack target a unit of another's that stands nearer its owner's
    /// start of `starts` than the attacker's: a wave that reached its enemy, not a defense of its
    /// base.
    fn note_waves(play: &MatchPlay<'_>, starts: &[Vec3], first_waves: &mut [FirstWave]) {
        let units = MatchUnits::of(play.game());
        let ms = play.tick().get() * 1000 / HZ;
        for (_, unit) in units.all() {
            let (Some(owner), Some(progress)) = (unit.get::<Owner>(), unit.get::<ActionProgress>())
            else {
                continue;
            };
            let Some(target) = progress.attack_target().and_then(AttackAim::unit) else {
                continue;
            };
            let Some(entity) = play.game().entity_of(target) else {
                continue;
            };
            let Some(defender) = play.game().entity(entity).get::<Owner>() else {
                continue;
            };
            let slot = |owner: &Owner| usize::try_from(owner.player_slot().get());
            let (Ok(attacker), Ok(defender)) = (slot(owner), slot(defender)) else {
                continue;
            };
            // A unit of a player of no start, as the map's civilians, holds no base to reach.
            let (Some(&home), Some(&base)) = (starts.get(attacker), starts.get(defender)) else {
                continue;
            };
            let wave = &mut first_waves[attacker];
            if attacker == defender || wave.ms.is_some() {
                continue;
            }
            let at = units.position(target);
            if at.distance(base) < at.distance(home) {
                wave.ms = Some(ms);
            }
        }
    }

    /// How many units of each type player `player_slot` holds, each whole and alive, by the
    /// type's name; a projectile in flight is no holding.
    fn held(play: &MatchPlay<'_>, player_slot: u32) -> BTreeMap<String, usize> {
        let world = play.game();
        let names = world.resource::<MatchNames>();
        let types = names.table::<UnitType>().expect("a match names its types");
        let mut held = BTreeMap::new();
        let owned = MatchUnits::of(world).all().filter(|(_, unit)| {
            MatchUnits::owned_by(unit, player_slot)
                && !unit.contains::<Site>()
                && !unit.contains::<Projectile>()
                && unit.get::<Life>().is_none_or(|life| !life.is_empty())
        });
        for (_, unit) in owned {
            let typed = *unit.get::<UnitType>().expect("a unit has its type");
            let name = types.name(typed).expect("a type of the match is named");
            *held.entry(name.to_owned()).or_insert(0) += 1;
        }
        held
    }
}
