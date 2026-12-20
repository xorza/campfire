use campfire_common::DeclaredName;
use campfire_values::{AnyOf, FilterData, FilterTag, RelationSet, Stat, TagFilterData};

use crate::zero_hour::format::ini::battle_plan::BattlePlan;
use crate::zero_hour::format::ini::object_ini::ini_crush::IniCrush;
use crate::zero_hour::format::ini::object_ini::ini_die_mux::IniDieMux;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::ini_status_test::ObjectStatus;
use crate::zero_hour::format::ini::object_ini::object_kinds::{KindMask, ObjectKind, ObjectKinds};
use crate::zero_hour::format::ini::object_ini::set_condition::{SetCondition, SetKind};
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;
use crate::zero_hour::format::map::mood::Mood;

/// The mode's bots, and its option of the money each player starts with, by their names: the
/// skirmish AI at each of its levels, and the builder and the attacker the Zero Hour check plays.
pub(crate) const LEVELS: [&str; 3] = ["easy", "medium", "hard"];
pub(crate) const BUILDER: &str = "builder";
pub(crate) const ATTACKER: &str = "attacker";
pub(crate) const START_MONEY: &str = "start_money";

/// The mode's option of the level of difficulty a map's scripts run at.
pub(crate) const DIFFICULTY: &str = "difficulty";

