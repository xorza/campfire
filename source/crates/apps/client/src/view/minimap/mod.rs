use std::num::NonZeroUsize;

use bevy::app::{App, Plugin, PostStartup, Update};
use bevy::asset::{Assets, Handle, RenderAssetUsages};
use bevy::camera::visibility::Visibility;
use bevy::camera::{Camera, Camera3d};
use bevy::ecs::change_detection::{DetectChanges, DetectChangesMut, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::entity_disabling::Disabled;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::message::MessageWriter;
use bevy::ecs::query::{Added, Allow, Changed, Or, With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::{resource_added, resource_exists};
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut, Single};
use bevy::image::{Image, ImageSampler};
use bevy::input::ButtonInput;
use bevy::input::mouse::MouseButton;
use bevy::math::{DVec2, Vec2, Vec3};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::transform::components::GlobalTransform;
use bevy::ui::widget::ImageNode;
use bevy::ui::{Node, PositionType, RelativeCursorPosition, Val};
use campfire_client_files::{Minimap, RadarShown, TerrainQuads};
use campfire_names::MatchNames;
use campfire_net::PendingOrders;
use campfire_orders::OrdersDirective;
use campfire_sim::{MatchRate, Position, SimTick, Unpredicted};
use campfire_units::{Dead, HeightGrid, Owner, TypeOriginBook};
use campfire_values::{NameId, Tag, UnitTags, UnitType};
use campfire_vision::{CellBits, ExploredCells, SeenCells};

use crate::input_map::{Act, InputMap};
use crate::own_player::OwnPlayer;
use crate::selection::{Selection, SelectionVoice};
use crate::ui_style::PanelRoot;
use crate::view::bar_homes::{BarHomes, BarSystems};
use crate::view::camera_rig::CameraRig;
use crate::view::client_data::ClientLoad;
use crate::view::client_data::terrain_image::TerrainImage;
use crate::view::float_num::{FloatNum, ground_point};
use crate::view::fog::{FogSight, MatchFog};
use crate::view::guise::Guise;
use crate::view::match_colors::MatchColors;
use crate::view::match_hud::MatchHud;
use crate::view::minimap::radar_events::{AttackMarked, EventTime, RadarEvents};
use crate::view::worn::{ChangedWorn, Worn};

/// The minimap's terrain, as the client composes it at load (02-engine-core.md, The minimap is
/// drawn from the terrain at load): its cells across and down, the frame that places them on the
/// ground, and each cell's color, row 0 at the least z, as `W3DRadar::buildTerrainTexture` gives
/// each radar cell the terrain's color averaged over the cells round it and darkened by its height.
#[derive(Resource, Debug, Clone, PartialEq)]
pub(crate) struct MinimapGround {
    side: usize,
    frame: Frame,
    colors: Vec<[u8; 3]>,
}

/// What the minimap's terrain is composed of: the terrain's composed texture, its ground quads, and
/// the height grid they lie on.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TerrainSource<'t> {
    pub(crate) image: &'t TerrainImage,
    pub(crate) quads: &'t TerrainQuads,
    pub(crate) grid: &'t HeightGrid,
}

/// The fog that lights the minimap's terrain: as `sight` shows it, and each cell's fog cell, none
/// for one past the fog's.
#[derive(Debug, Clone, Copy)]
struct FogLight<'f> {
    fog: &'f MatchFog,
    sight: FogSight<'f>,
    cells: &'f [Option<usize>],
}

/// Where a square grid of `side` cells stands on the ground: its corner of the least x and z, and
/// its width and depth, in meters.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Frame {
    corner: Vec2,
    size: Vec2,
}

/// The minimap as the client shows it: its look, its image, which it writes again as what it
/// draws changes, its radar, and each cell's fog cell, once the fog loaded.
#[derive(Resource, Debug)]
pub(crate) struct MinimapView {
    look: Minimap,
    image: Handle<Image>,
    radar: Radar,
    fog_cells: Vec<Option<usize>>,
    /// Who sees a unit of each type on the minimap, by the type's place.
    shown: Vec<RadarShown>,
}

/// What shows the minimap: nothing, as a mode of no radar tag; its tag, once the match's names
/// resolve it; or a tag the match lacks, which shows it never; or a tag not yet resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Radar {
    None,
    Unresolved,
    Tag(Tag),
    Unknown,
}

