use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why the import drops a window of a layout, or a part of one (09-zero-hour.md, A layout converts
/// what the client draws).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum WindowDropCause {
    /// A window of a kind a layout holds none of, as a slider of its own up and down, a progress
    /// bar or a tab control, with its children.
    Kind,
    /// A check box, a radio button, a slider, an entry field or a combo box drawn in colors, where
    /// the client draws a widget in images alone, with its children.
    Colors,
    /// A widget of no data of its kind, or of data past what its kind holds, as a slider whose
    /// least value is not below its most, a list that takes several rows or whose track draws an
    /// image, or a list's title, with its children.
    Data,
    /// An entry field's hiding of its text, which the client shows.
    Secret,
    /// A window of no pixel each way, or past what a rectangle holds, with its children.
    Rect,
    /// A state's image no mapped image file gives.
    NoImage,
    /// A state's image stored turned a quarter, which a rectangle of a texture does not turn.
    Rotated,
    /// A state's image of a texture no archive holds.
    NoTexture,
    /// A text whose label the string table lacks, which the game shows as missing, or whose label
    /// no text's id spells.
    Label,
    /// A text of a font of no size above 0, which draws no text, and a list of one, with its
    /// children, whose rows take its size.
    Font,
    /// A window's name no declared name spells, which leaves it unnamed.
    Name,
}
