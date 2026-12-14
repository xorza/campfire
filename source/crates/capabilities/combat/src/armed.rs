use std::cmp::Reverse;

use campfire_actions::{ActionBook, ActionSlots, SlotTimes};
use campfire_common::Tick;
use campfire_declarations::ById;
use campfire_math::Num;
use campfire_values::{ActionId, Relation, TagSet};

use crate::armor::Armor;
use crate::weapon::Weapon;

/// What a unit chooses its weapon by: its slots and their times, the action and weapon books, its
/// tags and its stats, in the tick `now`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Armed<'a> {
    pub(crate) slots: &'a ActionSlots,
    pub(crate) times: Option<&'a SlotTimes>,
    pub(crate) book: &'a ActionBook,
    pub(crate) weapons: &'a ById<ActionId, Weapon>,
    pub(crate) holder: TagSet,
    pub(crate) stats: &'a [Num],
    pub(crate) now: Tick,
}

impl Armed<'_> {
    /// The slot of the weapon it attacks a target of `tags` with, a unit it regards with
    /// `relation`, of the armor `armor`, each weapon's reach of it as `reaches` says of its slot:
    /// of its weapons whose `when` its tags pass, whose filter selects the target and whose kind
    /// the armor does not spare, of those that reach the target one ready, or preferred, before one
    /// cooling, then one preferred, then the one of the most estimated damage, then the lowest
    /// slot; and while none reaches it, the first, as Zero Hour's
    /// `WeaponSet::chooseBestWeaponForTarget` walks its slots and falls back to its primary
    /// (04-capabilities/combat.md, Combat chooses the weapon; 04-capabilities/combat.md, An attack
    /// may prefer its targets). None for no such weapon.
    pub(crate) fn choose(
        self,
        (relation, tags): (Relation, TagSet),
        armor: Option<Armor<'_>>,
        reaches: impl Fn(u8) -> bool,
    ) -> Option<u8> {
        let mut weapons = self
            .slots
            .weapons_in(self.book, self.holder, Some((relation, tags)))
            .filter_map(|at| {
                let slot = self.slots.slot(at).expect("a weapon's slot");
                let rank = slot.rank.expect("a weapon is learned");
                let action = slot.action.expect("a weapon's slot holds its action");
                let weapon = self.weapons.get(action).expect("an attack is a weapon");
                let spared = armor.is_some_and(|armor| armor.spares(weapon.kind));
                (!spared).then_some((at, rank, weapon))
            })
            .peekable();
        let first = weapons.peek().map(|&(at, ..)| at);
        let ranked = weapons
            .filter(|&(at, ..)| reaches(at))
            .map(|(at, rank, weapon)| {
                let ready = self
                    .times
                    .and_then(|times| times.slot(at))
                    .is_none_or(|time| time.ready_at <= self.now);
                let preferred = weapon.prefers(tags);
                let estimate = weapon.estimate(self.stats, rank, armor);
                ((ready || preferred, preferred, estimate, Reverse(at)), at)
            });
        ranked
            .max_by_key(|&(rank, _)| rank)
            .map(|(_, at)| at)
            .or(first)
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use bevy_ecs::world::World;
    use campfire_actions::{ActionRange, ActionSlots, SlotKind};
    use campfire_common::Ticks;
    use campfire_math::{Distance, Num, Rounding};
    use campfire_names::{Filter, Filters};
    use campfire_sim::MatchRate;
    use campfire_stats::{StatBook, Stats};
    use campfire_units::{Life, UnitTypeCore, Units};
    use campfire_values::{Rank, RelationSet, Speed, UnitType};

    use crate::Combat;
    use crate::on_death::OnDeath;
    use crate::weapon::internals::TestWeapon;
    use crate::weapon::{ClipRule, Pitch, Splash};

    /// A test unit's weapon: it aims at enemies within `range`, winds up `windup`, may attack
    /// again `period` after an attack's start, deals `damage`, fires a projectile of the type
    /// `projectile` when given, and keeps off, needs a clear line, splashes, scatters, bounds its
    /// pitch, flies its hit at a speed and spends its unit as given.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Arms {
        range: Num,
        min_range: Option<Num>,
        clear_line: Option<Num>,
        windup: Ticks,
        period: Ticks,
        damage: Num,
        projectile: Option<UnitType>,
        splash: Option<Splash>,
        scatter: Option<Num>,
        volley: Option<Volley>,
        pitch: Option<[Num; 2]>,
        speed: Option<Speed>,
        aim: Option<Num>,
        targets: Option<&'static [&'static str]>,
        suicide: Option<Num>,
    }

    /// A test weapon's clip and the offsets of its pattern about its target.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct Volley {
        clip: ClipRule,
        offsets: Box<[[Num; 2]]>,
    }

    /// A test unit's combat values: the life pool it starts with, whether it stays when it dies,
    /// and its one weapon, if it has one.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Armed {
        pub life: Num,
        pub on_death: OnDeath,
        pub arms: Option<Arms>,
    }

    impl Arms {
        /// A melee weapon of `range`, `windup` ticks, `period` ticks and `damage`.
        pub const fn melee(range: Num, windup: u64, period: u64, damage: Num) -> Self {
            Self {
                range,
                min_range: None,
                clear_line: None,
                windup: Ticks::new(windup),
                period: Ticks::new(period),
                damage,
                projectile: None,
                splash: None,
                scatter: None,
                volley: None,
                pitch: None,
                speed: None,
                aim: None,
                targets: None,
                suicide: None,
            }
        }

        /// The same weapon, firing projectiles of the homing type `projectile`.
        #[must_use]
        pub fn ranged(self, projectile: UnitType) -> Self {
            Self {
                projectile: Some(projectile),
                ..self
            }
        }

        /// Adds the weapon to the book of `world`, and gives `unit_type` it in its one slot and
        /// the stats it reads: the rate that makes its period at the match's rate, then its
        /// damage, at the first two places of the match's stat book.
        pub fn give(self, world: &mut World, unit_type: UnitType) {
            let hz = world.resource::<MatchRate>().hz().get();
            let weapon = TestWeapon {
                projectile: self.projectile,
                splash: self.splash,
                scatter: self.scatter,
                clip: self.volley.as_ref().map(|volley| volley.clip),
                pattern: self.volley.map(|volley| volley.offsets),
                pitch: self.pitch.map(|[low, high]| Pitch::of(low, high)),
                speed: self.speed,
                aim_deg: self.aim,
                suicide: self.suicide,
                min_range: self.min_range.map(|meters| Distance::new(meters).unwrap()),
                clear_line: self.clear_line.map(|meters| Distance::new(meters).unwrap()),
                ..TestWeapon::new(
                    self.targets.map_or_else(
                        || Filters::from(Filter::of_match_relations(world, RelationSet::Enemies)),
                        |texts| {
                            let filter = |text: &&str| Filter::of_match(world, text);
                            texts.iter().map(filter).collect()
                        },
                    ),
                    ActionRange::meters(self.range),
                    self.windup,
                )
            };
            let id = Combat::add_weapon(world, weapon);
            Units::give_type(
                world,
                unit_type,
                ActionSlots::new([(id, SlotKind::new(0), Some(Rank::FIRST))]),
            );
            // The rate whose attacks are `period` ticks apart, rounded up so the period
            // rounds back to `period`.
            let period = Num::from_int(i64::try_from(self.period.get()).unwrap()).unwrap();
            let rate = Num::int(i64::from(hz))
                .checked_div(period, Rounding::Ceiling)
                .unwrap();
            debug_assert!(
                world.resource::<StatBook>().len() >= 2,
                "a stat book of a rate and a damage"
            );
            Stats::give_type_stats(world, unit_type, &[rate, self.damage]);
        }
    }

    impl Armed {
        /// A unit of `life` that despawns when it dies, with a melee weapon of `range`, `windup`
        /// ticks, `period` ticks and `damage`.
        pub const fn melee(life: Num, range: Num, windup: u64, period: u64, damage: Num) -> Self {
            Self {
                life,
                on_death: OnDeath::Despawn,
                arms: Some(Arms::melee(range, windup, period, damage)),
            }
        }

        /// A unit of 10 life that stays when it dies, with a melee weapon of 2 m that winds up no
        /// tick and deals nothing, each tick.
        pub fn sparring() -> Self {
            Self::melee(Num::int(10), Num::int(2), 0, 1, Num::ZERO).on_death(OnDeath::Stay)
        }

        /// A unit of `life` with no weapon, that despawns when it dies.
        pub const fn unarmed(life: Num) -> Self {
            Self {
                life,
                on_death: OnDeath::Despawn,
                arms: None,
            }
        }

        /// The same unit, which `on_death` says whether it stays when it dies.
        #[must_use]
        pub fn on_death(self, on_death: OnDeath) -> Self {
            Self { on_death, ..self }
        }

        /// The same unit, its weapon firing projectiles of the homing type `projectile`.
        #[must_use]
        pub fn ranged(self, projectile: UnitType) -> Self {
            let arms = self
                .arms
                .expect("a ranged unit is armed")
                .ranged(projectile);
            Self {
                arms: Some(arms),
                ..self
            }
        }

        /// The same unit, its weapon taking no target nearer than `meters`.
        #[must_use]
        pub fn keeping_off(self, meters: Num) -> Self {
            let arms = self.arms.expect("a unit that keeps off is armed");
            Self {
                arms: Some(Arms {
                    min_range: Some(meters),
                    ..arms
                }),
                ..self
            }
        }

        /// The same unit, its weapon reaching no target while the ground rises more than
        /// `slack` above the line to it.
        #[must_use]
        pub fn lined(self, slack: Num) -> Self {
            let arms = self.arms.expect("a unit that needs a clear line is armed");
            Self {
                arms: Some(Arms {
                    clear_line: Some(slack),
                    ..arms
                }),
                ..self
            }
        }

        /// The same unit, its weapon's projectile splashing as `splash` says.
        #[must_use]
        pub fn splashing(self, splash: Splash) -> Self {
            let arms = self.arms.expect("a splashing unit is armed");
            Self {
                arms: Some(Arms {
                    splash: Some(splash),
                    ..arms
                }),
                ..self
            }
        }

        /// The same unit, its weapon's projectile scattering within `radius` of its target.
        #[must_use]
        pub fn scattering(self, radius: Num) -> Self {
            let arms = self.arms.expect("a scattering unit is armed");
            Self {
                arms: Some(Arms {
                    scatter: Some(radius),
                    ..arms
                }),
                ..self
            }
        }

        /// The same unit, its weapon's shots in clips of `clip`, each aimed at one of `offsets`
        /// about its target its clip has not used (09-zero-hour.md, The Scud Storm is an attack
        /// its power orders).
        #[must_use]
        pub fn patterned(self, offsets: &[[Num; 2]], clip: ClipRule) -> Self {
            let arms = self.arms.expect("a patterned unit is armed");
            Self {
                arms: Some(Arms {
                    volley: Some(Volley {
                        clip,
                        offsets: offsets.into(),
                    }),
                    ..arms
                }),
                ..self
            }
        }

        /// The same unit, its weapon's targets lying from `low` to `high` degrees of pitch.
        #[must_use]
        pub fn pitched(self, low: Num, high: Num) -> Self {
            let arms = self.arms.expect("a pitched unit is armed");
            Self {
                arms: Some(Arms {
                    pitch: Some([low, high]),
                    ..arms
                }),
                ..self
            }
        }

        /// The same unit, which turns toward its weapon's target until it faces it within `aim`
        /// degrees.
        #[must_use]
        pub fn aiming(self, aim: Num) -> Self {
            let arms = self.arms.expect("an aiming unit is armed");
            Self {
                arms: Some(Arms {
                    aim: Some(aim),
                    ..arms
                }),
                ..self
            }
        }

        /// The same unit, its weapon of no projectile slow: its hit flies at `speed` meters a
        /// second.
        #[must_use]
        pub fn slow(self, speed: Num) -> Self {
            let arms = self.arms.expect("a slow unit is armed");
            Self {
                arms: Some(Arms {
                    speed: Speed::new(speed),
                    ..arms
                }),
                ..self
            }
        }

        /// The same unit, its weapon dealing it `amount` as its hit lands.
        #[must_use]
        pub fn suiciding(self, amount: Num) -> Self {
            let arms = self.arms.expect("a suiciding unit is armed");
            Self {
                arms: Some(Arms {
                    suicide: Some(amount),
                    ..arms
                }),
                ..self
            }
        }

        /// The same unit, its weapon selecting the units any of the filters `texts` selects in
        /// place of every enemy.
        #[must_use]
        pub fn targeting(self, texts: &'static [&'static str]) -> Self {
            let arms = self.arms.expect("a targeting unit is armed");
            Self {
                arms: Some(Arms {
                    targets: Some(texts),
                    ..arms
                }),
                ..self
            }
        }

        /// Loads the next unit type of the mode, of these values, as `give` gives them.
        pub fn load(self, world: &mut World) -> UnitType {
            let unit_type = Units::load_next_type(world, &UnitTypeCore::default());
            self.give(world, unit_type);
            unit_type
        }

        /// Gives `unit_type` these values in its books, as its `combat` and `slots` sections
        /// would: its life, its death, and its weapon, whose book takes it, with the stats it
        /// reads; no slot when it has no weapon.
        pub fn give(self, world: &mut World, unit_type: UnitType) {
            Units::give_type(world, unit_type, Life::full(self.life));
            Units::give_type(world, unit_type, self.on_death);
            match self.arms {
                Some(arms) => arms.give(world, unit_type),
                None => Units::give_type(world, unit_type, ActionSlots::new([])),
            }
        }
    }
}