/// On the minimap's node.
#[derive(Component, Debug)]
struct MinimapNode;

/// The minimap: a node at the window's bottom left, or in the control bar's window of it once the
/// bar lays (02-engine-core.md, The HUD's parts draw in the bar's windows), of the terrain, the
/// fog, the units its player sees and the camera's view, shown while its player holds a radar,
/// which a click moves the camera from and a right click orders the selection's move from
/// (02-engine-core.md, A minimap click moves the camera, a right click orders a move).
#[derive(Debug)]
pub(crate) struct MinimapPlugin;

/// The side of the minimap's node, in pixels, and its inset from the window's corner.
const SIDE_PX: f32 = 256.0;
const INSET_PX: f32 = 12.0;
/// The color of the camera's view on the minimap.
const VIEW: [u8; 3] = [255, 255, 255];

/// The units the minimap draws whose place, team, guise or owner changed, that died, or that
/// entered a container, which draws no rider, since its last frame; those that left, lived again,
/// came out of a container or lost their guise are read apart, as their parts went.
type ChangedUnits<'w, 's> = Query<
    'w,
    's,
    (),
    (
        Or<(
            Changed<Position>,
            ChangedWorn,
            Changed<Guise>,
            Added<Dead>,
            Added<Disabled>,
        )>,
        Allow<Unpredicted>,
        Allow<Disabled>,
    ),
>;

impl Plugin for MinimapPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<AttackMarked>();
        app.add_systems(PostStartup, MinimapView::spawn.before(ClientLoad::drop));
        app.add_systems(
            Update,
            (
                MinimapView::move_in
                    .run_if(resource_added::<BarHomes>)
                    .after(BarSystems),
                MinimapView::show,
                RadarEvents::hear.run_if(resource_exists::<MatchRate>),
                RadarEvents::hear_beacons,
                RadarEvents::hear_cues,
                MinimapView::draw,
                MinimapView::click,
                RadarEvents::view_last.run_if(InputMap::on(&[Act::ViewEvent])),
            )
                .chain()
                .run_if(resource_exists::<MinimapView>),
        );
    }
}

