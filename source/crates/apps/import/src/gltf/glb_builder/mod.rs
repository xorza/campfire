use campfire_codec::Json;
use campfire_common::ErrorReport;
use gltf_json::accessor::{ComponentType, GenericComponentType, Type};
use gltf_json::buffer::{Stride, Target, View};
use gltf_json::texture::{Sampler, WrappingMode};
use gltf_json::validation::{Checked, USize64, Validate};
use gltf_json::{
    Accessor, Animation, Asset, Buffer, Extras, Image, Index, Material, Mesh, Node, Path, Root,
    Scene, Skin, Texture,
};

use crate::gltf::gltf_defaults::GLTF_DEFAULTS;

/// A glTF document of `gltf-json`'s schema and its one buffer, which `encode` writes as a GLB
/// file: a 12-byte header, the JSON chunk padded with spaces, and the buffer's chunk padded with
/// zeros, each to 4 bytes.
#[derive(Debug)]
pub(crate) struct GlbBuilder {
    /// The document, which only its own pushes write, so each buffer view has its run.
    document: Root,
    /// The buffer, a run of bytes for each kind of data it holds: the run of the document's
    /// buffer view of the same place, in the order each kind first came (09-zero-hour.md, One
    /// buffer view for each kind of data in a file).
    runs: Vec<ViewRun>,
    /// Each texture pushed, by its image's URI and its wrap, so materials of one texture share
    /// its image, its sampler and itself.
    textures: Vec<PushedTexture>,
}

/// A texture the document holds, by what made it, with the image and the sampler it takes.
#[derive(Debug)]
struct PushedTexture {
    uri: String,
    wrap: [WrappingMode; 2],
    image: Index<Image>,
    sampler: Index<Sampler>,
    texture: Index<Texture>,
}

/// What a buffer view holds: vertex attributes of one element size, its stride; indices; or data
/// no mesh draws, as an animation's keys and a skin's matrices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ViewKind {
    Attributes { stride: usize },
    Indices,
    Data,
}

impl ViewKind {
    const fn target(self) -> Option<Target> {
        match self {
            Self::Attributes { .. } => Some(Target::ArrayBuffer),
            Self::Indices => Some(Target::ElementArrayBuffer),
            Self::Data => None,
        }
    }

    /// The stride glTF asks of a view whose accessors share it: a vertex attribute's alone.
    const fn stride(self) -> Option<Stride> {
        match self {
            Self::Attributes { stride } => Some(Stride(stride)),
            Self::Indices | Self::Data => None,
        }
    }
}

/// A buffer view's bytes: those of every accessor of its kind, one after another.
#[derive(Debug)]
struct ViewRun {
    kind: ViewKind,
    bytes: Vec<u8>,
}

/// What an accessor's elements are, and the target of their view: none for data no mesh draws.
#[derive(Debug, Clone, Copy)]
struct Elements {
    component: ComponentType,
    kind: Type,
    /// Whether an integer component reads as 0 to 1.
    normalized: bool,
    target: Option<Target>,
}

impl Elements {
    const VEC3: Self = Self::floats(Type::Vec3);
    const VEC2: Self = Self::floats(Type::Vec2);
    const VEC4: Self = Self::floats(Type::Vec4);
    const COLORS: Self = Self {
        component: ComponentType::U8,
        kind: Type::Vec4,
        normalized: true,
        target: Some(Target::ArrayBuffer),
    };
    const JOINTS: Self = Self {
        component: ComponentType::U16,
        kind: Type::Vec4,
        normalized: false,
        target: Some(Target::ArrayBuffer),
    };

    /// Indices of `component`.
    const fn indices(component: ComponentType) -> Self {
        Self {
            component,
            kind: Type::Scalar,
            normalized: false,
            target: Some(Target::ElementArrayBuffer),
        }
    }

    const fn floats(kind: Type) -> Self {
        Self {
            component: ComponentType::F32,
            kind,
            normalized: false,
            target: Some(Target::ArrayBuffer),
        }
    }

    const fn data(kind: Type) -> Self {
        Self {
            target: None,
            ..Self::floats(kind)
        }
    }

    /// An element's bytes.
    fn size(self) -> usize {
        self.component.size() * self.kind.multiplicity()
    }

