use std::sync::Arc;

use bevy_ecs::world::World;
use campfire_geometry::GridOrder;
use campfire_navigation::SpawningBody;
use campfire_script::{
    CallError, CallExtension, CallParams, CallStart, Commit, Frame, ListPlace, ParamScope,
    ScriptRole, ScriptValue, StateValue,
};
use campfire_sim::StableId;
use campfire_units::{AudienceAll, AudienceNone};
use campfire_values::Scalar;

use crate::call_timers::CallTimers;
use crate::choices::Choices;
use crate::game_map::GameMap;
use crate::match_end::{MatchEnd, MatchResult};
use crate::match_picks::MatchPicks;
use crate::mode_script::ModeScript;
use crate::mode_spec::ModeSpec;
use crate::mode_world::{ModeWorld, ModeWorldCrate};
use crate::player_states::PlayerStates;
use crate::region_visits::RegionVisits;
use crate::timers::Timers;

/// What the mode adds to the call frame: the mode's params, which a mode's or an AI's call reads;
/// the players' state, which every call reads and writes back; as a call of the mode's scripts
/// sees them, who came into and left each region it watches, the players' choices and how the match
/// ended, before the call or in it; as a call of
/// the mode's own script sees it, the mode's state, which it writes and reads back, and which
/// commits with the choices it makes before its effects apply; the bodies the batch's calls
/// spawned, which a body spawned next needs room from, as the batch's view holds none of them;
/// the slots the batch's calls granted each unit that stood, which a grant after them counts, as
/// the batch's view holds its slots as the batch began; the timers a call of the mode's scripts
/// holds, which a timer it sets counts against their bound; and the order its searches for room
/// visit a grid's points in, made as the mode installs, so no call orders them
/// (04-capabilities/navigation.md, A search's order has an owner).
#[derive(Debug)]
pub(crate) struct ModeCall {
    book: Arc<ModeSpec>,
    /// The mode's values as scripts read them.
    script: ModeScript,
    /// The place in the mode's list of the script the running call is of, none for another role.
    running: Option<ListPlace>,
    /// Every field of the mode's state, in the order of their names.
    pub(crate) state: Vec<StateValue>,
    /// The fields of each class, `none` and `all`, as a commit splits them.
    none: Vec<StateValue>,
    all: Vec<StateValue>,
    pub(crate) choices: Choices,
    pub(crate) result: Option<MatchResult>,
    /// The bodies the batch's committed calls spawned, then the running call's.
    pub(crate) bodies: Vec<SpawningBody>,
    pub(crate) players: PlayerStates,
    visits: RegionVisits,
    /// How many of `bodies` the batch's committed calls spawned.
    committed: usize,
    /// How many slots the batch's calls granted each unit that stood, a unit once.
    granted: Vec<(StableId, usize)>,
    /// The timers a call of the mode's scripts counts against their bound.
    pub(crate) timers: CallTimers,
    pub(crate) search_order: GridOrder,
}

impl CallExtension for ModeCall {
    /// Before the effects, as an effect may read the mode's state and the choices.
    const COMMITS: Commit = Commit::BeforeEffects;

    /// A batch holds no body an earlier batch's calls spawned, which the batch's view holds; an
    /// earlier call of the batch changes the mode's state and the choices.
    fn begin_batch(&mut self, world: &World) {
        self.bodies.clear();
        self.committed = 0;
        self.granted.clear();
        let players = self.book.teams.players();
        self.players
            .refresh(world, &self.book.schema.players, players);
    }

    /// A call of the mode's scripts reads the choices and the match's end as `world` holds them,
    /// and one of its own script the mode's state too.
    fn begin(&mut self, world: &World, start: &CallStart) -> Result<(), CallError> {
        self.players.begin();
        self.running = start.listed.filter(|_| start.role == ScriptRole::Mode);
        // A bot's think reads the choices as the match holds them, between its ticks.
        if start.role == ScriptRole::Bot {
            self.choices.clone_from(world.resource::<Choices>());
        }
        let Some(script) = self.running else {
            return Ok(());
        };
        self.timers.begin(world.resource::<Timers>(), script);
        if self.holds_mode() {
            let (none, all) = (
                world.mode_fields::<AudienceNone>(),
                world.mode_fields::<AudienceAll>(),
            );
            self.book.schema.merge_state(none, all, &mut self.state);
        }
        self.choices.clone_from(world.resource::<Choices>());
        self.visits.clone_from(world.resource::<RegionVisits>());
        self.result = world.match_end().map(MatchEnd::result);
        self.bodies.truncate(self.committed);
        Ok(())
    }