impl MinimapGround {
    /// The minimap of `look`'s cells over `grid`, colored from `image` by the ground `quads` lay
    /// on it: each cell the texel its center's quad shows there, averaged with the cells round it,
    /// then darkened by `look`'s share as its ground lies below the map's highest, as the release
    /// game darkens a radar cell by its height below the map's highest (`interpolateColorForHeight`
    /// called with the map's highest as its middle).
    #[expect(
        clippy::cast_sign_loss,
        reason = "each place and each color is cast once it stands at 0 or more"
    )]
    pub(crate) fn of(terrain: TerrainSource<'_>, look: &Minimap) -> Self {
        let TerrainSource { image, quads, grid } = terrain;
        let side = NonZeroUsize::from(look.cells).get();
        let [ox, oz] = grid.origin().map(FloatNum::float);
        let [fx, fz] = grid.far_corner().map(FloatNum::float);
        let frame = Frame {
            corner: Vec2::new(ox.min(fx), oz.min(fz)),
            size: Vec2::new((fx - ox).abs(), (fz - oz).abs()),
        };
        let cell = grid.cell().float();
        let step = grid.step().float();
        let columns = grid.columns() as usize;
        let samples = grid.samples();
        let height = |at: Vec2| {
            let column = (((at.x - ox) / cell).round().max(0.0) as usize).min(columns - 1);
            let rows = samples.len() / columns;
            let row = (((at.y - oz) / cell).round().max(0.0) as usize).min(rows - 1);
            f32::from(samples[row * columns + column]) * step
        };
        let [lowest, highest] = samples.iter().fold([u8::MAX, 0], |[low, high], &sample| {
            [low.min(sample), high.max(sample)]
        });
        let [lowest, highest] = [lowest, highest].map(|sample| f32::from(sample) * step);
        let texels: Vec<[u8; 3]> = (0..side * side)
            .map(|at| image.texel(Self::uv(quads, grid, frame.center(side, at))))
            .collect();
        let dark = f32::from(look.dark) / 100.0;
        let colors = (0..side * side)
            .map(|at| {
                let (column, row) = (at % side, at / side);
                let mut sum = [0_u32; 3];
                let mut count = 0;
                for near_row in row.saturating_sub(1)..=(row + 1).min(side - 1) {
                    for near in column.saturating_sub(1)..=(column + 1).min(side - 1) {
                        let texel = texels[near_row * side + near];
                        for (sum, channel) in sum.iter_mut().zip(texel) {
                            *sum += u32::from(channel);
                        }
                        count += 1;
                    }
                }
                let below = if highest > lowest {
                    (highest - height(frame.center(side, at))) / (highest - lowest)
                } else {
                    0.0
                };
                let light = 1.0 - dark * below;
                sum.map(|sum| (sum as f32 / count as f32 * light).round() as u8)
            })
            .collect();
        Self {
            side,
            frame,
            colors,
        }
    }

    /// The point of the terrain's texture the ground quad under `at` shows there, in texels.
    #[expect(
        clippy::cast_sign_loss,
        reason = "a place is cast once it is clamped at 0 or more"
    )]
    fn uv(quads: &TerrainQuads, grid: &HeightGrid, at: Vec2) -> Vec2 {
        let [ox, oz] = grid.origin().map(FloatNum::float);
        let cell = grid.cell().float();
        let cells = quads.columns.saturating_sub(1).max(1) as usize;
        let rows = (quads.ground.len() / cells).max(1);
        let along = |offset: f32, count: usize| {
            let at = (offset / cell).clamp(0.0, count as f32 - f32::EPSILON);
            (at.floor() as usize, at.fract())
        };
        let (column, across) = along(at.x - ox, cells);
        let (row, down) = along(at.y - oz, rows);
        let Some(quad) = quads.ground.get(row * cells + column) else {
            return Vec2::ZERO;
        };
        let [a, b, c, d] = quad.uv;
        let top = a.lerp(b, across);
        let bottom = d.lerp(c, across);
        top.lerp(bottom, down)
    }
}

impl MinimapGround {
    /// Writes the terrain over `texels`: each cell's color, lit as `fog` lights its fog cell, and
    /// whole with no fog or past it.
    fn terrain(&self, texels: &mut [u8], fog: Option<FogLight<'_>>) {
        let texels = texels.as_chunks_mut::<4>().0.iter_mut();
        for (at, (texel, color)) in texels.zip(&self.colors).enumerate() {
            let light = fog.and_then(|light| {
                let cell = light.cells.get(at).copied().flatten()?;
                Some(light.fog.light(light.sight, cell))
            });
            let light = light.unwrap_or([u8::MAX; 3]);
            let lit: [u8; 3] = std::array::from_fn(|channel| {
                let product = u32::from(color[channel]) * u32::from(light[channel]);
                u8::try_from((product + 127) / 255)
                    .expect("a product of two bytes over 255 fits a byte")
            });
            *texel = [lit[0], lit[1], lit[2], u8::MAX];
        }
    }

    /// Draws the unit at `point` of the ground on `texels`, a square of `dot` cells in `color`;
    /// none of one past the minimap.
    fn unit(&self, texels: &mut [u8], point: Vec2, dot: usize, color: [u8; 3]) {
        if let Some(cell) = self.frame.cell_of(self.side, point) {
            square(texels, self.side, cell, dot, color);
        }
    }
}

impl Frame {
    /// The center of cell `at` of a grid of `side` cells across, row by row.
    fn center(self, side: usize, at: usize) -> Vec2 {
        let cell = Vec2::new((at % side) as f32 + 0.5, (at / side) as f32 + 0.5);
        self.corner + cell * self.size / side as f32
    }