    /// The kind of view that holds them. A vertex attribute's element is whole words of 4 bytes,
    /// as glTF starts each on one; a narrower one would need padding to its stride.
    fn view_kind(self) -> ViewKind {
        match self.target {
            Some(Target::ArrayBuffer) => {
                let stride = self.size();
                debug_assert_eq!(stride % 4, 0, "an attribute of whole words");
                ViewKind::Attributes { stride }
            }
            Some(Target::ElementArrayBuffer) => ViewKind::Indices,
            None => ViewKind::Data,
        }
    }
}

/// GLB's magic, `glTF`, its version, and its chunks' types, `JSON` and `BIN\0`.
const MAGIC: u32 = 0x4654_6C67;
const VERSION: u32 = 2;
const JSON_CHUNK: u32 = 0x4E4F_534A;
const BIN_CHUNK: u32 = 0x004E_4942;

impl GlbBuilder {
    pub(crate) fn new() -> Self {
        let mut document = Root {
            asset: Asset {
                version: String::from("2.0"),
                generator: Some(String::from("campfire-import")),
                ..Asset::default()
            },
            ..Root::default()
        };
        let scene = document.push(Scene {
            extensions: None,
            extras: Extras::default(),
            name: None,
            nodes: Vec::new(),
        });
        document.scene = Some(scene);
        Self {
            document,
            runs: Vec::new(),
            textures: Vec::new(),
        }
    }

    /// The document's one scene.
    pub(crate) fn scene(&mut self) -> &mut Scene {
        &mut self.document.scenes[0]
    }

    /// Makes `child` a child of `parent`.
    pub(crate) fn child(&mut self, parent: Index<Node>, child: Index<Node>) {
        self.document.nodes[parent.value()]
            .children
            .get_or_insert_with(Vec::new)
            .push(child);
    }

    /// An accessor of `vectors`, with their bounds, as glTF requires of positions.
    pub(crate) fn positions(&mut self, vectors: &[[f32; 3]]) -> Index<Accessor> {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for vector in vectors {
            for axis in 0..3 {
                min[axis] = min[axis].min(vector[axis]);
                max[axis] = max[axis].max(vector[axis]);
            }
        }
        let accessor = self.floats(vectors.as_flattened(), vectors.len(), Elements::VEC3);
        let bounds = &mut self.document.accessors[accessor.value()];
        bounds.min = Some(Json::f32s(&min).expect("three floats are JSON"));
        bounds.max = Some(Json::f32s(&max).expect("three floats are JSON"));
        accessor
    }

    /// An accessor of `vectors`.
    pub(crate) fn vectors(&mut self, vectors: &[[f32; 3]]) -> Index<Accessor> {
        self.floats(vectors.as_flattened(), vectors.len(), Elements::VEC3)
    }

    pub(crate) fn coordinates(&mut self, coordinates: &[[f32; 2]]) -> Index<Accessor> {
        self.floats(
            coordinates.as_flattened(),
            coordinates.len(),
            Elements::VEC2,
        )
    }

    /// An accessor of colors, each 4 bytes read as 0 to 1.
    pub(crate) fn colors(&mut self, colors: &[[u8; 4]]) -> Index<Accessor> {
        self.accessor(colors.iter().copied(), colors.len(), Elements::COLORS)
    }

    /// An accessor of each vertex's joints, four indices of a skin's.
    pub(crate) fn joints(&mut self, joints: &[[u16; 4]]) -> Index<Accessor> {
        let bytes = joints
            .as_flattened()
            .iter()
            .map(|joint| joint.to_le_bytes());
        self.accessor(bytes, joints.len(), Elements::JOINTS)
    }

    /// An accessor of each vertex's weights, one for each of its joints.
    pub(crate) fn weights(&mut self, weights: &[[f32; 4]]) -> Index<Accessor> {
        self.floats(weights.as_flattened(), weights.len(), Elements::VEC4)
    }

    /// An accessor of an animation's key times, in seconds, with their bounds, as glTF requires
    /// of a sampler's input.
    pub(crate) fn times(&mut self, times: &[f32]) -> Index<Accessor> {
        let accessor = self.floats(times, times.len(), Elements::data(Type::Scalar));
        let bounds = &mut self.document.accessors[accessor.value()];
        let [min, max] = [times.first(), times.last()].map(|time| {
            let time = *time.expect("a sampler of a key at least");
            Some(Json::f32s(&[time]).expect("a float is JSON"))
        });
        (bounds.min, bounds.max) = (min, max);
        accessor
    }

