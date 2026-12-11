use campfire_client_files::{KeysFile, Press};

use crate::zero_hour::format::ini::mouse_ini::MouseIni;

/// The milliseconds of a second.
const MILLISECONDS: f32 = 1000.0;

/// The imported package's keys: the engine's own, but none for an avatar's casts and learning,
/// its items and the shop, which the game lacks, so their keys stay its panel's
/// (selection-and-camera.md, The engine's acts the game lacks), and its press, `mouse`'s, which
/// drags past its `DragTolerance` pixels and clicks within its `DragToleranceMS`, its double click
/// the engine's, as Zero Hour takes Windows' (02-engine-core.md, Keys are the mode's data). The
/// game's pixels are taken as logical pixels.
#[expect(
    clippy::cast_precision_loss,
    reason = "the pixels and the milliseconds `Mouse.ini` sets are far below 2²⁴, exact in f32"
)]
pub(crate) fn keys_file(mouse: &MouseIni) -> KeysFile {
    KeysFile {
        cast: Vec::new(),
        learn: Vec::new(),
        items: Vec::new(),
        shop: Vec::new(),
        press: Press {
            drag: mouse.drag_tolerance as f32,
            click: mouse.drag_tolerance_ms as f32 / MILLISECONDS,
            ..Press::default()
        },
        ..KeysFile::default()
    }
}

#[cfg(test)]
mod tests;