/// The names the import's stages write that the rules package beside the mode declares,
/// `source/packages/zero-hour/data/rules.toml`, each checked once as the import's rules are
/// read, and the filters the stages write, made of them: a stage takes a name, never its text.
/// The rules package's test checks that it declares each.
#[derive(Debug, Clone)]
pub(crate) struct RulesNames {
    /// The player resource every cost is in.
    pub(crate) money: DeclaredName,
    /// The mode's pool of life, and its stat of the most life.
    pub(crate) life: DeclaredName,
    pub(crate) life_stat: Stat,
    /// The stat a stage of continuous fire adds to.
    pub(crate) rate_of_fire: Stat,
    /// The stats a level of veterancy adds to every weapon's damage and rate of fire
    /// (04-capabilities/combat.md, A weapon's bonus is a sum of stats).
    pub(crate) veterancy_damage: Stat,
    pub(crate) veterancy_rate: Stat,
    /// The stat a map's difficulty adds to every weapon's rate of fire (campaign.md, A difficulty's
    /// bonuses are a player's modifier).
    pub(crate) solo_rate: Stat,
    /// The stats a garrison's modifier adds to its riders' weapons' range and damage, and the
    /// modifier, which the import gives of `GameData.ini`'s `GARRISONED` bonuses
    /// (04-capabilities/combat.md, A container's modifier holds on its riders).
    pub(crate) garrison_range: Stat,
    pub(crate) garrison_damage: Stat,
    pub(crate) garrisoned: DeclaredName,
    /// The stat a propaganda tower's heal adds to every weapon's rate of fire, and the share of its
    /// most life a unit regains a second, which the heal adds to
    /// (09-zero-hour.md, A propaganda tower is an aura).
    pub(crate) propaganda_rate: Stat,
    pub(crate) life_regen_share: Stat,
    /// What a horde, Nationalism and Fanaticism add to a weapon's rate of fire, one stat as a
    /// weapon sums their bonuses (09-zero-hour.md, The horde's bonuses are one stat).
    pub(crate) horde_rate: Stat,
    /// The stat that scales the experience a unit gains on the veterancy track, which an
    /// `ExperienceScalarUpgrade` adds to (04-capabilities/progression.md, A track may scale its
    /// gains).
    pub(crate) xp_scale: Stat,
    /// The tag of a unit a designator marked, the stat a shot at such a unit adds to its
    /// shooter's rate of fire, and the modifier the shooter holds for it
    /// (09-zero-hour.md, A designator marks its target).
    pub(crate) designated: DeclaredName,
    pub(crate) designated_rate: Stat,
    pub(crate) target_designated: DeclaredName,
    /// The life a unit regains a second, which a heal of a module adds to, the heal of a base's
    /// building, and the modifier a damage gives the unit it takes life of, which keeps that heal
    /// off (04-capabilities/stats.md, A heal over time is regen; 04-capabilities/combat.md, A
    /// struck unit holds a modifier for a time).
    pub(crate) life_regen: Stat,
    pub(crate) base_regen: DeclaredName,
    pub(crate) struck: DeclaredName,
    /// The stat of the power a unit gives above 0 and takes below, its object's `EnergyProduction`,
    /// the tag of an object of `KindOf = POWERED`, and the modifier a short player holds, which
    /// disables its units of that tag (09-zero-hour.md, A disabled unit is the rules package's).
    pub(crate) power: Stat,
    pub(crate) powered: DeclaredName,
    pub(crate) underpowered: DeclaredName,
    /// The tag of a disabled unit, which the shortage's modifier gives its powered units.
    pub(crate) disabled: DeclaredName,
    /// The tag of a type that counts for a multiplayer victory (09-zero-hour.md, Defeat by the
    /// last building that counts).
    pub(crate) counts_for_victory: DeclaredName,
    /// The tags of a structure, a wall, a base defense, a tech building's base defense, infantry, a
    /// vehicle and an aircraft, of the objects' `KindOf` and `FenceWidth`.
    pub(crate) structure: DeclaredName,
    pub(crate) wall: DeclaredName,
    pub(crate) base_defense: DeclaredName,
    pub(crate) tech_base_defense: DeclaredName,
    pub(crate) infantry: DeclaredName,
    pub(crate) vehicle: DeclaredName,
    pub(crate) aircraft: DeclaredName,
    /// The tags of a huge vehicle and of one no garrison takes, which a container refuses
    /// (04-capabilities/interaction.md, A container says who rides).
    pub(crate) huge_vehicle: DeclaredName,
    pub(crate) no_garrison: DeclaredName,
    /// The tag of a garrison a missile's garrison kill clears
    /// (04-capabilities/interaction.md, A hit may clear a container).
    pub(crate) clearable: DeclaredName,
    /// The tag of a tunnel of its player's network, a structure of a `TunnelContain`
    /// (09-zero-hour.md, A tunnel guard waits inside).
    pub(crate) tunnel: DeclaredName,
    /// The tags of a dozer, a harvester, a hero, a unit select all passes over and a command
    /// center, of the objects' `KindOf`, which the selection's keys take by
    /// (09-zero-hour.md, The import tags what the keys select).
    pub(crate) dozer: DeclaredName,
    pub(crate) harvester: DeclaredName,
    pub(crate) hero: DeclaredName,
    pub(crate) ignores_select_all: DeclaredName,
    pub(crate) command_center: DeclaredName,
    /// The tags of a salvager, a weapon salvager and an armor salvager, of `KindOf = SALVAGER`,
    /// `WEAPON_SALVAGER` and `ARMOR_SALVAGER`, and of a trainable type, of `IsTrainable`, which a
    /// salvage crate's drop and its cases test (09-zero-hour.md, A science a crate tests is a tag).
    pub(crate) salvager: DeclaredName,
    pub(crate) weapon_salvager: DeclaredName,
    pub(crate) armor_salvager: DeclaredName,
    /// The tags of a structure a capture takes from the neutrals, of `KindOf = CAPTURABLE`, and of
    /// one no capture takes, of `IMMUNE_TO_CAPTURE`; and what a capture targets
    /// (09-zero-hour.md, The import takes what a capture may target by tags).
    pub(crate) capturable: DeclaredName,
    pub(crate) immune_to_capture: DeclaredName,
    pub(crate) captured: [FilterData; 2],
    /// The tags of an object that makes money, of `KindOf = CASH_GENERATOR`, and of a faction's
    /// tech building, of `FS_TECHNOLOGY`; the modifier a hack disables its target by, of the tag
    /// `disabled`; and what a building's hack, a vehicle's hack and a steal of cash target
    /// (09-zero-hour.md, A hack disables for its time).
    pub(crate) cash_generator: DeclaredName,
    pub(crate) tech_building: DeclaredName,
    pub(crate) hacked: DeclaredName,
    pub(crate) hacked_structures: [FilterData; 2],
    pub(crate) hacked_vehicles: FilterData,
    /// What a crippled warehouse kills in its dock, a gatherer of no airborne locomotor, as
    /// `SupplyWarehouseDockUpdate::setDockCrippled` spares an aircraft.
    pub(crate) crippled_docker: FilterData,
    /// Where a gatherer with nowhere to go regroups, in order: its player's cash generator, else
    /// its command center, else its structure, as `RegroupingState::onEnter` looks for them.
    pub(crate) regroup: [FilterData; 3],
    pub(crate) robbed: FilterData,
    /// What a cash hack takes money of, an enemy's cash generating structure, as
    /// `ActionManager::canDoSpecialPowerAtObject` tests it (09-zero-hour.md, A cash hack is a
    /// steal).
    pub(crate) cash_hacked: FilterData,
    /// What a laser lock targets, an enemy vehicle (09-zero-hour.md, A laser lock is
    /// an assist of the unit's own).
    pub(crate) laser_locked: FilterData,
    /// What a disguise takes the look of, a vehicle of any side that is no aircraft, no boat and no
    /// cliff jumper, as `canDoSpecialPowerAtObject` tests it (04-capabilities/vision.md, A disguise
    /// is a look and a pass).
    pub(crate) disguised: FilterData,
    /// The engine's tag of a building under construction or sold, which a sabotage passes over,
    /// and of a container that holds riders, which a hijack passes over in a transport.
    pub(crate) constructing: DeclaredName,
    pub(crate) holding: DeclaredName,
    /// The tag and the modifier of a train's engine a script holds at its stations (campaign.md, A
    /// held train is a modifier), and those of a train's car whose riders a script lets out on its
    /// left and on its right (campaign.md, A car's side is a modifier).
    pub(crate) train_held: DeclaredName,
    pub(crate) evacuates: [DeclaredName; 2],
    /// The tag of a vehicle whose pilot a shot killed, which infantry crews
    /// (09-zero-hour.md, A pilot's death leaves its vehicle to any infantry).
    pub(crate) unmanned: DeclaredName,
    /// The tag and the modifier of no end of a vehicle a hijacker took, which no hijacker takes
    /// again and whose death ejects no pilot (09-zero-hour.md, A hijack marks its vehicle).
    pub(crate) hijacked: DeclaredName,
    /// The tag and the modifier of a unit between its unpack and the end of its pack, whose tag
    /// blocks moving (09-zero-hour.md, The Nuke Cannon deploys).
    pub(crate) deployed: DeclaredName,
    /// The battle plans' names (09-zero-hour.md, A plan's bonuses are its player's
    /// modifier): the tag of a member, which a plan's player modifier holds on; the tags of a
    /// center whose plan stands and whose plan is under way, and of each plan, by its place; the
    /// stats its weapon bonuses add to every weapon's damage, range and rate of fire, each named
    /// only when a plan changes it; and the stats that scale the damage a unit takes and its sight
    /// (04-capabilities/combat.md, A stat scales the damage a unit takes;
    /// 04-capabilities/vision.md, A stat scales a unit's sight).
    pub(crate) plan_member: DeclaredName,
    pub(crate) plan_active: DeclaredName,
    pub(crate) plan_changing: DeclaredName,
    pub(crate) plans: [DeclaredName; BattlePlan::ALL.len()],
    pub(crate) plan_damage: Stat,
    pub(crate) plan_range: Stat,
    pub(crate) plan_rate: Stat,
    /// The stat Frenzy's modifiers add to every weapon's damage, of `GameData.ini`'s
    /// `FRENZY_ONE`, `FRENZY_TWO` and `FRENZY_THREE` bonuses (09-zero-hour.md, A frenzy is an
    /// area's timed modifier).
    pub(crate) frenzy_damage: Stat,
    pub(crate) damage_taken: Stat,
    pub(crate) sight_scale: Stat,
    /// The engine's stat of the share a player pays over a cost, which a `CostModifierUpgrade`'s
    /// player modifier adds to (04-capabilities/production.md, A player's modifiers may change its
    /// prices).
    pub(crate) cost_scale: Stat,
    /// The stat whose whole part a gatherer's player gains beside each delivery, which a gatherer's
    /// boost adds to while its player holds its upgrade (04-capabilities/production.md, A
    /// gatherer's delivery may take a bonus).
    pub(crate) supply_bonus: Stat,
    /// The tag of a pilot, which enters an allied vehicle and gives it its levels
    /// (09-zero-hour.md, A pilot's entry is a use).
    pub(crate) pilot: DeclaredName,
    /// The track of veterancy, the one the import gives its trainable types, on which an ejected
    /// pilot takes its vehicle's level (04-capabilities/actions.md, A spawn may take its maker's
    /// level).
    pub(crate) veterancy: DeclaredName,
    /// The tag of a vehicle of a weapon set of `CARBOMB`, which a Terrorist makes a car bomb, and
    /// the modifier of a car bomb, of its set's tag, of no end (09-zero-hour.md, A car
    /// bomb is a cast).
    pub(crate) car_bombable: DeclaredName,
    pub(crate) car_bomb: DeclaredName,
    /// The tag of a charge, of a `StickyBombUpdate`, which no attack or order targets, as a
    /// weapon of the original reaches a `PROJECTILE` only when it is anti-projectile
    /// (04-capabilities/actions.md, A charge is a unit stuck to its target).
    pub(crate) charge: DeclaredName,
    /// The tags of a boat, of `KindOf = BOAT`, a drone, of `DRONE`, and a transport, of
    /// `TRANSPORT`, which a hijack passes over (09-zero-hour.md, A hijack captures
    /// and spends its unit).
    pub(crate) boat: DeclaredName,
    pub(crate) drone: DeclaredName,
    pub(crate) transport: DeclaredName,
    /// The tags of the buildings a sabotage tells apart, each of its kind of `KindOf`: a power
    /// plant, `FS_POWER`, a barracks, a war factory, an airfield, an aircraft carrier, a
    /// superweapon, a strategy center, a supply center, a supply drop zone, an internet center
    /// and a fake building (09-zero-hour.md, A sabotage is a cast that spends its
    /// unit).
    pub(crate) power_plant: DeclaredName,
    pub(crate) barracks: DeclaredName,
    pub(crate) war_factory: DeclaredName,
    pub(crate) airfield: DeclaredName,
    pub(crate) aircraft_carrier: DeclaredName,
    pub(crate) superweapon: DeclaredName,
    pub(crate) strategy_center: DeclaredName,
    pub(crate) supply_center: DeclaredName,
    pub(crate) supply_dropzone: DeclaredName,
    pub(crate) internet_center: DeclaredName,
    pub(crate) fake_building: DeclaredName,
    /// The tag of shrubbery, of `KindOf = SHRUBBERY`.
    pub(crate) shrubbery: DeclaredName,
    /// The tag of an object a build clears, of `KindOf = CLEARED_BY_BUILD`.
    pub(crate) cleared_by_build: DeclaredName,
    /// The tag of an object no attack targets, of `KindOf = UNATTACKABLE`.
    pub(crate) unattackable: DeclaredName,
    /// The engine's tag of a projectile, which a filter selects only when it names it, and the
    /// tags of a small and of a ballistic missile, of `KindOf = SMALL_MISSILE` and
    /// `BALLISTIC_MISSILE`, which a weapon that shoots missiles down names.
    pub(crate) projectile: DeclaredName,
    pub(crate) small_missile: DeclaredName,
    pub(crate) ballistic_missile: DeclaredName,
    /// The tags of a mine and a demo trap, of `KindOf = MINE` and `DEMOTRAP`, which an anti-mine
    /// weapon reaches and a mine detector detects alone.
    pub(crate) mine: DeclaredName,
    pub(crate) demo_trap: DeclaredName,
    /// The tag of an inert object, of `KindOf = INERT`, as a radiation field, which counts for no
    /// player's objects, as `Team::hasAnyObjects` skips it.
    pub(crate) inert: DeclaredName,
    /// The tag of a cliff jumper, of `KindOf = CLIFF_JUMPER`, which a disguise passes over.
    pub(crate) cliff_jumper: DeclaredName,
    /// The tag of a money hacker, of `KindOf = MONEY_HACKER`, which an Internet Center takes.
    pub(crate) money_hacker: DeclaredName,
    /// The tag of a unit a parachute holds, of `KindOf = PARACHUTABLE`, which the supply drop
    /// zone's crate parachute takes alone.
    pub(crate) parachutable: DeclaredName,
    /// The tag of a parachute, of `KindOf = PARACHUTE`, which no crate's pickup takes, as
    /// `CrateCollide::isValidToExecute` refuses it.
    pub(crate) parachute: DeclaredName,
    /// The tag of an object a player may select, of `KindOf = SELECTABLE`, which a map's scripts
    /// count.
    pub(crate) selectable: DeclaredName,
    /// The tag of a unit that may attack, of `KindOf = CAN_ATTACK`, which a frenzy takes.
    pub(crate) can_attack: DeclaredName,
    /// The tags of an object an EMP spares in the air, of `KindOf = EMP_HARDENED`, of one whose
    /// spawns are its weapons, of `SPAWNS_ARE_THE_WEAPONS`, and of a structure of a faction's
    /// kind, as `Object::isFactionStructure` tests it, which an EMP disables, by the modifier
    /// `emp`, of the tag `disabled` (09-zero-hour.md, A leaflet's and a pulse's ends disable).
    pub(crate) emp_hardened: DeclaredName,
    pub(crate) spawns_are_the_weapons: DeclaredName,
    /// The tag of `CLEANUP_HAZARD`, a toxin's or a radiation's field, and the filter a cleanup
    /// scans and fires by, of the enemies and the neutral, as each field is the neutral team's
    /// (09-zero-hour.md, An ambulance cleans what its scan finds).
    pub(crate) cleanup_hazard: DeclaredName,
    pub(crate) hazards: FilterData,
    /// The tags of an object a player's score counts, of `KindOf = SCORE`, and of one it counts
    /// as made alone, `SCORE_CREATE`, or as lost or killed alone, `SCORE_DESTROY`
    /// (04-capabilities/games.md, A player's tallies are the mode's).
    pub(crate) score: DeclaredName,
    pub(crate) score_create: DeclaredName,
    pub(crate) score_destroy: DeclaredName,
    /// The tallies of a player's units and buildings built, lost and destroyed and its money
    /// earned, in the order of the score screen's columns (04-capabilities/games.md, A player's tallies
    /// are the mode's).
    pub(crate) tallies: [DeclaredName; 7],
    pub(crate) faction_structure: DeclaredName,
    pub(crate) emp: DeclaredName,
    /// The tag of a unit a poison hurts, of a `PoisonedBehavior`.
    pub(crate) poisonable: DeclaredName,
    /// The tag of a unit aflame, and of one burned, which flame sets aflame no more, of a
    /// `FlammableUpdate`.
    pub(crate) aflame: DeclaredName,
    pub(crate) burned: DeclaredName,
    /// The tag of a unit of a `FlammableUpdate`, and the filter of those a spread lights, neither
    /// aflame nor burned, as `PartitionFilterFlammable` allows an object that would ignite
    /// (09-zero-hour.md, A fire spreads by a timer).
    pub(crate) flammable: DeclaredName,
    pub(crate) ignitable: FilterData,
    pub(crate) trainable: DeclaredName,
    /// The tag of a unit that gives its player a radar, which the minimap shows by
    /// (02-engine-core.md, A minimap by a radar tag).
    pub(crate) radar: DeclaredName,
    /// The tag of a unit that may stealth, which a `StealthUpgrade` gives and a stealth of
    /// `InnateStealth = No` requires, and of a detector, of the property `detects`
    /// (09-zero-hour.md, Camouflage is a tag; 09-zero-hour.md, A `StealthDetectorUpdate` detects).
    pub(crate) can_stealth: DeclaredName,
    pub(crate) detector: DeclaredName,
    /// The tag of a unit a power granted its stealth, which a stealth of `InnateStealth = No`
    /// requires as it does `can_stealth` (09-zero-hour.md, A grant is a modifier of no end).
    pub(crate) stealth_granted: DeclaredName,
    /// The tests of a unit a script lets hide, of no `script_unstealthed`, which an innate stealth
    /// requires, and of one that also holds `can_stealth` or `stealth_granted`, which a stealth of
    /// `InnateStealth = No` requires (campaign.md, A script's stealth is a modifier); and of a unit
    /// that does not hide, of no engine tag `hiding`, which the idle scan
    /// of a type that hides requires but of `AutoAcquireEnemiesWhenIdle`'s `Stealthed`
    /// (04-capabilities/control.md, A hiding unit scans as its type allows).
    pub(crate) innate_stealth: AnyOf<TagFilterData>,
    /// The tag and the modifier of a unit a script lets hide no more.
    pub(crate) unstealthed: DeclaredName,
    /// The tags and the modifiers of a placed unit's own night, day, snow and clear weather
    /// (campaign.md, A map's object draws its own night and snow).
    pub(crate) own_night: DeclaredName,
    pub(crate) own_day: DeclaredName,
    pub(crate) own_snow: DeclaredName,
    pub(crate) own_clear: DeclaredName,
    /// The stance of each mood, in its order (campaign.md, A unit's mood is a stance).
    moods: [DeclaredName; 5],
    pub(crate) camouflaged: AnyOf<TagFilterData>,
    pub(crate) shown: TagFilterData,
    /// The test of a unit shown to its enemies and the neutrals, of neither engine tag `hiding` nor
    /// `constructing`, as `ShroudRevealToAllRange` looks (09-zero-hour.md, `ShroudRevealToAllRange`
    /// shows its object).
    pub(crate) exposed: TagFilterData,
    /// The tags an upgrade module gives its unit as it sets the armor set's or the weapon set's
    /// `PLAYER_UPGRADE` (09-zero-hour.md, Zero Hour's upgrade flags are tags and stats).
    pub(crate) armor_upgrade: DeclaredName,
    pub(crate) weapon_upgrade: DeclaredName,
    /// The tags of a unit at a stage of continuous fire, `MEAN` and `FAST`, and of one fallen from
    /// a stage, `SLOW`.
    pub(crate) continuous_fire: [DeclaredName; 2],
    pub(crate) continuous_fire_slow: DeclaredName,
    /// The tags of a unit a crusher of each level crushes, from level 1
    /// (09-zero-hour.md, The levels become tags).
    pub(crate) crushable: [DeclaredName; IniCrush::LEVELS],
    /// The tag of a unit in its second life, which its modifier gives and its armor tests
    /// (04-capabilities/combat.md, A type may live twice).
    pub(crate) second_life: DeclaredName,
    /// The tag of each condition of a set, by its place among `SetCondition`'s, which the
    /// tests of a set's weapons and armors take (09-zero-hour.md, Each set condition is a tag):
    /// the weapon set's `PLAYER_UPGRADE` at its place, which `set_condition` reads as the armor
    /// set's for an armor set's.
    set_conditions: [DeclaredName; SetCondition::ALL.len()],
    /// The tag of a lock of each weapon slot, by its place, which a switched type's weapons test
    /// and its switches give (09-zero-hour.md, A lock is a tag of a slot).
    weapon_locks: [DeclaredName; WeaponSlot::ALL.len()],
    /// The test of a unit that is no site, of no engine tag `constructing`.
    pub(crate) built: TagFilterData,
    /// The test of a unit no orphan, of no engine tag `orphaned` (04-capabilities/actions.md, A tie
    /// names its end).
    pub(crate) unorphaned: TagFilterData,
    /// The tags of the markers the players start at and their starting units rally at, which a
    /// map's `Player_<n>_Start` and `Player_<n>_Rally` waypoints carry, and their param, the
    /// start place, from 0 (09-zero-hour.md, A skirmish starts with the faction's start objects).
    pub(crate) start: DeclaredName,
    pub(crate) rally: DeclaredName,
    pub(crate) place: DeclaredName,
    /// The tag of a marker made from a waypoint, which the mode's scripts find the waypoints by,
    /// and its params, the labels of the paths it is a point of and the markers of the waypoints
    /// it links to, which a bot walks a path by (09-zero-hour.md, A waypoint's links and labels are
    /// its marker's params).
    pub(crate) waypoint: DeclaredName,
    pub(crate) labels: DeclaredName,
    pub(crate) links: DeclaredName,
    /// The tag of a marker made from an area a map's scripts name (09-zero-hour.md, An area is a
    /// marker of a region).
    pub(crate) area: DeclaredName,
    /// The param of a waypoint's or an area's marker that keeps its name in the map.
    pub(crate) marker_name: DeclaredName,
    /// The surfaces a walker moves on, the ground, the water and a dead building's rubble, of a
    /// locomotor's `Surfaces` (09-zero-hour.md, Water is a surface; 09-zero-hour.md, A dead
    /// building stands as rubble).
    pub(crate) ground: DeclaredName,
    pub(crate) water: DeclaredName,
    pub(crate) rubble: DeclaredName,
    /// The layer a flier's body moves on (04-capabilities/navigation.md, Fliers share a layer).
    pub(crate) air: DeclaredName,
    /// The slot kinds of a type's weapons and of its trains, builds and gather.
    pub(crate) weapon_slot: DeclaredName,
    pub(crate) command_slot: DeclaredName,
    /// The slot kind of a rider's entry, and the entry, an action of the `enter` kind
    /// (04-capabilities/interaction.md, An entry is an action of the container's).
    pub(crate) use_slot: DeclaredName,
    pub(crate) enter: DeclaredName,
    /// Every unit, of no tag.
    pub(crate) every: FilterData,
    /// Every unit of a team the unit's own regards as hostile.
    pub(crate) hostiles: FilterData,
    /// Every unit its own team may attack.
    pub(crate) enemies: FilterData,
    /// Every unit its own team may attack that is, or is not, an air target, the engine's tag
    /// (09-zero-hour.md, A weapon's anti flags are its targets).
    pub(crate) enemies_in_air: FilterData,
    pub(crate) enemies_on_ground: FilterData,
    /// Every unit not in the air, which a burning body touches (09-zero-hour.md, A burning
    /// object burns what touches it).
    pub(crate) grounded: FilterData,
    /// The enemies an anti-mine weapon reaches off the ground: a mine and a demo trap, which
    /// `getVictimAntiMask` gives the anti-mine bit (09-zero-hour.md, An anti-mine weapon
    /// reaches mines).
    pub(crate) enemy_mines: [FilterData; 2],
    /// The tag of a unit in the air, which a weapon's anti flags and a radius that spares the
    /// airborne test.
    pub(crate) air_target: DeclaredName,
    /// Every unit of a team the unit's own regards as friendly.
    pub(crate) allies: FilterData,
    /// Every unit but a structure of a team the unit's own regards as friendly.
    pub(crate) allied_units: FilterData,
    /// Every unit that is no structure.
    pub(crate) no_structures: FilterData,
    /// Every structure its own team may attack, every structure of a friendly team, and every
    /// structure of a neutral team.
    pub(crate) enemy_structures: FilterData,
    pub(crate) allied_structures: FilterData,
    pub(crate) neutral_structures: FilterData,
    /// Every structure.
    pub(crate) structures: FilterData,
    /// Every vehicle of a friendly team but an aircraft.
    pub(crate) allied_ground_vehicles: FilterData,
    /// Every aircraft of a friendly team above the ground, as `isAboveTerrain` and Zero Hour's
    /// `AirborneTargetingHeight` take it.
    pub(crate) allied_aircraft_aloft: FilterData,
    /// Every wall.
    pub(crate) walls: FilterData,
    /// Every unit of the tag `shrubbery`, of `KindOf = SHRUBBERY`, which a projectile of
    /// `ProjectileCollidesWith = SHRUBBERY` meets.
    pub(crate) shrubs: FilterData,
}