    /// An accessor of an animation's moves, each a vector.
    pub(crate) fn moves(&mut self, moves: &[[f32; 3]]) -> Index<Accessor> {
        self.floats(
            moves.as_flattened(),
            moves.len(),
            Elements::data(Type::Vec3),
        )
    }

    /// An accessor of an animation's turns, each a quaternion `x, y, z, w`.
    pub(crate) fn turns(&mut self, turns: &[[f32; 4]]) -> Index<Accessor> {
        self.floats(
            turns.as_flattened(),
            turns.len(),
            Elements::data(Type::Vec4),
        )
    }

    /// An accessor of matrices, each its columns in order, as a skin's inverse bind matrices.
    pub(crate) fn matrices(&mut self, matrices: &[[f32; 16]]) -> Index<Accessor> {
        self.floats(
            matrices.as_flattened(),
            matrices.len(),
            Elements::data(Type::Mat4),
        )
    }

    /// An accessor of `indices`, in 16 bits when each is below 65,535, the value glTF keeps from
    /// 16-bit indices, and in 32 otherwise (09-zero-hour.md, Indices take 16 bits when each is
    /// below 65,535).
    pub(crate) fn indices(&mut self, indices: &[u32]) -> Index<Accessor> {
        if indices.iter().all(|&index| index < u32::from(u16::MAX)) {
            let bytes = indices
                .iter()
                .map(|&index| u16::try_from(index).expect("below 65,535").to_le_bytes());
            let elements = Elements::indices(ComponentType::U16);
            self.accessor(bytes, indices.len(), elements)
        } else {
            let bytes = indices.iter().map(|index| index.to_le_bytes());
            let elements = Elements::indices(ComponentType::U32);
            self.accessor(bytes, indices.len(), elements)
        }
    }

    /// A texture of the image at `uri`, wrapped as `wrap_s` and `wrap_t`: the one the document
    /// holds when another material made it, with the image of that URI and the sampler of that
    /// wrap it holds, each pushed once.
    pub(crate) fn texture(
        &mut self,
        uri: String,
        wrap_s: WrappingMode,
        wrap_t: WrappingMode,
    ) -> Index<Texture> {
        let wrap = [wrap_s, wrap_t];
        if let Some(pushed) = self
            .textures
            .iter()
            .find(|pushed| pushed.uri == uri && pushed.wrap == wrap)
        {
            return pushed.texture;
        }
        let image = self.textures.iter().find(|pushed| pushed.uri == uri);
        let image = image.map_or_else(
            || {
                self.document.push(Image {
                    buffer_view: None,
                    mime_type: None,
                    name: None,
                    uri: Some(uri.clone()),
                    extensions: None,
                    extras: Extras::default(),
                })
            },
            |pushed| pushed.image,
        );
        let sampler = self.textures.iter().find(|pushed| pushed.wrap == wrap);
        let sampler = sampler.map_or_else(
            || {
                self.document.push(Sampler {
                    wrap_s: Checked::Valid(wrap_s),
                    wrap_t: Checked::Valid(wrap_t),
                    ..Sampler::default()
                })
            },
            |pushed| pushed.sampler,
        );
        let texture = self.document.push(Texture {
            name: None,
            sampler: Some(sampler),
            source: image,
            extensions: None,
            extras: Extras::default(),
        });
        self.textures.push(PushedTexture {
            uri,
            wrap,
            image,
            sampler,
            texture,
        });
        texture
    }

    /// `material`'s index, with each extension it uses in `extensionsUsed`, in name order.
    pub(crate) fn material(&mut self, material: Material) -> Index<Material> {
        if let Some(extensions) = &material.extensions {
            let specular = extensions
                .specular
                .is_some()
                .then_some("KHR_materials_specular");
            let unlit = extensions.unlit.is_some().then_some("KHR_materials_unlit");
            let others = extensions.others.keys().map(String::as_str);
            self.use_extensions(specular.into_iter().chain(unlit).chain(others));
        }
        self.document.push(material)
    }

    /// `node`'s index.
    pub(crate) fn node(&mut self, node: Node) -> Index<Node> {
        self.document.push(node)
    }

    /// Moves each node of its scene by `by`, so its model's origin lies `-by` from where it was,
    /// as an asset pipeline moves a model's pivot: a node's matrix, or its translation.
    pub(crate) fn moved(&mut self, by: [f32; 3]) {
        let roots = self.document.scenes[0].nodes.clone();
        for root in roots {
            let node = &mut self.document.nodes[root.value()];
            let at = match &mut node.matrix {
                Some(matrix) => &mut matrix[12..15],
                None => &mut node.translation.get_or_insert([0.0; 3])[..],
            };
            for (at, by) in at.iter_mut().zip(by) {
                *at += by;
            }
        }
    }

