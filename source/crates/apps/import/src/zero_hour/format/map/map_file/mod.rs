use std::borrow::Cow;
use std::collections::BTreeMap;

use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;

use crate::zero_hour::format::latin_1;
use crate::zero_hour::format::look_conditions::LookConditions;
use crate::zero_hour::format::map::chunk_file::ChunkFile;
use crate::zero_hour::format::map::chunk_reader::{ChunkReader, RawChunk};
use crate::zero_hour::format::map::error::{Chunk, MapReadError, Packing};
use crate::zero_hour::format::map::map_dict::{self, DictValue};
use crate::zero_hour::format::map::map_object::MapObject;
use crate::zero_hour::format::map::map_side::{MapSide, MapSides};
use crate::zero_hour::format::map::team_template::TeamTemplate;
use crate::zero_hour::format::map::terrain::{
    BlendShape, BlendTile, CliffUv, Terrain, TerrainCell, TerrainFields, TextureClass,
};
use crate::zero_hour::format::map::time_of_day::TimeOfDay;
use crate::zero_hour::format::map::trigger_area::TriggerArea;
use crate::zero_hour::format::map::water_area::{WaterArea, WaterKind};
use crate::zero_hour::format::ref_pack;

/// A map as the game reads its `.map` file, `WorldHeightMap`'s chunks: its heights, its
/// terrain's tiles and blends, the objects the game keeps, in the file's order, and its objects'
/// lights.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ZeroHourMap {
    pub(crate) heights: MapHeights,
    /// Its cells in the file's order, one for each sample of the heights, checked to name only
    /// what it holds.
    pub(crate) terrain: Terrain,
    pub(crate) objects: Vec<MapObject>,
    /// The three lights its objects are drawn in at its time of day (`GlobalLighting`), on the
    /// game's axes, a light the file does not give as the game starts it, dark and straight down.
    pub(crate) lights: [GameLight; 3],
    /// The three lights its terrain is drawn in at its time of day, as `lights` gives its
    /// objects'.
    pub(crate) terrain_lights: [GameLight; 3],
    pub(crate) time: TimeOfDay,
    /// Its water areas, in the file's order (`PolygonTriggers`); none for a map of none.
    pub(crate) water: Vec<WaterArea>,
    /// The areas its scripts name, the other polygon triggers, in the file's order.
    pub(crate) areas: Vec<TriggerArea>,
    /// The links of its waypoints, each from the waypoint of the first id to that of the second,
    /// in the file's order (`WaypointsList`); none for a map of none.
    pub(crate) links: Vec<[i32; 2]>,
    /// The conditions its models follow: night at a time of day of night, snow when its world
    /// dictionary's `weather` is snowy.
    pub(crate) conditions: LookConditions,
    /// The label of its name in the string table, its world dictionary's `mapName`; none for a map
    /// of none.
    pub(crate) name: Option<String>,
    /// Its sides with their scripts, in the file's order (`SidesList`); none for a map of none.
    pub(crate) sides: Vec<MapSide>,
    /// Its teams, in the file's order (`SidesList`); none for a map of none.
    pub(crate) teams: Vec<TeamTemplate>,
}

/// The polygon triggers of a map: its water areas and the areas its scripts name.
#[derive(Debug, Default, PartialEq, Eq)]
struct Polygons {
    water: Vec<WaterArea>,
    areas: Vec<TriggerArea>,
}

/// What the import reads of a map's `WorldInfo`: whether its weather is snowy, and its name's
/// label, none for an empty one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct WorldInfo {
    snowy: bool,
    name: Option<String>,
}

/// A map's `GlobalLighting` as the import reads it: its time of day, and the lights of its
/// objects and of its terrain at that time.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Lighting {
    time: TimeOfDay,
    lit: Lit,
}

/// The lights of a time of day: its objects' and its terrain's.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Lit {
    objects: [GameLight; 3],
    terrain: [GameLight; 3],
}

/// `WEATHER_SNOWY`.
const SNOWY: i32 = 1;

/// One of the game's global lights: its ambient and diffuse colors, and the way its light goes,
/// which the game calls its position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GameLight {
    pub(crate) ambient: [f32; 3],
    pub(crate) diffuse: [f32; 3],
    pub(crate) position: [f32; 3],
}

