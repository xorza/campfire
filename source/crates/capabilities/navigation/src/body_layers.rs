use campfire_units::Layer;

/// The layers a body meets others on: its own, and, at a deck's end, where the deck comes down to
/// the ground, the other of the deck's layer and its base (04-capabilities/navigation.md, A
/// deck's end is on both layers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodyLayers {
    own: Layer,
    other: Option<Layer>,
}

impl BodyLayers {
    /// `own`, and the other layer it stands on there, none but at a deck's end.
    pub(crate) const fn new(own: Layer, other: Option<Layer>) -> Self {
        Self { own, other }
    }

    /// The layer its body is on.
    pub(crate) const fn own(self) -> Layer {
        self.own
    }

    pub(crate) fn holds(self, layer: Layer) -> bool {
        self.own == layer || self.other == Some(layer)
    }

    /// Whether two bodies of these layers meet: the one's own is among the other's.
    pub(crate) fn meets(self, other: Self) -> bool {
        self.holds(other.own) || other.holds(self.own)
    }
}

impl From<Layer> for BodyLayers {
    fn from(own: Layer) -> Self {
        Self::new(own, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bodies_meet_where_one_stands_on_the_others_own_layer() {
        let [ground, deck, air] = [0, 1, 2].map(Layer::new);
        let on = BodyLayers::new;
        let (under, over) = (BodyLayers::from(ground), BodyLayers::from(deck));
        let (off, onto) = (on(deck, Some(ground)), on(ground, Some(deck)));
        assert!(under.meets(under));
        assert!(!under.meets(over));
        // One on the deck's end meets one on the ground beside it, one on the ground at the end
        // one on the deck, and the two meet each other.
        for (one, two) in [(off, under), (onto, over), (off, onto), (off, off)] {
            assert!(one.meets(two), "{one:?} {two:?}");
            assert!(two.meets(one), "{one:?} {two:?}");
        }
        assert!(!BodyLayers::from(air).meets(off));
        assert!(off.holds(ground) && off.holds(deck) && !off.holds(air));
    }
}
