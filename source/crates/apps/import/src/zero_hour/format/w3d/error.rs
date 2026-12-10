use std::fmt;

use thiserror::Error;

use crate::zero_hour::format::error::CutShort;

/// Why a W3D file's bytes are no model the importer converts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum W3dError {
    /// A chunk or a field runs past its end.
    #[error("a chunk runs past its end")]
    Short,
    /// A name is not ASCII.
    #[error("a name is not ASCII")]
    NotAscii,
    /// A chunk lacks a part it needs, as a mesh its header.
    #[error("a chunk lacks {0}")]
    Missing(W3dPart),
    /// An index of a list passes what it names, or a pivot's parent does not come before it.
    #[error("{index} among {list} passes what it names")]
    Index { list: W3dList, index: u32 },
    /// A list is not as long as its mesh's header or its pass counts it.
    #[error("{0} are not their count")]
    Counts(W3dList),
    /// A float of a list is infinite or not a number.
    #[error("a float among {0} is not finite")]
    NotFinite(W3dList),
    /// A channel's last frame comes before its first.
    #[error("a channel ends at frame {last}, before its first, {first}")]
    ChannelEnds { first: u16, last: u16 },
    /// An HLOD has other than one level of detail.
    #[error("an HLOD has {0} levels of detail")]
    Levels(u32),
    /// An HLOD of one level of detail has other than one array of it.
    #[error("an HLOD of one level of detail has {0} arrays of it")]
    LodArrays(u32),
    /// A mesh is of a geometry the importer does not draw, as a camera-aligned one.
    #[error("a mesh is of geometry {0:#x}")]
    Geometry(u32),
    /// A material pass holds more texture stages than the game's two.
    #[error("a pass holds more than two texture stages")]
    Stages,
    /// An animation has no frame, or a rate of none a second.
    #[error("an animation has no frame or a rate of 0")]
    Timing,
    /// An animation has more frames than a raw channel's 16 bits name.
    #[error("an animation has {0} frames")]
    Frames(u32),
    /// An animation's channel is of a type the importer does not convert, as an Euler turn, or
    /// of other than its type's floats a key.
    #[error("a channel is of type {kind} and {len} floats a key")]
    Channel { kind: u16, len: u16 },
    /// A compressed animation is of a flavor other than time-coded, as adaptive delta.
    #[error("a compressed animation is of flavor {0}")]
    Flavor(u16),
    /// A time-coded key steps to its value, which the importer does not convert.
    #[error("a time-coded key steps")]
    Step,
    /// A time-coded channel's keys do not rise from frame 0, or pass the last frame.
    #[error("a time-coded channel's keys do not rise from frame 0 within the frames")]
    TimeCodes,
    /// A compressed animation holds a time-coded visibility channel, which the importer does not
    /// convert.
    #[error("a compressed animation holds a time-coded visibility channel")]
    TimedVisibility,
}

/// A part a chunk needs, which a file may lack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum W3dPart {
    MeshHeader,
    MaterialPass,
    TextureName,
    Ids,
    ShaderIds,
    VertexMaterialInfo,
    EmitterHeader,
    HierarchyHeader,
    HlodHeader,
    AnimationHeader,
}

/// A list of a model, whose length, indices or floats a file may hold wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum W3dList {
    Positions,
    Normals,
    Triangles,
    Influences,
    Colors,
    Coordinates,
    MaterialIds,
    ShaderIds,
    TextureIds,
    Opacities,
    PivotParents,
    PivotPoses,
    ChannelKeys,
}

impl fmt::Display for W3dPart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::MeshHeader => "a mesh's header",
            Self::MaterialPass => "a mesh's material pass",
            Self::TextureName => "a texture's name",
            Self::Ids => "a list's ids",
            Self::ShaderIds => "a pass's shader ids",
            Self::VertexMaterialInfo => "a vertex material's info",
            Self::EmitterHeader => "an emitter's header",
            Self::HierarchyHeader => "a hierarchy's header",
            Self::HlodHeader => "an HLOD's header",
            Self::AnimationHeader => "an animation's header",
        })
    }
}

impl fmt::Display for W3dList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Positions => "a mesh's positions",
            Self::Normals => "a mesh's normals",
            Self::Triangles => "a mesh's triangles",
            Self::Influences => "a mesh's influences",
            Self::Colors => "a pass's colors",
            Self::Coordinates => "a stage's coordinates",
            Self::MaterialIds => "a pass's vertex material ids",
            Self::ShaderIds => "a pass's shader ids",
            Self::TextureIds => "a stage's texture ids",
            Self::Opacities => "the vertex materials' opacities",
            Self::PivotParents => "a hierarchy's pivots' parents",
            Self::PivotPoses => "a hierarchy's pivots' poses",
            Self::ChannelKeys => "a channel's keys",
        })
    }
}

impl From<CutShort> for W3dError {
    fn from(_: CutShort) -> Self {
        Self::Short
    }
}
