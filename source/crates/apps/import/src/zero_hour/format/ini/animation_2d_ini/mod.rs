use std::collections::BTreeMap;

use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::{BlockKinds, IniText};

/// The 2D animations of Zero Hour's `Animation2D.ini` files, as `Anim2DCollection` reads them,
/// by their names in lower case, as `findTemplate` finds them; a file read later replaces an
/// animation of the same name.
#[derive(Debug, Default)]
pub(crate) struct Animation2DIni {
    animations: BTreeMap<String, IniAnimation>,
}

/// What the import reads of an animation: its `AnimationMode`, a loop by default; its
/// `AnimationDelay` in milliseconds, 0 by default, as `Anim2DTemplate` starts them; its
/// `NumberImages`, and the images its `Image` lines or its `ImageSequence` give, in their order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IniAnimation {
    pub(crate) mode: Anim2dMode,
    pub(crate) delay_ms: u32,
    pub(crate) count: u32,
    pub(crate) images: Vec<String>,
}

/// An animation's mode, `Anim2DModeNames`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Anim2dMode {
    None,
    Once,
    OnceBackwards,
    Loop,
    LoopBackwards,
    PingPong,
    PingPongBackwards,
}

impl Anim2dMode {
    /// Each mode by its name in lower case.
    const NAMED: [(&'static str, Self); 7] = [
        ("none", Self::None),
        ("once", Self::Once),
        ("once_backwards", Self::OnceBackwards),
        ("loop", Self::Loop),
        ("loop_backwards", Self::LoopBackwards),
        ("ping_pong", Self::PingPong),
        ("ping_pong_backwards", Self::PingPongBackwards),
    ];
}

impl Default for IniAnimation {
    fn default() -> Self {
        Self {
            mode: Anim2dMode::Loop,
            delay_ms: 0,
            count: 0,
            images: Vec::new(),
        }
    }
}

impl Animation2DIni {
    /// Reads one INI file, adding its animations to those read before. A count of images below
    /// 1, an `ImageSequence` before the count, or a mode the game does not name fails the read,
    /// as `Anim2DTemplate`'s parse throws.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        for block in IniText::of(bytes)
            .lines()
            .blocks(BlockKinds::One("animation"))
        {
            let block = block?;
            let mut animation = IniAnimation::default();
            for line in &block.fields {
                let number = line.number;
                let whole =
                    || u32::try_from(line.int()?).map_err(|_| IniError::Range { line: number });
                match line.word() {
                    "numberimages" => {
                        animation.count = whole()?;
                        if animation.count == 0 {
                            return Err(IniError::Range { line: number });
                        }
                    }
                    "image" => animation.images.push(line.value()?.to_owned()),
                    "imagesequence" => {
                        if animation.count == 0 {
                            return Err(IniError::Range { line: number });
                        }
                        let base = line.value()?;
                        let named = (0..animation.count).map(|at| format!("{base}{at:03}"));
                        animation.images = named.collect();
                    }
                    "animationmode" => {
                        let value = line.value()?;
                        let mode = Anim2dMode::NAMED
                            .iter()
                            .find(|(name, _)| value.eq_ignore_ascii_case(name));
                        animation.mode = mode.ok_or(IniError::NotListed { line: number })?.1;
                    }
                    "animationdelay" => animation.delay_ms = whole()?,
                    _ => {}
                }
            }
            self.animations
                .insert(block.name()?.to_ascii_lowercase(), animation);
        }
        Ok(())
    }

    /// The animation `name`, of any case; none for a name no file gives.
    pub(crate) fn get(&self, name: &str) -> Option<&IniAnimation> {
        self.animations.get(&name.to_ascii_lowercase())
    }
}

#[cfg(test)]
mod tests;
