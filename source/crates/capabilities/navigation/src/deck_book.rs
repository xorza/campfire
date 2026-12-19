use bevy_ecs::resource::Resource;
use campfire_common::DeclaredName;
use campfire_declarations::{Book, BookAt, BookCx, BookError, BookPlace, ById, Section, Sections};
use campfire_geometry::Grid;
use campfire_math::{Distance, Num, Vec3};
use campfire_units::{Body, BodyForm, Deck, Layer, MapBook, MapPoint};
use campfire_values::{Names, UnitType};

use crate::corridor::Corridor;
use crate::deck_layer_data::DeckLayerData;
use crate::error::NavigationDataError;
use crate::map_navigation_data::MapNavigationData;
use crate::mode_navigation_data::ModeNavigationData;
use crate::walker::Walker;

/// The mode's deck layer, when it has one, with the map's decks, which stand for the whole
/// match. Map data, not state: a restore takes it from the map, as a new match does.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
#[component(immutable)]
pub struct DeckBook {
    pub layer: Option<DeckLayer>,
}

/// The layer every deck lies on, the layer whose walkers walk the decks, the height under which
/// a deck, or a body that stands, walls that layer's ground below it
/// (04-capabilities/navigation.md, A deck is a layer over its base), and the map's decks, none of
/// which overlap another (04-capabilities/navigation.md, One deck layer).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckLayer {
    pub layer: Layer,
    pub over: Layer,
    pub clearance: Num,
    pub decks: Vec<Deck>,
}

impl DeckBook {
    /// The rule of the deck layer: no unit type's body lies on it, as a walker steps onto it
    /// from its base and no body stands there (04-capabilities/navigation.md, A deck is a layer
    /// over its base).
    pub(crate) fn rule(cx: &BookCx<'_>) -> Result<(), BookError> {
        let Some(layer) = cx.book::<Self>()?.layer.as_ref().map(|decks| decks.layer) else {
            return Ok(());
        };
        let bodies = cx.book::<ById<UnitType, BodyForm>>()?;
        for unit in cx.standing() {
            if bodies
                .get(unit.unit_type)
                .is_some_and(|body| body.layer() == layer)
            {
                return Err(unit.at().rule(NavigationDataError::BodyOnDeckLayer));
            }
        }
        Ok(())
    }

    /// The mode's deck layer and the map's decks; an error as `of` gives.
    pub(crate) fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let map = cx.book::<MapBook>()?;
        let layers = cx.names_if::<Layer>()?.map(|layers| &**layers);
        let deck = cx.mode_section::<ModeNavigationData>();
        let layer = deck.and_then(|data| data.deck.as_ref());
        let layer = DeckLayer::of(layer, layers).map_err(|problem| {
            let at = BookPlace::Section(ModeNavigationData::KEY);
            BookAt::mode(at).rule(problem)
        })?;
        let book = Self::of(map, layer, cx.source().map);
        book.map_err(|problem| BookAt::mode(BookPlace::Map).rule(problem))
    }

    /// The decks of a map of `sections`, as `map` places their points, on `layer`; an error for
    /// decks with no deck layer, a point that has no place on the map, ends and a width that make
    /// no deck, or two decks that overlap (04-capabilities/navigation.md, One deck layer).
    pub fn of(
        map: &MapBook,
        layer: Option<DeckLayer>,
        sections: &Sections,
    ) -> Result<Self, NavigationDataError> {
        let mut data = sections
            .get::<MapNavigationData>()
            .into_iter()
            .flat_map(|navigation| &navigation.decks)
            .peekable();
        let Some(mut layer) = layer else {
            return match data.peek() {
                Some(_) => Err(NavigationDataError::NoDeckLayer),
                None => Ok(Self::default()),
            };
        };
        let ground = |point: &MapPoint| -> Result<[Num; 2], NavigationDataError> {
            let at = map.checked_position(*point)?;
            Ok([at.x, at.z])
        };
        for (at, data) in data.enumerate() {
            let [from, to] = [ground(&data.from)?, ground(&data.to)?];
            let deck = Deck::new(from, to, data.width, data.heights)
                .map_err(|problem| NavigationDataError::Deck { deck: at, problem })?;
            if let Some(first) = layer.decks.iter().position(|other| other.overlaps(&deck)) {
                return Err(NavigationDataError::DecksOverlap { first, second: at });
            }
            layer.decks.push(deck);
        }
        Ok(Self { layer: Some(layer) })
    }

    /// Whether a body that stands `height` above its ground leaves it free; none does with no deck
    /// layer (04-capabilities/navigation.md, A raised body leaves its ground free).
    pub(crate) fn raises(&self, height: Num) -> bool {
        self.layer
            .as_ref()
            .is_some_and(|layer| layer.clears(height))
    }

    /// The walker that walks the decks as `walker`, a walker of the layer they lie over: of its
    /// radius, trampling and surfaces, on the deck layer; none for a walker of another layer, or
    /// one that does not move on the first surface, as a deck is ground, or with no deck layer.
    pub(crate) fn deck_walker(&self, walker: Walker) -> Option<Walker> {
        let layer = self
            .layer
            .as_ref()
            .filter(|layer| layer.over == walker.layer && walker.grounded())?;
        Some(Walker {
            layer: layer.layer,
            ..walker
        })
    }
}

