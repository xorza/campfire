use std::collections::BTreeMap;
use std::f32::consts::TAU;

use bevy::app::{App, Plugin, PostUpdate, Startup, Update};
use bevy::asset::{AssetId, AssetPath, AssetServer, Assets, Handle};
use bevy::color::{Color, ColorToComponents};
use bevy::ecs::component::Component;
use bevy::ecs::query::Allow;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::resource_exists;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::image::Image;
use bevy::math::{Vec2, Vec3};
use bevy::mesh::Mesh;
use bevy::time::Time;
use campfire_actions::{ActionProgress, AttackAim};
use campfire_client_files::{RadiusDecal, SizedDecal};
use campfire_names::MatchNames;
use campfire_sim::{Position, Unpredicted};
use campfire_units::{Owner, TypeOriginBook};
use campfire_values::{ActionId, PackageIndex, PackagePath, UnitType};

use crate::own_player::OwnPlayer;
use crate::view::client_data::ClientLoad;
use crate::view::drawing::DrawingOf;
use crate::view::effects::ground_lattice::{GroundLattice, LaidSquare};
use crate::view::effects::group_mesh::{GroupKind, GroupMesh};
use crate::view::effects::particle_quads::GroupQuads;
use crate::view::file_material::{FileBlend, FileMaterial, FileMaterialPlugin};
use crate::view::float_num::FloatNum;
use crate::view::ground_heights::GroundHeights;
use crate::view::map_metric::{self, Lifts};
use crate::view::match_colors::MatchColors;
use crate::view::match_hud::MatchHud;
use crate::view::package_source::PackageAssets;
use crate::view::view_clock::ViewClock;
use crate::view::view_systems::ViewSystems;
use crate::view::wearer::Wearer;

/// Draws the decals of radii on the ground (02-engine-core.md, A radius is a decal on the ground).
#[derive(Debug)]
pub(crate) struct GroundDecalsPlugin;

/// The decals of radii the packages' looks give, each drawn over the ground about a point:
/// each decal's look, each of a texture's draw group, the decal of the cursor that aims each
/// action, of the cursor that aims a guard, and of the attack of each type whose power orders
/// one; and each group's mesh and its frame's quads.
#[derive(Resource, Debug, Default)]
pub(crate) struct GroundDecals {
    looks: Vec<DecalLook>,
    groups: Vec<DecalGroup>,
    cursors: BTreeMap<ActionId, SizedLook>,
    guard: Option<DecalId>,
    attacks: BTreeMap<UnitType, SizedLook>,
}

/// A decal's look as the client draws it: its texture's group, its color, none for its owner's,
/// its opacity at its throb's low and high, and its throb's period in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
struct DecalLook {
    group: usize,
    color: Option<[u8; 3]>,
    opacity: [f32; 2],
    throb_s: f32,
}

/// A texture's draw group: its texture, its mesh, and the quads of the frame's decals of it.
#[derive(Debug)]
struct DecalGroup {
    texture: AssetId<Image>,
    mesh: GroupMesh,
    quads: GroupQuads,
}

/// A decal's look, by its place among the looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DecalId(usize);

/// A decal's look and its radius in meters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SizedLook {
    pub(crate) look: DecalId,
    pub(crate) radius: f32,
}

/// On what shows a decal on the ground: its look and its radius, and the point it lies about,
/// none while it shows none. A cursor's follows the ground under the cursor; a drawing's, its
/// unit's attack of a point of the ground, which its owner alone sees.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct ShownDecal {
    pub(crate) sized: SizedLook,
    pub(crate) at: Option<Vec3>,
}

impl ShownDecal {
    /// The point a decal of an attack at `target` lies about, over the drawn heights `lifts`:
    /// a target of the ground's; none for a unit's or none.
    fn attacked(target: Option<AttackAim>, lifts: Option<&GroundHeights>) -> Option<Vec3> {
        match target? {
            AttackAim::Ground(point) => Some(map_metric::ground(Position::from(point), lifts)),
            AttackAim::Enemy(_) | AttackAim::Forced(_) => None,
        }
    }
}

/// How far a decal's depth is biased over the ground's quads, past the marks' 2.
const DECAL_BIAS: i32 = 3;

impl Plugin for GroundDecalsPlugin {
    fn build(&self, app: &mut App) {
        FileMaterialPlugin::require(app);
        app.add_systems(Startup, GroundDecals::load);
        app.add_systems(
            Update,
            GroundDecals::aim_attacks
                .run_if(resource_exists::<GroundDecals>)
                .in_set(ViewSystems),
        );
        app.add_systems(
            PostUpdate,
            GroundDecals::draw.run_if(resource_exists::<GroundDecals>),
        );
    }
}

/// What the decals load from: the match's unit types and names, the packages' client data and
/// the mode's HUD.
#[derive(Debug, Clone, Copy)]
struct DecalSources<'a> {
    origins: &'a TypeOriginBook,
    names: &'a MatchNames,
    load: &'a ClientLoad,
    hud: &'a MatchHud,
}

