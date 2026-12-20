// A float's rounding and its NaNs differ by target and by a thread's flags, so the sim computes
// in none (07-determinism-core.md, One step: an `i128`, rounded once).
#![warn(clippy::float_arithmetic)]
#![expect(
    clippy::type_complexity,
    reason = "a Bevy query names its data and its filters in one type"
)]

use bevy_ecs::schedule::{IntoScheduleConfigs, SystemSet};
use campfire_actions::{
    Action, ActionBook, ActionProgress, ActionSlots, ActionsSystems, RangeBonus, TurretMount,
};
use campfire_common::EnumAll;
use campfire_declarations::{
    ById, ClientForm, Declarations, InstallCx, Module, ModuleSystems, NameSets, ServerForm,
    SetPlace,
};
use campfire_deliveries::DeliverySystems;
use campfire_math::RngStream;
use campfire_players::Player;
use campfire_script::{ApiVersion, EventPhase, Status};
use campfire_sim::{Capability, SimSystems, SimTick};
use campfire_stats::{LifePool, ModifierAppliers, StatsSystems, TypePools};
use campfire_units::{
    BodyUnit, DamageHits, Dead, Deaths, Due, Life, SpawnPoint, UnitEntity, UnitGrid, UnitsSystems,
};
use campfire_values::{ActionId, DamageKind, DeathKind, UnitType};

use crate::attacks::choosing::Choosing;
use crate::attacks::hits::Hits;
use crate::attacks::starts::Starts;
use crate::attacks::striking::Striking;
use crate::combat_column::RowReads;
use crate::combat_event::{OnAttack, OnAttackHit, OnDamageTaken, OnKill, OnTakedown};
use crate::fired_units::FiredUnits;
use crate::held_hits::HeldHits;
use crate::next_damage::NextDamage;
use crate::part_hold::PartHold;
use crate::shot_end::ShotEnd;
use crate::splash_shot::SplashShot;
use crate::streak_shots::StreakShots;
use crate::turret::aiming::Aiming;
use crate::volley::{GoingOff, Volley};

mod ability_target_book;
mod armed;
mod armor;
mod armor_book;
mod assist_data;
mod assists;
mod assists_data;
mod attack_data;
mod attack_effect_data;
mod attacks;
mod barrel_turns;
mod barrels;
mod bonus_stats;
mod clip_shots;
mod combat_api;
mod combat_book;
mod combat_books;
mod combat_column;
mod combat_data;
mod combat_effect;
mod combat_event;
mod damage;
mod damage_effect_data;
mod damage_handle;
mod damage_pass;
mod damage_scale;
mod damage_scale_data;
mod death_action_data;
mod death_actions;
mod death_way_data;
mod death_way_id;
mod decay;
mod defense_data;
mod defense_scan;
mod defense_shots;
mod demise;
mod deploy;
mod deploy_data;
mod deployment;
mod detonate_effect_data;
mod disarm_effect_data;
mod dying;
mod error;
mod fired_units;
mod heal;
mod heal_effect_data;
mod heal_handle;
mod held_hits;
mod in_second_life;
mod kept;
mod kill_effect_data;
mod last_damage;
mod mine_data;
mod mine_spec;
mod mines;
mod mode_combat_data;
mod next_damage;
mod on_death;
mod on_death_data;
mod own_shot;
mod part_hold;
mod pass_queue;
mod per_rank;
mod player_attackers;
mod pulse_data;
mod pulse_spread;
mod pulse_times;
mod pulses;
mod recent_attack;
mod recent_attackers;
mod respawn;
mod respond_effect_data;
mod response_data;
mod response_limits;
mod responses;
mod second_life;
mod second_life_data;
mod shot_end;
mod shot_source;
mod shot_streak;
mod splash_scan;
mod splash_shot;
mod streak_shots;
mod swell;
mod swelling;
mod target_gains;
mod target_modifier_book;
mod target_modifier_data;
mod turret;
mod type_armor;
mod type_struck;
mod unanswered_deaths;
mod undying;
mod undying_data;
mod unit_offset;
mod volley;
mod weapon;
mod weapon_names;
mod weighers;
mod wielded;

