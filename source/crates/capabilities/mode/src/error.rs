use campfire_common::{DeclaredName, EnumAll, PlayerSlot};
use campfire_script::CapabilityRefusal;
use campfire_sim::Capability;
use campfire_values::Scalar;
use thiserror::Error;

/// Why the mode's own data breaks a rule of the mode. Packages are untrusted, so each is an
/// expected failure.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ModeDataError {
    /// A bot takes a leaver's place in a mode no player joins late.
    #[error("bot_takeover without late_join")]
    BotTakeoverWithoutLateJoin,
    /// A player controls its avatar in a mode of no avatar.
    #[error("avatar control in a mode of no avatar")]
    AvatarControlWithoutAvatars,
    /// A field of the mode's state goes to an owner or a team, which the mode's state has none
    /// of.
    #[error("a field of the mode's state goes to an owner or a team")]
    StateAudience,
    /// An option and a param of one name, which `ctx.params` reads as one (03-game-scripting.md, A
    /// mode declares its options).
    #[error("the mode declares a param of the option's name")]
    OptionParam,
    /// A choice of loadout entries names no slot kind, or a choice of avatars names one.
    #[error("a choice of loadout entries fills a slot kind, one of avatars none")]
    ChoiceSlot,
    /// A choice of values lists none, 255 or more, or one twice, or takes more than one; or another
    /// choice lists values.
    #[error(
        "a choice of values lists its values, each once and fewer than 255, and takes one; another \
         lists none"
    )]
    ChoiceValues,
    /// Two choices of loadout entries fill slot kinds of other ranks.
    #[error("choices of loadout entries fill slot kinds of other ranks")]
    LoadoutRanks,
    /// A limit of an option the mode lacks, or of one of a value that is no whole count
    /// (04-capabilities/production.md, A type may be limited).
    #[error("the limits' option {0} is one of the mode's, each value a whole count")]
    LimitOption(DeclaredName),
}

/// Why the picks a session's terms carry are none of the mode's options (08-sessions.md, The
/// host picks, and the terms record the pick). Terms come from a server or a published log, so
/// each is an expected failure.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PickError {
    /// Picks of another count than the mode's options.
    #[error("{given} picks of the mode's {options} options")]
    Count { given: usize, options: usize },
    /// A pick past its option's values.
    #[error("the pick {place} of the option {option}, which has no value there")]
    Place { option: DeclaredName, place: u8 },
    /// A host's pick of an option the mode does not declare.
    #[error("the mode has no option {0}")]
    Unknown(DeclaredName),
    /// A host's pick of a value its option lacks.
    #[error("the option {option} has no value {value}")]
    NoValue { option: DeclaredName, value: Scalar },
    /// A host's two picks of one option.
    #[error("the option {0} is picked twice")]
    Twice(DeclaredName),
}

