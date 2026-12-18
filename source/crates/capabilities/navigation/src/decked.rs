use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_math::{Num, Vec3};
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnce};
use campfire_units::{Body, BodyForm, Deck, MatchGround, MoveStep, UnitEntity};
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::deck_book::DeckBook;
use crate::deck_unit_data::DeckUnitData;
use crate::error::NavigationDataError;

/// Marks a unit whose box is a deck while it lives, of a type of `deck = true`; its deck opens
/// as it stands and closes as it dies (04-capabilities/navigation.md, Two kinds of deck;
/// 04-capabilities/navigation.md, A deck falls with its unit).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub struct Decked;

impl Decked {
    /// The deck of a unit it marks at `position` with `body`, a box, along its longer edge, flat
    /// at the height the unit stands at over the match's `ground` there, as
    /// `Bridge::Bridge(Object*)` lays a landmark bridge's corners at its object's height
    /// (04-capabilities/navigation.md, Two kinds of deck).
    pub(crate) fn deck(ground: &MatchGround, position: Vec3, body: &Body) -> Deck {
        let half_edges = body.half_edges().expect("a deck's body is a box");
        let under = ground.point(Vec3::new(position.x, Num::ZERO, position.z)).y;
        let height = under + position.y;
        let [long, short] = half_edges.map(|[x, z]| Vec3::new(x, Num::ZERO, z));
        let [long, short] = if long.length() >= short.length() {
            [long, short]
        } else {
            [short, long]
        };
        let center = Vec3::new(position.x, Num::ZERO, position.z);
        let [from, to] = [center - long, center + long].map(|end| [end.x, end.z]);
        Deck::new(from, to, short.length() * 2, [height; 2])
            .expect("a box within the world's bound is a deck")
    }

    /// The unit types of `deck = true`; an error for one whose body is no box, one that walks,
    /// and any in a mode of no deck layer.
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let bodies = cx.book::<ById<UnitType, BodyForm>>()?;
        let steps = cx.book::<ById<UnitType, MoveStep>>()?;
        let decks = cx.book::<DeckBook>()?;
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            if unit.data.section::<DeckUnitData>().is_none() {
                continue;
            }
            let fail = |problem| Err(unit.at().rule(problem));
            if decks.layer.is_none() {
                return fail(NavigationDataError::NoDeckLayer);
            }
            let boxed = bodies
                .get(unit.unit_type)
                .is_some_and(|body| body.shape().is_box());
            if !boxed || steps.get(unit.unit_type).is_some() {
                return fail(NavigationDataError::DeckNotBox);
            }
            book.set(unit.unit_type, Self);
        }
        Ok(book.build())
    }
}

impl PerId<UnitType> for Decked {
    const SCRIPTS_ONLY: bool = false;
}

impl SimComponent for Decked {
    const NAME: &'static str = "navigation.decked";
    type Host = UnitEntity;

    // A unit of a type of `deck = true`, whose box stands.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let book = world.get_resource::<ById<UnitType, Self>>();
        let typed = world.get::<UnitType>(entity);
        typed.is_some_and(|&unit_type| book.is_some_and(|book| book.get(unit_type).is_some()))
    }
}

impl Replication for Decked {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnce;
}