pub use crate::ability_target_book::AbilityTargetBook;
pub use crate::armor::{Armor, ArmorId, ArmorShare};
pub use crate::armor_book::ArmorBook;
pub use crate::assist_data::AssistData;
pub use crate::assists::Assists;
pub use crate::assists_data::AssistsData;
pub use crate::attack_data::{
    AttackData, ClipData, ClipRefill, FallData, OuterData, PatternData, PitchData, PreAttackData,
    PreAttackEach, ScatterData, SplashData, StageData, StreakData, WeaponValue,
};
pub use crate::attack_effect_data::AttackEffectData;
pub use crate::attacks::Attacks;
pub use crate::barrel_turns::BarrelTurns;
pub use crate::barrels::Barrels;
pub use crate::barrels::barrels_data::{BarrelData, BarrelsData};
pub use crate::bonus_stats::{BonusData, BonusStats};
pub use crate::clip_shots::{ClipShots, HomeClip, HomeReload};
pub use crate::combat_api::CombatApi;
pub use crate::combat_book::CombatBook;
pub use crate::combat_column::CombatColumn;
pub use crate::combat_data::{CombatData, CombatPatch, TaggedArmorData};
pub use crate::damage::{Damage, DamageCause};
pub use crate::damage_effect_data::DamageEffectData;
pub use crate::damage_handle::DamageHandle;
pub use crate::damage_pass::{CalcDamage, CalcHeal, DamagePass};
pub use crate::damage_scale_data::DamageScaleData;
pub use crate::death_action_data::DeathActionData;
pub use crate::death_actions::DeathActions;
pub use crate::death_way_data::DeathWayData;
pub use crate::death_way_id::DeathWayId;
pub use crate::decay::Decay;
pub use crate::defense_data::DefenseData;
pub use crate::defense_shots::{DefenseShot, DefenseShots};
pub use crate::demise::{Demise, TakenWay};
pub use crate::deploy::Deploy;
pub use crate::deploy_data::DeployData;
pub use crate::deployment::Deployment;
pub use crate::detonate_effect_data::DetonateEffectData;
pub use crate::disarm_effect_data::DisarmEffectData;
pub use crate::dying::Dying;
pub use crate::error::{
    CombatDataError, CombatRefusal, DeathError, DefenseError, DeployError, DetonateError,
    MineError, PulseError, ResponseError, UndyingError,
};
pub use crate::heal::{Heal, HealCause};
pub use crate::heal_effect_data::HealEffectData;
pub use crate::heal_handle::HealHandle;
pub use crate::in_second_life::InSecondLife;
pub use crate::kept::Kept;
pub use crate::kill_effect_data::KillEffectData;
pub use crate::last_damage::LastDamage;
pub use crate::mine_data::MineData;
pub use crate::mine_spec::MineSpec;
pub use crate::mines::Mines;
pub use crate::mode_combat_data::{LeechData, ModeCombatData, ModeCombatPatch};
pub use crate::on_death::{DeathWay, OnDeath};
pub use crate::on_death_data::OnDeathData;
pub use crate::pass_queue::{PassEntry, PassQueue};
pub use crate::per_rank::PerRank;
pub use crate::player_attackers::PlayerAttackers;
pub use crate::pulse_data::{PulseData, SpreadData, SwellData};
pub use crate::pulse_spread::PulseSpread;
pub use crate::pulse_times::PulseTimes;
pub use crate::pulses::{Defense, Pulse, PulseAim, Pulses};
pub use crate::recent_attack::RecentAttack;
pub use crate::recent_attackers::RecentAttackers;
pub use crate::respawn::Respawn;
pub use crate::respond_effect_data::RespondEffectData;
pub use crate::response_data::ResponseData;
pub use crate::response_limits::ResponseLimits;
pub use crate::responses::{Response, Responses};
pub use crate::second_life::SecondLife;
pub use crate::second_life_data::SecondLifeData;
pub use crate::shot_source::ShotSource;
pub use crate::shot_streak::ShotStreak;
pub use crate::swell::{Swell, SwellShare};
pub use crate::swelling::Swelling;
pub use crate::target_gains::TargetGains;
pub use crate::target_modifier_book::{TargetModifier, TargetModifierBook};
pub use crate::target_modifier_data::TargetModifierData;
pub use crate::turret::Turret;
pub use crate::turret::turret_aim::TurretAim;
pub use crate::turret::turret_data::{TurretData, TurretPatch, TurretPitchData, TurretSweepData};
pub use crate::type_armor::{TaggedArmor, TypeArmor};
pub use crate::type_struck::TypeStruck;
pub use crate::unanswered_deaths::{DeathCall, OnUnitDeath, UnansweredDeaths};
pub use crate::undying::Undying;
pub use crate::undying_data::UndyingData;
pub use crate::unit_offset::UnitOffset;
pub use crate::weapon::{
    ClipRule, OuterRing, Pattern, PeriodAsk, Pitch, PreAttackRule, Rate, Scatter, Splash, Streak,
    Weapon, WeaponDamage, WeaponDelivery,
};
pub use crate::weighers::{Weigh, Weighers};

