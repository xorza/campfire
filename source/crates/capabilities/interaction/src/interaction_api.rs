use campfire_script::{ApiBuilder, ApiHolder, MemberDecl, Unit};

use crate::interaction_column::InteractionColumn;
use crate::use_data::UseData;
use crate::uses_data::UsesData;

/// The data of `interaction`: a unit type's `use` and `uses`, and a container's riders and room
/// as the view holds them (04-capabilities/interaction.md, A script reads a container's riders).
/// It gives scripts no name it runs: the `use` and `enter` orders start a use and an entry, whose
/// actions run their hooks; a rider's `inside` waits for the script view to hold riders.
#[derive(Debug)]
pub struct InteractionApi;

impl InteractionApi {
    pub(crate) fn register(api: &mut ApiBuilder<'_>) {
        let field =
            |name, description| MemberDecl::field(ApiHolder::of::<Unit>(), name, description);
        api.plan(field(
            "inside",
            "the host it rides or garrisons in, `()` with none",
        ))
        .bind(
            field(
                "passengers",
                "the stable ids of the units inside it, in the order they entered, none for \
                     no container; read as its riders are received",
            ),
            |unit: &mut Unit| InteractionColumn::passengers(unit),
        )
        .bind(
            field(
                "room",
                "the room its container has left, its network's for a network's, `()` for no \
                     container; read as its riders are received",
            ),
            |unit: &mut Unit| InteractionColumn::room(unit),
        )
        .method(
            MemberDecl::method(
                ApiHolder::of::<Unit>(),
                "room_of",
                &[&["rider"]],
                "the room `rider` would take of its container, as the container counts its \
                     riders, `()` when it is no container or `rider` rides nothing",
            ),
            |unit: Unit, rider: Unit| InteractionColumn::room_of(&unit, &rider),
        )
        .data::<UseData>(&[])
        .data::<UsesData>(&[]);
    }
}
