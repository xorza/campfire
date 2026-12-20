use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use crate::zero_hour::format::latin_1;
use crate::zero_hour::format::map::chunk_reader::ChunkReader;
use crate::zero_hour::format::map::error::MapReadError;
use crate::zero_hour::format::map::map_dict::{self, DictValue};
use crate::zero_hour::format::map::mood::Mood;

/// A team template, as `TeamTemplateInfo` reads its dictionary, of a map's sides or of the skirmish
/// scripts: its name, its owner's side, its units, its production's priority, its rise on success
/// and its fall on failure, the most instances of it, its production's condition, the scripts its
/// life runs, whether its condition's actions run as it is made, whether the AI may recruit its
/// units, the waypoint of its home, empty for none, its attitude, the frames its units idle as they are made, the share of its units whose
/// loss destroys it, whether its units attack a common target, whether the AI trains a unit it
/// lost again, whether it is a singleton, of one instance, and its reinforcement's: the template
/// of its transport, empty for none, the waypoint it starts at, empty for its destination,
/// whether its units start inside its transports, and whether its transports leave the map once
/// they let them out; each value of no entry the game's default.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct TeamTemplate {
    pub(crate) name: String,
    pub(crate) owner: String,
    pub(crate) units: Vec<TeamUnits>,
    pub(crate) priority: i32,
    pub(crate) priority_rise: i32,
    pub(crate) priority_fall: i32,
    pub(crate) most_instances: i32,
    pub(crate) production_condition: String,
    pub(crate) scripts: TeamScripts,
    pub(crate) executes_actions_on_create: bool,
    pub(crate) recruitable: bool,
    pub(crate) home: String,
    pub(crate) aggressiveness: i32,
    pub(crate) initial_idle_frames: i32,
    pub(crate) destroyed_threshold: f32,
    pub(crate) attack_common_target: bool,
    pub(crate) auto_reinforce: bool,
    pub(crate) singleton: bool,
    pub(crate) transport: String,
    pub(crate) origin: String,
    pub(crate) starts_full: bool,
    pub(crate) transports_exit: bool,
}

/// A unit type of a team, with the least and the most of it the team is built with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TeamUnits {
    pub(crate) kind: String,
    pub(crate) least: i32,
    pub(crate) most: i32,
}

/// The scripts a team's life runs, each by its name, empty for none: as it is made, as it idles,
/// as it sights an enemy and as the enemy is gone, as a unit of it is destroyed and as it is, and
/// its generic hooks, which run for it each frame, in their order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TeamScripts {
    pub(crate) on_create: String,
    pub(crate) on_idle: String,
    pub(crate) on_enemy_sighted: String,
    pub(crate) on_all_clear: String,
    pub(crate) on_unit_destroyed: String,
    pub(crate) on_destroyed: String,
    pub(crate) hooks: Vec<String>,
}

impl TeamTemplate {
    /// The mood of each unit that joins it, as `Object::setTeam` gives it its attitude.
    pub(crate) const fn mood(&self) -> Mood {
        Mood::of(self.aggressiveness)
    }

    /// The most unit types of a team, `MAX_UNIT_TYPES`.
    const UNIT_TYPES: usize = 7;
    /// The most generic hooks of a team, `MAX_GENERIC_SCRIPTS`.
    const HOOKS: usize = 16;
    /// The name the editor gives a template it holds none of, `NONE_STRING`.
    const NONE: &str = "<none>";