/// The random stream an attack's roll draws from, for its attacker in its tick.
pub const ROLL_STREAM: RngStream = RngStream::new("combat.roll");

/// The random stream an attack's scatter draws from, for its attacker in its tick
/// (04-capabilities/combat.md, An attack may scatter).
pub const SCATTER_STREAM: RngStream = RngStream::new("combat.scatter");

/// The random stream an attack's period draws from, for its attacker in its tick, of a weapon of
/// a most period (09-zero-hour.md, The Scud Storm is an attack its power orders).
pub const PERIOD_STREAM: RngStream = RngStream::new("combat.period");

/// The random stream an attack's pattern draws its place from, for its attacker in its tick
/// (09-zero-hour.md, The Scud Storm is an attack its power orders).
pub const PATTERN_STREAM: RngStream = RngStream::new("combat.pattern");

/// The `combat` capability: teams, the life pool, attacks, damage and deaths.
#[derive(Debug)]
pub struct Combat;

/// Combat's steps.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash, EnumAll)]
pub enum CombatSystems {
    /// Dead units whose respawn is due come back, before any input of the tick can reach
    /// them.
    Respawn,
    /// The streaks whose coast ended lose their stage, and the units whose streak changed, or
    /// that lived again, push their grants, before the grant pass of Inputs.
    StreakAtInputs,
    /// Then those whose target gains changed.
    GainsAtInputs,
    /// Then, after the orders, those whose assist began or ended.
    AssistAtInputs,
    /// Before the chase: each attacker chooses its weapon against its attack target.
    Choose,
    /// Attacks start, and targets that are gone are dropped.
    Attack,
    /// After the projectiles fly and before areas trigger: the hits of the attacks'
    /// projectiles queue their damage.
    Hits,
    /// The attacks going off pay the toggles that cost an attack.
    Pay,
    /// Windups that end strike, or fire, each with its roll drawn.
    Strike,
    /// The tick's damage is dealt.
    Damage,
    /// The units whose streak changed as they struck push their grants, before the grant pass of
    /// Resolve.
    StreakAtResolve,
    /// Then those whose target gains changed.
    GainsAtResolve,
    /// Then those whose assist began or ended.
    AssistAtResolve,
    /// Units at zero life die.
    Die,
    /// Once the dead died, each unit in its second life and each unit between its unpack and the
    /// end of its pack holds its type's modifier, before stats hold the tick's.
    TypeHolds,
    /// Then the tick's dead run their types' death actions, whose effects the tick applies after
    /// them, as it does a cast's.
    DeathActions,
    /// The dead whose type despawns go, after the Mode stage saw them, and those whose type kept
    /// them go as their time ends.
    Despawn,
}

impl ModuleSystems for CombatSystems {
    const ALL: &'static [Self] = &Self::ALL;