impl GroundDecals {
    /// Loads the decals, as the start reads the client files.
    fn load(
        (origins, names, load, hud): (
            Res<'_, TypeOriginBook>,
            Res<'_, MatchNames>,
            Res<'_, ClientLoad>,
            Res<'_, MatchHud>,
        ),
        assets: Res<'_, AssetServer>,
        mut materials: ResMut<'_, Assets<FileMaterial>>,
        mut commands: Commands<'_, '_>,
    ) {
        let sources = DecalSources {
            origins: &origins,
            names: &names,
            load: &load,
            hud: &hud,
        };
        let image = |package, path: &PackagePath| {
            assets.load(AssetPath::from(PackageAssets::asset_path(package, path)))
        };
        let decals = Self::of(sources, image, |texture| {
            materials.add(FileBlend::decals(texture, DECAL_BIAS))
        });
        commands.insert_resource(decals);
    }

    /// The decals of `sources`, each texture as `image` loads a path of a package, each group
    /// drawn in the material `material` makes of its texture.
    fn of(
        sources: DecalSources<'_>,
        mut image: impl FnMut(PackageIndex, &PackagePath) -> Handle<Image>,
        mut material: impl FnMut(Handle<Image>) -> Handle<FileMaterial>,
    ) -> Self {
        let DecalSources {
            origins,
            names,
            load,
            hud,
        } = sources;
        let mut decals = Self::default();
        let mut add = |decals: &mut Self, package, decal: &RadiusDecal| {
            let texture = image(package, decal.texture());
            decals.add(texture, decal, &mut material)
        };
        decals.guard =
            (hud.0.guard_cursor.as_ref()).map(|decal| add(&mut decals, PackageIndex::MODE, decal));
        let mut sized = |decals: &mut Self, package, decal: &SizedDecal| SizedLook {
            look: add(decals, package, &decal.decal),
            radius: decal.radius.get().float(),
        };
        for (at, package) in (0..=u16::MAX).zip(&load.packages) {
            let package_index = PackageIndex::new(at);
            for (name, look) in package.units.actions() {
                let action = names.named::<ActionId>((package_index, name.as_str()));
                if let (Some(action), Some(cursor)) = (action, &look.cursor) {
                    let cursor = sized(&mut decals, package_index, cursor);
                    decals.cursors.insert(action, cursor);
                }
            }
        }
        for (unit_type, origin) in origins.iter() {
            let looks = load.packages.get(usize::from(origin.package.get()));
            let look = looks.and_then(|looks| looks.units.units().get(&*origin.name));
            if let Some(decal) = look.and_then(|look| look.attack_decal.as_ref()) {
                let attack = sized(&mut decals, origin.package, decal);
                decals.attacks.insert(unit_type, attack);
            }
        }
        decals
    }

    /// Adds the look of `decal` of `texture`, in the group of its texture, which `material` draws
    /// a new one in.
    fn add(
        &mut self,
        texture: Handle<Image>,
        decal: &RadiusDecal,
        material: &mut impl FnMut(Handle<Image>) -> Handle<FileMaterial>,
    ) -> DecalId {
        let id = texture.id();
        let found = self.groups.iter().position(|group| group.texture == id);
        let group = found.unwrap_or_else(|| {
            self.groups.push(DecalGroup {
                texture: id,
                mesh: GroupMesh::new(material(texture), GroupKind::Marks),
                quads: GroupQuads::default(),
            });
            self.groups.len() - 1
        });
        let [low, high] = decal.opacity().map(FloatNum::float);
        self.looks.push(DecalLook {
            group,
            color: decal.color(),
            opacity: [low, high],
            throb_s: decal.throb_ms().get() as f32 / 1000.0,
        });
        DecalId(self.looks.len() - 1)
    }

    /// The decal of the cursor that aims `action`, none for an action whose look shows none.
    pub(crate) fn cursor(&self, action: ActionId) -> Option<SizedLook> {
        self.cursors.get(&action).copied()
    }

    /// The decal of the cursor that aims a guard, none for a HUD of none.
    pub(crate) const fn guard(&self) -> Option<DecalId> {
        self.guard
    }

    /// The decal of the attack of `unit_type`'s power, none for a type whose look shows none.
    pub(crate) fn attack(&self, unit_type: UnitType) -> Option<SizedLook> {
        self.attacks.get(&unit_type).copied()
    }

    /// Lays each drawing's decal about the point of the ground its unit attacks, while it does
    /// and its owner is the client's own player, as `AttackNugget::create` hands the decal to
    /// the attacker's `RadiusDecalUpdate`, which drops it once its object no longer attacks and
    /// shows it to its owner alone.
    fn aim_attacks(
        own: OwnPlayer<'_, '_>,
        lifts: Lifts<'_>,
        mut roots: Query<'_, '_, (&DrawingOf, &mut ShownDecal)>,
        units: Query<'_, '_, (&ActionProgress, Option<&Owner>), Allow<Unpredicted>>,
    ) {
        let slot = own.player_slot();
        for (&DrawingOf(unit), mut shown) in &mut roots {
            let target = units.get(unit).ok().and_then(|(progress, owner)| {
                let owned = owner.is_some_and(|owner| Some(owner.player_slot()) == slot);
                progress.attack_target().filter(|_| owned)
            });
            let at = ShownDecal::attacked(target, lifts.get());
            if shown.at != at {
                shown.at = at;
            }
        }
    }

