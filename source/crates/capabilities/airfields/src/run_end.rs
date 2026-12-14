use serde::{Deserialize, Serialize};

/// How a run's aircraft goes once its drops are done, or it gives up on them: on along its heading
/// off the map, or at once, as Zero Hour's `HeadOffMapState` flies a transport off and removes one
/// of `SelfDestructObject` (04-capabilities/airfields.md, A run flies straight and leaves past the
/// map's bounds).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunEnd {
    #[default]
    FliesOff,
    Vanishes,
}