    fn place(self) -> SetPlace {
        match self {
            // Before the steps that start the tick, which so find the units that live again, as
            // navigation finds the static bodies.
            Self::Respawn => SetPlace::stage(SimSystems::Inputs).before(UnitsSystems::Begin),
            Self::StreakAtInputs => SetPlace::stage(SimSystems::Inputs)
                .after(UnitsSystems::Begin)
                .before(ActionsSystems::HoldAtInputs),
            Self::GainsAtInputs => SetPlace::stage(SimSystems::Inputs)
                .after(Self::StreakAtInputs)
                .before(ActionsSystems::HoldAtInputs),
            Self::AssistAtInputs => SetPlace::stage(SimSystems::Inputs)
                .after(Self::GainsAtInputs)
                .after(ActionsSystems::Order)
                .before(ActionsSystems::HoldAtInputs),
            Self::Choose => SetPlace::stage(SimSystems::Act).before(ActionsSystems::Chase),
            Self::Attack => SetPlace::at(ActionsSystems::WindUp),
            Self::Hits => SetPlace::at(ActionsSystems::Hit),
            Self::Pay => SetPlace::at(ActionsSystems::Pay),
            Self::Strike => SetPlace::at(ActionsSystems::Strike),
            // The timed deaths die after the damage, which clears the tick's deaths, and before
            // the deaths are found.
            Self::Damage => SetPlace::stage(SimSystems::Resolve)
                .before(ActionsSystems::Resolve)
                .before(UnitsSystems::Expire),
            Self::StreakAtResolve => SetPlace::at(ActionsSystems::Resolve),
            Self::GainsAtResolve => {
                SetPlace::at(ActionsSystems::Resolve).after(Self::StreakAtResolve)
            }
            Self::AssistAtResolve => {
                SetPlace::at(ActionsSystems::Resolve).after(Self::GainsAtResolve)
            }
            Self::Die => (SetPlace::stage(SimSystems::Resolve).after(StatsSystems::GrantAtResolve))
                .after(UnitsSystems::Expire)
                .before(StatsSystems::ClearDead),
            Self::TypeHolds => (SetPlace::stage(SimSystems::Resolve).after(Self::Die))
                .before(StatsSystems::ClearDead),
            Self::DeathActions => (SetPlace::stage(SimSystems::Resolve).after(Self::TypeHolds))
                .before(StatsSystems::ClearDead)
                .before(DeliverySystems::AfterDeaths),
            Self::Despawn => SetPlace::stage(SimSystems::Vision).after(UnitsSystems::Leave),
        }
    }
}

impl Module for Combat {
    const CAPABILITY: Option<Capability> = Some(Capability::Combat);
    const NEEDS: &'static [Capability] = &[Capability::Stats];
    const USES: &'static [Capability] = &[Capability::Vision];
    type Systems = CombatSystems;

