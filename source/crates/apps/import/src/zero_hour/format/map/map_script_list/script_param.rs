use crate::zero_hour::format::latin_1;
use crate::zero_hour::format::map::chunk_reader::ChunkReader;
use crate::zero_hour::format::map::error::MapReadError;

/// A parameter of a script's condition or action, as `Parameter::ReadParameter` reads one: a
/// point, or a value of its type, which the game reads as an integer, a real and a text and uses
/// one or two of by the type.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ScriptParam {
    Point([f32; 3]),
    Value {
        kind: ParamType,
        int: i32,
        real: f32,
        text: String,
    },
}

/// The type of a script's parameter, `Parameter::ParameterType`, in the game's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParamType {
    Int,
    Real,
    Script,
    Team,
    Counter,
    Flag,
    Comparison,
    Waypoint,
    Boolean,
    TriggerArea,
    TextString,
    Side,
    Sound,
    ScriptSubroutine,
    Unit,
    ObjectType,
    Point,
    Angle,
    TeamState,
    Relation,
    AiMood,
    Dialog,
    Music,
    Movie,
    WaypointPath,
    LocalizedText,
    Bridge,
    KindOfParam,
    AttackPrioritySet,
    RadarEventType,
    SpecialPower,
    Science,
    Upgrade,
    CommandButtonAbility,
    Boundary,
    Buildable,
    SurfacesAllowed,
    ShakeIntensity,
    CommandButton,
    FontName,
    ObjectStatus,
    CommandButtonAllAbilities,
    SkirmishWaypointPath,
    Color,
    Emoticon,
    ObjectPanelFlag,
    FactionName,
    ObjectTypeList,
    RevealName,
    ScienceAvailability,
    LeftOrRight,
    Percent,
}

impl ParamType {
    /// The operators of a comparison, in the order of their numbers (`Parameter::LESS_THAN` to
    /// `NOT_EQUAL`).
    pub(crate) const COMPARISONS: [&str; 6] = ["<", "<=", "==", ">=", ">", "!="];

    /// What a player may do of a science, in the order of their numbers
    /// (`ScienceAvailabilityNames`).
    pub(crate) const SCIENCE_AVAILABILITIES: [&str; 3] = ["Available", "Disabled", "Hidden"];

    /// Every type, by its number in a file.
    const ALL: [Self; 52] = [
        Self::Int,
        Self::Real,
        Self::Script,
        Self::Team,
        Self::Counter,
        Self::Flag,
        Self::Comparison,
        Self::Waypoint,
        Self::Boolean,
        Self::TriggerArea,
        Self::TextString,
        Self::Side,
        Self::Sound,
        Self::ScriptSubroutine,
        Self::Unit,
        Self::ObjectType,
        Self::Point,
        Self::Angle,
        Self::TeamState,
        Self::Relation,
        Self::AiMood,
        Self::Dialog,
        Self::Music,
        Self::Movie,
        Self::WaypointPath,
        Self::LocalizedText,
        Self::Bridge,
        Self::KindOfParam,
        Self::AttackPrioritySet,
        Self::RadarEventType,
        Self::SpecialPower,
        Self::Science,
        Self::Upgrade,
        Self::CommandButtonAbility,
        Self::Boundary,
        Self::Buildable,
        Self::SurfacesAllowed,
        Self::ShakeIntensity,
        Self::CommandButton,
        Self::FontName,
        Self::ObjectStatus,
        Self::CommandButtonAllAbilities,
        Self::SkirmishWaypointPath,
        Self::Color,
        Self::Emoticon,
        Self::ObjectPanelFlag,
        Self::FactionName,
        Self::ObjectTypeList,
        Self::RevealName,
        Self::ScienceAvailability,
        Self::LeftOrRight,
        Self::Percent,
    ];

    /// The type of `number`; an error for a number past the game's types.
    fn of(number: i32) -> Result<Self, MapReadError> {
        usize::try_from(number)
            .ok()
            .and_then(|at| Self::ALL.get(at).copied())
            .ok_or(MapReadError::ParamType(number))
    }
}

impl ScriptParam {
    /// The list and the type that `params`, of a call that puts a type in a list or takes one from
    /// it, name; none of other parameters.
    pub(crate) fn listing(params: &[Self]) -> Option<(&str, &str)> {
        match params {
            [
                Self::Value {
                    kind: ParamType::ObjectTypeList,
                    text: list,
                    ..
                },
                Self::Value {
                    kind: ParamType::ObjectType,
                    text: of_type,
                    ..
                },
            ] => Some((list, of_type)),
            _ => None,
        }
    }

    /// The parameter at the front of `body`: its type, then a point of three reals for
    /// `Coord3D`, and an integer, a real and a text for every other type, as the game writes
    /// them; the names the game changed since, as `Fundamentalist` to `GLA`, stay as written.
    pub(super) fn read(body: &mut ChunkReader<'_>) -> Result<Self, MapReadError> {
        let kind = ParamType::of(body.cursor.i32()?)?;
        if kind == ParamType::Point {
            let mut point = [0.0; 3];
            for axis in &mut point {
                *axis = body.cursor.f32()?;
            }
            return Ok(Self::Point(point));
        }
        let int = body.cursor.i32()?;
        let real = body.cursor.f32()?;
        let text = latin_1::text(body.text()?);
        Ok(Self::Value {
            kind,
            int,
            real,
            text,
        })
    }
}