/// Why a host's picks are none of the mode's: of an option, or of a player slot's choice.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum HostPickError {
    #[error(transparent)]
    Option(#[from] PickError),
    #[error(transparent)]
    PlayerSlot(#[from] PlayerSlotPickError),
    #[error(transparent)]
    Team(#[from] TeamPickError),
}

/// Why team picks are none of the mode's: the terms carry another count of them, or a place past
/// the mode's teams, or a host names a player slot or a team the mode lacks, or picks one player
/// slot's team twice; or a team holds more players than its most, or a player slot of no pick
/// finds no team with room.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TeamPickError {
    /// Picks of another count than the player slots.
    #[error("{given} team picks, where the session has {expected} player slots")]
    Count { given: usize, expected: usize },
    /// A pick past the mode's teams.
    #[error("the team {place} of player slot {}, which the mode lacks", player_slot.get())]
    Place { player_slot: PlayerSlot, place: u8 },
    /// A pick of a player slot past the session's.
    #[error("player slot {} is none of the session's", _0.get())]
    PlayerSlot(PlayerSlot),
    /// A pick of a team the mode does not declare.
    #[error("the mode has no team {0}")]
    Unknown(DeclaredName),
    /// Two picks of one player slot's team.
    #[error("the team of player slot {} is picked twice", _0.get())]
    Twice(PlayerSlot),
    /// More players on a team than its most.
    #[error("the team {team} holds at most {most} players")]
    Most { team: DeclaredName, most: u32 },
    /// A player slot of no pick finds no team with room among those its picks leave.
    #[error("player slot {} of no team finds no team with room", _0.get())]
    Full(PlayerSlot),
}

/// Why player slot picks are none of the mode's: the terms carry another count of them, or a place
/// past a choice's values, or a host names a player slot, a choice or a value the mode lacks, picks
/// one player slot's choice twice, or gives two player slots one value of a unique choice.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PlayerSlotPickError {
    /// Picks of another count than the player slots times the mode's choices of values.
    #[error(
        "{given} player slot picks, where the player slots and the mode's choices of values take {expected}"
    )]
    Count { given: usize, expected: usize },
    /// A pick past its choice's values.
    #[error("the pick {place} of the choice {choice} of player slot {}, which has no value there", player_slot.get())]
    Place {
        player_slot: PlayerSlot,
        choice: DeclaredName,
        place: u8,
    },
    /// A pick of a player slot past the session's.
    #[error("player slot {} is none of the session's", _0.get())]
    PlayerSlot(PlayerSlot),
    /// A pick of a choice the mode does not declare, or one of avatars or loadout entries.
    #[error("the mode has no choice of values {0}")]
    Unknown(DeclaredName),
    /// A pick of a value its choice does not list.
    #[error("the choice {choice} lists no value {value}")]
    NoValue {
        choice: DeclaredName,
        value: DeclaredName,
    },
    /// Two picks of one player slot's choice.
    #[error("the choice {choice} of player slot {} is picked twice", player_slot.get())]
    Twice {
        player_slot: PlayerSlot,
        choice: DeclaredName,
    },
    /// Two player slots' picks of one value of a unique choice.
    #[error("two player slots pick the value {place} of the unique choice {choice}")]
    Taken { choice: DeclaredName, place: u8 },
}

/// Why a host's `--pick` is no player slot pick: it is not `player_slot:choice=value`, or its
/// player slot, its choice or its value does not read.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PlayerSlotPickTextError {
    #[error("a player slot's choice is picked as player_slot:choice=value")]
    Form,
    #[error("{0:?} is no player slot")]
    PlayerSlot(String),
    #[error("{0:?} is no choice's name")]
    Choice(String),
    #[error("{0:?} is no value's name")]
    Value(String),
}

/// Why a host's `--team` is no team pick: it is not `player_slot=team`, or its player slot or its
/// team does not read.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TeamPickTextError {
    #[error("a player slot's team is picked as player_slot=team")]
    Form,
    #[error("{0:?} is no player slot")]
    PlayerSlot(String),
    #[error("{0:?} is no team's name")]
    Team(String),
}

/// Why a host's `--option` is no pick: it names no value, after `=`, or its name or its value
/// does not read.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum OptionValueError {
    #[error("an option is picked as name=value")]
    NoValue,
    #[error("{0:?} is no option's name")]
    Name(String),
    #[error("{0:?} is no number")]
    Value(String),
}

/// Why the mode's teams, relations or map do not load: they name what the mode does not have.
/// Packages are untrusted, so each is an expected failure.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ModeError {
    /// More teams than a team index counts.
    #[error("more teams than a team index counts")]
    TooManyTeams,
    /// A relation of a team to itself, or of a pair the relations name before.
    #[error("a relation of \"{0}\" and \"{1}\" again, or of a team to itself")]
    RepeatedRelation(DeclaredName, DeclaredName),
    #[error("\"{0}\" names two teams")]
    RepeatedTeam(DeclaredName),
    /// A team whose most players is below its player slots.
    #[error("the team \"{0}\" holds fewer players than its player slots")]
    TeamMost(DeclaredName),
    #[error("\"{0}\" names two markers")]
    RepeatedMarker(DeclaredName),
    #[error("no team \"{0}\"")]
    UnknownTeam(DeclaredName),
    #[error("no unit type \"{0}\"")]
    UnknownUnitType(DeclaredName),
    #[error("no path \"{0}\"")]
    UnknownPath(DeclaredName),
    /// A placed unit of the type walks from an end of no path.
    #[error("a placed \"{0}\" walks from an end of no path")]
    NoPathToWalk(DeclaredName),
    /// A placed unit of the type names a rail the map lacks, or a rail and a path, is of no
    /// railcar's type, or is a car no engine of its rail stands before in the map's order.
    #[error(
        "a placed \"{unit_type}\" on rail {rail} is no railcar of a line of the map, behind an \
         engine placed before it"
    )]
    Railcar { unit_type: DeclaredName, rail: u32 },
    /// A placed unit of the type names a variation its type does not have.
    #[error("a placed \"{unit_type}\" is of variation {variation}, which its type does not have")]
    NoVariation {
        unit_type: DeclaredName,
        variation: u8,
    },
    /// A point of the map has the shape of the other metric's points.
    #[error("a point of the map does not fit its metric")]
    PointShape,
    /// The marker's region is not a simple polygon within the map's bounds of its metric, or the
    /// marker has a point too.
    #[error(
        "marker \"{0}\": the region is no simple polygon within the bounds, or has a point too"
    )]
    Region(DeclaredName),
    /// The marker is watched and has no region.
    #[error("marker \"{0}\" is watched and has no region")]
    Watched(DeclaredName),
    /// A placed unit of a spatial map gives a height, which its point holds.
    #[error("a placed unit of a spatial map gives a height")]
    SpatialHeight,
    /// A point of the map is outside its bounds.
    #[error("a map point is outside the map's bounds")]
    OutOfBounds,
    /// A placed unit of the type names an owner past the map's players, or one of another team.
    #[error("a placed \"{0}\" names an owner past the map's players or of another team")]
    Owner(DeclaredName),
}

