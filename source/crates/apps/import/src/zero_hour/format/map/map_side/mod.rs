use std::collections::BTreeMap;

use campfire_math::Num;

use crate::zero_hour::format::map::chunk_file::ChunkFile;
use crate::zero_hour::format::map::chunk_reader::{ChunkReader, RawChunk};
use crate::zero_hour::format::map::error::{Chunk, MapReadError};
use crate::zero_hour::format::map::map_dict::{self, DictValue};
use crate::zero_hour::format::map::map_object::object_state::{
    ObjectProperty, ObjectState, PanelFlag,
};
use crate::zero_hour::format::map::map_script_list::MapScriptList;
use crate::zero_hour::format::map::team_template::TeamTemplate;
use crate::zero_hour::format::{game_float, latin_1};

/// A side of a map's `SidesList`, as `SidesList::ParseSidesDataChunk` reads one: its player's
/// name, empty for the neutral side, its faction's, its player template's name, its color,
/// `playerColor`'s red, green and blue, none where it gives none, whether a person plays it, the names of the sides it regards as allies and as enemies, in the order its lists
/// give them, its build list, in the file's order, and its scripts, none for a side the file gives
/// no list of.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct MapSide {
    pub(crate) name: String,
    pub(crate) faction: String,
    pub(crate) color: Option<[u8; 3]>,
    pub(crate) is_human: bool,
    pub(crate) allies: Vec<String>,
    pub(crate) enemies: Vec<String>,
    pub(crate) build_list: Vec<MapBuild>,
    pub(crate) scripts: MapScriptList,
}

/// A structure of a side's build list, as `ParseSidesDataChunk` reads one: the name a script
/// knows its building by, empty for none, its object's template, its point on the ground, its
/// height forced to 0, its angle in radians, whether it stands at the start, its rebuilds,
/// `u32::MAX` for unlimited (`UNLIMITED_REBUILDS`), the script its building runs as it is built,
/// its health in percent, and whether it may not be sold; the game's defaults where the chunk is
/// of a version before 3.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MapBuild {
    pub(crate) name: String,
    pub(crate) kind: String,
    pub(crate) point: [f32; 2],
    pub(crate) angle: f32,
    pub(crate) initially_built: bool,
    pub(crate) rebuilds: u32,
    pub(crate) script: String,
    pub(crate) health_percent: i32,
    pub(crate) unsellable: bool,
}

/// A map's `SidesList`: its sides, in the file's order, and its teams, each side's default one
/// among them, in the file's order.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct MapSides {
    pub(crate) sides: Vec<MapSide>,
    pub(crate) teams: Vec<TeamTemplate>,
}

impl MapSide {
    /// The most sides a map holds (`MAX_PLAYER_COUNT`), past which the game stops its read in
    /// the middle of the chunk.
    const MOST: usize = 16;

