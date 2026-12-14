use std::num::NonZeroU32;

use campfire_actions::ActionTarget;
use campfire_capabilities::{Directive, Order};
use campfire_common::PlayerSlot;
use campfire_harness::MatchUnits;
use campfire_math::Num;
use campfire_names::MatchNames;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_players::{OrderUnits, PlayersWorld};
use campfire_progression::{PerkBook, PlayerPerks, ProgressionDirective};
use campfire_sim::StableId;
use campfire_values::{Tag, UnitTags};

use crate::failure::CheckFailure;
use crate::match_play::{self, BaseStarts, MatchPlay, PlayTools};
use crate::pins::DisableSteps;

/// The player slot that casts the power, and the one whose units it strikes.
const CASTER: u32 = 0;
const STRUCK: u32 = 1;

/// The tag of a disabled unit, which the power's modifier gives.
const DISABLED: &str = "disabled";

/// A play of a power whose cargo plane's bomb disables the units about the point it ends over, on
/// Tournament Desert (other-powers.md, A leaflet's and a pulse's ends disable): player 1 from its
/// base start at rank 5, and player 2 from its own, ordered nothing but the play's orders. Player 1
/// learns the science by its points and casts the power from its command center at player 2's
/// unit `struck`, which the bomb disables for its time, while player 2's nearest `spared`, of a
/// kind the bomb spares, takes nothing.
#[derive(Debug)]
pub(crate) struct DisablePlay {
    starts: BaseStarts,
    center: &'static str,
    power: &'static str,
    science: &'static str,
    struck: &'static str,
    spared: &'static str,
    reach: Num,
}

impl DisablePlay {
    /// America's Leaflet Drop, at China's Red Guard: its leaflets disable infantry and vehicles,
    /// and spare China's supply center, a structure, within their `AffectRadius` of 110.
    pub(crate) const LEAFLET_DROP: Self = Self {
        starts: BaseStarts::AMERICA_RANK_5_CHINA,
        center: "americacommandcenter",
        power: "power_superweaponleafletdrop",
        science: "science_leafletdrop",
        struck: "chinainfantryredguard",
        spared: "chinasupplycenter",
        reach: Num::int(110),
    };

    /// China's EMP Pulse, at America's Crusader: its pulse disables vehicles and faction
    /// structures, and spares America's Ranger, infantry, within its `EffectRadius` of 200.
    pub(crate) const EMP_PULSE: Self = Self {
        starts: BaseStarts::CHINA_RANK_5_AMERICA,
        center: "chinacommandcenter",
        power: "power_superweaponemppulse",
        science: "science_emppulse",
        struck: "americatankcrusader",
        spared: "americainfantryranger",
        reach: Num::int(200),
    };

    /// Plays the power in a match of `packages` at `rate` ticks a second: its steps, or none, with
    /// each failure in `failures`.
    pub(crate) fn run(
        &self,
        packages: ModePackages,
        rate: NonZeroU32,
        tools: PlayTools,
        failures: &mut Vec<CheckFailure>,
    ) -> Option<DisableSteps> {
        let slot = match_play::slot(&packages, self.center, self.power);
        let played = slot.and_then(|slot| {
            (self.starts).play(packages, rate, tools, |play, _| self.steps(play, slot))
        });
        played.map_err(|failure| failures.push(failure)).ok()
    }

    /// The play's steps in `play`, from its start's tick, the power in the center's slot `slot`.
    fn steps(&self, play: &mut MatchPlay<'_>, slot: u8) -> Result<DisableSteps, CheckFailure> {
        play.step();
        let perk = play
            .game()
            .get_resource::<PerkBook>()
            .and_then(|book| book.names().named(self.science))
            .ok_or(CheckFailure::NoPerk(self.science))?;
        let learn = Order {
            units: OrderUnits::NONE,
            directive: Directive::from(ProgressionDirective::LearnPerk { perk }),
        };
        play.order(&[learn]);
        play.step();
        let player = play.game().player_entity(PlayerSlot::new(CASTER));
        let player = player.ok_or(CheckFailure::ProductionStart)?;
        let held = play.game().get::<PlayerPerks>(player);
        if !held.is_some_and(|held| held.holds(perk)) {
            return Err(CheckFailure::NoPerk(self.science));
        }
        let disabled = play.game().resource::<MatchNames>().tags().named(DISABLED);
        let disabled = disabled.ok_or(CheckFailure::NoStep("the disabled tag"))?;
        let center = play.first_owned(self.center, CASTER)?;
        let struck = play.first_owned(self.struck, STRUCK)?;
        let spared = self.nearest(play, struck)?;
        let at = MatchUnits::of(play.game()).position(struck);
        let cast = OrdersDirective::Slot {
            slot,
            target: ActionTarget::Point(at),
        };
        play.order(&[Order::one(center, cast)]);
        play.step_until("the power's disable", |play| {
            Self::holds(play, struck, disabled)
        })?;
        let spared = !Self::holds(play, spared, disabled);
        let ended = play.step_until("the disable's end", |play| {
            !Self::holds(play, struck, disabled)
        })?;
        Ok(DisableSteps {
            spared,
            held_ticks: ended - 1,
        })
    }

    /// Player 2's unit of `spared` nearest `to`; a failure when none stands within the power's
    /// reach.
    fn nearest(&self, play: &MatchPlay<'_>, to: StableId) -> Result<StableId, CheckFailure> {
        let units = MatchUnits::of(play.game());
        let at = units.position(to);
        let distance = |id: StableId| (units.position(id) - at).ground().length();
        let owned = play.owned(self.spared, STRUCK)?;
        let nearest = owned.into_iter().min_by_key(|&id| distance(id));
        nearest
            .filter(|&id| distance(id) <= self.reach)
            .ok_or(CheckFailure::NoStep(
                "a spared unit within the power's reach",
            ))
    }

    /// Whether `unit` holds `tag`.
    fn holds(play: &MatchPlay<'_>, unit: StableId, tag: Tag) -> bool {
        let units = MatchUnits::of(play.game());
        let tags = units.unit(unit).get::<UnitTags>();
        tags.is_some_and(|tags| tags.tags.contains(tag))
    }
}
