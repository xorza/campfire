use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why the import drops a command set's button from its producer's panel, or a part of one
/// (09-zero-hour.md, The panel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum PanelDropCause {
    /// A button at a place past 14, which the game's control bar does not draw.
    Place,
    /// A button of a command the engine holds no order for, as a general's power or a guard.
    Command,
    /// A button of no image, or of an image no mapped image file gives.
    NoImage,
    /// A button's image stored turned a quarter, which an icon's rectangle does not turn.
    Rotated,
    /// A button's image of a texture no archive holds.
    NoTexture,
    /// A button whose label marks no key, or marks a character no key types.
    NoKey,
    /// An upgrade's other command set, which its object takes once it or its player holds
    /// another upgrade, which no panel shows.
    OtherSet,
    /// An upgrade's command set of no button the import converts, under which its producer's own
    /// panel stays.
    EmptySet,
    /// An icon's animation of another mode than a loop, which a tag's icon does not play, or of
    /// another count of images than its `NumberImages`.
    Animation,
    /// A button's power's `RadiusCursorRadius` that no number holds, whose aim shows no ring.
    CursorRadius,
    /// A button's `DescriptLabel` the string table lacks, whose tooltip shows no description.
    NoDescription,
    /// A scheme's `BuildUpClockColor` other than the first scheme's, as the HUD's clock is of one
    /// color for every side.
    ClockBySide,
    /// A side no control bar's scheme takes, nor the scheme `Default`, whose faction's players see
    /// the observer's bar; and the observer's, of none, which leaves the HUD's parts in their
    /// corners.
    NoScheme,
    /// A powers' shortcut bar's button of another command than a power's from the shortcut, as
    /// the selection of a type's units.
    ShortcutCommand,
    /// A powers' shortcut bar's button whose power no building's button of the import makes, or
    /// that no button file gives.
    NoShortcutPower,
    /// A line of the control bar whose label the string table lacks, or whose string's
    /// conversions are not the line's arguments, which shows its arguments alone.
    LineText,
}
