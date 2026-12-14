use std::num::NonZeroU16;

use campfire_actions::{Action, DeliveryAim, LoadedAction, RangeBonus};
use campfire_common::{DeclaredName, Ticks};
use campfire_declarations::BookError;
use campfire_math::{Distance, Num, Rounding};
use campfire_names::{Filter, TagNames};
use campfire_sim::MatchRate;
use campfire_stats::{ModifierBook, StatBook};
use campfire_units::StatId;
use campfire_values::{
    DamageKind, DeathKind, ModifierId, NameKind, Named, Names, Number, Rank, Ranked, Scalar, Stat,
    Tag, TimeTooLarge, UnknownName,
};

use crate::attack_data::{AttackData, SplashData, StreakData, WeaponValue};
use crate::bonus_stats::{BonusData, BonusStats};
use crate::error::CombatDataError;
use crate::per_rank::PerRank;
use crate::weapon::{
    ClipRule, OuterRing, Pattern, Pitch, PreAttackRule, Rate, Scatter, ScatterTag, Splash, Stages,
    Streak, StreakFall, StreakStage, Weapon, WeaponDamage, WeaponDelivery,
};

/// What an attack's weapon resolves by: its action as the load holds it and as the book holds
/// it, the match's rate, and the names of the match's stats, damage kinds, death kinds, tags and
/// modifiers.
#[derive(Debug, Clone, Copy)]
pub(crate) struct WeaponNames<'c> {
    pub(crate) loaded: LoadedAction<'c>,
    pub(crate) action: &'c Action,
    pub(crate) tick_rate: MatchRate,
    pub(crate) stats: Option<&'c StatBook>,
    pub(crate) kinds: Option<&'c Names<DamageKind>>,
    pub(crate) deaths: Option<&'c Names<DeathKind>>,
    pub(crate) tags: &'c TagNames,
    pub(crate) modifiers: Option<&'c ModifierBook>,
}

