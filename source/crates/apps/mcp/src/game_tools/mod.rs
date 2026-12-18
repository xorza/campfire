use std::ffi::OsString;
use std::fmt::Write as _;
use std::num::NonZeroU32;
use std::sync::Arc;

use campfire_codec::{Json, JsonValue};
use campfire_console::{
    CameraAsk, CameraPose, ConsoleAnswer, ConsoleAsk, ConsoleEvent, Detail, EventLevel, GameRole,
    PaceAsk, PaceStatus, Reply, RunAsk, RunStop, SessionStatus, ShotAsk, ShotRegion, UnitSelection,
    UnitTable, UnitsAsk, VitalsAsk, VitalsTable,
};
use serde::de::DeserializeOwned;

use crate::call_cancel::CallCancel;
use crate::call_result::CallResult;
use crate::error::GameFailure;
use crate::event_ring::EventFilter;
use crate::game_kind::GameKind;
use crate::games::Games;
use crate::tool_name::ToolName;
use crate::tool_params::{
    CameraParams, EventsParams, GameParams, PaceParams, RunParams, ShotParams, StartParams,
    UnitsParams, VitalsParams,
};

/// The tools that start, read and drive this workspace's games (02-engine-core.md, Tools by
/// outcome, by what they act on): `game_` acts on the processes, `sim_` on the match.
#[derive(Debug, Clone)]
pub(crate) struct GameTools {
    games: Arc<Games>,
}

/// The rows of a table unless a call names a limit.
const TABLE_ROWS: u32 = 100;

/// The events of a read unless a call names a limit.
const EVENTS: u32 = 50;

impl GameTools {
    pub(crate) const fn new(games: Arc<Games>) -> Self {
        Self { games }
    }

    /// The result of the call `name` of `arguments`, which `cancel` ends; a failure is the
    /// result, which says what to change.
    pub(crate) fn answer(
        &self,
        name: ToolName,
        arguments: Option<&JsonValue>,
        cancel: &CallCancel,
    ) -> CallResult {
        self.call(name, arguments, cancel)
            .unwrap_or_else(|failure| CallResult::failure(&failure))
    }

    /// Stops the games, and starts no more, as the server stops.
    pub(crate) fn close(&self) {
        self.games.stop_all();
    }