    /// The cell of a grid of `side` cells across under `point`, by its column and row; none past
    /// the grid.
    #[expect(
        clippy::cast_sign_loss,
        reason = "a place is cast once it stands within 0 and the side"
    )]
    fn cell_of(self, side: usize, point: Vec2) -> Option<[usize; 2]> {
        let at = (point - self.corner) / self.size * side as f32;
        let inside = |value: f32| {
            (0.0..side as f32)
                .contains(&value)
                .then_some(value as usize)
        };
        Some([inside(at.x)?, inside(at.y)?])
    }

    /// The point of the ground at `share` of the way across and down.
    fn point_at(self, share: Vec2) -> Vec2 {
        self.corner + share * self.size
    }

    /// The part of the segment from `from` to `to` within a grid of `side` cells across, as the
    /// cells of its two ends; none for a segment that misses the grid, or whose end is no point.
    /// The segment is cut on the grid's rectangle before it becomes cells, as Liang and Barsky
    /// clip a line, so a line to a point however far past the minimap keeps its slope and is
    /// drawn up to the edge (02-engine-core.md, A segment is clipped before it becomes cells). In
    /// `f64`, as an end 10⁹ m away leaves an `f32` no cell's width.
    #[expect(
        clippy::cast_sign_loss,
        reason = "a clipped place is cast once it stands within 0 and the side"
    )]
    fn clip(self, side: usize, from: Vec2, to: Vec2) -> Option<[[usize; 2]; 2]> {
        let across = side as f64;
        let cells = |point: Vec2| {
            (point.as_dvec2() - self.corner.as_dvec2()) / self.size.as_dvec2() * across
        };
        let from = cells(from);
        let way = cells(to) - from;
        if !(from.is_finite() && way.is_finite()) {
            return None;
        }
        // The shares of the way at which the segment enters and leaves the rectangle.
        let (mut enters, mut leaves) = (0.0_f64, 1.0_f64);
        for axis in 0..2 {
            // Toward the edge at 0, then toward the one at `across`: how fast it nears each from
            // inside, and how far inside it starts.
            for (pace, room) in [(-way[axis], from[axis]), (way[axis], across - from[axis])] {
                if pace == 0.0 {
                    if room < 0.0 {
                        return None;
                    }
                } else if pace < 0.0 {
                    enters = enters.max(room / pace);
                } else {
                    leaves = leaves.min(room / pace);
                }
            }
        }
        if enters > leaves {
            return None;
        }
        let cell = |share: f64| {
            let at = (from + way * share).clamp(DVec2::ZERO, DVec2::splat(across));
            // A point on the far edge is its last cell's.
            [at.x, at.y].map(|at| (at as usize).min(side - 1))
        };
        Some([cell(enters), cell(leaves)])
    }

    /// Draws the outline through `corners`, in turn round it, on `texels`, a grid of `side` cells
    /// across, in `color`: each side's part within the grid.
    fn outline(self, texels: &mut [u8], side: usize, corners: [Vec2; 4], color: [u8; 3]) {
        for at in 0..4 {
            if let Some([from, to]) = self.clip(side, corners[at], corners[(at + 1) % 4]) {
                line(texels, side, from, to, fill(color));
            }
        }
    }
}

