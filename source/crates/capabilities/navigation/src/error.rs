use campfire_common::{DeclaredName, EnumAll};
use campfire_geometry::PolygonError;
use campfire_script::CapabilityRefusal;
use campfire_sim::Capability;
use campfire_units::MapPointError;
use thiserror::Error;

/// Why a map cannot be walked as its mode needs, for the widest walker among the map's walls and
/// placed units that cannot walk. Waypoints count from 0.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MapProblem {
    /// A wall or a placed unit stands so near the point of `marker` that the widest walker cannot
    /// stand on it.
    #[error(
        "a wall or a placed unit stands so near marker \"{marker}\" that the widest unit \
                 that walks cannot stand on it"
    )]
    MarkerBlocked { marker: DeclaredName },
    /// A wall or a structure stands so near `waypoint` of `path` that the widest walker cannot
    /// stand on it, and so never reaches it.
    #[error(
        "a wall or a placed unit stands so near waypoint {waypoint} of path \"{path}\" that \
                 the widest unit that walks cannot stand on it"
    )]
    WaypointBlocked { path: DeclaredName, waypoint: usize },
    /// The walls and structures close every way from the waypoint before `waypoint` of `path` to
    /// it.
    #[error(
        "the walls and placed units close every way to waypoint {waypoint} of path \"{path}\" \
                 from the one before it"
    )]
    WaypointUnreachable { path: DeclaredName, waypoint: usize },
    /// Placed unit `unit`, of `unit_type`, a box, reaches past the bounds.
    #[error("placed unit {unit}, a \"{unit_type}\" box, reaches past the bounds")]
    BoxOutside {
        unit: usize,
        unit_type: DeclaredName,
    },
}

/// Why the map's paths and walls, or a unit type's body, break a rule of navigation. Packages are
/// untrusted, so each is an expected failure; paths and walls count from 0.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NavigationDataError {
    /// The mode declares navigation, and its map has no pathing grid for units to plan routes over.
    #[error("the mode declares navigation, and its map has no [navigation] cells")]
    NoPathingGrid,
    /// A point of a path or a wall has no place on the map.
    #[error(transparent)]
    Point(#[from] MapPointError),
    /// The pathing grid's cell is not positive or beyond the world's bound, or it makes more than
    /// 2²² cells.
    #[error(
        "the pathing grid needs a positive cell within the world's bound and at most 2²² cells"
    )]
    Grid,
    /// A wall names a layer the mode does not declare.
    #[error("no layer \"{0}\"")]
    UnknownLayer(DeclaredName),
    /// The points of wall `wall` make no simple polygon.
    #[error("wall {wall}")]
    Wall {
        wall: usize,
        #[source]
        problem: PolygonError,
    },
    #[error("\"{0}\" names two paths")]
    RepeatedPath(DeclaredName),
    /// A path has no waypoint.
    #[error("path \"{0}\" has no waypoint")]
    EmptyPath(DeclaredName),
    /// The mode's landing search takes rings of no gap, which never reach past its first.
    #[error("the landing's rings need a positive gap")]
    LandingRing,
    /// The unit type walks and has a box body, which only a type that stands still has.
    #[error("a box body on a type that walks")]
    BoxWalks,
}

/// Why the navigation capability refused a script call: a script gave it a value it does not
/// take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumAll)]
pub enum NavigationRefusal {
    /// A distance that is not more than 0, or beyond the world's bound.
    NotADistance,
    /// A speed of no step a tick: 0, negative, too small to move a bit, or past twice the
    /// world's bound.
    NotASpeed,
    /// A forced move of a unit that does not walk.
    NoWalker,
}

impl CapabilityRefusal for NavigationRefusal {
    const CAPABILITY: Capability = Capability::Navigation;
    const CASES: &'static [Self] = &Self::ALL;

    fn message(self) -> &'static str {
        match self {
            Self::NotADistance => "distance is not more than 0, or beyond the world's bound",
            Self::NotASpeed => {
                "speed moves less than a bit a tick, or past twice the world's bound"
            }
            Self::NoWalker => "the unit does not walk",
        }
    }
}

/// Why a `crush` section or the data that names a crush's action breaks a rule of navigation.
/// Packages are untrusted, so each is an expected failure.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CrushError {
    /// A crush's action that aims at something but a unit.
    #[error("a crush's action aims at a unit")]
    Aims,
    /// A `crush` section names an action of another kind.
    #[error("its crush names action {0}, which is not of the `crush` kind")]
    NotCrush(DeclaredName),
    /// Data other than a `crush` section names a crush's action: a unit type's slots or a
    /// loadout.
    #[error("names action {0}, a crush's, which only a `crush` section names")]
    Named(DeclaredName),
}