impl RulesNames {
    /// The kinds of `mask`, each with the tag that says it, in the order of `kind_tags`; none
    /// for a mask of a kind the import does not read or of no tag.
    pub(crate) fn mask_kinds(
        &self,
        mask: KindMask,
    ) -> Option<impl Iterator<Item = (ObjectKind, &DeclaredName)>> {
        let tags = self.kind_tags();
        let tagged = ObjectKinds::of(&tags.map(|(kind, _)| kind));
        if mask.unread || mask.kinds.intersection(tagged) != mask.kinds {
            return None;
        }
        Some(
            tags.into_iter()
                .filter(move |&(kind, _)| mask.kinds.holds(kind)),
        )
    }

    /// The tags of the kinds of `mask`, each `negated` or not; none for a mask of a kind the
    /// import does not read or of no tag.
    pub(crate) fn mask_tags(&self, mask: KindMask, negated: bool) -> Option<Vec<FilterTag>> {
        let tag = |(_, name): (ObjectKind, &DeclaredName)| FilterTag {
            name: name.clone(),
            negated,
        };
        Some(self.mask_kinds(mask)?.map(tag).collect())
    }

    /// The tag of each kind of `KindOf` that a tag of its own says, which a type of the kind
    /// holds and a container's filters test.
    pub(crate) const fn kind_tags(&self) -> [(ObjectKind, &DeclaredName); 55] {
        [
            (ObjectKind::Structure, &self.structure),
            (ObjectKind::FsBaseDefense, &self.base_defense),
            (ObjectKind::TechBaseDefense, &self.tech_base_defense),
            (ObjectKind::Infantry, &self.infantry),
            (ObjectKind::Vehicle, &self.vehicle),
            (ObjectKind::Aircraft, &self.aircraft),
            (ObjectKind::HugeVehicle, &self.huge_vehicle),
            (ObjectKind::NoGarrison, &self.no_garrison),
            (ObjectKind::Powered, &self.powered),
            (ObjectKind::Dozer, &self.dozer),
            (ObjectKind::Harvester, &self.harvester),
            (ObjectKind::Hero, &self.hero),
            (ObjectKind::IgnoresSelectAll, &self.ignores_select_all),
            (ObjectKind::CommandCenter, &self.command_center),
            (ObjectKind::Salvager, &self.salvager),
            (ObjectKind::WeaponSalvager, &self.weapon_salvager),
            (ObjectKind::ArmorSalvager, &self.armor_salvager),
            (ObjectKind::Shrubbery, &self.shrubbery),
            (ObjectKind::ClearedByBuild, &self.cleared_by_build),
            (ObjectKind::Unattackable, &self.unattackable),
            (ObjectKind::Capturable, &self.capturable),
            (ObjectKind::ImmuneToCapture, &self.immune_to_capture),
            (ObjectKind::CashGenerator, &self.cash_generator),
            (ObjectKind::FsTechnology, &self.tech_building),
            (ObjectKind::Boat, &self.boat),
            (ObjectKind::Drone, &self.drone),
            (ObjectKind::Transport, &self.transport),
            (ObjectKind::FsPower, &self.power_plant),
            (ObjectKind::FsBarracks, &self.barracks),
            (ObjectKind::FsWarfactory, &self.war_factory),
            (ObjectKind::FsAirfield, &self.airfield),
            (ObjectKind::AircraftCarrier, &self.aircraft_carrier),
            (ObjectKind::FsSuperweapon, &self.superweapon),
            (ObjectKind::FsStrategyCenter, &self.strategy_center),
            (ObjectKind::FsSupplyCenter, &self.supply_center),
            (ObjectKind::FsSupplyDropzone, &self.supply_dropzone),
            (ObjectKind::FsInternetCenter, &self.internet_center),
            (ObjectKind::FsFake, &self.fake_building),
            (ObjectKind::SmallMissile, &self.small_missile),
            (ObjectKind::BallisticMissile, &self.ballistic_missile),
            (ObjectKind::Mine, &self.mine),
            (ObjectKind::Demotrap, &self.demo_trap),
            (ObjectKind::Inert, &self.inert),
            (ObjectKind::CliffJumper, &self.cliff_jumper),
            (ObjectKind::MoneyHacker, &self.money_hacker),
            (ObjectKind::Parachutable, &self.parachutable),
            (ObjectKind::Parachute, &self.parachute),
            (ObjectKind::Selectable, &self.selectable),
            (ObjectKind::CanAttack, &self.can_attack),
            (ObjectKind::EmpHardened, &self.emp_hardened),
            (
                ObjectKind::SpawnsAreTheWeapons,
                &self.spawns_are_the_weapons,
            ),
            (ObjectKind::CleanupHazard, &self.cleanup_hazard),
            (ObjectKind::Score, &self.score),
            (ObjectKind::ScoreCreate, &self.score_create),
            (ObjectKind::ScoreDestroy, &self.score_destroy),
        ]
    }
}

