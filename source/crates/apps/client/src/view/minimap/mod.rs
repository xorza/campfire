use std::num::NonZeroUsize;

use bevy::app::{App, Plugin, PostStartup, Update};
use bevy::asset::{Assets, Handle, RenderAssetUsages, embedded_asset};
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
use bevy::ui::{Node, PositionType, RelativeCursorPosition, Val};
use bevy::ui_render::UiMaterialPlugin;
use bevy::ui_render::ui_material::MaterialNode;
use campfire_client_files::{Minimap, RadarShown};
use campfire_mode::MatchStage;
use campfire_names::MatchNames;
use campfire_orders::OrdersDirective;
use campfire_session::PendingOrders;
use campfire_sim::{MatchRate, Position, SimTick, Unpredicted};
use campfire_units::{Dead, Owner, PlayArea, TypeOriginBook};
use campfire_values::{NameId, Tag, UnitTags, UnitType};
use campfire_vision::{CellBits, ExploredCells, SeenCells};

use crate::input_map::{Act, InputMap};
use crate::own_player::OwnPlayer;
use crate::selection::{Selection, SelectionVoice};
use crate::ui_style::PanelRoot;
use crate::view::bar_homes::{BarHomes, BarSystems};
use crate::view::camera_rig::CameraRig;
use crate::view::client_data::ClientLoad;
use crate::view::float_num::{self, FloatNum, ground_point};
use crate::view::fog::{FogSight, MatchFog};
use crate::view::guise::Guise;
use crate::view::match_colors::MatchColors;
use crate::view::match_hud::MatchHud;
use crate::view::minimap::minimap_material::{MinimapMaterial, ViewBox};
use crate::view::minimap::radar_events::{AttackMarked, EventTime, RadarEvents};
use crate::view::minimap::terrain_raster::TerrainRaster;
use crate::view::worn::{ChangedWorn, Worn};

/// The minimap's terrain, of the play area's part of the map's (`TerrainRaster::lay`): its cells
/// across and down, the frame that places them on the ground, and each cell's color, row 0 at the
/// least z, as `W3DRadar::buildTerrainTexture` gives each radar cell the terrain's color averaged
/// over the cells round it and darkened by its height.
#[derive(Resource, Debug, Clone, PartialEq)]
pub(crate) struct MinimapGround {
    side: usize,
    frame: Frame,
    colors: Vec<[u8; 3]>,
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

/// The minimap as the client shows it: its look, its two layers, each written again as what it
/// draws changes, and the material that shows them under the camera's view, its radar, and each
/// cell's fog cell, once the fog loaded.
#[derive(Resource, Debug)]
pub(crate) struct MinimapView {
    look: Minimap,
    /// The terrain, lit by the fog.
    ground: Handle<Image>,
    /// The units and the radar events' marks, each color multiplied by its alpha.
    overlay: Handle<Image>,
    material: Handle<MinimapMaterial>,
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
/// bar lays (12-client.md, The HUD's parts draw in the bar's windows), of the terrain, the
/// fog, the units its player sees and the camera's view, shown while its player holds a radar,
/// which a click moves the camera from and a right click orders the selection's move from
/// (12-client.md, A minimap click moves the camera, a right click orders a move).
#[derive(Debug)]
pub(crate) struct MinimapPlugin;

/// The side of the minimap's node, in pixels, and its inset from the window's corner.
const SIDE_PX: f32 = 256.0;
const INSET_PX: f32 = 12.0;
/// The color of the camera's view on the minimap.
const VIEW: [u8; 3] = [255, 255, 255];

/// The texels of a layer of the minimap: the bytes of sRGB colors, which its shader mixes as the
/// original mixes them, and decodes once mixed.
const LAYER_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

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
        embedded_asset!(app, "minimap.wesl");
        app.add_plugins(UiMaterialPlugin::<MinimapMaterial>::default());
        app.add_message::<AttackMarked>();
        app.add_systems(PostStartup, MinimapView::spawn.before(ClientLoad::drop));
        app.add_systems(
            Update,
            (
                MinimapView::move_in
                    .run_if(resource_added::<BarHomes>)
                    .after(BarSystems),
                MinimapView::lay,
                MinimapView::show,
                RadarEvents::hear.run_if(resource_exists::<MatchRate>),
                RadarEvents::hear_beacons,
                RadarEvents::hear_cues,
                MinimapView::shade_ground,
                MinimapView::draw_overlay,
                MinimapView::frame,
                MinimapView::click,
                RadarEvents::view_last.run_if(InputMap::on(&[Act::ViewEvent])),
            )
                .chain()
                .run_if(resource_exists::<MinimapView>),
        );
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