impl DeckLayer {
    /// The deck layer `data` names, of the layers `layers` names, with no deck yet; an error for
    /// a layer the mode does not declare, or a deck layer over itself.
    pub fn of(
        data: Option<&DeckLayerData>,
        layers: Option<&Names<Layer>>,
    ) -> Result<Option<Self>, NavigationDataError> {
        let Some(data) = data else {
            return Ok(None);
        };
        let named = |name: &DeclaredName| {
            let layer = layers.and_then(|layers| layers.named(name.as_str()));
            layer.ok_or_else(|| NavigationDataError::UnknownLayer(name.clone()))
        };
        let (layer, over) = (named(&data.layer)?, named(&data.over)?);
        if layer == over {
            return Err(NavigationDataError::DeckOverItself(data.layer.clone()));
        }
        Ok(Some(Self {
            layer,
            over,
            clearance: data.clearance,
            decks: Vec::new(),
        }))
    }

    /// Whether what stands `height` above the ground leaves it free.
    fn clears(&self, height: Num) -> bool {
        height >= self.clearance
    }

    /// Marks each cell of `grid` whose center lies under a deck where the deck stands less than
    /// the layer's clearance over `map`'s ground there (04-capabilities/navigation.md, A low deck
    /// walls the ground).
    pub(crate) fn low_cells(&self, grid: &Grid, map: &MapBook, mut mark: impl FnMut(usize)) {
        for deck in &self.decks {
            deck.cells(grid, Num::ZERO, Num::ZERO, |cell| {
                let center = grid.center(cell, Num::ZERO);
                let ground = map.space.point(center).y;
                if !self.clears(deck.height_at([center.x, center.z]) - ground) {
                    mark(cell);
                }
            });
        }
    }

    /// Marks each cell of `grid` a walker of `radius` may stand in on the deck layer: each whose
    /// center lies on a deck drawn in by the radius at its sides and lengthened past each end by
    /// the radius and two cells, so the corridor holds, across its whole width, a row of entries
    /// past the walls a low deck grows on its base by the radius from its cells' squares, which
    /// reach up to √½ of a cell past their centers (04-capabilities/navigation.md, A deck opens a
    /// corridor of cells).
    pub(crate) fn corridor_cells(
        &self,
        grid: &Grid,
        radius: Distance,
        mut mark: impl FnMut(usize),
    ) {
        for deck in &self.decks {
            let corridor = Corridor {
                deck,
                grid,
                reach: radius,
            };
            corridor.cells(&mut mark);
        }
    }

    /// Marks each cell of a corridor, as `corridor_cells` gives them, past its deck's ends: those
    /// a walker of `radius` steps between the deck layer and its base at
    /// (04-capabilities/navigation.md, A deck opens a corridor of cells).
    pub(crate) fn entry_cells(&self, grid: &Grid, radius: Distance, mut mark: impl FnMut(usize)) {
        for deck in &self.decks {
            let corridor = Corridor {
                deck,
                grid,
                reach: radius,
            };
            corridor.entries(&mut mark);
        }
    }

    /// Whether `point`, `[x, z]`, lies on a deck, its edges in: a goal there is on the deck
    /// layer (04-capabilities/navigation.md, A goal over a deck is on it).
    pub(crate) fn holds(&self, point: [Num; 2]) -> bool {
        self.decks
            .iter()
            .any(|deck| deck.holds(point, Num::ZERO, Num::ZERO))
    }

    /// The layer a body of `layer` stands on at `position`: the deck layer where a deck of its
    /// base holds the point, else its own (04-capabilities/navigation.md, A goal over a deck is on
    /// it).
    pub(crate) fn layer_at(&self, layer: Layer, position: Vec3) -> Layer {
        if layer == self.over && self.holds([position.x, position.z]) {
            self.layer
        } else {
            layer
        }
    }

    /// The layer beside its own that `body`, a walker's whose center lies at `point`, `[x, z]`,
    /// stands on at a deck's end: past the ends of every deck, one on the deck layer stands on the
    /// base too, and one on the base that a deck would hold up there, were its reach its body's
    /// radius, on the deck layer (04-capabilities/navigation.md, A deck's end is on both layers).
    pub(crate) fn end_layer(&self, grid: &Grid, body: &Body, point: [Num; 2]) -> Option<Layer> {
        let layer = body.layer();
        if layer != self.layer && layer != self.over {
            return None;
        }
        if self.holds(point) {
            return None;
        }
        if layer == self.layer {
            return Some(self.over);
        }
        let reach = body.radius().and_then(Distance::new)?;
        self.height_at(grid, reach, point).map(|_| self.layer)
    }

    /// The height of the deck under `point`, `[x, z]`, of those that hold up a walker of `reach`
    /// there, the first's; none where none does.
    pub(crate) fn height_at(&self, grid: &Grid, reach: Distance, point: [Num; 2]) -> Option<Num> {
        let deck = self
            .decks
            .iter()
            .find(|deck| Corridor { deck, grid, reach }.holds_up(point))?;
        Some(deck.height_at(point))
    }
}

impl Book for DeckBook {
    const SCRIPTS_ONLY: bool = false;
}