    /// Writes the state of a call of the mode's own script, each class of it unless it is what
    /// `world` holds, and its choices unless they are, as a write marks them changed.
    fn commit(&mut self, world: &mut World) {
        self.players.commit(world, &self.book.schema.players);
        if self.running.is_none() {
            return;
        }
        self.committed = self.bodies.len();
        if !self.holds_mode() {
            return;
        }
        let (none, all) = (&mut self.none, &mut self.all);
        self.book.schema.split_state(&self.state, none, all);
        world.commit_mode_fields::<AudienceNone>(none);
        world.commit_mode_fields::<AudienceAll>(all);
        if *world.resource::<Choices>() != self.choices {
            world.resource_mut::<Choices>().clone_from(&self.choices);
            world.commit_picks(MatchPicks::of(&self.book.choices, &self.choices));
        }
    }
}

impl CallParams for ModeCall {
    const SCOPE: ParamScope = ParamScope::Mode;

    fn param(&self, name: &str) -> Option<ScriptValue> {
        self.script.param_named(name)
    }

    /// None: a mode's params are read by name alone, as no effect list of the mode's numbers
    /// a param by its place.
    fn param_at(&self, _: usize) -> Option<Scalar> {
        None
    }
}

impl ModeCall {
    pub(crate) fn new(book: Arc<ModeSpec>, script: ModeScript) -> Self {
        Self {
            book,
            script,
            running: None,
            state: Vec::new(),
            none: Vec::new(),
            all: Vec::new(),
            choices: Choices::default(),
            result: None,
            bodies: Vec::new(),
            committed: 0,
            granted: Vec::new(),
            timers: CallTimers::default(),
            players: PlayerStates::default(),
            visits: RegionVisits::default(),
            search_order: GridOrder::build(),
        }
    }

    /// The place in the mode's list of the script the running call is of, which a call of the
    /// mode's role always is.
    pub(crate) const fn listed(&self) -> ListPlace {
        self.running
            .expect("a call of the mode's role runs in a script of its list")
    }

    /// Who came into and left each region the mode watches, as a call of its scripts sees them;
    /// none in another's.
    pub(crate) fn visits(&self) -> Option<&RegionVisits> {
        self.running.map(|_| &self.visits)
    }

    /// Whether the running call is of the mode's own script, which holds the mode's state and
    /// choices, and ends the match (03-game-scripting.md, Rules scripts in order).
    pub(crate) fn holds_mode(&self) -> bool {
        self.running == Some(self.book.schema.mode)
    }

    /// How many slots the batch's calls granted `id`, a unit that stood.
    pub(crate) fn granted_to(&self, id: StableId) -> usize {
        self.granted
            .iter()
            .find(|&&(granted, _)| granted == id)
            .map_or(0, |&(_, count)| count)
    }

    /// Counts `count` slots granted `id`, a unit that stood, as a grant applies.
    pub(crate) fn grant(&mut self, id: StableId, count: usize) {
        match self.granted.iter_mut().find(|(granted, _)| *granted == id) {
            Some((_, held)) => *held += count,
            None => self.granted.push((id, count)),
        }
    }

    /// The match's mode.
    pub(crate) fn spec(&self) -> Arc<ModeSpec> {
        Arc::clone(&self.book)
    }

    /// `ctx.map`.
    pub(crate) fn map(&self) -> GameMap {
        self.script.map()
    }

    /// The mode's part of `frame`, which the mode added as it installed.
    pub(crate) fn of(frame: &Frame) -> &Self {
        frame
            .extension()
            .expect("a match whose mode installed has its part of the frame")
    }

    /// The mode's part of `frame`, to change.
    pub(crate) fn of_mut(frame: &mut Frame) -> &mut Self {
        frame
            .extension_mut()
            .expect("a match whose mode installed has its part of the frame")
    }
}
