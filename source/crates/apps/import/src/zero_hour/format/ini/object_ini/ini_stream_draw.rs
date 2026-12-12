use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// A `W3DProjectileStreamDraw`, as `W3DProjectileStreamDrawModuleData` reads it, each 0 or empty
/// by default: its `Texture`, its `Width` in units, its `TileFactor`, the times its texture
/// repeats along each segment, its `ScrollRate`, the texture's share it scrolls along the strip a
/// second, and its `MaxSegments`, the most of the newest points it draws through, 0 for all.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct IniStreamDraw {
    pub(crate) texture: String,
    pub(crate) width: f32,
    pub(crate) tile_factor: f32,
    pub(crate) scroll_rate: f32,
    pub(crate) max_segments: i32,
}

impl IniStreamDraw {
    /// Takes the module's line of `word`, a field it reads or another.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<(), IniError> {
        match word {
            "texture" => at.value()?.clone_into(&mut self.texture),
            "width" => self.width = at.real()?,
            "tilefactor" => self.tile_factor = at.real()?,
            "scrollrate" => self.scroll_rate = at.real()?,
            "maxsegments" => self.max_segments = at.int()?,
            _ => {}
        }
        Ok(())
    }
}