impl GameLight {
    /// The light the game starts each with.
    const DARK: Self = Self {
        ambient: [0.0; 3],
        diffuse: [0.0; 3],
        position: [0.0, 0.0, -1.0],
    };
}

/// A map's heights: one byte for each sample, row after row in the file's order, each row
/// `width` samples, and the samples of its border on each side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MapHeights {
    pub(crate) width: usize,
    pub(crate) depth: usize,
    pub(crate) border: usize,
    /// The first playable boundary, in cells, the one a map starts with active; none when the
    /// file holds none.
    pub(crate) boundary: Option<[i32; 2]>,
    pub(crate) samples: Vec<u8>,
}

/// The mark that ends each blended tile (`FLAG_VAL`).
const BLEND_MARK: u32 = 0x7ADA_0000;

/// The heights' span past which a cell of a map that stores no cliff bits is a cliff:
/// `PATHFIND_CLIFF_SLOPE_LIMIT_F`, 9.8, lies between 15 and 16 steps of 0.625.
const CLIFF_STEPS: u8 = 16;

/// Which list of a map's texture classes a class is of: the terrain's, which holds one more
/// field, or the edges'.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClassForm {
    Terrain,
    Edge,
}

impl ZeroHourMap {
    /// The map whose file, packed or not, is `packed`.
    pub(crate) fn read(packed: &[u8]) -> Result<Self, MapReadError> {
        let bytes = Self::unpack(packed)?;
        let ChunkFile {
            names,
            chunks: mut reader,
        } = ChunkFile::read(&bytes)?;
        let mut chunks: [Option<RawChunk<'_>>; 8] = [const { None }; 8];
        let kinds = [
            Chunk::HeightMapData,
            Chunk::BlendTileData,
            Chunk::ObjectsList,
            Chunk::GlobalLighting,
            Chunk::WorldInfo,
            Chunk::PolygonTriggers,
            Chunk::WaypointsList,
            Chunk::SidesList,
        ];
        while !reader.is_empty() {
            let chunk = reader.chunk()?;
            let name = ChunkFile::name_of(&names, &chunk)?;
            let Some(at) = kinds.iter().position(|kind| kind.name().as_bytes() == name) else {
                continue;
            };
            if chunks[at].replace(chunk).is_some() {
                return Err(MapReadError::Twice(kinds[at]));
            }
        }
        let [
            heights,
            terrain,
            objects,
            lighting,
            world,
            polygons,
            links,
            sides,
        ] = chunks;
        let heights = Self::heights(heights.ok_or(MapReadError::Missing(Chunk::HeightMapData))?)?;
        let terrain = Self::terrain(
            terrain.ok_or(MapReadError::Missing(Chunk::BlendTileData))?,
            &heights,
        )?;
        let terrain = Terrain::new(terrain, heights.width).map_err(MapReadError::Terrain)?;
        let objects = Self::objects(
            objects.ok_or(MapReadError::Missing(Chunk::ObjectsList))?,
            &names,
        )?;
        let lighting =
            Self::lighting(lighting.ok_or(MapReadError::Missing(Chunk::GlobalLighting))?)?;
        let world = match world {
            Some(world) => Self::world(world, &names)?,
            None => WorldInfo::default(),
        };
        let Polygons { water, areas } = polygons
            .map(Self::polygons)
            .transpose()?
            .unwrap_or_default();
        let links = links.map(Self::links).transpose()?.unwrap_or_default();
        let sides = sides.map(|sides| MapSide::read_all(sides, &names));
        let MapSides { sides, teams } = sides.transpose()?.unwrap_or_default();
        Ok(Self {
            heights,
            terrain,
            objects,
            lights: lighting.lit.objects,
            terrain_lights: lighting.lit.terrain,
            time: lighting.time,
            water,
            areas,
            links,
            conditions: LookConditions {
                night: lighting.time == TimeOfDay::Night,
                snow: world.snowy,
            },
            name: world.name,
            sides,
            teams,
        })
    }

    /// The most bytes a packed map unpacks to, which its header states and no unpacker passes:
    /// more than every packed map of the install holds together (09-zero-hour.md, A size a file
    /// states has a named bound).
    const MOST_UNPACKED_BYTES: usize = 64 << 20;

    /// The file's bytes, unpacked as `CompressionManager` unpacks them: by the tag of its first
    /// four bytes, past an 8-byte header that ends with the unpacked size, refused past
    /// `MOST_UNPACKED_BYTES` before any of it unpacks, and as they are under no tag the game
    /// knows.
    fn unpack(packed: &[u8]) -> Result<Cow<'_, [u8]>, MapReadError> {
        let (Some(tag), Some(size), Some(stream)) =
            (packed.get(..4), packed.get(4..8), packed.get(8..))
        else {
            return Ok(Cow::Borrowed(packed));
        };
        let len = usize::try_from(u32::from_le_bytes(size.try_into().expect("four bytes")))
            .expect("a u32 fits usize");
        let bounded = || {
            (len <= Self::MOST_UNPACKED_BYTES)
                .then_some(len)
                .ok_or(MapReadError::Unpacked { len })
        };
        let unpacked = match tag {
            b"EAR\0" => ref_pack::decode(stream, bounded()?).map_err(MapReadError::RefPack)?,
            [b'Z', b'L', b'1'..=b'9', 0] => decompress_to_vec_zlib_with_limit(stream, bounded()?)
                .map_err(|error| MapReadError::Zlib(error.status))?,
            b"NOX\0" => return Err(MapReadError::Packing(Packing::Nox)),
            b"EAB\0" => return Err(MapReadError::Packing(Packing::BTree)),
            b"EAH\0" => return Err(MapReadError::Packing(Packing::Huffman)),
            _ => return Ok(Cow::Borrowed(packed)),
        };
        if unpacked.len() != len {
            return Err(MapReadError::PackedSize {
                written: unpacked.len(),
                len,
            });
        }
        Ok(Cow::Owned(unpacked))
    }

