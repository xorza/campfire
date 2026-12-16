use crate::zero_hour::loss::panel_drop_cause::PanelDropCause;
use crate::zero_hour::loss::window_drop_cause::WindowDropCause;

/// Why a mapped image is none the client draws: none of its name, one turned a quarter, or one of
/// a texture no archive holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImageMiss {
    NoImage,
    Rotated,
    NoTexture,
}

impl From<ImageMiss> for PanelDropCause {
    fn from(miss: ImageMiss) -> Self {
        match miss {
            ImageMiss::NoImage => Self::NoImage,
            ImageMiss::Rotated => Self::Rotated,
            ImageMiss::NoTexture => Self::NoTexture,
        }
    }
}

impl From<ImageMiss> for WindowDropCause {
    fn from(miss: ImageMiss) -> Self {
        match miss {
            ImageMiss::NoImage => Self::NoImage,
            ImageMiss::Rotated => Self::Rotated,
            ImageMiss::NoTexture => Self::NoTexture,
        }
    }
}
