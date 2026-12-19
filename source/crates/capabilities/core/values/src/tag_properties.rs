use crate::block::Block;

/// The properties of a set of tags: what they block, whether they hide their unit or let it detect
/// hidden units, whether a build clears them, whether no player's select holds their unit, and
/// whether a click on their unit attacks it though it is neutral; and those that only engine tags
/// hold: whether a filter selects their unit only when it names one of them, whether their unit
/// passes through each unit that holds them too, and whether their unit is its friends' secret.
/// Each system asks it the one question it needs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TagProperties(u16);

impl TagProperties {
    /// No property.
    pub const NONE: Self = Self(0);
    const HIDDEN: u16 = 1 << Block::ALL.len();
    const DETECTS: u16 = Self::HIDDEN << 1;
    const NAMED_ONLY: u16 = Self::DETECTS << 1;
    const PASSES: u16 = Self::NAMED_ONLY << 1;
    const CLEARED: u16 = Self::PASSES << 1;
    const UNSELECTABLE: u16 = Self::CLEARED << 1;
    const SECRET: u16 = Self::UNSELECTABLE << 1;
    const ATTACKABLE: u16 = Self::SECRET << 1;

    #[must_use]
    pub const fn with_block(self, block: Block) -> Self {
        Self(self.0 | (1 << block as u8))
    }

    #[must_use]
    pub const fn with_hidden(self) -> Self {
        Self(self.0 | Self::HIDDEN)
    }

    #[must_use]
    pub const fn with_detects(self) -> Self {
        Self(self.0 | Self::DETECTS)
    }

    /// The property of a delivery's tag: a filter selects its unit only when it names it.
    #[must_use]
    pub const fn with_named_only(self) -> Self {
        Self(self.0 | Self::NAMED_ONLY)
    }

    /// The property of a gathering worker's tag: its unit passes through each unit that holds it
    /// too.
    #[must_use]
    pub const fn with_passes(self) -> Self {
        Self(self.0 | Self::PASSES)
    }

    /// The property of a tag a build clears: a placement passes over its unit, and the site it
    /// places removes it.
    #[must_use]
    pub const fn with_cleared(self) -> Self {
        Self(self.0 | Self::CLEARED)
    }

    /// The property of a tag whose unit no player's select holds, and no pick of the client
    /// takes (04-capabilities/control.md, An unselectable unit is no player's to command).
    #[must_use]
    pub const fn with_unselectable(self) -> Self {
        Self(self.0 | Self::UNSELECTABLE)
    }

    /// The property of a beacon's tag: its unit is seen by its team and the teams friendly to it
    /// alone, whatever else sees its cell (04-capabilities/control.md, Beacons).
    #[must_use]
    pub const fn with_secret(self) -> Self {
        Self(self.0 | Self::SECRET)
    }

    /// The property of a tag whose neutral unit a player's plain click attacks
    /// (04-capabilities/control.md, A click may attack a neutral unit).
    #[must_use]
    pub const fn with_attackable(self) -> Self {
        Self(self.0 | Self::ATTACKABLE)
    }

    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn blocks(self, block: Block) -> bool {
        self.0 & (1 << block as u8) != 0
    }

    pub const fn is_hidden(self) -> bool {
        self.0 & Self::HIDDEN != 0
    }

    pub const fn detects(self) -> bool {
        self.0 & Self::DETECTS != 0
    }

    pub const fn is_named_only(self) -> bool {
        self.0 & Self::NAMED_ONLY != 0
    }

    pub const fn passes(self) -> bool {
        self.0 & Self::PASSES != 0
    }

    pub const fn is_cleared(self) -> bool {
        self.0 & Self::CLEARED != 0
    }

    pub const fn is_unselectable(self) -> bool {
        self.0 & Self::UNSELECTABLE != 0
    }

    pub const fn is_secret(self) -> bool {
        self.0 & Self::SECRET != 0
    }

    pub const fn is_attackable(self) -> bool {
        self.0 & Self::ATTACKABLE != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_property_is_its_own_bit() {
        let none = TagProperties::default();
        for block in Block::ALL {
            let properties = none.with_block(block);
            let blocked: Vec<_> = Block::ALL
                .into_iter()
                .filter(|&b| properties.blocks(b))
                .collect();
            assert_eq!(blocked, [block]);
            assert!(!properties.is_hidden() && !properties.detects());
        }
        let both = none.with_hidden().union(none.with_detects());
        assert!(both.is_hidden() && both.detects());
        assert!(!both.is_cleared());
        let cleared = none.with_cleared();
        assert!(cleared.is_cleared());
        assert!(!cleared.is_hidden() && !cleared.detects() && !cleared.passes());
        assert!(!cleared.is_unselectable());
        let unselectable = none.with_unselectable();
        assert!(unselectable.is_unselectable());
        assert!(!unselectable.is_cleared());
        assert!(!unselectable.passes());
        assert!(!unselectable.is_named_only());
        assert!(!unselectable.is_secret());
        let secret = none.with_secret();
        assert!(secret.is_secret());
        assert!(!secret.is_unselectable() && !secret.is_hidden() && !secret.detects());
        let attackable = none.with_attackable();
        assert!(attackable.is_attackable());
        assert!(!attackable.is_secret() && !secret.is_attackable());
        assert!(Block::ALL.into_iter().all(|block| !both.blocks(block)));
    }
}