#[expect(
    clippy::type_complexity,
    reason = "a Bevy query names its data and its filters in one type"
)]
impl MinimapView {
    /// Spawns the minimap's node, hidden, and its image, of the HUD's look, on a map whose
    /// terrain gave its ground.
    fn spawn(
        (ground, hud): (Option<Res<'_, MinimapGround>>, Option<Res<'_, MatchHud>>),
        (load, origins): (Res<'_, ClientLoad>, Res<'_, TypeOriginBook>),
        mut images: ResMut<'_, Assets<Image>>,
        mut commands: Commands<'_, '_>,
    ) {
        let Some(ground) = ground else {
            return;
        };
        let look = hud.map_or_else(Minimap::default, |hud| hud.0.minimap.clone());
        let side = u32::try_from(ground.side).expect("a minimap's side fits u32");
        let size = Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        };
        let mut image = Image::new_fill(
            size,
            TextureDimension::D2,
            &[0, 0, 0, u8::MAX],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        );
        image.sampler = ImageSampler::nearest();
        let image = images.add(image);
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(INSET_PX),
                bottom: Val::Px(INSET_PX),
                width: Val::Px(SIDE_PX),
                height: Val::Px(SIDE_PX),
                ..Node::default()
            },
            ImageNode::new(image.clone()),
            RelativeCursorPosition::default(),
            Visibility::Hidden,
            PanelRoot,
            MinimapNode,
        ));
        let shown = origins
            .iter()
            .map(|(_, origin)| {
                let look = load.of(origin.package).units.units().get(&*origin.name);
                look.map_or(RadarShown::Everyone, |look| look.radar)
            })
            .collect();
        let radar = match look.radar {
            Some(_) => Radar::Unresolved,
            None => Radar::None,
        };
        commands.insert_resource(RadarEvents::new(&look));
        commands.insert_resource(Self {
            look,
            image,
            radar,
            fog_cells: Vec::new(),
            shown,
        });
    }

    /// Moves the node into the control bar's window of it, square, as tall as the window and
    /// centered across it, at most as wide.
    fn move_in(
        homes: Res<'_, BarHomes>,
        node: Single<'_, '_, (Entity, &mut Node), With<MinimapNode>>,
        mut commands: Commands<'_, '_>,
    ) {
        let (entity, mut node) = node.into_inner();
        *node = Node {
            height: Val::Percent(100.0),
            max_width: Val::Percent(100.0),
            aspect_ratio: Some(1.0),
            ..Node::default()
        };
        commands.entity(entity).insert(ChildOf(homes.minimap));
    }

    /// Shows the minimap while its player holds a unit of the radar tag, at all times in a mode
    /// of none; its tag resolved once the match's names come, a tag the match lacks showing none.
    fn show(
        (own, names): (OwnPlayer<'_, '_>, Option<Res<'_, MatchNames>>),
        units: Query<'_, '_, (&Owner, &UnitTags), (Without<Dead>, Allow<Unpredicted>)>,
        mut view: ResMut<'_, Self>,
        node: Single<'_, '_, &mut Visibility, With<MinimapNode>>,
    ) {
        if let (Radar::Unresolved, Some(names), Some(radar)) = (view.radar, names, &view.look.radar)
        {
            let tag = names.tags().named(radar.as_str());
            if tag.is_none() {
                tracing::error!(
                    radar = radar.as_str(),
                    "the minimap's radar names no tag of the match"
                );
            }
            view.radar = tag.map_or(Radar::Unknown, Radar::Tag);
        }
        let shown = match view.radar {
            Radar::None => true,
            Radar::Unresolved | Radar::Unknown => false,
            Radar::Tag(tag) => {
                let own = own.player_slot();
                units.iter().any(|(owner, tags)| {
                    Some(owner.player_slot()) == own && tags.tags.contains(tag)
                })
            }
        };
        let visibility = if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        node.into_inner().set_if_neq(visibility);
    }

    /// Writes the minimap's image again: the terrain, darkened by the fog, each unit its player's
    /// team sees as a square of its team's color, the marks of its events, and the camera's view
    /// on the ground. It writes only as one of those changes, as a tick passes while a mark shows
    /// or after the last went, or as it shows again: an image written changes its texture, which
    /// the renderer uploads whole.
    fn draw(
        (ground, fog): (Res<'_, MinimapGround>, Option<Res<'_, MatchFog>>),
        mut view: ResMut<'_, Self>,
        mut images: ResMut<'_, Assets<Image>>,
        own: OwnPlayer<'_, '_>,
        (units, changed, mut gone, mut revived, (mut out, mut bare)): (
            Query<
                '_,
                '_,
                (&Position, Worn, &UnitType, Option<&Owner>),
                (Without<Dead>, Allow<Unpredicted>),
            >,
            ChangedUnits<'_, '_>,
            RemovedComponents<'_, '_, Position>,
            RemovedComponents<'_, '_, Dead>,
            (
                RemovedComponents<'_, '_, Disabled>,
                RemovedComponents<'_, '_, Guise>,
            ),
        ),
        (colors, camera): (
            Res<'_, MatchColors>,
            Single<'_, '_, (Ref<'_, Camera>, Ref<'_, GlobalTransform>), With<Camera3d>>,
        ),
        (node, events, tick, rate, mut marked): (
            Single<'_, '_, Ref<'_, Visibility>, With<MinimapNode>>,
            Res<'_, RadarEvents>,
            Res<'_, SimTick>,
            Option<Res<'_, MatchRate>>,
            Local<'_, bool>,
        ),
    ) {
        // Each frame reads every reader of the units that left, lived again or came out, so a
        // frame that shows again reads none of before.
        let removed =
            gone.read().count() + revived.read().count() + out.read().count() + bare.read().count();
        let units_changed = removed > 0 || !changed.is_empty();
        if **node == Visibility::Hidden {
            return;
        }
        let (seen, explored) = (own.seen_cells(), own.explored_cells());
        let (camera, place) = &*camera;
        let time = rate.map(|rate| EventTime {
            now: tick.start(),
            rate: *rate,
        });
        let shows = time.is_some_and(|time| events.shows(time));
        let changed = node.is_changed()
            || events.is_changed()
            || ((shows || *marked) && tick.is_changed())
            || units_changed
            || colors.is_changed()
            || fog.as_ref().is_some_and(DetectChanges::is_changed)
            || camera.is_changed()
            || place.is_changed()
            || seen.as_ref().is_some_and(DetectChanges::is_changed)
            || explored.as_ref().is_some_and(DetectChanges::is_changed);
        if !changed {
            return;
        }
        let side = ground.side;
        let Self {
            image,
            fog_cells,
            look,
            shown,
            ..
        } = &mut *view;
        if fog_cells.is_empty()
            && let Some(fog) = fog.as_deref()
        {
            fog_cells.extend((0..side * side).map(|at| {
                let center = ground.frame.center(side, at);
                fog.cell_at(Vec3::new(center.x, 0.0, center.y))
            }));
        }
        let none = CellBits::default();
        let sight = match own.player_slot() {
            None => FogSight::All,
            Some(_) => FogSight::Cells {
                seen: seen.as_deref().map_or(&none, SeenCells::cells),
                explored: explored.as_deref().map_or(&none, ExploredCells::cells),
            },
        };
        let Some(mut target) = images.get_mut(&*image) else {
            return;
        };
        let texels = target.data.as_mut().expect("a minimap holds its texels");
        let light = fog.as_deref().map(|fog| FogLight {
            fog,
            sight,
            cells: fog_cells,
        });
        ground.terrain(texels, light);
        let seen = seen.as_deref().map(SeenCells::cells);
        let own = own.player_slot();
        let dot = NonZeroUsize::from(look.dot).get();
        for (position, worn, &unit_type, owner) in &units {
            let unit_type = worn.type_drawn(unit_type);
            let mine = owner.is_some_and(|owner| Some(owner.player_slot()) == own);
            let drawn = match shown.get(unit_type.index()).copied() {
                Some(RadarShown::Everyone) | None => true,
                Some(RadarShown::Owner) => mine,
                Some(RadarShown::Never) => false,
            };
            if !drawn {
                continue;
            }
            let at = position.get();
            let point = Vec2::new(at.x.float(), at.z.float());
            let point3 = Vec3::new(point.x, 0.0, point.y);
            let sees = match (seen, fog.as_deref()) {
                (Some(seen), Some(fog)) => fog.cell_at(point3).is_some_and(|cell| seen.holds(cell)),
                _ => true,
            };
            if !sees {
                continue;
            }
            ground.unit(texels, point, dot, colors.rgb(worn.wearer()));
        }
        if let Some(time) = time {
            events.draw(texels, &ground, time);
        }
        *marked = shows;
        if let Some(corners) = view_corners(camera, place) {
            ground.frame.outline(texels, side, corners, VIEW);
        }
    }

    /// Moves the camera to the point a click on the minimap names, and to each a drag begun on it
    /// passes, and orders the selection's move to the one a right click names.
    fn click(
        (buttons, node): (
            Res<'_, ButtonInput<MouseButton>>,
            Single<'_, '_, (&RelativeCursorPosition, &Visibility), With<MinimapNode>>,
        ),
        ground: Res<'_, MinimapGround>,
        (selection, mut orders, mut voices): (
            Res<'_, Selection>,
            ResMut<'_, PendingOrders>,
            MessageWriter<'_, SelectionVoice>,
        ),
        mut rig: ResMut<'_, CameraRig>,
        mut dragging: Local<'_, bool>,
    ) {
        let (cursor, visibility) = *node;
        if !buttons.pressed(MouseButton::Left) {
            *dragging = false;
        }
        if *visibility == Visibility::Hidden || !cursor.cursor_over() {
            return;
        }
        let Some(share) = cursor.normalized else {
            return;
        };
        // The node's normalized place runs from −0.5 to 0.5 across and down from its center.
        let point = ground.frame.point_at(share + Vec2::splat(0.5));
        // A drag moves the camera while it began on the minimap, not one begun on the ground.
        *dragging |= buttons.just_pressed(MouseButton::Left);
        if *dragging {
            rig.look_at(point);
        }
        if buttons.just_pressed(MouseButton::Right) {
            let to = ground_point(Vec3::new(point.x, 0.0, point.y));
            let order = to.and_then(|to| selection.order(OrdersDirective::Move { to }));
            if let Some(order) = order {
                orders.push(order);
                voices.write(SelectionVoice::Move);
            }
        }
    }
}