    /// The team whose dictionary is at the front of `body`, its keys named by `names`; a unit
    /// type is one of it when its name is given and its most is above 0, as `TeamTemplateInfo`
    /// counts them, so a `<none>` of no count is none, and when it names a template, as
    /// `doCreateReinforcements` passes over one `findTemplate` finds none of, empty or `<none>`;
    /// a transport, an origin or a home of `<none>` is none, empty.
    pub(crate) fn read(
        body: &mut ChunkReader<'_>,
        names: &BTreeMap<u32, &[u8]>,
    ) -> Result<Self, MapReadError> {
        let mut team = Self::default();
        let mut units: [Option<String>; Self::UNIT_TYPES] = std::array::from_fn(|_| None);
        let mut counts = [[0; 2]; Self::UNIT_TYPES];
        let mut hooks: [String; Self::HOOKS] = std::array::from_fn(|_| String::new());
        map_dict::read(body, names, |key, value| {
            let text = |value: &DictValue<'_>| match value {
                DictValue::Text(text) => latin_1::text(text),
                _ => String::new(),
            };
            let int = |value: &DictValue<'_>| match value {
                DictValue::Int(int) => *int,
                _ => 0,
            };
            let flag = |value: &DictValue<'_>| matches!(value, DictValue::Bool(true));
            let named = |value: &DictValue<'_>| {
                let name = text(value);
                if name == Self::NONE {
                    String::new()
                } else {
                    name
                }
            };
            // The place among `of`'s of the key of `prefix` and a number of `of`, as hooks
            // count from 0 and unit types from 1.
            let numbered = |prefix: &[u8], of: RangeInclusive<usize>| {
                key.strip_prefix(prefix)
                    .and_then(|rest| std::str::from_utf8(rest).ok()?.parse::<usize>().ok())
                    .filter(|number| of.contains(number))
                    .map(|number| number - of.start())
            };
            let scripts = &mut team.scripts;
            match key {
                b"teamName" => team.name = text(&value),
                b"teamOwner" => team.owner = text(&value),
                b"teamProductionPriority" => team.priority = int(&value),
                b"teamProductionPrioritySuccessIncrease" => team.priority_rise = int(&value),
                b"teamProductionPriorityFailureDecrease" => team.priority_fall = int(&value),
                b"teamMaxInstances" => team.most_instances = int(&value),
                b"teamProductionCondition" => team.production_condition = text(&value),
                b"teamOnCreateScript" => scripts.on_create = text(&value),
                b"teamOnIdleScript" => scripts.on_idle = text(&value),
                b"teamEnemySightedScript" => scripts.on_enemy_sighted = text(&value),
                b"teamAllClearScript" => scripts.on_all_clear = text(&value),
                b"teamOnUnitDestroyedScript" => scripts.on_unit_destroyed = text(&value),
                b"teamOnDestroyedScript" => scripts.on_destroyed = text(&value),
                b"teamExecutesActionsOnCreate" => team.executes_actions_on_create = flag(&value),
                b"teamIsAIRecruitable" => team.recruitable = flag(&value),
                b"teamHome" => team.home = named(&value),
                b"teamAggressiveness" => team.aggressiveness = int(&value),
                b"teamInitialIdleFrames" => team.initial_idle_frames = int(&value),
                b"teamDestroyedThreshold" => {
                    if let DictValue::Real(threshold) = value {
                        team.destroyed_threshold = threshold;
                    }
                }
                b"teamAttackCommonTarget" => team.attack_common_target = flag(&value),
                b"teamAutoReinforce" => team.auto_reinforce = flag(&value),
                b"teamIsSingleton" => team.singleton = flag(&value),
                b"teamTransport" => team.transport = named(&value),
                b"teamReinforcementOrigin" => team.origin = named(&value),
                b"teamStartsFull" => team.starts_full = flag(&value),
                b"teamTransportsExit" => team.transports_exit = flag(&value),
                _ => {
                    let unit = 1..=Self::UNIT_TYPES;
                    if let Some(at) = numbered(b"teamGenericScriptHook", 0..=Self::HOOKS - 1) {
                        hooks[at] = text(&value);
                    } else if let Some(at) = numbered(b"teamUnitType", unit.clone()) {
                        units[at] = Some(text(&value));
                    } else if let Some(at) = numbered(b"teamUnitMinCount", unit.clone()) {
                        counts[at][0] = int(&value);
                    } else if let Some(at) = numbered(b"teamUnitMaxCount", unit) {
                        counts[at][1] = int(&value);
                    }
                }
            }
        })?;
        team.units = (units.into_iter().zip(counts))
            .filter_map(|(kind, [least, most])| {
                Some(TeamUnits {
                    kind: kind?,
                    least,
                    most,
                })
            })
            .filter(|units| units.most > 0 && !units.kind.is_empty() && units.kind != Self::NONE)
            .collect();
        team.scripts.hooks = hooks.into_iter().filter(|hook| !hook.is_empty()).collect();
        Ok(team)
    }
}
