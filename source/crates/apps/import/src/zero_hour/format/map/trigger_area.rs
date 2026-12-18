/// An area a map's scripts name, a polygon trigger not of water (`PolygonTrigger`): its name, and
/// its points on the game's ground plane, in whole units, in the file's order, two at least, as
/// the game keeps a polygon of two.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TriggerArea {
    pub(crate) name: Vec<u8>,
    pub(crate) points: Vec<[i32; 2]>,
}
