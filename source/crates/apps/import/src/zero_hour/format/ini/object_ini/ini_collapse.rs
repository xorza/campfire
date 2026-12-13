use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `StructureCollapseUpdate`, as its lines write it: the least and the most
/// milliseconds it waits after its death before it drops, `MinCollapseDelay` and
/// `MaxCollapseDelay`; the share of gravity its drop is spared, `CollapseDamping`; and the most
/// it shudders on each ground axis, `MaxShudder`; each 0 when absent.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct IniCollapse {
    pub(crate) delay_ms: [f32; 2],
    pub(crate) damping: f32,
    pub(crate) shudder: f32,
}

impl IniCollapse {
    /// The milliseconds from its death until the top of a building `height` high is under the
    /// ground, from its longest delay, at `gravity`, below 0, less its damping, as
    /// `StructureCollapseUpdate::update` ends it, the drop's speed a frame's growth at each step
    /// taken whole: its longest delay alone of a drop that never falls.
    pub(crate) fn lasts_ms(&self, height: f32, gravity: f32) -> f32 {
        let pull = -gravity * (1.0 - self.damping);
        let [_, most] = self.delay_ms;
        if pull <= 0.0 || height <= 0.0 {
            return most;
        }
        most + (2.0 * height / pull).sqrt() * 1000.0
    }

    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "mincollapsedelay" => self.delay_ms[0] = at.real()?,
            "maxcollapsedelay" => self.delay_ms[1] = at.real()?,
            "collapsedamping" => self.damping = at.real()?,
            "maxshudder" => self.shudder = at.real()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