    /// The sides and the teams of `chunk`, a `SidesList` of version 1 to 3, whose names `names`
    /// gives, each side with the list of its place in the chunk's `PlayerScriptsList`, a list past
    /// the sides dropped as the game drops it; an error for more sides than the game reads.
    pub(crate) fn read_all(
        chunk: RawChunk<'_>,
        names: &BTreeMap<u32, &[u8]>,
    ) -> Result<MapSides, MapReadError> {
        chunk.check_version(Chunk::SidesList, 1..=3)?;
        let mut body = chunk.body;
        let count = body.count()?;
        if count > Self::MOST {
            return Err(MapReadError::SideCount(count));
        }
        let mut sides = Vec::with_capacity(count);
        for _ in 0..count {
            let mut side = Self::default();
            // A value of another type reads as the game's `Dict` reads it: an empty text, or false.
            map_dict::read(&mut body, names, |key, value| {
                let text = value.text().map(latin_1::text);
                let names = || Self::names(text.as_deref().unwrap_or_default());
                match key {
                    b"playerName" => side.name = text.unwrap_or_default(),
                    b"playerFaction" => side.faction = text.unwrap_or_default(),
                    // `Player::initFromDict` takes the integer's low three bytes, its alpha whole.
                    b"playerColor" => {
                        side.color = match value {
                            DictValue::Int(color) => {
                                let [blue, green, red, _] = color.to_le_bytes();
                                Some([red, green, blue])
                            }
                            _ => None,
                        };
                    }
                    b"playerIsHuman" => side.is_human = matches!(value, DictValue::Bool(true)),
                    b"playerAllies" => side.allies = names(),
                    b"playerEnemies" => side.enemies = names(),
                    _ => {}
                }
            })?;
            side.build_list = MapBuild::read_all(&mut body, chunk.version)?;
            sides.push(side);
        }
        let mut teams = Vec::new();
        if chunk.version >= 2 {
            for _ in 0..body.count()? {
                teams.push(TeamTemplate::read(&mut body, names)?);
            }
        }
        while !body.is_empty() {
            let inner = body.chunk()?;
            if ChunkFile::name_of(names, &inner)? != b"PlayerScriptsList" {
                continue;
            }
            let lists = MapScriptList::read_all(inner, names)?;
            for (side, scripts) in sides.iter_mut().zip(lists) {
                side.scripts = scripts;
            }
        }
        Ok(MapSides { sides, teams })
    }

    /// The names of a side's list of `text`, each a token between spaces, tabs or line ends, as
    /// `AsciiString::nextToken` splits it.
    fn names(text: &str) -> Vec<String> {
        text.split([' ', '\t', '\r', '\n'])
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect()
    }
}

impl MapBuild {
    /// The rebuilds of an entry that rebuilds its building with no end (`UNLIMITED_REBUILDS`).
    pub(crate) const UNLIMITED: u32 = u32::MAX;

    /// The build list at the front of `body`, of a `SidesList` of `version`.
    fn read_all(body: &mut ChunkReader<'_>, version: u16) -> Result<Vec<Self>, MapReadError> {
        let count = body.count()?;
        let mut builds = Vec::with_capacity(count);
        for _ in 0..count {
            let name = latin_1::text(body.text()?);
            let kind = latin_1::text(body.text()?);
            let point = [body.cursor.f32()?, body.cursor.f32()?];
            body.cursor.f32()?;
            let angle = body.cursor.f32()?;
            let initially_built = body.cursor.u8()? != 0;
            let rebuilds = body.cursor.u32()?;
            let mut build = Self {
                name,
                kind,
                point,
                angle,
                initially_built,
                rebuilds,
                script: String::new(),
                health_percent: 100,
                unsellable: false,
            };
            if version >= 3 {
                build.script = latin_1::text(body.text()?);
                build.health_percent = body.cursor.i32()?;
                // Whether it whines, then whether it may not be sold, then whether it may be
                // repaired.
                body.cursor.u8()?;
                build.unsellable = body.cursor.u8()? != 0;
                body.cursor.u8()?;
            }
            builds.push(build);
        }
        Ok(builds)
    }

    /// Where its building stands on the game's ground, exactly; `None` for a coordinate no `Num`
    /// holds.
    pub(crate) fn ground(&self) -> Option<[Num; 2]> {
        let [x, y] = self.point.map(|axis| game_float::to_num(axis).ok());
        Some([x?, y?])
    }

    /// What its building is given as it stands, as `buildStructureNow` gives it: its health and
    /// whether it may not be sold, and its script, a property the import makes nothing of, which
    /// names none as `<none>` or empty.
    pub(crate) fn state(&self) -> ObjectState {
        let mut state = ObjectState {
            flags: BTreeMap::from([(PanelFlag::Unsellable, self.unsellable)]),
            health_percent: Some(self.health_percent),
            ..ObjectState::default()
        };
        if !self.script.is_empty() && self.script != Self::NO_SCRIPT {
            state.others.insert(ObjectProperty::Script);
        }
        state
    }

    /// The script a build list's entry names as it names none, as the editor writes it.
    const NO_SCRIPT: &str = "<none>";
}

#[cfg(test)]
mod tests;
