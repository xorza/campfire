use campfire_math::Vec3;
use campfire_sim::StableId;

use crate::deck_book::DeckLayer;
use crate::kind_room::KindRoom;
use crate::regions::Regions;
use crate::unit_deck::UnitDeck;
use crate::walker::Walker;
use crate::walker_kinds::WalkerKinds;

/// For each kind of walker of the layer the decks lie over and its twin on the deck layer: the
/// cells where one steps to the other, and the reachable sets of the two joined across those
/// cells, so a walker's reach spans a deck (04-capabilities/navigation.md, A route crosses at an
/// entry). Derived from the decks and the clearances, not state.
#[derive(Debug, Clone, Default)]
pub(crate) struct DeckJoins {
    /// The deck layer, with the map's decks, then the living units' decks.
    decks: Option<DeckLayer>,
    map_decks: usize,
    /// The ids of the units of the units' decks, in their order, by id.
    units: Vec<StableId>,
    pairs: Vec<DeckJoin>,
    /// Each kind's pair, by its place among the kinds, and whether the kind is the pair's deck.
    sides: Vec<Option<PairSide>>,
    /// The parents of the sets as a join unites them, kept between joins.
    parents: Vec<u32>,
}

/// A kind of the layer the decks lie over and its twin on the deck layer, by their places among
/// the kinds; the cells either steps to the other at, one bit a cell; and the group of each set of
/// the base's regions, then of the deck's, the lowest set of the group.
#[derive(Debug, Clone)]
struct DeckJoin {
    base: usize,
    deck: usize,
    entries: Vec<u64>,
    groups: Vec<u32>,
    base_sets: usize,
}

/// Which of a walker and its twin a part of a route is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LayerSide {
    Own,
    Twin,
}

/// A kind's pair, and whether the kind is its deck.
#[derive(Debug, Clone, Copy)]
struct PairSide {
    pair: usize,
    on_deck: bool,
}

impl DeckJoins {
    /// The pairs of `walkers`, of `rooms` each, each kind of the deck layer of `decks` with the
    /// kind of its base of its radius, with no sets joined yet.
    pub(crate) fn new(
        rooms: &[KindRoom],
        walkers: &WalkerKinds,
        decks: Option<&DeckLayer>,
    ) -> Self {
        let words = rooms
            .first()
            .map_or(0, |room| room.lattice().cells().div_ceil(64));
        let mut sides = vec![None; walkers.len()];
        let mut pairs = Vec::new();
        if let Some(decks) = decks {
            for (deck, walker) in walkers.iter().enumerate() {
                if walker.layer != decks.layer {
                    continue;
                }
                let base = Walker {
                    layer: decks.over,
                    ..*walker
                };
                let base = walkers
                    .position(base)
                    .expect("a deck's walker is the twin of one of its base");
                let mut entries = vec![0; words];
                let room = &rooms[deck];
                decks.entry_cells(room.lattice(), room.reach(), |cell| {
                    entries[cell / 64] |= 1 << (cell % 64);
                });
                let pair = pairs.len();
                sides[base] = Some(PairSide {
                    pair,
                    on_deck: false,
                });
                sides[deck] = Some(PairSide {
                    pair,
                    on_deck: true,
                });
                pairs.push(DeckJoin {
                    base,
                    deck,
                    entries,
                    groups: Vec::new(),
                    base_sets: 0,
                });
            }
        }
        Self {
            decks: decks.cloned(),
            map_decks: decks.map_or(0, |decks| decks.decks.len()),
            units: Vec::new(),
            pairs,
            sides,
            parents: Vec::new(),
        }
    }

    /// The deck layer, with every living deck, the map's and the units'.
    pub(crate) const fn decks(&self) -> Option<&DeckLayer> {
        self.decks.as_ref()
    }

    /// How many of its decks are the map's, before the units'.
    pub(crate) const fn map_decks(&self) -> usize {
        self.map_decks
    }

    /// The units' decks it holds, by their units' ids.
    pub(crate) fn unit_decks(&self) -> impl Iterator<Item = UnitDeck> {
        let decks = self
            .decks
            .as_ref()
            .map_or(&[][..], |decks| &decks.decks[self.map_decks..]);
        let units = self.units.iter().zip(decks);
        units.map(|(&id, &deck)| UnitDeck { id, deck })
    }