/// The points of the ground the corners of `camera`'s view meet at height 0, in turn round it;
/// none for a corner that looks at no ground.
fn view_corners(camera: &Camera, place: &GlobalTransform) -> Option<[Vec2; 4]> {
    let size = camera.logical_viewport_size()?;
    let corners = [
        Vec2::ZERO,
        Vec2::new(size.x, 0.0),
        size,
        Vec2::new(0.0, size.y),
    ];
    let mut points = [Vec2::ZERO; 4];
    for (point, corner) in points.iter_mut().zip(corners) {
        let ray = camera.viewport_to_world(place, corner).ok()?;
        let direction = Vec3::from(ray.direction);
        if direction.y >= 0.0 {
            return None;
        }
        let at = ray.origin + direction * (-ray.origin.y / direction.y);
        *point = Vec2::new(at.x, at.z);
    }
    Some(points)
}

/// A paint of a line in `color`.
fn fill(color: [u8; 3]) -> impl FnMut(&mut [u8], f32) {
    move |texel, _| texel.copy_from_slice(&color)
}

/// Fills a square of `dot` cells at `cell` of `texels`, `side` cells across, with `color`.
fn square(texels: &mut [u8], side: usize, [column, row]: [usize; 2], dot: usize, color: [u8; 3]) {
    for near_row in row..(row + dot).min(side) {
        for near in column..(column + dot).min(side) {
            let at = (near_row * side + near) * 4;
            texels[at..at + 3].copy_from_slice(&color);
        }
    }
}

