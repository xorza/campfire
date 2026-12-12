use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// A `W3DLaserDraw`, as `W3DLaserDrawModuleData` reads it, each as its constructor starts it: its
/// `Texture`; its `NumBeams`, 1; its `InnerBeamWidth`, 0, and `OuterBeamWidth`, 1, in units; its
/// `InnerColor` and `OuterColor`, each red, green, blue and alpha from 0 to 255, black and clear;
/// whether its texture tiles along the beam, its `Tile`, no; its `ScrollRate`, 0; its `Segments`,
/// 1, and `ArcHeight`, 0, which curve a beam of more than one segment; and its `TilingScalar`, 1.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniLaserDraw {
    pub(crate) texture: String,
    pub(crate) beams: i32,
    pub(crate) inner_width: f32,
    pub(crate) outer_width: f32,
    pub(crate) inner_color: [u8; 4],
    pub(crate) outer_color: [u8; 4],
    pub(crate) tile: bool,
    pub(crate) scroll_rate: f32,
    pub(crate) segments: i32,
    pub(crate) arc_height: f32,
    pub(crate) tiling_scalar: f32,
}

impl Default for IniLaserDraw {
    fn default() -> Self {
        Self {
            texture: String::new(),
            beams: 1,
            inner_width: 0.0,
            outer_width: 1.0,
            inner_color: [0; 4],
            outer_color: [0; 4],
            tile: false,
            scroll_rate: 0.0,
            segments: 1,
            arc_height: 0.0,
            tiling_scalar: 1.0,
        }
    }
}

impl IniLaserDraw {
    /// Takes the module's line of `word`, a field it reads or another.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<(), IniError> {
        match word {
            "texture" => at.value()?.clone_into(&mut self.texture),
            "numbeams" => self.beams = at.int()?,
            "innerbeamwidth" => self.inner_width = at.real()?,
            "outerbeamwidth" => self.outer_width = at.real()?,
            "innercolor" => self.inner_color = Self::color(at)?,
            "outercolor" => self.outer_color = Self::color(at)?,
            "tile" => self.tile = at.yes()?,
            "scrollrate" => self.scroll_rate = at.real()?,
            "segments" => self.segments = at.int()?,
            "archeight" => self.arc_height = at.real()?,
            "tilingscalar" => self.tiling_scalar = at.real()?,
            _ => {}
        }
        Ok(())
    }

    /// A color as `INI::parseColorInt` reads it: red, green, blue and alpha, the alpha 255 when
    /// the line gives none, each from 0 to 255.
    fn color(at: &IniLine<'_>) -> Result<[u8; 4], IniError> {
        let color = if let Ok(color) = at.int_coord(["R", "G", "B", "A"]) {
            color
        } else {
            let [red, green, blue] = at.int_coord(["R", "G", "B"])?;
            [red, green, blue, 255]
        };
        let channel =
            |channel| u8::try_from(channel).map_err(|_| IniError::Range { line: at.number });
        let [red, green, blue, alpha] = color.map(channel);
        Ok([red?, green?, blue?, alpha?])
    }
}