    fn declare<D: Declarations>(d: &mut D) {
        d.removals::<Dead>();
        d.scratch::<Due<GoingOff>>();
        d.scratch::<Due<SplashShot>>();
        d.scratch::<Due<ShotEnd>>();
        d.section::<CombatData>();
        d.section::<TurretData>();
        d.section::<ModeCombatData>();
        d.extend::<NameSets>(ModeCombatData::armor_names);
        d.component::<TurretAim>();
        d.timed::<TurretAim>();
        d.book::<ById<UnitType, Turret>>(Turret::book);
        d.book::<ById<UnitType, TurretMount>>(Turret::mounts);
        d.observer(Aiming::revived);
        d.part::<BodyUnit, TurretAim>(|at| at.of_type::<Turret>().map(TurretAim::rest));
        d.section::<BarrelsData>();
        d.section::<SecondLifeData>();
        d.section::<UndyingData>();
        d.book::<ById<UnitType, Barrels>>(Barrels::book);
        d.component::<BarrelTurns>();
        // A unit with slots turns the barrels of its weapons on a server, which alone launches;
        // a client never holds it.
        d.server_part::<ActionSlots, BarrelTurns>();
        d.component::<Kept>();
        d.component::<Life>();
        d.component::<RecentAttackers>();
        d.component::<PlayerAttackers>();
        d.part::<Player, PlayerAttackers>(|_| Some(PlayerAttackers::default()));
        d.component::<ClipShots>();
        // A unit with slots counts the shots of its weapons with a clip, from its spawn or a
        // grant of slots on; a client receives its own units' counts, as it predicts them.
        d.server_part::<ActionSlots, ClipShots>();
        d.component::<ShotStreak>();
        // A unit with slots counts its streak on a server, as a script may grant it a streak
        // weapon; a client never holds it.
        d.server_part::<ActionSlots, ShotStreak>();
        d.timed::<ShotStreak>();
        d.scratch::<StreakShots>();
        d.component::<TargetGains>();
        // And it holds what its last target's tags gave it, which a client never holds.
        d.server_part::<ActionSlots, TargetGains>();
        d.book::<TargetModifierBook>(TargetModifierBook::build);
        d.book::<ById<UnitType, Assists>>(Assists::book);
        d.extend::<ModifierAppliers>(Assists::applied_ways);
        d.extend::<ModifierAppliers>(AttackEffectData::applied_ways);
        d.book::<AbilityTargetBook>(AbilityTargetBook::build);
        d.scratch::<FiredUnits>();
        d.component::<Respawn>();
        d.timed::<Respawn>();
        d.state::<BodyUnit, Respawn>();
        d.component::<Decay>();
        d.timed::<Decay>();
        d.state::<BodyUnit, Decay>();
        d.component::<Demise>();
        d.state::<BodyUnit, Demise>();
        d.scratch::<PassQueue>();
        d.scratch::<Volley>();
        d.resource::<NextDamage>();
        d.resource::<HeldHits>();
        d.observer(HeldHits::drop_died);
        d.report::<Deaths>();
        d.report::<DamageHits>();
        d.resource::<UnansweredDeaths>();
        d.mode_events::<UnansweredDeaths>(EventPhase::Losses);
        d.calls::<Weighers>();
        d.names::<DamageKind>(Self::damage_kinds);
        d.names::<DeathKind>(Self::death_kinds);
        d.fact::<LifePool>(Self::life_pool);
        d.book::<CombatBook>(CombatBook::build);
        d.listed::<AttackData>();
        d.book::<ById<ActionId, Weapon>>(Weapon::book);
        d.book::<ById<ActionId, RangeBonus>>(Self::range_bonuses);
        d.extend::<ModifierAppliers>(ShotStreak::applied_ways);
        d.extend::<ModifierAppliers>(ModeCombatData::applied_ways);
        d.extend::<ModifierAppliers>(Responses::applied_ways);
        d.extend::<ModifierAppliers>(TypeStruck::applied_ways);
        d.rule(Self::rule);
        d.rule(Self::attacks_rule);
        d.listed::<DeathActionData>();
        d.book::<ById<UnitType, DeathActions>>(DeathActions::book);
        d.rule(Self::deaths_rule);
        d.listed::<DamageEffectData>();
        d.listed::<AttackEffectData>();
        d.listed::<DetonateEffectData>();
        d.listed::<DisarmEffectData>();
        d.listed::<RespondEffectData>();
        d.listed::<KillEffectData>();
        d.rule(DetonateEffectData::rule);
        d.listed::<HealEffectData>();
        d.require::<Respawn, Dead>();
        d.require::<Decay, Dead>();
        d.require::<Demise, Dead>();
        d.require::<Respawn, SpawnPoint>();
        d.column::<CombatColumn, RowReads>(CombatColumn::fill_row);
        d.api(CombatApi::register);
        d.hook::<OnAttack>(Status::Runs(ApiVersion::FIRST));
        d.hook::<OnUnitDeath>(Status::Runs(ApiVersion::FIRST));
        d.hook::<OnAttackHit>(Status::Runs(ApiVersion::FIRST));
        d.hook::<OnDamageTaken>(Status::Runs(ApiVersion::FIRST));
        d.hook::<OnKill>(Status::Runs(ApiVersion::FIRST));
        d.hook::<OnTakedown>(Status::Runs(ApiVersion::FIRST));
        d.hook::<CalcDamage>(Status::Runs(ApiVersion::FIRST));
        d.hook::<CalcHeal>(Status::Runs(ApiVersion::FIRST));
        d.book::<ById<UnitType, Life>>(TypePools::lives);
        d.book::<ById<UnitType, OnDeath>>(OnDeath::book);
        d.book::<ArmorBook>(ArmorBook::build);
        d.book::<ById<UnitType, SecondLife>>(SecondLife::book);
        d.book::<ById<UnitType, Undying>>(Undying::book);
        d.component::<InSecondLife>();
        // A unit of a type of life takes it as it spawns, a projectile's too, so an attack
        // reaches it (04-capabilities/actions.md, A projectile type may have life).
        d.part::<UnitEntity, Life>(|at| at.of_type::<Life>().copied());
        d.book::<ById<UnitType, Pulses>>(Pulses::book);
        d.component::<PulseTimes>();
        d.timed::<PulseTimes>();
        d.observer(PulseTimes::revived);
        d.observer(PulseTimes::finished);
        // A unit of a type of pulses fires them from its spawn on, on a server, as the tick it
        // spawns in counts their delays.
        d.part::<BodyUnit, PulseTimes>(|at| {
            let now = at.world().get_resource::<SimTick>()?.start();
            at.of_type::<Pulses>()
                .map(|pulses| PulseTimes::start(pulses, now))
        });
        // And a unit of a type of a swelling pulse its swell's clock, which every client draws its
        // width by (04-capabilities/combat.md, A pulse may swell).
        d.component::<Swelling>();
        d.observer(Swelling::lived);
        d.part::<BodyUnit, Swelling>(|at| {
            let now = at.world().get_resource::<SimTick>()?.start();
            let pulse = at.of_type::<Pulses>()?.swelling()?;
            Some(Swelling::start(now.after(pulse.delay)))
        });
        // And a unit of a type of defenses holds their last shots, which its clients draw.
        d.component::<DefenseShots>();
        d.part::<BodyUnit, DefenseShots>(|at| {
            let defenses = at.of_type::<Pulses>()?.defenses().count();
            (defenses > 0).then(|| DefenseShots::new(defenses))
        });
        d.book::<ById<UnitType, MineSpec>>(MineSpec::book);
        d.component::<Mines>();
        // A unit of a type of a mine holds its mines, from its spawn on, on a server.
        d.part::<BodyUnit, Mines>(|at| at.of_type::<MineSpec>().map(Mines::full));
        d.book::<ById<UnitType, Responses>>(Responses::book);
        d.book::<ById<UnitType, TypeStruck>>(TypeStruck::book);
        d.book::<ById<UnitType, Deploy>>(Deploy::book);
        d.extend::<ModifierAppliers>(Deploy::applied_ways);
        d.component::<Deployment>();
        d.timed::<Deployment>();
        // A unit of a type that deploys stands packed from its spawn on.
        d.part::<BodyUnit, Deployment>(|at| at.of_type::<Deploy>().map(|_| Deployment::Packed));
        d.component::<ResponseLimits>();
        d.part::<BodyUnit, ResponseLimits>(|at| {
            at.of_type::<Responses>().map(ResponseLimits::start)
        });
        // A unit that can die keeps who struck it, for its death's assisters.
        d.part::<BodyUnit, RecentAttackers>(|at| {
            at.of_type::<OnDeath>().map(|_| RecentAttackers::default())
        });
    }