/// Paints the line from cell `from` to cell `to` of `texels`, both cells of its grid of `side`
/// cells across, as Bresenham steps it: one cell more than the longer of its two spans, so at most
/// `side` cells, each between its ends. `paint` takes each cell's color and its share of the way
/// from `from`, 0 there and 1 at `to`.
fn line(
    texels: &mut [u8],
    side: usize,
    from: [usize; 2],
    to: [usize; 2],
    mut paint: impl FnMut(&mut [u8], f32),
) {
    debug_assert!(
        from.iter().chain(&to).all(|&at| at < side),
        "a line's ends are cells of the grid"
    );
    let steps = to[0].abs_diff(from[0]).max(to[1].abs_diff(from[1]));
    let mut step = 0;
    let mut write = |[x, y]: [usize; 2]| {
        let at = (y * side + x) * 4;
        let share = if steps == 0 {
            0.0
        } else {
            step as f32 / steps as f32
        };
        paint(&mut texels[at..at + 3], share);
        step += 1;
    };
    let [mut x, mut y] = from;
    let (dx, dy) = (
        to[0].abs_diff(x).cast_signed(),
        -to[1].abs_diff(y).cast_signed(),
    );
    let toward = |from: usize, to: usize| if to > from { 1 } else { -1 };
    let (sx, sy) = (toward(x, to[0]), toward(y, to[1]));
    let mut error = dx + dy;
    for _ in 0..dx.max(-dy) {
        write([x, y]);
        let twice = 2 * error;
        if twice >= dy {
            error += dy;
            x = x
                .checked_add_signed(sx)
                .expect("a step between the line's ends");
        }
        if twice <= dx {
            error += dx;
            y = y
                .checked_add_signed(sy)
                .expect("a step between the line's ends");
        }
    }
    debug_assert_eq!([x, y], to, "the line ends at its end");
    write(to);
}

pub(super) mod radar_events;

#[cfg(feature = "internals")]
pub(crate) mod bench;

#[cfg(test)]
mod tests;