    /// Draws each decal shown over the ground, as `lay` lays them, its owner's color the
    /// client's own player's, white for a client of none.
    fn draw(
        (time, own, colors, heights): DrawReads<'_, '_>,
        shown: Query<'_, '_, &ShownDecal>,
        mut decals: ResMut<'_, Self>,
        mut meshes: ResMut<'_, Assets<Mesh>>,
        mut commands: Commands<'_, '_>,
    ) {
        let owners =
            (own.player_slot()).map_or(Color::WHITE, |slot| colors.color(Wearer::Player(slot)));
        let frame = DecalFrame {
            owners,
            ground: heights.as_deref(),
            elapsed_s: time.elapsed_secs_f64(),
        };
        let decals = &mut *decals;
        decals.lay(shown, frame);
        for group in &mut decals.groups {
            group
                .mesh
                .show(&mut group.quads, &mut meshes, &mut commands);
        }
    }

    /// Writes each group's quads of the decals `shown` lays about their points, of the frame
    /// `frame`: each the square its radius bounds over the ground's lattice under it, its texture
    /// stretched over the square, of its color or its owner's, and of its opacity at the time,
    /// which throbs from its low to its high and back along a sine of its period, as
    /// `RadiusDecal::update` throbs it.
    fn lay<'s>(&mut self, shown: impl IntoIterator<Item = &'s ShownDecal>, frame: DecalFrame<'_>) {
        for group in &mut self.groups {
            group.quads.clear();
        }
        for shown in shown {
            let Some(at) = shown.at else {
                continue;
            };
            let look = self.looks[shown.sized.look.0];
            let color = look.color.map_or(frame.owners, |[red, green, blue]| {
                Color::srgb_u8(red, green, blue)
            });
            let reach = Vec2::splat(shown.sized.radius);
            let center = Vec2::new(at.x, at.z);
            let lattice = GroundLattice::of(frame.ground, center - reach, center + reach);
            let [red, green, blue] = color.to_linear().to_f32_array_no_alpha();
            let laid = LaidSquare {
                lift: 0.0,
                uv: [Vec2::ZERO, Vec2::ONE],
                color: [red, green, blue, look.opacity(frame.elapsed_s)],
            };
            lattice.lay(&mut self.groups[look.group].quads, laid);
        }
    }
}

/// What a frame's draw reads beside the decals: the match's clock, the player whose color an
/// owner's decal wears, and the drawn ground's heights.
type DrawReads<'w, 's> = (
    Res<'w, Time<ViewClock>>,
    OwnPlayer<'w, 's>,
    Res<'w, MatchColors>,
    Option<Res<'w, GroundHeights>>,
);

/// What a frame lays the decals by: its owner's color, the ground and the match's time.
#[derive(Debug, Clone, Copy)]
struct DecalFrame<'a> {
    owners: Color,
    ground: Option<&'a GroundHeights>,
    elapsed_s: f64,
}

impl DecalLook {
    /// Its opacity `elapsed_s` seconds into the match: from its low at a quarter turn back of
    /// its throb to its high a quarter turn on, `low + (high − low) × (sin θ + 1) / 2`.
    fn opacity(&self, elapsed_s: f64) -> f32 {
        // The phase within a throb, which an f64 keeps exact to a match's end.
        let phase =
            (elapsed_s.rem_euclid(f64::from(self.throb_s)) / f64::from(self.throb_s)) as f32;
        let [low, high] = self.opacity;
        low + (high - low) * 0.5 * ((TAU * phase).sin() + 1.0)
    }
}

#[cfg(test)]
pub(crate) mod reach_in {
    use bevy::asset::Handle;
    use bevy::image::Image;
    use campfire_values::ActionId;

    use crate::view::effects::group_mesh::{GroupKind, GroupMesh};
    use crate::view::effects::particle_quads::GroupQuads;
    use crate::view::ground_decals::{DecalGroup, DecalId, DecalLook, GroundDecals, SizedLook};

    impl GroundDecals {
        /// The decals of a guard's cursor, the first look, and of the cursor of each action of
        /// `cursors` of its radius, the next, in one group.
        pub(crate) fn of_cursors(cursors: impl IntoIterator<Item = (ActionId, f32)>) -> Self {
            let look = DecalLook {
                group: 0,
                color: None,
                opacity: [1.0; 2],
                throb_s: 1.0,
            };
            let mut decals = Self {
                looks: vec![look],
                groups: vec![DecalGroup {
                    texture: Handle::<Image>::default().id(),
                    mesh: GroupMesh::new(Handle::default(), GroupKind::Marks),
                    quads: GroupQuads::default(),
                }],
                guard: Some(DecalId(0)),
                ..Self::default()
            };
            for (action, radius) in cursors {
                let look = DecalId(decals.looks.len());
                decals.looks.push(decals.looks[0]);
                decals.cursors.insert(action, SizedLook { look, radius });
            }
            decals
        }
    }
}

#[cfg(test)]
mod tests;