    /// Adds combat to a match: in Inputs, dead units whose respawn is due come back; in Act, each
    /// attacker chooses its weapon, and attacks in range start once ready; in DamageHit, windups
    /// that end strike, or fire when ranged and the match has projectiles; in Resolve, the tick's
    /// damage is dealt, and each mine's life gives its mines, then units at zero life die, each
    /// with its killer and assisters, and run their types' death actions; in Vision, the dead whose
    /// type despawns go, after the Mode stage saw them. A streak weapon's shot counts in its unit's
    /// streak, whose stage's modifier its unit holds, the stage ending in Inputs past its coast;
    /// each shot sets its unit's target gains, whose modifiers its unit holds. A unit's hits,
    /// damage, death and despawn, its attackers, its toggles' pay, its streak and its target gains
    /// are the server's: a predicting client deals no damage, as its pools and its deaths come from
    /// the server, despawns no unit, forgets no attacker it never held, pays no toggle and counts
    /// no streak; it predicts a respawn that is due. The server gives each shot of a weapon of
    /// barrels its launch once it struck, and sets off each mine at the units that touch it after
    /// the strikes. The turrets' aim, the slow weapons' hits, the pay of toggles that cost an
    /// attack, the barrels, the mines, the streaks and the target gains install only in a match
    /// whose books have them, and so do the death actions (02-engine-core.md, Books before the
    /// install).
    fn install(cx: &mut InstallCx<'_, Self::Systems>) {
        let turrets = cx
            .book::<ById<UnitType, Turret>>()
            .is_some_and(|turrets| !turrets.is_empty());
        let slow = cx
            .book::<ById<ActionId, Weapon>>()
            .is_some_and(|weapons| weapons.values().any(Weapon::is_slow));
        let direct_splash = cx.book::<ById<ActionId, Weapon>>().is_some_and(|weapons| {
            weapons
                .values()
                .any(|weapon| weapon.splash().is_some() && !weapon.fires_projectile())
        });
        let ends = cx
            .book::<ById<ActionId, Weapon>>()
            .is_some_and(|weapons| weapons.values().any(|weapon| weapon.ends));
        let pulses = cx
            .book::<ById<UnitType, Pulses>>()
            .is_some_and(|pulses| !pulses.is_empty());
        let mine_specs = cx.book::<ById<UnitType, MineSpec>>();
        let mines = mine_specs.is_some_and(|mines| !mines.is_empty());
        let drains =
            mine_specs.is_some_and(|mines| mines.iter().any(|(_, mine)| mine.drain.is_some()));
        let barrels = cx
            .book::<ById<UnitType, Barrels>>()
            .is_some_and(|barrels| !barrels.is_empty());
        let streaks = cx
            .book::<ById<ActionId, Weapon>>()
            .is_some_and(|weapons| weapons.values().any(|weapon| weapon.streak.is_some()));
        let target_gains = cx
            .book::<TargetModifierBook>()
            .is_some_and(|targets| !targets.is_empty());
        let assists = cx
            .book::<ById<UnitType, Assists>>()
            .is_some_and(|assists| !assists.is_empty());
        let given = cx
            .book::<AbilityTargetBook>()
            .is_some_and(|given| !given.is_empty());
        let actions = cx.book::<ActionBook>();
        let toggles = actions.is_some_and(|book| book.iter().any(Action::toggles_per_attack));
        let deaths = cx
            .book::<ById<UnitType, DeathActions>>()
            .is_some_and(|deaths| !deaths.is_empty());
        let deploys = cx
            .book::<ById<UnitType, Deploy>>()
            .is_some_and(|deploys| !deploys.is_empty());
        if turrets {
            cx.by_role(
                CombatSystems::Attack,
                Aiming::aim::<ServerForm>.before(Starts::start_attacks::<ServerForm>),
                Aiming::aim::<ClientForm>.before(Starts::start_attacks::<ClientForm>),
            );
        }
        cx.by_role(
            CombatSystems::Choose,
            Choosing::choose_weapons::<ServerForm>,
            Choosing::choose_weapons::<ClientForm>,
        );
        cx.by_role(
            CombatSystems::Attack,
            Starts::start_attacks::<ServerForm>,
            Starts::start_attacks::<ClientForm>,
        );
        cx.add(CombatSystems::Respawn, Dying::respawn);
        // A slow weapon's hits land, a splash's as it reads the grid, before the deliveries', as
        // a detonation's, whose weapon splashes at once (04-capabilities/combat.md, A detonation
        // is an effect).
        if slow || direct_splash {
            cx.server(
                CombatSystems::Hits,
                UnitGrid::before_reading((Hits::land_held, Hits::take_hits).chain()),
            );
        } else {
            cx.server(
                CombatSystems::Hits,
                UnitGrid::before_reading(Hits::take_hits),
            );
        }
        // A mine's life falls or rises as the tick's damage and heals are dealt.
        if mines {
            cx.server(
                CombatSystems::Damage,
                (DamagePass::run, Mines::fall).chain(),
            );
        } else {
            cx.server(CombatSystems::Damage, DamagePass::run);
        }
        // The tick's shots of no projectile end where they struck before the damage is dealt, as
        // a projectile's end runs before its damage.
        if ends {
            cx.scripted(CombatSystems::Damage, ShotEnd::run.before(DamagePass::run));
        }
        cx.server(CombatSystems::Die, Dying::die);
        if deaths {
            cx.server(CombatSystems::DeathActions, DeathActions::run);
        }
        cx.add(CombatSystems::TypeHolds, InSecondLife::hold);
        if deploys {
            cx.by_role(
                CombatSystems::Attack,
                Deployment::advance
                    .before(Aiming::aim::<ServerForm>)
                    .before(Starts::start_attacks::<ServerForm>),
                Deployment::advance
                    .before(Aiming::aim::<ClientForm>)
                    .before(Starts::start_attacks::<ClientForm>),
            );
            cx.add(
                CombatSystems::TypeHolds,
                Deployment::hold.after(InSecondLife::hold),
            );
        }
        cx.add(CombatSystems::Pay, Volley::collect);
        cx.by_role(
            CombatSystems::Strike,
            (
                (Attacks::collect_attacks, Attacks::attack_events)
                    .chain()
                    .run_if(Volley::any),
                Striking::strike::<ServerForm>,
                Striking::record_fire,
            )
                .chain(),
            Striking::strike::<ClientForm>,
        );
        if toggles {
            cx.server(
                CombatSystems::Pay,
                Striking::pay_attack_toggles.after(Volley::collect),
            );
        }
        cx.server(
            CombatSystems::Respawn,
            Dying::forget_attackers.before(Dying::respawn),
        );
        cx.server(CombatSystems::Despawn, Dying::decay);
        // A pulse's or a mine's splash goes off as an attack's of no projectile, in the strike's
        // tick, after the pulses fire, whose defenses scan the grid, and the mines' touchers set
        // them off: as no unit moves between them, a refresh before each finds the grid current.
        let strike = Striking::strike::<ServerForm>;
        if pulses {
            cx.server(
                CombatSystems::Strike,
                UnitGrid::before_reading(PulseTimes::fire).after(strike),
            );
        }
        // An orphan's drain ditches the mines it takes before a toucher sets one off.
        if drains {
            cx.server(
                CombatSystems::Strike,
                UnitGrid::before_reading((Mines::drain, Mines::touch).chain())
                    .after(strike)
                    .after(PulseTimes::fire),
            );
        } else if mines {
            cx.server(
                CombatSystems::Strike,
                UnitGrid::before_reading(Mines::touch)
                    .after(strike)
                    .after(PulseTimes::fire),
            );
        }
        if direct_splash {
            cx.server(
                CombatSystems::Strike,
                UnitGrid::before_reading(Hits::splash_struck)
                    .after(strike)
                    .after(PulseTimes::fire)
                    .after(Mines::touch),
            );
        }
        if barrels {
            cx.server(
                CombatSystems::Strike,
                BarrelTurns::launch.after(Striking::strike::<ServerForm>),
            );
        }
        if streaks {
            cx.server(CombatSystems::Strike, ShotStreak::count.after(strike));
        }
        if target_gains {
            cx.server(
                CombatSystems::Strike,
                TargetGains::gain
                    .after(strike)
                    .before(Striking::record_fire),
            );
        }
        // Each part's grants push in its own set, so the parts push in one order every run.
        if streaks {
            cx.server(
                CombatSystems::StreakAtInputs,
                (ShotStreak::coast, ShotStreak::want).chain(),
            );
            cx.server(CombatSystems::StreakAtResolve, ShotStreak::want);
        }
        if target_gains {
            cx.server(CombatSystems::GainsAtInputs, TargetGains::want);
            cx.server(CombatSystems::GainsAtResolve, TargetGains::want);
        }
        if assists || given {
            cx.server(
                CombatSystems::Strike,
                Assists::count_shots
                    .after(strike)
                    .after(PulseTimes::fire)
                    .after(Hits::splash_struck)
                    .before(Striking::record_fire),
            );
        }
        if assists {
            cx.server(
                CombatSystems::Strike,
                UnitGrid::before_reading(Assists::call)
                    .after(Assists::count_shots)
                    .before(Striking::record_fire),
            );
        }
        if assists || given {
            cx.server(CombatSystems::AssistAtInputs, ActionProgress::want);
            cx.server(CombatSystems::AssistAtResolve, ActionProgress::want);
        }
    }
}

#[cfg(feature = "internals")]
pub mod internals {
    pub use crate::armed::internals::{Armed, Arms};
    pub use crate::attacks::internals::Attack;
    pub use crate::weapon::internals::TestWeapon;
}
