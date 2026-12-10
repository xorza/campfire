/// How a mesh's pixels are colored, and how they meet what is drawn behind them
/// (`W3dShaderStruct`), each code typed as it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Shader {
    pub(crate) depth_write: bool,
    pub(crate) dest_blend: DestBlend,
    pub(crate) primary_gradient: PrimaryGradient,
    pub(crate) detail_color: DetailColor,
    pub(crate) src_blend: SrcBlend,
    pub(crate) alpha_test: bool,
    pub(crate) texturing: bool,
}

/// What the pixel a shader draws is multiplied by before it is added to what is behind it,
/// `W3DSHADER_SRCBLENDFUNC_*`; a code the game names none of is kept for its loss's line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SrcBlend {
    Zero,
    One,
    SrcAlpha,
    OneMinusSrcAlpha,
    Other(u8),
}

/// What is behind the pixel a shader draws is multiplied by, `W3DSHADER_DESTBLENDFUNC_*`, whose
/// codes are not the source's: 2 is the source's color here and its alpha there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DestBlend {
    Zero,
    One,
    SrcColor,
    OneMinusSrcColor,
    SrcAlpha,
    OneMinusSrcAlpha,
    Other(u8),
}

/// How the light of the vertices meets the texture, `PriGradientType`: off, the texture alone,
/// its color and its alpha, as OpenGL's decal; modulate, the texture times the light; add, the
/// texture's color plus the light, its alpha times the vertices' opacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimaryGradient {
    Disable,
    Modulate,
    Add,
    Other(u8),
}

/// How the detail stage's color meets the first stage's, `DetailColorFuncType`: none, the first
/// stage alone; scale, it times the detail; add, it plus the detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailColor {
    Disable,
    Detail,
    Scale,
    InvScale,
    Add,
    Other(u8),
}

/// What a shader's first stage draws of a stage of no texture: the vertices' light; nothing, of
/// color and alpha 0; or the vertices' light of alpha 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NullTexture {
    Light,
    Clear,
    ClearLight,
}

/// An alpha test's cutoff, 96 of 255, `D3DRS_ALPHAREF = 0x60` as the game sets it.
pub(crate) const CUTOFF: f32 = 96.0 / 255.0;

impl SrcBlend {
    pub(crate) const fn of(code: u8) -> Self {
        match code {
            0 => Self::Zero,
            1 => Self::One,
            2 => Self::SrcAlpha,
            3 => Self::OneMinusSrcAlpha,
            other => Self::Other(other),
        }
    }
}

impl DestBlend {
    pub(crate) const fn of(code: u8) -> Self {
        match code {
            0 => Self::Zero,
            1 => Self::One,
            2 => Self::SrcColor,
            3 => Self::OneMinusSrcColor,
            4 => Self::SrcAlpha,
            5 => Self::OneMinusSrcAlpha,
            other => Self::Other(other),
        }
    }
}

impl PrimaryGradient {
    pub(crate) const fn of(code: u8) -> Self {
        match code {
            0 => Self::Disable,
            1 => Self::Modulate,
            2 => Self::Add,
            other => Self::Other(other),
        }
    }
}

impl DetailColor {
    pub(crate) const fn of(code: u8) -> Self {
        match code {
            0 => Self::Disable,
            1 => Self::Detail,
            2 => Self::Scale,
            3 => Self::InvScale,
            4 => Self::Add,
            other => Self::Other(other),
        }
    }
}

impl Shader {
    /// A `W3dShaderStruct` of 16 bytes.
    pub(super) const fn read(record: &[u8; 16]) -> Self {
        Self {
            depth_write: record[1] != 0,
            dest_blend: DestBlend::of(record[3]),
            primary_gradient: PrimaryGradient::of(record[5]),
            src_blend: SrcBlend::of(record[7]),
            detail_color: DetailColor::of(record[9]),
            alpha_test: record[12] != 0,
            texturing: record[8] != 0,
        }
    }

    /// Whether it draws its texture alone, of no light, color or opacity of the vertices
    /// (`ShaderClass::Apply`); with no texture, the game draws the vertices' light.
    pub(crate) const fn is_unlit(self) -> bool {
        self.texturing && matches!(self.primary_gradient, PrimaryGradient::Disable)
    }

    /// What its first stage draws of a stage that holds no texture
    /// (`TextureBaseClass::Apply_Null`), which native Direct3D samples as the null vector, `(0, 0,
    /// 0, 0)`: with texturing off, the vertices' light, as of any triangle; with it on, an alpha of
    /// 0, and a color of 0, but the vertices' light under `GRADIENT_ADD`, which adds it to the
    /// texture's.
    pub(crate) const fn null_texture(self) -> NullTexture {
        match (self.texturing, self.primary_gradient) {
            (false, _) => NullTexture::Light,
            (true, PrimaryGradient::Add) => NullTexture::ClearLight,
            (true, _) => NullTexture::Clear,
        }
    }
}