impl WeaponNames<'_> {
    /// The weapon `data` gives, as its rules allow it.
    pub(crate) fn weapon(self, data: &AttackData) -> Result<Weapon, BookError> {
        self.rule(data)
            .map_err(|problem| self.loaded.at().rule(problem))?;
        let bonus = |bonus: &BonusData| {
            let stats = bonus.stats().iter().map(|stat| self.stat(stat));
            stats.collect::<Result<BonusStats, BookError>>()
        };
        let rate = match (&data.rate, &data.rate_bonus) {
            (WeaponValue::Stat(stat), None) => Rate::Stat(self.stat(stat)?),
            (WeaponValue::Stat(_), Some(_)) => {
                return Err(self.loaded.at().rule(CombatDataError::RateBonus));
            }
            (WeaponValue::Own(periods), sped) => {
                let ticks = |rank, periods: &Ranked<Number>| {
                    let ms = self.loaded.data.whole_at(rank, periods);
                    self.ticks(ms.filter(|&ms| ms > 0).ok_or(CombatDataError::Period)?)
                };
                let least = self.at_ranks(|rank| ticks(rank, periods))?;
                // Each rank's most is at least its least (09-zero-hour.md, The Scud Storm is an
                // attack its power orders).
                let most = data.period_max.as_ref().map(|most| {
                    self.at_ranks(|rank| {
                        let most = ticks(rank, most)?;
                        if most < *least.at(rank) {
                            return Err(CombatDataError::PeriodMax);
                        }
                        Ok(most)
                    })
                });
                Rate::Period {
                    ticks: least,
                    most: most.transpose()?,
                    bonus: sped.as_ref().map(bonus).transpose()?,
                }
            }
        };
        let damage = match (&data.damage, &data.damage_bonus) {
            (WeaponValue::Stat(stat), None) => WeaponDamage::Stat(self.stat(stat)?),
            (WeaponValue::Stat(_), Some(_)) => {
                return Err(self.loaded.at().rule(CombatDataError::DamageBonus));
            }
            (WeaponValue::Own(amounts), scaled) => WeaponDamage::Amount {
                amounts: self.at_ranks(|rank| {
                    let amount = self.loaded.data.value_at(rank, amounts);
                    let amount = amount.and_then(Scalar::to_num);
                    amount
                        .filter(|amount| *amount >= Num::ZERO)
                        .ok_or(CombatDataError::Amount)
                })?,
                bonus: scaled.as_ref().map(bonus).transpose()?,
            },
        };
        let kind = self
            .kinds
            .and_then(|kinds| kinds.named(data.damage_kind.as_str()));
        let kind = kind.ok_or_else(|| self.unknown(DamageKind::NAMES, &data.damage_kind))?;
        let death = match &data.death_kind {
            None => DeathKind::FIRST,
            Some(name) => {
                let death = self.deaths.and_then(|deaths| deaths.named(name.as_str()));
                death.ok_or_else(|| self.unknown(DeathKind::NAMES, name))?
            }
        };
        let clip = data.clip.as_ref().map(|clip| {
            self.at_ranks(|rank| {
                let whole = |ranked: &Ranked<Number>| self.loaded.data.whole_at(rank, ranked);
                let shots = whole(&clip.shots).and_then(|shots| u16::try_from(shots).ok());
                Ok(ClipRule {
                    shots: shots
                        .and_then(NonZeroU16::new)
                        .ok_or(CombatDataError::Clip)?,
                    reload: self.ticks(whole(&clip.reload_ms).ok_or(CombatDataError::Clip)?)?,
                    refill: clip.refill,
                })
            })
        });
        let scatter = data.scatter.as_ref().map(|scatter| {
            let tags = scatter.tags.iter().map(|(name, &radius)| {
                Ok(ScatterTag {
                    tag: self.tag(name)?,
                    radius,
                })
            });
            Ok::<_, BookError>(Scatter {
                radius: scatter.radius,
                tags: tags.collect::<Result<_, _>>()?,
            })
        });
        // Each offset its point times its scale, rounded once, which the data's read bounds.
        let pattern = data.pattern.as_ref().map(|pattern| {
            let offset = |axis: Num| {
                axis.checked_mul(pattern.scale, Rounding::NearestEven)
                    .expect("a pattern's read bounds its offsets")
            };
            let offsets = pattern.points.iter().map(|&[x, z]| [offset(x), offset(z)]);
            Pattern {
                offsets: offsets.collect(),
            }
        });
        let streak = data.streak.as_ref().map(|streak| self.streak(streak));
        let pre_attack = data.pre_attack.as_ref().map(|pre_attack| {
            let ticks = self.at_ranks(|rank| {
                let ms = self.loaded.data.whole_at(rank, &pre_attack.ms);
                self.ticks(ms.ok_or(CombatDataError::PreAttack)?)
            })?;
            Ok::<_, BookError>(PreAttackRule {
                ticks,
                each: pre_attack.each,
            })
        });
        // A speed delays the hit of a weapon of no delivery (04-capabilities/combat.md, A slow
        // weapon delays its damage).
        let delivery = match (&self.action.delivery, data.speed) {
            (Some(_), Some(_)) => return Err(self.loaded.at().rule(CombatDataError::Speed)),
            (None, Some(speed)) => WeaponDelivery::Slow(speed),
            (None, None) => WeaponDelivery::AtOnce,
            (Some(_), None) => WeaponDelivery::Projectile { pattern },
        };
        let splash = data.splash.as_ref().map(|splash| self.splash(splash));
        Ok(Weapon {
            rate,
            damage,
            kind,
            death,
            delivery,
            scatter: scatter.transpose()?,
            splash: splash.transpose()?,
            prefers: data
                .prefers
                .as_ref()
                .map(|prefers| Filter::resolve(prefers.filter(), self.tags))
                .transpose()
                .map_err(|name| self.loaded.at().unknown(name))?,
            clip: clip.transpose()?,
            pitch: data.pitch_deg.map(|pitch| Pitch::of(pitch.low, pitch.high)),
            streak: streak.transpose()?,
            pre_attack: pre_attack.transpose()?,
            aim: data.aim_deg,
            assist: data.assist.map(|assist| assist.range),
            suicide: data.suicide,
            ends: self.action.delivery.is_none() && !self.loaded.data.on_end.is_empty(),
        })
    }

    /// The stats that add to the range of `data`'s attack, if it names some.
    pub(crate) fn range_bonus(self, data: &AttackData) -> Result<Option<RangeBonus>, BookError> {
        let bonus = data.range_bonus.as_ref().map(|bonus| {
            let stats = bonus.stats().iter().map(|stat| self.stat(stat));
            stats.collect::<Result<RangeBonus, BookError>>()
        });
        bonus.transpose()
    }

    /// The splash `data` gives, its outer ring's amount at each rank.
    fn splash(self, data: &SplashData) -> Result<Splash, BookError> {
        let outer = data.outer.as_ref().map(|outer| {
            let amounts = self.at_ranks(|rank| {
                let amount = self.loaded.data.value_at(rank, &outer.amount);
                let amount = amount.and_then(Scalar::to_num);
                amount
                    .filter(|amount| *amount >= Num::ZERO)
                    .ok_or(CombatDataError::OuterAmount)
            })?;
            let fall = outer.fall_radius.map(|fall| {
                Distance::new(fall).expect("a splash's data holds a ring's fall from 0")
            });
            Ok::<_, BookError>(OuterRing {
                radius: Distance::new(outer.radius).expect("a splash's data holds a ring from 0"),
                amounts,
                fall,
            })
        });
        Ok(Splash {
            radius: Distance::new(data.radius).expect("a splash's data holds a radius from 0"),
            affects: Filter::resolve(&data.affects, self.tags)
                .map_err(|name| self.loaded.at().unknown(name))?,
            spares_source: data.spares_source,
            at_source: data.at_source,
            spares_kin: data.spares_kin,
            outer: outer.transpose()?,
        })
    }

    /// The streak `data` gives, its coast and its fall's hold in ticks, each stage's modifier and
    /// its fall's one of its package's, and its stages as `Stages::new` takes them.
    fn streak(self, data: &StreakData) -> Result<Streak, BookError> {
        let broken = |problem| self.loaded.at().rule(problem);
        let coast = self.ticks(data.coast_ms).map_err(broken)?;
        let stages = data.stages.iter().map(|stage| {
            let names = self.modifiers.map(ModifierBook::names);
            let named =
                names.and_then(|names| names.named((self.loaded.package, stage.modifier.as_str())));
            Ok(StreakStage {
                shots: stage.shots,
                modifier: named.ok_or_else(|| self.unknown(ModifierId::NAMES, &stage.modifier))?,
            })
        });
        let fall = data.fall.as_ref().map(|fall| {
            let names = self.modifiers.map(ModifierBook::names);
            let named =
                names.and_then(|names| names.named((self.loaded.package, fall.modifier.as_str())));
            Ok(StreakFall {
                modifier: named.ok_or_else(|| self.unknown(ModifierId::NAMES, &fall.modifier))?,
                hold: self.ticks(fall.ms).map_err(broken)?,
            })
        });
        let stages = stages.collect::<Result<Vec<_>, BookError>>()?;
        Ok(Streak {
            coast,
            stages: Stages::new(stages).map_err(broken)?,
            fall: fall.transpose()?,
        })
    }

    /// The rules of `data`'s fields that no case of a weapon holds, as each crosses two: a
    /// weapon's delivery is a projectile launched at a unit, a scatter of a delivery and a pattern
    /// aim a projectile of it that flies to a point, and an outer ring goes with an amount of its
    /// own
    /// (04-capabilities/combat.md, An attack may scatter; 04-capabilities/combat.md, One bonus
    /// scales both rings). `weapon` refuses the others where it builds the case each belongs to.
    fn rule(self, data: &AttackData) -> Result<(), CombatDataError> {
        let delivery = self.action.delivery.as_ref();
        let aim = delivery.map(|delivery| delivery.aim);
        if delivery.is_some() && !aim.is_some_and(DeliveryAim::is_at_unit) {
            Err(CombatDataError::Delivery)
        } else if (data.pattern.is_some() || data.scatter.is_some() && delivery.is_some())
            && !aim.is_some_and(DeliveryAim::flies_to_point)
        {
            Err(CombatDataError::Scatter)
        } else if data.pattern.is_some() && data.clip.is_none() {
            Err(CombatDataError::PatternClip)
        } else if delivery.is_some()
            && (data.suicide.is_some()
                || (data.splash.as_ref())
                    .is_some_and(|splash| splash.at_source || splash.spares_kin))
        {
            Err(CombatDataError::AtAttacker)
        } else if data.suicide.is_some_and(|suicide| suicide <= Num::ZERO) {
            Err(CombatDataError::Suicide)
        } else if data.damage.own().is_none()
            && data
                .splash
                .as_ref()
                .is_some_and(|splash| splash.outer.is_some())
        {
            Err(CombatDataError::OuterBesideStat)
        } else {
            Ok(())
        }
    }

    /// The value `at` gives at each of its action's ranks, from 1 to its last; the first error
    /// it gives at a rank.
    fn at_ranks<T>(
        self,
        at: impl Fn(Rank) -> Result<T, CombatDataError>,
    ) -> Result<PerRank<T>, BookError> {
        PerRank::try_new(self.action.ranks.len(), at)
            .map_err(|problem| self.loaded.at().rule(problem))
    }

    /// `ms` in ticks at the match's rate.
    fn ticks(self, ms: u64) -> Result<Ticks, CombatDataError> {
        Ok(self.tick_rate.ticks(ms).ok_or(TimeTooLarge)?)
    }

    fn stat(self, stat: &Stat) -> Result<StatId, BookError> {
        let Some(stats) = self.stats else {
            return Err(self.unknown(StatId::NAMES, stat));
        };
        stats.named_in(self.loaded.at(), stat)
    }

    fn tag(self, name: &DeclaredName) -> Result<Tag, BookError> {
        let tag = self.tags.named(name.as_str());
        tag.ok_or_else(|| self.unknown(Tag::NAMES, name))
    }

    /// The error of `name`, a name of kind `of` that the match does not have.
    fn unknown(self, of: NameKind, name: &(impl ToString + ?Sized)) -> BookError {
        self.loaded.at().unknown(UnknownName::new(of, name))
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use bevy_ecs::world::World;
    use campfire_actions::{ActionBook, ActionData, LoadedAction, RangeBonus};
    use campfire_common::DeclaredName;
    use campfire_declarations::ById;
    use campfire_declarations::internals::BookLoad;
    use campfire_names::MatchNames;
    use campfire_sim::MatchRate;
    use campfire_stats::{ModifierBook, StatBook};
    use campfire_values::{ActionId, DamageKind, DeathKind, PackageIndex};

    use crate::Combat;
    use crate::attack_data::AttackData;
    use crate::weapon::Weapon;
    use crate::weapon_names::WeaponNames;

    impl Combat {
        /// Resolves the weapon of `action`, which the action book of `world` loaded from `data` of
        /// the mode's package, into the match's weapon book and its range bonus into theirs, as the
        /// load resolves them.
        pub fn load_weapon(
            world: &mut World,
            action: ActionId,
            data: &ActionData,
            name: &DeclaredName,
        ) {
            let Some(attack) = data.section::<AttackData>() else {
                return;
            };
            let book = world.resource::<ActionBook>();
            let names = WeaponNames {
                loaded: LoadedAction {
                    package: PackageIndex::MODE,
                    name,
                    action,
                    data,
                },
                action: book.get(action).expect("the book loaded the action"),
                tick_rate: *world.resource::<MatchRate>(),
                stats: world.get_resource::<StatBook>(),
                kinds: world.resource::<MatchNames>().table::<DamageKind>(),
                deaths: world.resource::<MatchNames>().table::<DeathKind>(),
                tags: world.resource::<MatchNames>().tags(),
                modifiers: world.get_resource::<ModifierBook>(),
            };
            let weapon = names.weapon(attack).expect("a test's weapon resolves");
            let bonus = names.range_bonus(attack);
            if let Some(bonus) = bonus.expect("a test's range bonus resolves") {
                ById::<ActionId, RangeBonus>::amend(world, |_, book| book.set(action, bonus));
            }
            ById::<ActionId, Weapon>::amend(world, |_, book| book.set(action, weapon));
        }
    }
}
