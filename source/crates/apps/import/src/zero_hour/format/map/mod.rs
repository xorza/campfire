//! The game's `.map` files.

pub(crate) mod chunk_file;
pub(crate) mod chunk_reader;
pub(crate) mod error;
pub(crate) mod map_dict;
pub(crate) mod map_file;
pub(crate) mod map_object;
pub(crate) mod map_script_list;
pub(crate) mod map_side;
pub(crate) mod mood;
pub(crate) mod skirmish_scripts;
pub(crate) mod team_template;
pub(crate) mod terrain;
pub(crate) mod time_of_day;
pub(crate) mod trigger_area;
pub(crate) mod water_area;

/// A cell of the pathfinder, 10 units wide (`PATHFIND_CELL_SIZE`), which the navigation's cells
/// take (09-zero-hour.md, Cliffs are walls).
pub(crate) const PATHFIND_CELL: i64 = 10;
