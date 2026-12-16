use bevy_ecs::resource::Resource;
use campfire_common::DeclaredName;
use campfire_declarations::{Book, BookAt, BookCx, BookError, BookPlace, Section};
use campfire_units::Layer;
use campfire_values::{Names, Team, UnitTags};

use crate::crossing::Crossing;
use crate::error::NavigationDataError;
use crate::mode_navigation_data::ModeNavigationData;
use crate::moves::Moves;

/// The mode's rules of who moves whom in a crowd, which steering and collision read, and of who
/// passes whom, which the brake, steering and collision read, and the mode's teams, whose crowd
/// costs the load makes.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
#[component(immutable)]
pub(crate) struct CrowdBook {
    pub moves: Moves,
    pub(crate) crossing: Crossing,
    /// The layers whose bodies pass through each other.
    pub(crate) passing: Box<[Layer]>,
    pub(crate) teams: Box<[Team]>,
}

impl CrowdBook {
    /// The rules of the mode's navigation and the mode's teams; the default rules for a load of
    /// none, and no team for a match of no mode; an error for a passing layer the mode does not
    /// declare.
    pub(crate) fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let data = cx.mode_section::<ModeNavigationData>();
        let teams = cx.names_if::<Team>()?;
        let layers = cx.names_if::<Layer>()?.map(|layers| &**layers);
        let passing = data.map_or(&[][..], |data| &data.passing);
        let passing = Self::passing(passing, layers).map_err(|problem| {
            let at = BookPlace::Section(ModeNavigationData::KEY);
            BookAt::mode(at).rule(problem)
        })?;
        Ok(Self {
            moves: data.map_or_else(Moves::default, |data| data.moves),
            crossing: data.map_or_else(Crossing::default, |data| data.crossing),
            passing,
            teams: teams.map_or_else(Box::default, |teams| {
                teams.iter().map(|(team, _)| team).collect()
            }),
        })
    }

    /// The layers `names` names, of the layers `layers` names; an error for one the mode does not
    /// declare.
    fn passing(
        names: &[DeclaredName],
        layers: Option<&Names<Layer>>,
    ) -> Result<Box<[Layer]>, NavigationDataError> {
        let named = |name: &DeclaredName| {
            let layer = layers.and_then(|layers| layers.named(name.as_str()));
            layer.ok_or_else(|| NavigationDataError::UnknownLayer(name.clone()))
        };
        names.iter().map(named).collect()
    }

    /// Whether a unit of `tags` on `layer` passes through each unit that passes too: by its tags,
    /// as a worker in its gather loop, or by its layer, as Zero Hour's fliers
    /// (04-capabilities/navigation.md, Fliers share a layer).
    pub(crate) fn passes(&self, layer: Layer, tags: Option<&UnitTags>) -> bool {
        tags.is_some_and(|tags| tags.passes()) || self.layer_passes(layer)
    }

    /// Whether the bodies of `layer` pass through each other.
    pub(crate) fn layer_passes(&self, layer: Layer) -> bool {
        self.passing.contains(&layer)
    }
}

impl Book for CrowdBook {
    const SCRIPTS_ONLY: bool = false;
}
