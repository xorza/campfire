use campfire_common::StableNumber;
use campfire_script::{ApiBuilder, ApiHolder, Ctx, MemberDecl, ScriptValue, Unit};
use campfire_sim::StableId;

use crate::interaction_column::InteractionColumn;
use crate::use_data::UseData;
use crate::uses_data::UsesData;

/// The data of `interaction`: a unit type's `use` and `uses`, and a container's riders and room
/// as the view holds them, and the container a rider rides in, which the view holds as its
/// container's rider, as a rider is out of the world (04-capabilities/interaction.md, A script
/// reads a container's riders). It gives scripts no name it runs: the `use` and `enter` orders
/// start a use and an entry, whose actions run their hooks.
#[derive(Debug)]
pub struct InteractionApi;

impl InteractionApi {
    pub(crate) fn register(api: &mut ApiBuilder<'_>) {
        let field =
            |name, description| MemberDecl::field(ApiHolder::of::<Unit>(), name, description);
        let container_of = MemberDecl::call(
            "container_of",
            &[&["id"]],
            "the container the unit of the stable id `id` rides or garrisons in, as `unit.id` \
             gives it, a unit out of the world that `ctx.unit` does not give; `()` for a unit \
             that rides nothing, an id of no unit, or a container whose riders the caller does \
             not receive",
        );
        api.call(container_of, |ctx: &mut Ctx, id: i64| {
            let id = u64::try_from(id)
                .ok()
                .map(|bits| StableId::from(StableNumber::new(bits)));
            Ok(id.map_or(ScriptValue::UNIT, |id| {
                InteractionColumn::container_of(ctx.view(), id)
            }))
        });
        api.bind(
            field(
                "is_garrison",
                "whether its entry gives it its riders' side, as a garrison does; false for no \
                     container",
            ),
            |unit: &mut Unit| InteractionColumn::is_garrison(unit),
        )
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
