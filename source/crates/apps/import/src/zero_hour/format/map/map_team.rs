/// A team of a map's `SidesList`, as `TeamFactory::initFromSides` makes one: its name, which a
/// placed object's `originalOwner` names, and the name of the side that owns it, empty for the
/// neutral side.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct MapTeam {
    pub(crate) name: String,
    pub(crate) owner: String,
}