/// Why the mode's kill bounty does not load: a fault of its data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum BountyError {
    /// A unit type gives a `[bounty]` in a mode that gives none.
    #[error("a unit type's bounty in a mode of no [bounty]")]
    NoModeBounty,
}

/// Why the mode's tallies do not load: a fault of its data.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TallyError {
    /// Two tallies take one name.
    #[error("two tallies named {0}")]
    Twice(DeclaredName),
    /// More tallies than an id holds.
    #[error("more tallies than 256")]
    Many,
}

/// Why a unit type's income is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum IncomeError {
    /// A period of more ticks than a count holds.
    #[error("an income's period fits a count of ticks")]
    Period,
}

/// Why the mode capability refused a script call: a script gave it a value it does not take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumAll)]
pub enum ModeRefusal {
    /// A count of values other than the choice's.
    ChoiceCount,
    /// A value of a unique choice another player chose.
    ChoiceTaken,
    /// A resource amount to add, take or set below 0.
    NegativeAmount,
    /// A sound's volume or a part of the mix's below 0.
    NegativeVolume,
    /// A fade of the music's of less than 0 milliseconds.
    NegativeFade,
    /// A time of the wrecks' of less than 0 milliseconds.
    NegativeWreckTime,
    /// A body with no room where it would spawn: past the bounds, or over a wall, a body that
    /// stands or one the call spawns.
    NoRoom,
    /// A `calc_damage` or a `calc_heal` that returns no number.
    NotAnAmount,
    /// A point outside the map's bounds.
    OutOfBounds,
    /// A unit of a player on another player's team: a player's units stand on its team, or on one
    /// that holds no player.
    PlayerOffTeam,
    /// A value chosen twice in one choice.
    RepeatedChoiceValue,
    /// A player's resource past what an integer holds.
    ResourceOverflow,
    /// A resource to take of which the player holds less.
    ResourceShort,
    /// A fade's table that reads as no fade, of a level outside 0 to 1, or of a phase past
    /// `u32::MAX` ticks.
    NotAFade,
    /// A camera's table that reads as no change of it, as `CameraTable::change` refuses one.
    NotACamera,
    /// A stage's table that turns no part, as `StageChange::is_valid` refuses one.
    NotAStage,
    /// A play area of no area, or past the map's bounds.
    NotAPlayArea,
    /// A shake of a strength below 0.
    NoShake,
    /// A tremor's table of no tremor, or of a radius or degrees below 0.
    NotATremor,
    /// A bounty share's text that writes no decimal from 0 to 1 of at most 9 digits.
    NotAShare,
    /// A bounty share in a mode of no `[bounty]`.
    NoBounty,
    /// A search for room of a gap not above 0, or of steps below 0 or past `GridOrder::MAX_STEPS`.
    RoomSearch,
    /// A search of rings of radii that are not two numbers, a gap not above 0, an inner ring
    /// below 0 or past the outer, or an outer ring of more than `Rings::MAX_SAMPLES` samples.
    RingSearch,
    /// A call of a rules script to what only the mode's own script does: end the match, or record
    /// a choice.
    RulesScript,
    /// A relation of a team to itself, which is friendly.
    SelfRelation,
    /// An action whose ranks are not those of the slot kind it goes in.
    SlotKindRanks,
    /// A tally of gains to pause or to count again, which the players' resources total.
    TallyOfGains,
    /// Timer data that is not `()`, a bool, an integer, a `Num`, a string, a unit, a position, or
    /// a list of units, bools, integers, `Num`s or strings.
    TimerData,
    /// More slots than a unit holds.
    TooManySlots,
    /// A timer of a new name with `Timers::MOST` held.
    TooManyTimers,
    /// A value the choice does not offer.
    UnknownChoiceValue,
    /// Who stands in, came into or left a marker that is not watched, or asked in a call of no
    /// script of the mode.
    Unwatched,
}

