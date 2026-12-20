use schemars::generate::SchemaSettings;
use schemars::{JsonSchema, Schema};
use serde::Serialize;

use crate::tool_name::ToolName;
use crate::tool_params::{
    CameraParams, EventsParams, GameParams, PaceParams, RunParams, ShotParams, StartParams,
    UnitsParams, VitalsParams,
};

/// A tool as `tools/list` gives it: its name, title, description, the schema of its arguments,
/// the hints of what it does, and the size of result Claude Code keeps inline.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Tool {
    name: &'static str,
    title: &'static str,
    description: &'static str,
    input_schema: Schema,
    annotations: ToolHints,
    #[serde(rename = "_meta")]
    meta: ToolMeta,
}

/// What a tool does, and so the hints it gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToolEffect {
    /// It changes nothing.
    Reads,
    /// A repeat leaves what it changed as it was.
    Sets,
    /// It changes something a repeat changes again.
    Changes,
}

/// MCP's hints of what a tool does.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ToolHints {
    title: &'static str,
    read_only_hint: bool,
    destructive_hint: bool,
    idempotent_hint: bool,
    open_world_hint: bool,
}

#[derive(Debug, Serialize)]
struct ToolMeta {
    #[serde(rename = "anthropic/maxResultSizeChars")]
    max_result_size_chars: u32,
}

impl Tool {
    /// The most characters a tool's text result keeps inline in Claude Code.
    pub(crate) const RESULT_CHARS: u32 = 200_000;

    /// The tools, in the one order `tools/list` gives.
    pub(crate) fn all() -> Vec<Self> {
        ToolName::ALL.iter().copied().map(Self::of).collect()
    }

    /// The tool `name`: its title, description, schema and effect.
    fn of(name: ToolName) -> Self {
        match name {
            ToolName::GameStart => Self::new::<StartParams>(
                name,
                "Start a game",
                "Start a game: build the client and the server, then start one with its console; \
                 returns once it answers, before its load, with its handle.",
                ToolEffect::Changes,
            ),
            ToolName::GameStop => Self::new::<GameParams>(
                name,
                "Stop a game",
                "Stop a game: close its console's input, wait, then end it; gives its exit status.",
                ToolEffect::Sets,
            ),
            ToolName::GameEvents => Self::new::<EventsParams>(
                name,
                "Read a game's log",
                "Read the latest events of a game's log, by level, target and tick.",
                ToolEffect::Reads,
            ),
            ToolName::GameVitals => Self::new::<VitalsParams>(
                name,
                "Read a game's vitals",
                "Read a game's vitals, one sample a second of its frames' time and its process's \
                 memory, allocations, CPU time, faults and log warnings, the latest or up to a \
                 minute of them, a row each.",
                ToolEffect::Reads,
            ),
            ToolName::SimStatus => Self::new::<GameParams>(
                name,
                "Read the match's status",
                "Read the match's status: its phase, tick, rate, pace, state hash, players' \
                 resources and script failures.",
                ToolEffect::Reads,
            ),
            ToolName::SimUnits => Self::new::<UnitsParams>(
                name,
                "Table the match's units",
                "Table the match's units: of a player slot, a team, a type, ids or a probe state, \
                 concise unless asked, in pages.",
                ToolEffect::Reads,
            ),
            ToolName::SimRun => Self::new::<RunParams>(
                name,
                "Run the match",
                "Run a local match as fast as its server sustains to a tick, a count of ticks or \
                 until a condition holds, then pause; gives the tick it paused at and why.",
                ToolEffect::Changes,
            ),
            ToolName::SimPace => Self::new::<PaceParams>(
                name,
                "Set the match's pace",
                "Pause a local match, play it on, or set its speed.",
                ToolEffect::Sets,
            ),
            ToolName::ViewScreenshot => Self::new::<ShotParams>(
                name,
                "Show the client's window",
                "Screenshot the client's window, a rectangle of the last screenshot's pixels or \
                 the box round units, scaled to fit an image Claude reads at its own pixels.",
                ToolEffect::Reads,
            ),
            ToolName::ViewCamera => Self::new::<CameraParams>(
                name,
                "Move the client's camera",
                "Read the client's camera, set its pose, or turn it to a unit or a point.",
                ToolEffect::Sets,
            ),
        }
    }

    /// A tool of the arguments `P`, whose schema is JSON Schema 2020-12's, MCP's dialect unless a
    /// schema names another, its root's title and description, the params type's own, left out
    /// for the tool's.
    fn new<P: JsonSchema>(
        name: ToolName,
        title: &'static str,
        description: &'static str,
        effect: ToolEffect,
    ) -> Self {
        let mut input_schema = SchemaSettings::draft2020_12()
            .into_generator()
            .into_root_schema_for::<P>();
        input_schema.remove("title");
        input_schema.remove("description");
        assert_eq!(
            input_schema.get("type").and_then(|kind| kind.as_str()),
            Some("object"),
            "a tool's arguments are an object, as MCP asks"
        );
        Self {
            name: name.name(),
            title,
            description,
            input_schema,
            annotations: ToolHints {
                title,
                read_only_hint: effect == ToolEffect::Reads,
                destructive_hint: false,
                idempotent_hint: effect != ToolEffect::Changes,
                open_world_hint: false,
            },
            meta: ToolMeta {
                max_result_size_chars: Self::RESULT_CHARS,
            },
        }
    }
}
