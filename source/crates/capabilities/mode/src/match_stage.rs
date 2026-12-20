use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::Ticks;
use campfire_players::MatchEntity;
use campfire_sim::{MatchRate, SimComponent};
use campfire_states::{Replication, SentOnChange};
use campfire_units::UnitsWorld;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// How a scene of the match stands on every player's screen, on the match's entity, which every
/// client shows as it last came (03-game-scripting.md, A scene takes the screen). It comes with the
/// first change the mode makes to it, so a match of none holds none, and its default is a match of
/// no scene.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchStage {
    /// The view in a frame of 16 to 9, black above and below it, the panels out of it.
    pub letterbox: StageFade,
    /// The world in shades of gray.
    pub gray: StageFade,
    /// The player's clicks and keys do nothing.
    pub input_held: bool,
    /// The marks drawn over units, as their gauges, do not show.
    pub marks_hidden: bool,
    /// The map's sky does not show.
    pub sky_hidden: bool,
    /// The ground past the play area shows in all of its light, no shroud over it.
    pub border_lit: bool,
    /// The minimap shows whether its player holds a radar or not, and past a hide.
    pub minimap_forced: bool,
    /// The minimap does not show, but forced.
    pub minimap_hidden: bool,
    /// The map's weather does not fall.
    pub weather_hidden: bool,
    /// How long each wreck of a life thrown while it holds stays and sinks, in place of its look's
    /// own times; none for its own.
    pub wrecks: Option<WreckTimes>,
}

/// How long a wreck stays where it lies, then how long it sinks before it is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WreckTimes {
    pub stay: Ticks,
    pub sink: Ticks,
}

/// A part of the stage that comes and goes over a time.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StageFade {
    pub on: bool,
    /// How long it takes to come, or to go, from the change that turned it, 0 for at once.
    pub lasts: Ticks,
}

/// A change of the stage as a script's table gives it: each part it turns, and the time the parts
/// that fade take, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StageChange {
    letterbox: Option<bool>,
    gray: Option<bool>,
    input: Option<bool>,
    marks: Option<bool>,
    sky: Option<bool>,
    border: Option<bool>,
    minimap: Option<bool>,
    minimap_forced: Option<bool>,
    weather: Option<bool>,
    #[serde(default)]
    ms: u64,
}

impl StageChange {
    /// Whether it turns any part, and its time is of a part that fades.
    pub(crate) const fn is_valid(self) -> bool {
        let fades = self.letterbox.is_some() || self.gray.is_some();
        let turns = fades
            || self.input.is_some()
            || self.marks.is_some()
            || self.sky.is_some()
            || self.border.is_some()
            || self.minimap.is_some()
            || self.minimap_forced.is_some()
            || self.weather.is_some();
        turns && (fades || self.ms == 0)
    }
}

impl MatchStage {
    /// Whether the minimap shows of a player who holds a radar or not, `radar`, as Zero Hour's
    /// `Radar::isRadarForced` and `isRadarHidden` decide it (03-game-scripting.md, A scene takes
    /// the screen).
    pub const fn shows_minimap(&self, radar: bool) -> bool {
        self.minimap_forced || (!self.minimap_hidden && radar)
    }

    /// Makes `change`, a valid one, to the stage of the match of `world`.
    pub(crate) fn turn(world: &mut World, change: StageChange) {
        let lasts = world.resource::<MatchRate>().window(change.ms);
        let faded = |was: StageFade, on: Option<bool>| match on {
            Some(on) if on != was.on => StageFade { on, lasts },
            _ => was,
        };
        Self::change(world, |was| Self {
            letterbox: faded(was.letterbox, change.letterbox),
            gray: faded(was.gray, change.gray),
            input_held: change.input.map_or(was.input_held, |input| !input),
            marks_hidden: change.marks.map_or(was.marks_hidden, |marks| !marks),
            sky_hidden: change.sky.map_or(was.sky_hidden, |sky| !sky),
            border_lit: change.border.unwrap_or(was.border_lit),
            minimap_forced: change.minimap_forced.unwrap_or(was.minimap_forced),
            minimap_hidden: change
                .minimap
                .map_or(was.minimap_hidden, |minimap| !minimap),
            weather_hidden: change
                .weather
                .map_or(was.weather_hidden, |weather| !weather),
            ..was
        });
    }

    /// Sets the times of the wrecks thrown from now on to `wrecks`, none for each one's own.
    pub(crate) fn set_wrecks(world: &mut World, wrecks: Option<WreckTimes>) {
        Self::change(world, |was| Self { wrecks, ..was });
    }

    /// Makes of the stage of the match of `world` what `changed` gives of it.
    fn change(world: &mut World, changed: impl FnOnce(Self) -> Self) {
        let entity = world.match_entity();
        let entity = entity.expect("a match that started has its entity");
        let mut entity = world.entity_mut(entity);
        let mut stage = entity.entry::<Self>().or_default();
        let mut stage = stage.get_mut();
        let changed = changed(*stage);
        stage.set_if_neq(changed);
    }
}

impl SimComponent for MatchStage {
    const NAME: &'static str = "mode.stage";
    type Host = MatchEntity;

    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for MatchStage {
    const KIND: DataKind = DataKind::Match;
    type Sending = SentOnChange;
}