impl RulesNames {
    /// The engine's tag that says `object` holds the status `status`: a site's for
    /// `UNDER_CONSTRUCTION`, a flame's for `AFLAME`, and for a rider's, the weapon set condition
    /// its rider change gives it; none for a status no tag says.
    pub(crate) fn status_tag(
        &self,
        status: ObjectStatus,
        object: &IniObject,
    ) -> Option<&DeclaredName> {
        match status {
            ObjectStatus::UnderConstruction => Some(&self.constructing),
            ObjectStatus::Aflame => Some(&self.aflame),
            ObjectStatus::Rider(_) => object
                .rider_condition(status)
                .map(|condition| self.set_condition(SetKind::Weapon, condition)),
            ObjectStatus::Unread => None,
        }
    }

    /// The test of a way's or a die's die test `mux` of `object`, its required statuses each a
    /// tag and its exempt statuses each a negated tag; an exempt status no tag says is left out,
    /// as no unit holds what no tag says; none for a test of no tag. Each of its required
    /// statuses a tag says, as `IniObject::takes_way` takes a way and `IniObject::dies` a die.
    pub(crate) fn die_when(&self, mux: &IniDieMux, object: &IniObject) -> Option<TagFilterData> {
        let required = mux.status.required.iter().map(|&status| {
            let name = self.status_tag(status, object);
            let name = name.expect("each required status is said");
            FilterTag {
                name: name.clone(),
                negated: false,
            }
        });
        let exempt = mux.status.exempt.iter().filter_map(|&status| {
            let name = self.status_tag(status, object)?;
            Some(FilterTag {
                name: name.clone(),
                negated: true,
            })
        });
        let tags: Vec<FilterTag> = required.chain(exempt).collect();
        (!tags.is_empty()).then(|| TagFilterData::new(tags))
    }