    /// `mesh`'s index.
    pub(crate) fn mesh(&mut self, mesh: Mesh) -> Index<Mesh> {
        self.document.push(mesh)
    }

    /// `skin`'s index.
    pub(crate) fn skin(&mut self, skin: Skin) -> Index<Skin> {
        self.document.push(skin)
    }

    /// The document as it stands, its buffer views of no offset or length until `encode`.
    pub(crate) const fn document(&self) -> &Root {
        &self.document
    }

    /// `animation`'s index, with each extension it uses in `extensionsUsed`, in name order.
    pub(crate) fn animation(&mut self, animation: Animation) -> Index<Animation> {
        if let Some(extensions) = &animation.extensions {
            let others = extensions.others.keys().map(String::as_str);
            self.use_extensions(others);
        }
        self.document.push(animation)
    }

    /// Adds each of `extensions` that `extensionsUsed` lacks to it, in name order.
    fn use_extensions<'a>(&mut self, extensions: impl Iterator<Item = &'a str>) {
        let used = &mut self.document.extensions_used;
        for extension in extensions {
            if let Err(at) = used.binary_search_by(|known| known.as_str().cmp(extension)) {
                used.insert(at, extension.to_owned());
            }
        }
    }

    /// The GLB file's bytes: the buffer is its runs in their views' order, each from a multiple of
    /// 4 bytes. A debug build checks the document against glTF's schema first.
    pub(crate) fn encode(mut self) -> Vec<u8> {
        let mut buffer = Vec::with_capacity(
            self.runs
                .iter()
                .map(|run| run.bytes.len().next_multiple_of(4))
                .sum(),
        );
        assert_eq!(
            self.runs.len(),
            self.document.buffer_views.len(),
            "a run for each view"
        );
        for (run, view) in self.runs.iter().zip(&mut self.document.buffer_views) {
            buffer.resize(buffer.len().next_multiple_of(4), 0);
            view.byte_offset = Some(USize64::from(buffer.len()));
            view.byte_length = USize64::from(run.bytes.len());
            buffer.extend_from_slice(&run.bytes);
        }
        if let Some(whole) = self.document.buffers.first_mut() {
            whole.byte_length = USize64::from(buffer.len());
        }
        debug_assert_eq!(
            Self::problems(&self.document),
            Vec::<String>::new(),
            "the importer writes a valid glTF"
        );
        let mut json = Json::write_pruned(&self.document, GLTF_DEFAULTS).into_bytes();
        json.resize(json.len().next_multiple_of(4), b' ');
        buffer.resize(buffer.len().next_multiple_of(4), 0);
        let word = |value: usize| {
            u32::try_from(value)
                .expect("a model under 4 GiB")
                .to_le_bytes()
        };
        let chunks = 8
            + json.len()
            + if buffer.is_empty() {
                0
            } else {
                8 + buffer.len()
            };
        let mut out = Vec::with_capacity(12 + chunks);
        out.extend(MAGIC.to_le_bytes());
        out.extend(VERSION.to_le_bytes());
        out.extend(word(12 + chunks));
        out.extend(word(json.len()));
        out.extend(JSON_CHUNK.to_le_bytes());
        out.extend(json);
        if !buffer.is_empty() {
            out.extend(word(buffer.len()));
            out.extend(BIN_CHUNK.to_le_bytes());
            out.extend(buffer);
        }
        debug_assert_eq!(out.len(), 12 + chunks, "the header counts every byte");
        out
    }

    /// Each problem glTF's schema finds in `document`, by its path.
    fn problems(document: &Root) -> Vec<String> {
        let mut problems = Vec::new();
        document.validate(document, Path::new, &mut |path, error| {
            problems.push(format!("{}: {}", path(), ErrorReport::of(&error)));
        });
        problems
    }

    fn floats(&mut self, floats: &[f32], count: usize, elements: Elements) -> Index<Accessor> {
        let bytes = floats.iter().map(|float| float.to_le_bytes());
        self.accessor(bytes, count, elements)
    }

    /// An accessor of `count` `elements`, whose bytes, `items` in turn, end the run of their kind
    /// from a multiple of 4 bytes, as every accessor's components and a vertex attribute's
    /// elements need.
    fn accessor<const N: usize>(
        &mut self,
        items: impl ExactSizeIterator<Item = [u8; N]>,
        count: usize,
        elements: Elements,
    ) -> Index<Accessor> {
        debug_assert_eq!(items.len() * N, count * elements.size(), "whole elements");
        let view = self.view(elements.view_kind());
        let bytes = &mut self.runs[view.value()].bytes;
        bytes.resize(bytes.len().next_multiple_of(4), 0);
        let offset = bytes.len();
        bytes.reserve(items.len() * N);
        for item in items {
            bytes.extend_from_slice(&item);
        }
        self.document.push(Accessor {
            buffer_view: Some(view),
            byte_offset: (offset > 0).then(|| USize64::from(offset)),
            count: USize64::from(count),
            component_type: Checked::Valid(GenericComponentType(elements.component)),
            extensions: None,
            extras: Extras::default(),
            type_: Checked::Valid(elements.kind),
            min: None,
            max: None,
            name: None,
            normalized: elements.normalized,
            sparse: None,
        })
    }

    /// The view of `kind`: the document's, or a new one of an empty run, whose place and length
    /// `encode` sets. The first adds the one buffer.
    fn view(&mut self, kind: ViewKind) -> Index<View> {
        let index = |at: usize| Index::new(u32::try_from(at).expect("a few views"));
        if let Some(at) = self.runs.iter().position(|run| run.kind == kind) {
            return index(at);
        }
        if self.document.buffers.is_empty() {
            self.document.push(Buffer {
                byte_length: USize64(0),
                name: None,
                uri: None,
                extensions: None,
                extras: Extras::default(),
            });
        }
        let view = self.document.push(View {
            buffer: Index::new(0),
            byte_length: USize64(0),
            byte_offset: None,
            byte_stride: kind.stride(),
            name: None,
            target: kind.target().map(Checked::Valid),
            extensions: None,
            extras: Extras::default(),
        });
        self.runs.push(ViewRun {
            kind,
            bytes: Vec::new(),
        });
        debug_assert_eq!(view.value(), self.runs.len() - 1, "a run is its view's");
        view
    }
}