impl CapabilityRefusal for ModeRefusal {
    const CAPABILITY: Capability = Capability::Mode;
    const CASES: &'static [Self] = &Self::ALL;

    fn message(self) -> &'static str {
        match self {
            Self::ChoiceCount => "count of values is not the choice's",
            Self::ChoiceTaken => "value is another player's choice",
            Self::NegativeAmount => "resource amount is below 0",
            Self::NegativeVolume => "volume is below 0",
            Self::NegativeFade => "music's fade is below 0",
            Self::NegativeWreckTime => "wreck's time is below 0",
            Self::NoRoom => {
                "the body has no room there: past the bounds, or over a wall, a body that stands \
                 or one the call spawns"
            }
            Self::NotAnAmount => "calc_damage or calc_heal returns no number",
            Self::OutOfBounds => "point is outside the map's bounds",
            Self::PlayerOffTeam => "player is not on the unit's team",
            Self::RepeatedChoiceValue => "value is chosen twice",
            Self::ResourceOverflow => "player resource overflows",
            Self::ResourceShort => "player holds less of the resource",
            Self::NotAFade => {
                "fade is no table of `from` and `to` from 0 to 1 and `rise_ms`, `hold_ms` and \
                 `fall_ms` of at most 4,294,967,295 ticks"
            }
            Self::NoShake => "shake's strength is below 0",
            Self::NotATremor => {
                "tremor is no table of `radius`, `degrees` and `ms`, each 0 or more"
            }
            Self::NotAStage => {
                "stage is no table of `letterbox`, `gray`, `input`, `marks`, `sky` and `border`, at \
                 least one of them, each on or off, with `ms` for the first two"
            }
            Self::NotAPlayArea => "play area is no rectangle within the map's bounds",
            Self::NotACamera => {
                "camera is no table of a change: `at`, one of `yaw`, `turn` and `toward`, `height` \
                 and `tilt`, at least one of them, with `ms`, `ease_in_ms` and `ease_out_ms` \
                 within it, and `hold_ms` toward a unit"
            }
            Self::NotAShare => "bounty share is no decimal from 0 to 1 of at most 9 digits",
            Self::NoBounty => "the mode gives no [bounty]",
            Self::RoomSearch => {
                "a search for room takes a gap above 0 and a range of 0 to 128 gaps"
            }
            Self::RingSearch => {
                "a search of rings takes two radii, an inner from 0 to the outer, a gap above 0, \
                 and at most 4096 samples a ring"
            }
            Self::RulesScript => "only the mode's own script ends the match or records a choice",
            Self::SelfRelation => "a team's relation to itself is friendly",
            Self::SlotKindRanks => "action's ranks are not its slot kind's",
            Self::TallyOfGains => "a tally of gains counts for as long as the match runs",
            Self::TimerData => "timer data is not a value state can hold",
            Self::TooManySlots => "a unit holds at most 256 slots",
            Self::TooManyTimers => "a match holds at most 4096 timers",
            Self::UnknownChoiceValue => "value is not one the choice offers",
            Self::Unwatched => {
                "only a script of the mode asks who stands, came or left, of a watched marker"
            }
        }
    }
}

/// Why values and a default make no option. Data is untrusted, so each is an expected failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum OptionDataError {
    #[error("an option holds from 1 to 256 values")]
    Count,
    #[error("an option holds each value once")]
    Repeated,
    #[error("an option's default is one of its values")]
    NoDefault,
}

/// A timer `Timers::set` refuses: of a new name, with `Timers::MOST` held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimersFull;