    /// The tag of `condition` in a set of `kind`: the armor set's `PLAYER_UPGRADE` its own, and
    /// every other condition's one of both kinds, as a salvage crate sets the weapon's and the
    /// armor's levels together (`SalvageCrateCollide`).
    pub(crate) const fn set_condition(
        &self,
        kind: SetKind,
        condition: SetCondition,
    ) -> &DeclaredName {
        match (kind, condition) {
            (SetKind::Armor, SetCondition::PlayerUpgrade) => &self.armor_upgrade,
            _ => &self.set_conditions[condition as usize],
        }
    }

    /// The stance of `mood`.
    pub(crate) const fn stance(&self, mood: Mood) -> &DeclaredName {
        &self.moods[mood as usize]
    }

    /// The tag of a lock of `slot`.
    pub(crate) const fn weapon_lock(&self, slot: WeaponSlot) -> &DeclaredName {
        &self.weapon_locks[slot.index()]
    }
}

impl Default for RulesNames {
    fn default() -> Self {
        let name = |text| DeclaredName::new(text).expect("the rules package's names are names");
        let stat = |name: &DeclaredName| Stat::named(name.as_str()).expect("a name is a stat's");
        let filter = |relations, tag: Option<(&DeclaredName, bool)>| FilterData {
            relations,
            tags: tag
                .map(|(name, negated)| FilterTag {
                    name: name.clone(),
                    negated,
                })
                .into_iter()
                .collect(),
        };
        let life = name("life");
        let air_target = name("air_target");
        let structure = name("structure");
        let wall = name("wall");
        let shrubbery = name("shrubbery");
        let armor_upgrade = name("armor_upgrade");
        let weapon_upgrade = name("weapon_upgrade");
        let second_life = name("second_life");
        // The modifier, and its tag, of a unit a script lets hide no more
        // (`OBJECT_STATUS_SCRIPT_UNSTEALTHED`).
        let unstealthed = name("script_unstealthed");
        let let_hide = FilterTag {
            name: unstealthed.clone(),
            negated: true,
        };
        let tagged = |name: &DeclaredName, negated| {
            TagFilterData::new([FilterTag {
                name: name.clone(),
                negated,
            }])
        };
        Self {
            money: name("money"),
            life_stat: stat(&life),
            rate_of_fire: stat(&name("rate_of_fire")),
            veterancy_damage: stat(&name("veterancy_damage")),
            veterancy_rate: stat(&name("veterancy_rate")),
            solo_rate: stat(&name("solo_rate")),
            garrison_range: stat(&name("garrison_range")),
            garrison_damage: stat(&name("garrison_damage")),
            garrisoned: name("garrisoned"),
            propaganda_rate: stat(&name("propaganda_rate")),
            horde_rate: stat(&name("horde_rate")),
            xp_scale: stat(&name("xp_scale")),
            designated: name("designated"),
            designated_rate: stat(&name("designated_rate")),
            target_designated: name("target_designated"),
            life_regen_share: stat(&name("life_regen_share")),
            life_regen: stat(&name("life_regen")),
            base_regen: name("base_regen"),
            struck: name("struck"),
            power: stat(&name("power")),
            powered: name("powered"),
            underpowered: name("underpowered"),
            disabled: name("disabled"),
            huge_vehicle: name("huge_vehicle"),
            no_garrison: name("no_garrison"),
            clearable: name("clearable"),
            tunnel: name("tunnel"),
            use_slot: name("use"),
            enter: name("enter"),
            counts_for_victory: name("counts_for_victory"),
            base_defense: name("base_defense"),
            tech_base_defense: name("tech_base_defense"),
            radar: name("radar"),
            innate_stealth: AnyOf::new(vec![TagFilterData::new([let_hide.clone()])])
                .expect("one filter"),
            camouflaged: AnyOf::new(
                ["can_stealth", "stealth_granted"]
                    .map(|tag| {
                        let held = FilterTag {
                            name: name(tag),
                            negated: false,
                        };
                        TagFilterData::new([held, let_hide.clone()])
                    })
                    .to_vec(),
            )
            .expect("two filters"),
            shown: tagged(&name("hiding"), true),
            exposed: TagFilterData::new([&name("hiding"), &name("constructing")].map(|name| {
                FilterTag {
                    name: name.clone(),
                    negated: true,
                }
            })),
            can_stealth: name("can_stealth"),
            unstealthed,
            own_night: name("own_night"),
            own_day: name("own_day"),
            own_snow: name("own_snow"),
            own_clear: name("own_clear"),
            moods: ["sleep", "passive", "normal", "alert", "aggressive"].map(name),
            stealth_granted: name("stealth_granted"),
            detector: name("detector"),
            dozer: name("dozer"),
            harvester: name("harvester"),
            hero: name("hero"),
            ignores_select_all: name("ignores_select_all"),
            command_center: name("command_center"),
            salvager: name("salvager"),
            weapon_salvager: name("weapon_salvager"),
            armor_salvager: name("armor_salvager"),
            shrubbery: shrubbery.clone(),
            cleared_by_build: name("cleared_by_build"),
            unattackable: name("unattackable"),
            capturable: name("capturable"),
            immune_to_capture: name("immune_to_capture"),
            captured: [
                "hostiles:structure:!immune_to_capture:!constructing:!holding",
                "neutrals:structure:capturable:!immune_to_capture:!constructing:!holding",
            ]
            .map(|text| FilterData::parse(text).expect("a filter the import gives")),
            cash_generator: name("cash_generator"),
            tech_building: name("tech_building"),
            constructing: name("constructing"),
            holding: name("holding"),
            train_held: name("train_held"),
            evacuates: ["evac_left", "evac_right"].map(name),
            unmanned: name("unmanned"),
            hijacked: name("hijacked"),
            pilot: name("pilot"),
            deployed: name("deployed"),
            plan_member: name("plan_member"),
            plan_active: name("plan_active"),
            plan_changing: name("plan_changing"),
            plans: BattlePlan::ALL
                .map(|plan| DeclaredName::new(&format!("plan_{}", plan.name())).expect("a name")),
            plan_damage: stat(&name("plan_damage")),
            plan_range: stat(&name("plan_range")),
            plan_rate: stat(&name("plan_rate")),
            frenzy_damage: stat(&name("frenzy_damage")),
            damage_taken: stat(&name("damage_taken")),
            sight_scale: stat(&name("sight_scale")),
            cost_scale: stat(&name("cost_scale")),
            supply_bonus: stat(&name("supply_bonus")),
            veterancy: name("veterancy"),
            car_bombable: name("car_bombable"),
            car_bomb: name("car_bomb"),
            charge: name("charge"),
            boat: name("boat"),
            drone: name("drone"),
            transport: name("transport"),
            power_plant: name("power_plant"),
            barracks: name("barracks"),
            war_factory: name("war_factory"),
            airfield: name("airfield"),
            aircraft_carrier: name("aircraft_carrier"),
            superweapon: name("superweapon"),
            strategy_center: name("strategy_center"),
            supply_center: name("supply_center"),
            supply_dropzone: name("supply_dropzone"),
            internet_center: name("internet_center"),
            fake_building: name("fake_building"),
            hacked: name("hacked"),
            hacked_structures: [
                "hostiles:structure:capturable",
                "hostiles:structure:tech_building:!immune_to_capture",
            ]
            .map(|text| FilterData::parse(text).expect("a filter the import gives")),
            enemy_mines: ["enemies:mine", "enemies:demo_trap"]
                .map(|text| FilterData::parse(text).expect("a filter the import gives")),
            hacked_vehicles: FilterData::parse("hostiles:vehicle:!aircraft:!air_target")
                .expect("a filter the import gives"),
            crippled_docker: FilterData::parse("all:!aircraft").expect("a filter the import gives"),
            regroup: [
                "allies:cash_generator",
                "allies:command_center",
                "allies:structure",
            ]
            .map(|text| FilterData::parse(text).expect("a filter the import gives")),
            robbed: FilterData::parse("hostiles:cash_generator:capturable:!constructing")
                .expect("a filter the import gives"),
            cash_hacked: FilterData::parse(
                "enemies:structure:cash_generator:capturable:!constructing",
            )
            .expect("a filter the import gives"),
            laser_locked: FilterData::parse("enemies:vehicle").expect("a filter the import gives"),
            disguised: FilterData::parse("all:vehicle:!aircraft:!boat:!cliff_jumper")
                .expect("a filter the import gives"),
            projectile: name("projectile"),
            small_missile: name("small_missile"),
            ballistic_missile: name("ballistic_missile"),
            mine: name("mine"),
            demo_trap: name("demo_trap"),
            inert: name("inert"),
            cliff_jumper: name("cliff_jumper"),
            money_hacker: name("money_hacker"),
            parachutable: name("parachutable"),
            parachute: name("parachute"),
            selectable: name("selectable"),
            can_attack: name("can_attack"),
            emp_hardened: name("emp_hardened"),
            spawns_are_the_weapons: name("spawns_are_the_weapons"),
            cleanup_hazard: name("cleanup_hazard"),
            score: name("score"),
            score_create: name("score_create"),
            score_destroy: name("score_destroy"),
            tallies: [
                "units_built",
                "units_lost",
                "units_destroyed",
                "buildings_built",
                "buildings_lost",
                "buildings_destroyed",
                "money_earned",
            ]
            .map(name),
            hazards: FilterData::parse("enemies:cleanup_hazard")
                .expect("a filter the import gives"),
            faction_structure: name("faction_structure"),
            emp: name("emp"),
            poisonable: name("poisonable"),
            aflame: name("aflame"),
            burned: name("burned"),
            flammable: name("flammable"),
            ignitable: FilterData::parse("all:flammable:!aflame:!burned")
                .expect("a filter the import gives"),
            trainable: name("trainable"),
            infantry: name("infantry"),
            vehicle: name("vehicle"),
            aircraft: name("aircraft"),
            start: name("start"),
            rally: name("rally"),
            place: name("place"),
            waypoint: name("waypoint"),
            labels: name("labels"),
            links: name("links"),
            area: name("area"),
            marker_name: name("name"),
            ground: name("ground"),
            water: name("water"),
            rubble: name("rubble"),
            air: name("air"),
            weapon_slot: name("weapon"),
            command_slot: name("command"),
            every: FilterData::all(),
            hostiles: filter(RelationSet::Hostiles, None),
            enemies: filter(RelationSet::Enemies, None),
            enemies_in_air: filter(RelationSet::Enemies, Some((&air_target, false))),
            enemies_on_ground: filter(RelationSet::Enemies, Some((&air_target, true))),
            grounded: filter(RelationSet::All, Some((&air_target, true))),
            air_target: air_target.clone(),
            allies: filter(RelationSet::Allies, None),
            allied_units: filter(RelationSet::Allies, Some((&structure, true))),
            no_structures: filter(RelationSet::All, Some((&structure, true))),
            enemy_structures: filter(RelationSet::Enemies, Some((&structure, false))),
            allied_structures: filter(RelationSet::Allies, Some((&structure, false))),
            neutral_structures: filter(RelationSet::Neutrals, Some((&structure, false))),
            structures: filter(RelationSet::All, Some((&structure, false))),
            allied_ground_vehicles: FilterData {
                relations: RelationSet::Allies,
                tags: vec![
                    FilterTag {
                        name: name("vehicle"),
                        negated: false,
                    },
                    FilterTag {
                        name: name("aircraft"),
                        negated: true,
                    },
                ],
            },
            allied_aircraft_aloft: FilterData::parse("allies:vehicle:aircraft:air_target")
                .expect("a filter the import gives"),
            walls: filter(RelationSet::All, Some((&wall, false))),
            shrubs: filter(RelationSet::All, Some((&shrubbery, false))),
            set_conditions: SetCondition::ALL.map(|condition| match condition {
                SetCondition::PlayerUpgrade => weapon_upgrade.clone(),
                SetCondition::SecondLife => second_life.clone(),
                SetCondition::Veteran => name("set_veteran"),
                SetCondition::Elite => name("set_elite"),
                SetCondition::Hero => name("set_hero"),
                SetCondition::CrateUpgradeOne => name("set_crate_upgrade_one"),
                SetCondition::CrateUpgradeTwo => name("set_crate_upgrade_two"),
                SetCondition::VehicleHijack => name("set_vehicle_hijack"),
                SetCondition::CarBomb => name("set_car_bomb"),
                SetCondition::MineClearingDetail => name("set_mine_clearing_detail"),
                SetCondition::Rider1 => name("set_rider_1"),
                SetCondition::Rider2 => name("set_rider_2"),
                SetCondition::Rider3 => name("set_rider_3"),
                SetCondition::Rider4 => name("set_rider_4"),
                SetCondition::Rider5 => name("set_rider_5"),
                SetCondition::Rider6 => name("set_rider_6"),
                SetCondition::Rider7 => name("set_rider_7"),
                SetCondition::Rider8 => name("set_rider_8"),
                SetCondition::WeakVersusBaseDefenses => name("set_weak_versus_base_defenses"),
            }),
            weapon_locks: WeaponSlot::ALL.map(|slot| match slot {
                WeaponSlot::Primary => name("weapon_lock_primary"),
                WeaponSlot::Secondary => name("weapon_lock_secondary"),
                WeaponSlot::Tertiary => name("weapon_lock_tertiary"),
            }),
            built: tagged(&name("constructing"), true),
            unorphaned: tagged(&name("orphaned"), true),
            second_life,
            armor_upgrade,
            weapon_upgrade,
            continuous_fire: [name("continuous_fire_mean"), name("continuous_fire_fast")],
            continuous_fire_slow: name("continuous_fire_slow"),
            crushable: std::array::from_fn(|at| {
                DeclaredName::new(&format!("crushable_{}", at + 1)).expect("a name")
            }),
            life,
            structure,
            wall,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_filter_is_the_one_its_text_in_data_gives() {
        let names = RulesNames::default();
        for (filter, text) in [
            (&names.every, "all"),
            (&names.hostiles, "hostiles"),
            (&names.enemies, "enemies"),
            (&names.enemies_in_air, "enemies:air_target"),
            (&names.enemies_on_ground, "enemies:!air_target"),
            (&names.grounded, "all:!air_target"),
            (&names.allies, "allies"),
            (&names.allied_units, "allies:!structure"),
            (&names.no_structures, "all:!structure"),
            (&names.enemy_structures, "enemies:structure"),
            (&names.allied_structures, "allies:structure"),
            (&names.neutral_structures, "neutrals:structure"),
            (&names.allied_ground_vehicles, "allies:vehicle:!aircraft"),
            (
                &names.allied_aircraft_aloft,
                "allies:vehicle:aircraft:air_target",
            ),
            (&names.walls, "all:wall"),
            (&names.shrubs, "all:shrubbery"),
            (&names.ignitable, "all:flammable:!aflame:!burned"),
        ] {
            assert_eq!(*filter, FilterData::parse(text).unwrap(), "{text}");
        }
        for (filter, text) in [
            (&names.built, "all:!constructing"),
            (&names.unorphaned, "all:!orphaned"),
            (&names.shown, "all:!hiding"),
            (&names.exposed, "all:!hiding:!constructing"),
        ] {
            assert_eq!(*filter.filter(), FilterData::parse(text).unwrap(), "{text}");
        }
        let camouflaged = names
            .camouflaged
            .iter()
            .map(|filter| filter.filter().to_string());
        assert_eq!(
            camouflaged.collect::<Vec<_>>(),
            [
                "all:can_stealth:!script_unstealthed",
                "all:stealth_granted:!script_unstealthed"
            ]
        );
        let innate = names
            .innate_stealth
            .iter()
            .map(|filter| filter.filter().to_string());
        assert_eq!(innate.collect::<Vec<_>>(), ["all:!script_unstealthed"]);
        // The upgrade's tag is its kind's; a crate's level and a second life are one of both.
        let tag = |kind, condition| names.set_condition(kind, condition).as_str();
        assert_eq!(
            tag(SetKind::Weapon, SetCondition::PlayerUpgrade),
            "weapon_upgrade"
        );
        assert_eq!(
            tag(SetKind::Armor, SetCondition::PlayerUpgrade),
            "armor_upgrade"
        );
        for kind in [SetKind::Weapon, SetKind::Armor] {
            assert_eq!(
                tag(kind, SetCondition::CrateUpgradeOne),
                "set_crate_upgrade_one"
            );
            assert_eq!(tag(kind, SetCondition::SecondLife), "second_life");
        }
    }
}