    fn call(
        &self,
        name: ToolName,
        arguments: Option<&JsonValue>,
        cancel: &CallCancel,
    ) -> Result<CallResult, GameFailure> {
        let text = match name {
            ToolName::GameStart => {
                let params: StartParams = Self::read(arguments)?;
                let args: Vec<OsString> = params.args.into_iter().map(OsString::from).collect();
                let profile = params.profile.unwrap_or_default();
                let launched = self.games.start(params.game, &args, profile, cancel)?;
                let role = match launched.opening.role {
                    GameRole::Client => "client",
                    GameRole::Server => "server",
                };
                let mut text = format!(
                    "started game {} of the {role}, console {}",
                    launched.handle, launched.opening.fingerprint
                );
                if params.game == GameKind::Client {
                    text.push_str("; a local match starts paused after its first tick");
                }
                if launched.own_newer {
                    text.push_str(
                        "\nthis MCP server's binary on disk is newer than its process: restart \
                         it (/mcp) to load it",
                    );
                }
                text
            }
            ToolName::GameStop => {
                let params: GameParams = Self::read(arguments)?;
                let stopped = self.games.stop(params.handle)?;
                format!("stopped game {}: {}", stopped.handle, stopped.status)
            }
            ToolName::GameEvents => {
                let params: EventsParams = Self::read(arguments)?;
                let game = self.games.get(params.handle)?;
                let filter = EventFilter {
                    level: params.level.unwrap_or(EventLevel::Info),
                    target: params.target,
                    since_tick: params.since_tick,
                    limit: usize::try_from(params.limit.unwrap_or(EVENTS)).expect("a u32 fits"),
                };
                Self::events_text(&game.events(filter))
            }
            ToolName::GameVitals => {
                let params: VitalsParams = Self::read(arguments)?;
                let game = self.games.get(params.handle)?;
                let ask = ConsoleAsk::Vitals(VitalsAsk {
                    seconds: params.seconds.unwrap_or(NonZeroU32::MIN),
                });
                Self::reply_text(&game.ask(ask)?)
            }
            ToolName::SimStatus => {
                let params: GameParams = Self::read(arguments)?;
                let game = self.games.get(params.handle)?;
                Self::reply_text(&game.ask(ConsoleAsk::Status)?)
            }
            ToolName::SimUnits => {
                let params: UnitsParams = Self::read(arguments)?;
                let game = self.games.get(params.handle)?;
                let ask = UnitsAsk {
                    units: params.units.unwrap_or(UnitSelection::All),
                    detail: params.detail.unwrap_or(Detail::Concise),
                    first: params.first.unwrap_or(0),
                    limit: Some(params.limit.unwrap_or(TABLE_ROWS)),
                };
                Self::reply_text(&game.ask(ConsoleAsk::Units(ask))?)
            }
            ToolName::SimRun => {
                let params: RunParams = Self::read(arguments)?;
                let game = self.games.get(params.handle)?;
                // The game counts a run's ticks from the tick it starts at, so nothing here
                // sums them (02-engine-core.md, The game counts a run's ticks).
                let ask = ConsoleAsk::Run(RunAsk {
                    to: params.to,
                    wall_seconds: params.wall_seconds,
                });
                Self::reply_text(&game.ask_until(ask, cancel)?)
            }
            ToolName::SimPace => {
                let params: PaceParams = Self::read(arguments)?;
                let game = self.games.get(params.handle)?;
                let ask = ConsoleAsk::Pace(PaceAsk {
                    paused: params.paused,
                    speed: params.speed,
                });
                Self::reply_text(&game.ask(ask)?)
            }
            ToolName::ViewScreenshot => {
                let params: ShotParams = Self::read(arguments)?;
                let game = self.games.get(params.handle)?;
                let ask = ConsoleAsk::Screenshot(ShotAsk {
                    region: params.region.unwrap_or(ShotRegion::Window),
                });
                let reply = game.ask(ask)?;
                let ConsoleAnswer::Screenshot(shot) = reply.answer else {
                    return Ok(CallResult::text(Self::reply_text(&reply)));
                };
                let tick = reply.tick.map_or_else(
                    || "before tick 0".to_owned(),
                    |tick| format!("after tick {tick}"),
                );
                let [x, y] = shot.origin;
                let text = format!(
                    "{tick}: {} × {} px of the window's frame from ({x}, {y}), {} image px a frame \
                     px; {}",
                    shot.width,
                    shot.height,
                    shot.scale,
                    Self::pose_text(shot.camera)
                );
                return Ok(CallResult::screenshot(text, shot.png));
            }
            ToolName::ViewCamera => {
                let params: CameraParams = Self::read(arguments)?;
                let game = self.games.get(params.handle)?;
                let ask = ConsoleAsk::Camera(params.camera.unwrap_or(CameraAsk::Read));
                Self::reply_text(&game.ask(ask)?)
            }
        };
        Ok(CallResult::text(text))
    }

    /// A camera's pose as the agent reads it.
    fn pose_text(pose: CameraPose) -> String {
        let [x, z] = pose.pivot;
        format!(
            "camera at the point ({x}, {z}), yaw {} rad, pitch {} rad, {} m up",
            pose.yaw, pose.pitch, pose.height
        )
    }

    /// The arguments `P` of a call, none read as an empty object; a failure that says why they
    /// do not read.
    fn read<P: DeserializeOwned>(arguments: Option<&JsonValue>) -> Result<P, GameFailure> {
        let read = match arguments {
            Some(arguments) => arguments.read(),
            None => Json::parse("{}"),
        };
        read.map_err(GameFailure::Arguments)
    }