    /// Draws the unit at `point` of the ground on `texels`, a square of `dot` cells in `color`,
    /// whole; none of one past the minimap.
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
    /// drawn up to the edge (12-client.md, A segment is clipped before it becomes cells). In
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
}

#[expect(
    clippy::type_complexity,
    reason = "a Bevy query names its data and its filters in one type"
)]
impl MinimapView {
    /// Spawns the minimap's node, hidden, its layers and its material, of the HUD's look, and its
    /// ground, all of the map's until the match's play area comes, on a map whose terrain gave its
    /// raster.
    fn spawn(
        (raster, hud): (Option<Res<'_, TerrainRaster>>, Option<Res<'_, MatchHud>>),
        (load, origins): (Res<'_, ClientLoad>, Res<'_, TypeOriginBook>),
        (mut images, mut materials): (
            ResMut<'_, Assets<Image>>,
            ResMut<'_, Assets<MinimapMaterial>>,
        ),
        mut commands: Commands<'_, '_>,
    ) {
        let Some(raster) = raster else {
            return;
        };
        let ground = raster.lay(raster.extent());
        let look = hud.map_or_else(Minimap::default, |hud| hud.0.minimap.clone());
        let side = u32::try_from(ground.side).expect("a minimap's side fits u32");
        let size = Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        };
        let mut layer = |fill: [u8; 4]| {
            let mut image = Image::new_fill(
                size,
                TextureDimension::D2,
                &fill,
                LAYER_FORMAT,
                RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
            );
            image.sampler = ImageSampler::nearest();
            images.add(image)
        };
        let (ground_layer, overlay) = (layer([0, 0, 0, u8::MAX]), layer([0; 4]));
        let material = materials.add(MinimapMaterial {
            ground: ground_layer.clone(),
            overlay: overlay.clone(),
            view: ViewBox::NONE,
        });
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(INSET_PX),
                bottom: Val::Px(INSET_PX),
                width: Val::Px(SIDE_PX),
                height: Val::Px(SIDE_PX),
                ..Node::default()
            },
            MaterialNode(material.clone()),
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
        commands.insert_resource(ground);
        commands.insert_resource(RadarEvents::new(&look));
        commands.insert_resource(Self {
            look,
            ground: ground_layer,
            overlay,
            material,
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

    /// Lays the minimap over the match's play area, as that changes.
    fn lay(
        raster: Res<'_, TerrainRaster>,
        area: Query<'_, '_, &PlayArea, (Changed<PlayArea>, Allow<Unpredicted>)>,
        mut ground: ResMut<'_, MinimapGround>,
        mut view: ResMut<'_, Self>,
    ) {
        if let Ok(area) = area.single() {
            *ground = raster.lay(float_num::rect(area.bounds()));
            view.fog_cells.clear();
        }
    }

    /// Shows the minimap while its player holds a unit of the radar tag, at all times in a mode
    /// of none, as the match's stage forces or hides it; its tag resolved once the match's names
    /// come, a tag the match lacks showing none.
    fn show(
        (own, names): (OwnPlayer<'_, '_>, Option<Res<'_, MatchNames>>),
        units: Query<'_, '_, (&Owner, &UnitTags), (Without<Dead>, Allow<Unpredicted>)>,
        stages: Query<'_, '_, &MatchStage, Allow<Unpredicted>>,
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
        let radar = match view.radar {
            Radar::None => true,
            Radar::Unresolved | Radar::Unknown => false,
            Radar::Tag(tag) => {
                let own = own.player_slot();
                units.iter().any(|(owner, tags)| {
                    Some(owner.player_slot()) == own && tags.tags.contains(tag)
                })
            }
        };
        let stage = stages.single().copied().unwrap_or_default();
        let visibility = if stage.shows_minimap(radar) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        node.into_inner().set_if_neq(visibility);
    }

    /// Writes the minimap's terrain again, darkened by the fog as its player sees it, as the ground,
    /// the fog, or what its player sees or explored changes, or as it shows again: a layer written
    /// changes its texture, which the renderer uploads whole.
    fn shade_ground(
        (ground, fog): (Res<'_, MinimapGround>, Option<Res<'_, MatchFog>>),
        mut view: ResMut<'_, Self>,
        mut images: ResMut<'_, Assets<Image>>,
        own: OwnPlayer<'_, '_>,
        node: Single<'_, '_, Ref<'_, Visibility>, With<MinimapNode>>,
    ) {
        if **node == Visibility::Hidden {
            return;
        }
        let (seen, explored) = (own.seen_cells(), own.explored_cells());
        let changed = node.is_changed()
            || ground.is_changed()
            || fog.as_ref().is_some_and(DetectChanges::is_changed)
            || seen.as_ref().is_some_and(DetectChanges::is_changed)
            || explored.as_ref().is_some_and(DetectChanges::is_changed);
        if !changed {
            return;
        }
        let side = ground.side;
        let Self {
            ground: layer,
            fog_cells,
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
        let Some(mut target) = images.get_mut(&*layer) else {
            return;
        };
        let texels = target
            .data
            .as_mut()
            .expect("a minimap's layer holds its texels");
        let light = fog.as_deref().map(|fog| FogLight {
            fog,
            sight,
            cells: fog_cells,
        });
        ground.terrain(texels, light);
    }

    /// Writes the minimap's overlay again: each unit its player's team sees as a square of its
    /// team's color, and the marks of its events, as one of those changes, as a tick passes while
    /// a mark shows or after the last went, or as it shows again.
    fn draw_overlay(
        (ground, fog): (Res<'_, MinimapGround>, Option<Res<'_, MatchFog>>),
        view: Res<'_, Self>,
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
        colors: Res<'_, MatchColors>,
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
        let seen = own.seen_cells();
        let time = rate.map(|rate| EventTime {
            now: tick.start(),
            rate: *rate,
        });
        let shows = time.is_some_and(|time| events.shows(time));
        let changed = node.is_changed()
            || ground.is_changed()
            || events.is_changed()
            || ((shows || *marked) && tick.is_changed())
            || units_changed
            || colors.is_changed()
            || fog.as_ref().is_some_and(DetectChanges::is_changed)
            || seen.as_ref().is_some_and(DetectChanges::is_changed);
        if !changed {
            return;
        }
        let Some(mut target) = images.get_mut(&view.overlay) else {
            return;
        };
        let texels = target
            .data
            .as_mut()
            .expect("a minimap's layer holds its texels");
        texels.fill(0);
        let seen = seen.as_deref().map(SeenCells::cells);
        let own = own.player_slot();
        let dot = NonZeroUsize::from(view.look.dot).get();
        for (position, worn, &unit_type, owner) in &units {
            let unit_type = worn.type_drawn(unit_type);
            let mine = owner.is_some_and(|owner| Some(owner.player_slot()) == own);
            let drawn = match view.shown.get(unit_type.index()).copied() {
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
    }

    /// Lays the camera's view on the minimap's material, as the camera or the ground changes: a
    /// uniform, so a camera that moves writes no layer.
    fn frame(
        (view, ground): (Res<'_, Self>, Res<'_, MinimapGround>),
        camera: Single<'_, '_, (Ref<'_, Camera>, Ref<'_, GlobalTransform>), With<Camera3d>>,
        mut materials: ResMut<'_, Assets<MinimapMaterial>>,
    ) {
        let (camera, place) = &*camera;
        if !(ground.is_changed() || camera.is_changed() || place.is_changed()) {
            return;
        }
        let corners = view_corners(camera, place);
        let view_box = ViewBox::of(ground.frame, ground.side, corners);
        let held = materials.get(&view.material).map(|material| material.view);
        if held.is_some_and(|held| held != view_box)
            && let Some(mut material) = materials.get_mut(&view.material)
        {
            material.view = view_box;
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

/// Fills a square of `dot` cells at `cell` of `texels`, `side` cells across, with `color`, whole.
fn square(texels: &mut [u8], side: usize, [column, row]: [usize; 2], dot: usize, color: [u8; 3]) {
    let [red, green, blue] = color;
    for near_row in row..(row + dot).min(side) {
        for near in column..(column + dot).min(side) {
            let at = (near_row * side + near) * 4;
            texels[at..at + 4].copy_from_slice(&[red, green, blue, u8::MAX]);
        }
    }
}

/// Paints the line from cell `from` to cell `to` of `texels`, both cells of its grid of `side`
/// cells across, as Bresenham steps it: one cell more than the longer of its two spans, so at most
/// `side` cells, each between its ends. `paint` takes each cell's color and alpha and its share of
/// the way from `from`, 0 there and 1 at `to`.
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
        paint(&mut texels[at..at + 4], share);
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

mod minimap_material;
pub(super) mod radar_events;
pub(super) mod terrain_raster;

#[cfg(feature = "internals")]
pub(crate) mod bench;

#[cfg(test)]
mod tests;