    /// `HeightMapData` version 4 (`WorldHeightMap::ParseHeightMapData`): its sizes, its border,
    /// its playable boundaries, of which the import keeps the first, and its samples.
    fn heights(chunk: RawChunk<'_>) -> Result<MapHeights, MapReadError> {
        chunk.check_version(Chunk::HeightMapData, 4..=4)?;
        let mut body = chunk.body;
        let width = body.count()?;
        let depth = body.count()?;
        let border = body.count()?;
        let boundaries = body.count()?;
        let mut kept = body
            .cursor
            .take(boundaries.checked_mul(8).ok_or(MapReadError::Short)?)?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&bytes| i32::from_le_bytes(bytes));
        let boundary = kept.next().zip(kept.next()).map(|(x, y)| [x, y]);
        let len = body.count()?;
        if len == 0 || Some(len) != width.checked_mul(depth) {
            return Err(MapReadError::Samples { len, width, depth });
        }
        let samples = body.cursor.take(len)?.to_vec();
        body.ended(Chunk::HeightMapData)?;
        Ok(MapHeights {
            width,
            depth,
            border,
            boundary,
            samples,
        })
    }

    /// `BlendTileData` versions 6 to 8 (`WorldHeightMap::ParseBlendTileData`): each sample's
    /// tile, blend, third blend and cliff UVs; its cliff bits, which version 6 lacks and the
    /// game makes from the heights, and which version 7 stored rows of `(width + 1) / 8` bytes
    /// of; the texture classes, the edge classes, the blended tiles and the cliff UVs, each list
    /// past an unused entry 0 that an index of 0 names.
    fn terrain(chunk: RawChunk<'_>, heights: &MapHeights) -> Result<TerrainFields, MapReadError> {
        chunk.check_version(Chunk::BlendTileData, 6..=8)?;
        let version = chunk.version;
        let mut body = chunk.body;
        let len = body.count()?;
        if len != heights.samples.len() {
            return Err(MapReadError::Samples {
                len,
                width: heights.width,
                depth: heights.depth,
            });
        }
        let tiles = body.i16s(len)?;
        let blends = body.i16s(len)?;
        let extra_blends = body.i16s(len)?;
        let cliff_uvs = body.i16s(len)?;
        let cliffs = if version == 6 {
            Self::cliffs_of_heights(heights)
        } else {
            let row = if version == 7 {
                (heights.width + 1) / 8
            } else {
                heights.width.div_ceil(8)
            };
            let bytes = body
                .cursor
                .take(row.checked_mul(heights.depth).ok_or(MapReadError::Short)?)?;
            (0..len)
                .map(|at| {
                    let (y, x) = (at / heights.width, at % heights.width);
                    x / 8 < row && bytes[y * row + x / 8] & (1 << (x % 8)) != 0
                })
                .collect()
        };
        let tile_count = body.non_negative()?;
        let blend_count = body.count()?;
        let cliff_count = body.count()?;
        let classes = (0..body.count()?)
            .map(|_| Self::texture_class(&mut body, ClassForm::Terrain))
            .collect::<Result<_, _>>()?;
        let edge_tiles = body.non_negative()?;
        let edge_classes = (0..body.count()?)
            .map(|_| Self::texture_class(&mut body, ClassForm::Edge))
            .collect::<Result<_, _>>()?;
        let blend_tiles = (1..blend_count)
            .map(|at| Self::blend_tile(&mut body, at))
            .collect::<Result<_, _>>()?;
        let cliff_tiles = (1..cliff_count)
            .map(|_| Self::cliff_uv(&mut body))
            .collect::<Result<_, _>>()?;
        body.ended(Chunk::BlendTileData)?;
        let cells = (0..len)
            .map(|at| {
                Ok(TerrainCell {
                    tile: index(tiles[at])?,
                    blend: entry(blends[at])?,
                    extra_blend: entry(extra_blends[at])?,
                    cliff_uv: entry(cliff_uvs[at])?,
                    cliff: cliffs[at],
                })
            })
            .collect::<Result<_, MapReadError>>()?;
        Ok(TerrainFields {
            cells,
            tiles: tile_count,
            classes,
            edge_tiles,
            edge_classes,
            blends: blend_tiles,
            cliffs: cliff_tiles,
        })
    }

    /// The cliff bits `initCliffFlagsFromHeights` gives: a cell is a cliff when its four
    /// corners' heights span more than `CLIFF_STEPS` − 1 steps; the last row and column are none.
    fn cliffs_of_heights(heights: &MapHeights) -> Vec<bool> {
        let MapHeights { width, samples, .. } = heights;
        (0..samples.len())
            .map(|at| {
                let (y, x) = (at / width, at % width);
                if x + 1 == *width || y + 1 == heights.depth {
                    return false;
                }
                let corners = [at, at + 1, at + width, at + width + 1].map(|at| samples[at]);
                let low = corners.iter().min().expect("four corners");
                let high = corners.iter().max().expect("four corners");
                high - low >= CLIFF_STEPS
            })
            .collect()
    }

    /// A texture class of `form`: its first tile, its count of tiles, its width in tiles, a
    /// terrain class's field the game no longer reads, and its name, by which the conversion finds
    /// its texture.
    fn texture_class(
        body: &mut ChunkReader<'_>,
        form: ClassForm,
    ) -> Result<TextureClass, MapReadError> {
        let first_tile = body.non_negative()?;
        let tiles = body.non_negative()?;
        let width = body.non_negative()?;
        if form == ClassForm::Terrain {
            body.cursor.i32()?;
        }
        let name = body.text()?;
        Ok(TextureClass {
            first_tile,
            tiles,
            width,
            name: String::from_utf8(name.to_vec())
                .ok()
                .filter(|name| name.is_ascii())
                .ok_or(MapReadError::NotAscii)?,
        })
    }

    /// The blended tile at `at` of the file's list: its tile, its four direction bytes, of
    /// which exactly one is set, its inverted bits, its long diagonal, its custom edge class or
    /// −1, and the mark that ends it.
    fn blend_tile(body: &mut ChunkReader<'_>, at: usize) -> Result<BlendTile, MapReadError> {
        let tile = index(short_index(body.cursor.i32()?)?)?;
        let [horizontal, vertical, right, left, inverted, long] =
            body.cursor.take(6)?.try_into().expect("six bytes");
        let long = long != 0;
        let shape = match [horizontal, vertical, right, left].map(|set| set != 0) {
            [true, false, false, false] => BlendShape::Horizontal,
            [false, true, false, false] => BlendShape::Vertical,
            [false, false, true, false] => BlendShape::RightDiagonal { long },
            [false, false, false, true] => BlendShape::LeftDiagonal { long },
            _ => return Err(MapReadError::BlendShape(at)),
        };
        if inverted & !0b11 != 0 {
            return Err(MapReadError::BlendInverted(at));
        }
        let custom_edge = match body.cursor.i32()? {
            -1 => None,
            edge => Some(index(short_index(edge)?)?),
        };
        if body.cursor.u32()? != BLEND_MARK {
            return Err(MapReadError::BlendMark(at));
        }
        Ok(BlendTile {
            tile,
            shape,
            inverted: inverted & 1 != 0,
            flipped: inverted & 2 != 0,
            custom_edge,
        })
    }

    /// Cliff UVs: its tile, a `[u, v]` for each corner, and two bytes the game reads as bools.
    fn cliff_uv(body: &mut ChunkReader<'_>) -> Result<CliffUv, MapReadError> {
        let tile = index(short_index(body.cursor.i32()?)?)?;
        let mut corners = [[0.0; 2]; 4];
        for corner in &mut corners {
            *corner = [body.cursor.f32()?, body.cursor.f32()?];
        }
        Ok(CliffUv {
            tile,
            corners,
            flip: body.cursor.u8()? != 0,
            mutant: body.cursor.u8()? != 0,
        })
    }

    /// `GlobalLighting` versions 1 to 3 (`WorldHeightMap::ParseLightingDataChunk`): the map's time
    /// of day, then for each of the four, the first terrain light and the first object light, from
    /// version 2 the two other object lights, from version 3 the two other terrain lights; and the
    /// shadows' color, which the import does not keep. The lights of the map's time of day, each
    /// refused when a number of it is not finite.
    fn lighting(chunk: RawChunk<'_>) -> Result<Lighting, MapReadError> {
        chunk.check_version(Chunk::GlobalLighting, 1..=3)?;
        let version = chunk.version;
        let mut body = chunk.body;
        let time = body.cursor.i32()?;
        let time = TimeOfDay::of(time).ok_or(MapReadError::TimeOfDay(time))?;
        let dark = Lit {
            objects: [GameLight::DARK; 3],
            terrain: [GameLight::DARK; 3],
        };
        let mut times = [dark; 4];
        for lit in &mut times {
            lit.terrain[0] = Self::light(&mut body)?;
            lit.objects[0] = Self::light(&mut body)?;
            if version >= 2 {
                for light in &mut lit.objects[1..] {
                    *light = Self::light(&mut body)?;
                }
            }
            if version >= 3 {
                for light in &mut lit.terrain[1..] {
                    *light = Self::light(&mut body)?;
                }
            }
        }
        if !body.is_empty() {
            body.cursor.u32()?;
        }
        body.ended(Chunk::GlobalLighting)?;
        Ok(Lighting {
            time,
            lit: times[time.index()],
        })
    }

    /// The water areas and the scripts' areas of `PolygonTriggers` versions 2 to 4
    /// (`PolygonTrigger::ParsePolygonTriggersDataChunk`): of each polygon, its name, from version
    /// 4 its layer's, its id, whether it is water, from version 3 whether it is a river and its
    /// start, then its points, each three `i32`s; a polygon of fewer than two points is dropped,
    /// as the game deletes it. Version 1, of no water areas, which the game gives one over the
    /// whole map of `GameData.ini`'s extent, no shipped map has.
    fn polygons(chunk: RawChunk<'_>) -> Result<Polygons, MapReadError> {
        chunk.check_version(Chunk::PolygonTriggers, 2..=4)?;
        let version = chunk.version;
        let mut body = chunk.body;
        let mut polygons = Polygons::default();
        for _ in 0..body.count()? {
            let name = body.text()?;
            if version >= 4 {
                body.text()?;
            }
            body.cursor.i32()?;
            let water = body.cursor.u8()? != 0;
            let river = if version >= 3 {
                let river = body.cursor.u8()? != 0;
                let start = body.cursor.i32()?;
                river.then_some(start)
            } else {
                None
            };
            let count = body.count()?;
            let mut points = Vec::new();
            let mut height = 0;
            for at in 0..count {
                let point = [body.cursor.i32()?, body.cursor.i32()?];
                let z = body.cursor.i32()?;
                if at == 0 {
                    height = z;
                }
                points.push(point);
            }
            if count < 2 {
                continue;
            }
            if !water {
                polygons.areas.push(TriggerArea {
                    name: name.to_vec(),
                    points,
                });
                continue;
            }
            let kind = match river {
                Some(start) => WaterKind::River {
                    start: usize::try_from(start).map_err(|_| MapReadError::RiverStart(start))?,
                },
                None => WaterKind::Standing,
            };
            polygons.water.push(WaterArea::new(height, points, kind));
        }
        body.ended(Chunk::PolygonTriggers)?;
        Ok(polygons)
    }

    /// The links of `WaypointsList`'s one version (`TerrainLogic::parseWaypointData`): a count,
    /// then each link's two ids, each an `i32`.
    fn links(chunk: RawChunk<'_>) -> Result<Vec<[i32; 2]>, MapReadError> {
        chunk.check_version(Chunk::WaypointsList, 1..=1)?;
        let mut body = chunk.body;
        let mut links = Vec::new();
        for _ in 0..body.count()? {
            links.push([body.cursor.i32()?, body.cursor.i32()?]);
        }
        body.ended(Chunk::WaypointsList)?;
        Ok(links)
    }

    /// The map's `WorldInfo` dictionary, its keys named by `names`: snowy as
    /// `WorldHeightMap::ParseWorldDictDataChunk` sets the game's weather from its `weather`
    /// integer, and its `mapName`'s text, as `MapCache::addMap` reads it. Its one version is the world builder's
    /// `K_WORLDDICT_VERSION_1`.
    fn world(chunk: RawChunk<'_>, names: &BTreeMap<u32, &[u8]>) -> Result<WorldInfo, MapReadError> {
        chunk.check_version(Chunk::WorldInfo, 1..=1)?;
        let mut body = chunk.body;
        let mut info = WorldInfo::default();
        map_dict::read(&mut body, names, |key, value| match key {
            b"weather" => info.snowy = matches!(value, DictValue::Int(SNOWY)),
            b"mapName" => {
                info.name = match value {
                    DictValue::Text(label) if !label.is_empty() => Some(latin_1::text(label)),
                    DictValue::Bool(_)
                    | DictValue::Int(_)
                    | DictValue::Real(_)
                    | DictValue::Text(_)
                    | DictValue::Other => None,
                };
            }
            _ => {}
        })?;
        body.ended(Chunk::WorldInfo)?;
        Ok(info)
    }

    /// A light: its ambient color, its diffuse color and its position, each three floats.
    fn light(body: &mut ChunkReader<'_>) -> Result<GameLight, MapReadError> {
        let mut values = [0.0; 9];
        for value in &mut values {
            *value = body.cursor.f32()?;
        }
        if !values.iter().all(|value| value.is_finite()) {
            return Err(MapReadError::Lighting);
        }
        let three = |from: usize| [values[from], values[from + 1], values[from + 2]];
        Ok(GameLight {
            ambient: three(0),
            diffuse: three(3),
            position: three(6),
        })
    }

    /// `ObjectsList` version 3: its `Object` chunks of version 3, each kept as the game keeps
    /// it; a chunk of another name is skipped, as the game has no parser for it.
    fn objects(
        chunk: RawChunk<'_>,
        names: &BTreeMap<u32, &[u8]>,
    ) -> Result<Vec<MapObject>, MapReadError> {
        chunk.check_version(Chunk::ObjectsList, 3..=3)?;
        let mut body = chunk.body;
        let mut objects = Vec::new();
        while !body.is_empty() {
            let mut object = body.chunk()?;
            if *names
                .get(&object.id)
                .ok_or(MapReadError::UnknownName(object.id))?
                != b"Object"
            {
                continue;
            }
            object.check_version(Chunk::Object, 3..=3)?;
            let read = MapObject::read(&mut object.body, names)?;
            object.body.ended(Chunk::Object)?;
            if read.is_kept() {
                objects.push(read);
            }
        }
        Ok(objects)
    }
}

/// An `i32` index the game keeps in an `i16`.
fn short_index(value: i32) -> Result<i16, MapReadError> {
    i16::try_from(value).map_err(|_| MapReadError::Index(value))
}

fn index(value: i16) -> Result<u16, MapReadError> {
    u16::try_from(value).map_err(|_| MapReadError::Index(value.into()))
}

/// An index into a list past its unused entry 0: `None` for 0.
fn entry(value: i16) -> Result<Option<u16>, MapReadError> {
    Ok(index(value)?.checked_sub(1))
}

#[cfg(test)]
pub(crate) mod samples;

#[cfg(test)]
mod tests;
