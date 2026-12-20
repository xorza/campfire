use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::query::{Allow, Changed, Or};
use bevy_ecs::system::{Query, Res};
use campfire_declarations::ById;
use campfire_stats::{StatBook, UnitStats};
use campfire_values::UnitType;

use crate::own_sight::OwnSight;
use crate::sight::Sight;

/// Each unit's sight, its own or its type's, as its stats scale it (04-capabilities/vision.md, A
/// stat scales a unit's sight; 04-capabilities/vision.md, A call may give a unit its own sight).
#[derive(Debug)]
pub(crate) struct SightScales;

impl SightScales {
    /// Writes the sight of each unit whose stats or own sight changed, a rider's out of the world
    /// among them: its own, else its type's, scaled by its `sight_scale`, in a mode that declares
    /// one.
    pub(crate) fn scale(
        (book, sights): (Res<'_, StatBook>, Res<'_, ById<UnitType, Sight>>),
        mut units: Query<
            '_,
            '_,
            (&UnitType, &UnitStats, Option<&OwnSight>, &mut Sight),
            (Or<(Changed<UnitStats>, Changed<OwnSight>)>, Allow<Disabled>),
        >,
    ) {
        for (&unit_type, stats, own, mut sight) in &mut units {
            let base = own
                .map(|&OwnSight(own)| own)
                .or_else(|| sights.get(unit_type).copied());
            let base = base.expect("a unit of a sight has its own or its type's");
            let range = book.sight(stats.values(), base.range());
            let range = range.expect("installed in a mode that declares a sight scale");
            sight.set_if_neq(Sight::new(range).expect("a scaled sight is at least 0"));
        }
    }
}
