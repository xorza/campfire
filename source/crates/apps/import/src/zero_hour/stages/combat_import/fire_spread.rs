use campfire_actions::{ActionKeys, ListHook, Targeting};
use campfire_codec::{TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_stats::StartActionData;
use campfire_values::{FilterData, FilterTag, TagFilterData};
use serde::Serialize;

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::damage_type::DamageType;
use crate::zero_hour::format::ini::object_ini::ini_fire_spread::IniFireSpread;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::stages::combat_import::fire_error::FireError;

/// How an object's burning spreads, as its `FireSpreadUpdate` spreads it: each wait, drawn in
/// whole frames from `min_ms` to `max_ms`, one frame at the least, its burning sets aflame the
/// nearest flammable object, neither aflame nor burned, within `reach`
/// (09-zero-hour.md, A fire spreads by a timer).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FireSpread {
    reach: Num,
    min_ms: u64,
    max_ms: u64,
}

/// An effect of a spread's actions, as data writes it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum SpreadEffect<'a> {
    Modifier {
        id: DeclaredName,
        duration_ms: u64,
        duration_ms_max: u64,
    },
    First(Vec<SpreadCase<'a>>),
    Nearest {
        reach: Num,
        affects: &'a FilterData,
        then: Vec<Self>,
    },
    Respond {
        kind: DeclaredName,
    },
}

/// A case of a spread's `first`.
#[derive(Debug, Serialize)]
struct SpreadCase<'a> {
    when: TagFilterData,
    then: Vec<SpreadEffect<'a>>,
}

impl FireSpread {
    /// How the object of `spread` spreads its burning; none for one of no range, which spreads
    /// only by the embers it throws. A time or a range of no number the engine holds, or of a
    /// name past a declared name's length, is an error.
    pub(crate) fn of(spread: IniFireSpread) -> Result<Option<Self>, FireError> {
        if spread.range <= 0.0 {
            return Ok(None);
        }
        let ms = |ms: f32| game_time::of_duration(ms).map_err(|_| FireError);
        let frame_ms = game_time::frames_ms(1);
        let spread = Self {
            reach: game_float::to_num(spread.range).map_err(|_| FireError)?,
            min_ms: ms(spread.min_ms)?.max(frame_ms),
            max_ms: ms(spread.max_ms)?.max(frame_ms),
        };
        DeclaredName::new(&format!("{}_start", spread.name())).ok_or(FireError)?;
        Ok(Some(spread))
    }

    /// The name of its timer, `spread_<min_ms>_<max_ms>_<reach>`, its reach's point a `p`, which
    /// its actions' names extend.
    pub(crate) fn name(self) -> String {
        let reach = self.reach.to_string().replace('.', "p");
        format!("spread_{}_{}_{reach}", self.min_ms, self.max_ms)
    }

    /// The id of its timer, of the modifier whose run-out tries to spread.
    pub(crate) fn timer_id(self) -> DeclaredName {
        DeclaredName::new(&self.name()).expect("its conversion checked its names")
    }

    /// The id of the action a burning runs as it starts, which starts its timer.
    pub(crate) fn start_id(self) -> DeclaredName {
        DeclaredName::new(&format!("{}_start", self.name()))
            .expect("its conversion checked its names")
    }

    /// The id of the action its timer runs as it runs out, which tries to spread.
    fn try_id(self) -> DeclaredName {
        DeclaredName::new(&format!("{}_try", self.name()))
            .expect("its conversion checked its names")
    }

    /// Its timer: a modifier of no time of its own, whose run-out runs its try.
    pub(crate) fn timer(self) -> ImportedModifier {
        ImportedModifier {
            expire_action: Some(self.try_id()),
            ..ImportedModifier::default()
        }
    }

    /// Its two actions, of the `start` kind, with their tables: its start, which sets its timer
    /// at the burning unit, as `FireSpreadUpdate::startFireSpreading` waits before its first try;
    /// and its try, which, while the unit is aflame, sets off the flame response of the nearest
    /// flammable unit neither aflame nor burned within its reach, as `getClosestObject` finds it
    /// and `FlammableUpdate::tryToIgnite` lights it with no damage, and sets its timer again, as
    /// `FireSpreadUpdate::update` sleeps a new delay; once the unit is out, it stops.
    pub(crate) fn actions(self, names: &RulesNames) -> [(DeclaredName, TomlTable); 2] {
        let timer = || SpreadEffect::Modifier {
            id: self.timer_id(),
            duration_ms: self.min_ms,
            duration_ms_max: self.max_ms,
        };
        let aflame = TagFilterData::new([FilterTag {
            name: names.aflame.clone(),
            negated: false,
        }]);
        let nearest = SpreadEffect::Nearest {
            reach: self.reach,
            affects: &names.ignitable,
            then: vec![SpreadEffect::Respond {
                kind: DamageType::Flame.kind(),
            }],
        };
        let try_spread = SpreadEffect::First(vec![SpreadCase {
            when: aflame,
            then: vec![nearest, timer()],
        }]);
        let table = |effect: SpreadEffect<'_>| {
            let keys = ActionKeys::new(Targeting::Unit(vec![FilterData::all()]));
            let mut table = keys.table(&StartActionData {});
            ListHook::OnResolve.insert(&mut table, TomlValue::of(&[effect]));
            table
        };
        [
            (self.start_id(), table(timer())),
            (self.try_id(), table(try_spread)),
        ]
    }
}