    /// A reply as the agent reads it.
    fn reply_text(reply: &Reply) -> String {
        let tick = reply.tick.map_or_else(
            || "before tick 0".to_owned(),
            |tick| format!("after tick {tick}"),
        );
        match &reply.answer {
            ConsoleAnswer::Status(status) => Self::status_text(&tick, status),
            ConsoleAnswer::Units(table) => Self::table_text(table),
            ConsoleAnswer::Ran(stop) => {
                let why = match stop {
                    RunStop::Reached => "it ran its tick",
                    RunStop::Held => "its condition held",
                    RunStop::WallTime => "its wall time passed",
                    RunStop::Cancelled => "a cancel ended it",
                    RunStop::MatchEnded => "the match ended",
                };
                format!("paused {tick}: {why}")
            }
            ConsoleAnswer::Cancelled => "cancelled".to_owned(),
            ConsoleAnswer::Paced(pace) => format!("{tick}, {}", Self::pace_text(*pace)),
            ConsoleAnswer::Screenshot(shot) => format!(
                "{tick}: a screenshot of {} × {} px",
                shot.width, shot.height
            ),
            ConsoleAnswer::Camera(pose) => format!("{tick}: {}", Self::pose_text(*pose)),
            ConsoleAnswer::Vitals(table) => Self::vitals_text(&tick, table),
            ConsoleAnswer::Refused(refusal) => format!("refused: {refusal:?}"),
        }
    }

    fn pace_text(pace: PaceStatus) -> String {
        let state = if pace.paused { "paused" } else { "playing" };
        format!("{state} at {:?} speed", pace.speed).to_lowercase()
    }

    fn status_text(tick: &str, status: &SessionStatus) -> String {
        let mut text = format!("{tick}, {:?}", status.phase).to_lowercase();
        if let Some(rate) = status.rate {
            write!(text, ", {rate} ticks a second").expect("text writes");
        }
        if let Some(pace) = status.pace {
            write!(text, ", {}", Self::pace_text(pace)).expect("text writes");
        }
        if let Some(hash) = &status.state_hash {
            write!(text, "\nstate hash {hash}").expect("text writes");
        }
        for player in &status.players {
            let resources: Vec<String> = (player.resources.iter())
                .map(|(name, amount)| format!("{name} {amount}"))
                .collect();
            let resources = if resources.is_empty() {
                "no resources".to_owned()
            } else {
                resources.join(", ")
            };
            write!(text, "\nplayer slot {}: {resources}", player.player_slot).expect("text writes");
        }
        let failures = &status.script_failures;
        write!(text, "\nscript failures: {}", failures.count).expect("text writes");
        if let Some(latest) = &failures.latest {
            write!(
                text,
                ", the latest at tick {}, {}: {}",
                latest.tick, latest.hook, latest.error
            )
            .expect("text writes");
        }
        text
    }

    /// A table, with the rows it left when it is cut, and how to read them (02-engine-core.md, A
    /// table comes in pages).
    fn table_text(table: &UnitTable) -> String {
        let mut text = table.text.trim_end().to_owned();
        if table.shown < table.selected {
            let end = table.first + table.shown;
            write!(
                text,
                "\nrows {} to {end} of {}",
                table.first, table.selected
            )
            .expect("text writes");
            if end < table.selected {
                let left = table.selected - end;
                write!(text, "; {left} more from first = {end}").expect("text writes");
            }
            text.push_str("; narrow the units by player_slot, team, type, ids or state");
        }
        text
    }

    /// A table of vitals, with what its columns are.
    fn vitals_text(tick: &str, table: &VitalsTable) -> String {
        if table.held == 0 {
            return format!(
                "{tick}: no sample yet; the first comes a second after the game's first frame"
            );
        }
        format!(
            "{tick}: the latest {} of the {} samples held, one a second, each column headed by \
             how many samples before the latest it is\n{}",
            table.shown,
            table.held,
            table.text.trim_end()
        )
    }

    fn events_text(events: &[ConsoleEvent]) -> String {
        if events.is_empty() {
            return "no event".to_owned();
        }
        let mut text = String::new();
        for event in events {
            let tick = event
                .tick
                .map_or_else(String::new, |tick| format!("tick {tick} "));
            let level = format!("{:?}", event.level).to_lowercase();
            writeln!(text, "{tick}{level} {event}").expect("text writes");
        }
        text
    }
}

#[cfg(test)]
mod tests;