#[cfg(test)]
pub(crate) mod reach_in {
    use super::*;

    impl GlbBuilder {
        /// The bytes of `accessor`, as its view's run holds them.
        fn bytes_of(&self, accessor: Index<Accessor>) -> &[u8] {
            let accessor = &self.document.accessors[accessor.value()];
            let view = accessor.buffer_view.expect("an accessor of a view");
            let start = usize::try_from(accessor.byte_offset.unwrap_or_default().0).unwrap();
            let len = usize::try_from(accessor.count.0).unwrap()
                * accessor.component_type.unwrap().0.size()
                * accessor.type_.unwrap().multiplicity();
            &self.runs[view.value()].bytes[start..start + len]
        }

        pub(crate) fn floats_of(&self, accessor: Index<Accessor>) -> Vec<f32> {
            let (words, rest) = self.bytes_of(accessor).as_chunks::<4>();
            assert!(rest.is_empty());
            words.iter().copied().map(f32::from_le_bytes).collect()
        }

        /// The indices of `accessor`, of 16 or 32 bits.
        pub(crate) fn indices_of(&self, accessor: Index<Accessor>) -> Vec<u32> {
            let bytes = self.bytes_of(accessor);
            let accessor = &self.document.accessors[accessor.value()];
            if accessor.component_type.unwrap().0 == ComponentType::U16 {
                let (words, rest) = bytes.as_chunks::<2>();
                assert!(rest.is_empty());
                let index = |word: &[u8; 2]| u32::from(u16::from_le_bytes(*word));
                words.iter().map(index).collect()
            } else {
                let (words, rest) = bytes.as_chunks::<4>();
                assert!(rest.is_empty());
                words.iter().copied().map(u32::from_le_bytes).collect()
            }
        }

        pub(crate) fn joints_of(&self, accessor: Index<Accessor>) -> Vec<u16> {
            let (words, rest) = self.bytes_of(accessor).as_chunks::<2>();
            assert!(rest.is_empty());
            words.iter().copied().map(u16::from_le_bytes).collect()
        }

        pub(crate) fn colors_of(&self, accessor: Index<Accessor>) -> Vec<u8> {
            self.bytes_of(accessor).to_vec()
        }
    }
}

#[cfg(test)]
mod tests;
