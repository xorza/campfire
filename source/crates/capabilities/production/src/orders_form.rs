use bevy_ecs::change_detection::Mut;
use bevy_ecs::query::QueryData;
use campfire_declarations::{ClientForm, ServerForm};
use campfire_vision::TeamSight;

use crate::rally::Rally;

/// A form of the system that applies production's orders: what it reads of a unit that the
/// server alone holds, which a predicting client's form does not name
/// (10-replication-audiences.md, Prediction reads only what its client holds).
pub(crate) trait OrdersForm: TeamSight {
    /// A producer's rally point, which no client holds.
    type Rally: QueryData;

    /// The rally `read` holds, none in a form that reads none.
    fn rally<'w>(read: <Self::Rally as QueryData>::Item<'w, '_>) -> Option<Mut<'w, Rally>>;
}

impl OrdersForm for ServerForm {
    type Rally = Option<&'static mut Rally>;

    fn rally<'w>(read: <Self::Rally as QueryData>::Item<'w, '_>) -> Option<Mut<'w, Rally>> {
        read
    }
}

impl OrdersForm for ClientForm {
    type Rally = ();

    fn rally<'w>((): <Self::Rally as QueryData>::Item<'w, '_>) -> Option<Mut<'w, Rally>> {
        None
    }
}