    /// Takes `units` for the units' decks, sorted by id, and marks again the entries of each
    /// pair, of the kinds of `rooms`, every deck's. The caller joins the sets again.
    pub(crate) fn set_units(&mut self, rooms: &[KindRoom], units: &[UnitDeck]) {
        debug_assert!(units.is_sorted_by_key(|unit| unit.id));
        let decks = self
            .decks
            .as_mut()
            .expect("units' decks in a match of decks");
        decks.decks.truncate(self.map_decks);
        decks.decks.extend(units.iter().map(|unit| unit.deck));
        self.units.clear();
        self.units.extend(units.iter().map(|unit| unit.id));
        for pair in &mut self.pairs {
            pair.entries.fill(0);
            let room = &rooms[pair.deck];
            decks.entry_cells(room.lattice(), room.reach(), |cell| {
                pair.entries[cell / 64] |= 1 << (cell % 64);
            });
        }
    }

    /// Whether no kind has a twin.
    pub(crate) const fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    /// Joins again the sets of the pair of the kind at `at`, if it has one, of `regions` and
    /// `blocked`, each kind's, `words` words a kind: the sets of an entry open to both kinds join.
    pub(crate) fn join(&mut self, at: usize, regions: &[Regions], blocked: &[u64], words: usize) {
        let Some(side) = self.sides[at] else {
            return;
        };
        let pair = &mut self.pairs[side.pair];
        let (base, deck) = (&regions[pair.base], &regions[pair.deck]);
        let base_sets = base.count() as usize;
        let count = base_sets + deck.count() as usize;
        let count = u32::try_from(count).expect("the sets of two layers fit u32");
        self.parents.clear();
        self.parents.extend(0..count);
        let open =
            |kind: usize, cell: usize| blocked[kind * words + cell / 64] & (1 << (cell % 64)) == 0;
        let base_count = u32::try_from(base_sets).expect("fits as the sum does");
        for (word, &bits) in pair.entries.iter().enumerate() {
            let mut bits = bits;
            while bits != 0 {
                let cell = word * 64 + bits.trailing_zeros() as usize;
                bits &= bits - 1;
                if !(open(pair.base, cell) && open(pair.deck, cell)) {
                    continue;
                }
                let on_base = base.set(cell).expect("an open cell has a set");
                let on_deck = deck.set(cell).expect("an open cell has a set");
                Regions::unite(&mut self.parents, on_base, base_count + on_deck);
            }
        }
        pair.groups.clear();
        pair.groups
            .extend((0..count).map(|set| Regions::root(&mut self.parents, set)));
        pair.base_sets = base_sets;
    }

    /// Joins the sets of every pair, as `join` does one.
    pub(crate) fn join_all(&mut self, regions: &[Regions], blocked: &[u64], words: usize) {
        for pair in 0..self.pairs.len() {
            let base = self.pairs[pair].base;
            self.join(base, regions, blocked, words);
        }
    }

    /// The place among the kinds of the twin of the kind at `at`; none for a kind with no twin.
    pub(crate) fn twin_of(&self, at: usize) -> Option<usize> {
        let side = self.sides[at]?;
        let pair = &self.pairs[side.pair];
        Some(if side.on_deck { pair.base } else { pair.deck })
    }

    /// Whether the kind at `at`, which has a twin, steps to it at `cell`, where both may stand.
    pub(crate) fn steps(&self, at: usize, cell: usize) -> bool {
        let pair = self.pair(at);
        pair.entries[cell / 64] & (1 << (cell % 64)) != 0
    }

    /// Whether `goal` lies on the layer of the twin of the kind at `at`: on a living deck for a
    /// kind of the base, off every deck for one of the deck layer (04-capabilities/navigation.md, A
    /// goal over a deck is on it).
    pub(crate) fn takes(&self, at: usize, goal: Vec3) -> bool {
        let decks = self.decks.as_ref().expect("a pair's decks");
        let on_deck = self.sides[at].expect("a kind with a twin").on_deck;
        decks.holds([goal.x, goal.z]) != on_deck
    }

    /// The groups of the sets of the regions of `side` of the kind at `at`, which has a twin.
    pub(crate) fn groups(&self, at: usize, side: LayerSide) -> &[u32] {
        let on_deck = self.sides[at].expect("a kind with a twin").on_deck;
        let pair = self.pair(at);
        let (base, deck) = pair.groups.split_at(pair.base_sets);
        match (side, on_deck) {
            (LayerSide::Own, false) | (LayerSide::Twin, true) => base,
            (LayerSide::Own, true) | (LayerSide::Twin, false) => deck,
        }
    }

    fn pair(&self, at: usize) -> &DeckJoin {
        &self.pairs[self.sides[at].expect("a kind with a twin").pair]
    }
}
