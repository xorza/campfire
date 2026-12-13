use std::collections::{BTreeMap, BTreeSet};

use gltf_json::mesh::Semantic;
use gltf_json::validation::Checked;
use gltf_json::{Accessor, Index};

use crate::gltf::glb_builder::GlbBuilder;

/// A mesh's vertices on glTF's axes, as its format holds them but for what glTF forbids: a normal
/// of zero is its triangles' normals by area. It gives each primitive the vertices its triangles
/// draw, whatever game the mesh is of (09-zero-hour.md, A mesh's geometry is the import's, not a
/// game's; 09-zero-hour.md, The geometry type repairs what glTF forbids and a GPU draws as it
/// will).
#[derive(Debug)]
pub(crate) struct MeshGeometry {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    skin: Option<VertexSkin>,
}

/// Each vertex's joints of its mesh's skin, and its weight on each.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct VertexSkin {
    pub(crate) joints: Vec<[u16; 4]>,
    pub(crate) weights: Vec<[f32; 4]>,
}

/// What a primitive's vertices hold past their mesh's: each mesh vertex's texture coordinates and
/// its color, where the primitive draws with them.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct PrimitiveAttributes<'a> {
    pub(crate) coordinates: Option<&'a [[f32; 2]]>,
    pub(crate) colors: Option<&'a [[u8; 4]]>,
}

/// Whether the order of a primitive's triangles shows: `Given` for one whose material blends or
/// writes no depth, where a later triangle draws over an earlier one; `Free` for one of which
/// any order draws the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TriangleOrder {
    Given,
    Free,
}

/// A primitive's own vertices, each attribute a list of its own, and its triangles' indices into
/// them.
#[derive(Debug, PartialEq)]
pub(crate) struct PrimitiveGeometry {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    coordinates: Option<Vec<[f32; 2]>>,
    colors: Option<Vec<[u8; 4]>>,
    skin: Option<VertexSkin>,
    indices: Vec<u32>,
}

/// A primitive's accessors in a document: its attributes by their semantics, and its indices.
#[derive(Debug)]
pub(crate) struct PrimitiveAccessors {
    pub(crate) attributes: BTreeMap<Checked<Semantic>, Index<Accessor>>,
    pub(crate) indices: Index<Accessor>,
}

/// A vertex's bits, by which two vertices are one (09-zero-hour.md, Vertices equal in every bit
/// are one).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct VertexBits {
    position: [u32; 3],
    normal: [u32; 3],
    coordinates: Option<[u32; 2]>,
    color: Option<[u8; 4]>,
    skin: Option<JointsBits>,
}

/// The bits of a vertex's joints and weights, by which no pose parts two vertices at one
/// position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct JointsBits {
    joints: [u16; 4],
    weights: [u32; 4],
}

impl MeshGeometry {
    /// The mesh of `positions` and `normals`, one of each for each vertex, on glTF's axes and
    /// finite, with `skin` for a skin's, whose `triangles` give a normal of zero its direction.
    pub(crate) fn new(
        positions: Vec<[f32; 3]>,
        mut normals: Vec<[f32; 3]>,
        skin: Option<VertexSkin>,
        triangles: &[[u32; 3]],
    ) -> Self {
        assert_eq!(positions.len(), normals.len(), "a normal for each vertex");
        if let Some(skin) = &skin {
            assert_eq!(positions.len(), skin.joints.len(), "joints for each vertex");
            assert_eq!(
                positions.len(),
                skin.weights.len(),
                "weights for each vertex"
            );
        }
        Self::fill_zero_normals(&positions, triangles, &mut normals);
        Self {
            positions,
            normals,
            skin,
        }
    }

    /// The primitive of `triangles`, each three vertices of the mesh, counter-clockwise from its
    /// front, with `attributes` of its own: its triangles without each that draws nothing, and
    /// the vertices they draw, those equal in every bit as one, in the order of their first use;
    /// none when no triangle is left. Its triangles keep their order, but in the vertex cache's
    /// when `order` frees it, they need more vertices than the cache holds, and no two stand on
    /// the same three positions, where the later shows. A coordinate that is not finite, which
    /// glTF forbids and a GPU samples as it will, is 0 (09-zero-hour.md, Each primitive holds the
    /// vertices its triangles draw; 09-zero-hour.md, A triangle of two corners at one place goes;
    /// 09-zero-hour.md, Vertices go in the order their triangles first use them; 09-zero-hour.md,
    /// An opaque primitive's triangles go in vertex cache order).
    pub(crate) fn primitive(
        &self,
        triangles: &[[u32; 3]],
        attributes: PrimitiveAttributes<'_>,
        order: TriangleOrder,
    ) -> Option<PrimitiveGeometry> {
        let vertices = self.positions.len();
        assert!(
            attributes
                .coordinates
                .is_none_or(|list| list.len() == vertices),
            "coordinates for each vertex"
        );
        assert!(
            attributes.colors.is_none_or(|list| list.len() == vertices),
            "a color for each vertex"
        );
        // Each of the primitive's vertices, by the mesh's vertex that first gave its bits.
        let mut sources: Vec<usize> = Vec::new();
        let mut places: BTreeMap<VertexBits, u32> = BTreeMap::new();
        let mut indices = Vec::with_capacity(triangles.len() * 3);
        for triangle in triangles {
            let corners = triangle.map(|vertex| usize::try_from(vertex).expect("a u32 fits usize"));
            let bits = corners.map(|at| self.bits(at, attributes));
            if Self::draws_nothing(bits) {
                continue;
            }
            for (at, bits) in corners.into_iter().zip(bits) {
                let next = u32::try_from(sources.len()).expect("a primitive's vertices fit u32");
                let place = *places.entry(bits).or_insert_with(|| {
                    sources.push(at);
                    next
                });
                indices.push(place);
            }
        }
        if indices.is_empty() {
            return None;
        }
        if order == TriangleOrder::Free
            && sources.len() > vertex_cache::SIZE
            && !self.stacks(&indices, &sources)
        {
            cache_order(&mut indices, &mut sources);
        }
        Some(PrimitiveGeometry {
            positions: gather(&self.positions, &sources),
            normals: gather(&self.normals, &sources),
            coordinates: attributes.coordinates.map(|list| {
                let own = sources.iter().map(|&at| finite(list[at]));
                own.collect()
            }),
            colors: attributes.colors.map(|list| gather(list, &sources)),
            skin: self.skin.as_ref().map(|skin| VertexSkin {
                joints: gather(&skin.joints, &sources),
                weights: gather(&skin.weights, &sources),
            }),
            indices,
        })
    }

    /// The bits of the mesh's vertex `at`, with `attributes` of it.
    fn bits(&self, at: usize, attributes: PrimitiveAttributes<'_>) -> VertexBits {
        VertexBits {
            position: self.positions[at].map(f32::to_bits),
            normal: self.normals[at].map(f32::to_bits),
            coordinates: attributes
                .coordinates
                .map(|list| finite(list[at]).map(f32::to_bits)),
            color: attributes.colors.map(|list| list[at]),
            skin: self.skin.as_ref().map(|skin| JointsBits {
                joints: skin.joints[at],
                weights: skin.weights[at].map(f32::to_bits),
            }),
        }
    }

    /// Whether two triangles of `indices`, each three of the vertices of `sources`, stand on the
    /// same three positions, so that one draws over the other.
    fn stacks(&self, indices: &[u32], sources: &[usize]) -> bool {
        let mut seen = BTreeSet::new();
        indices.as_chunks().0.iter().any(|triangle: &[u32; 3]| {
            let mut positions = triangle.map(|index| {
                let vertex = sources[usize::try_from(index).expect("a u32 fits usize")];
                self.positions[vertex].map(f32::to_bits)
            });
            positions.sort_unstable();
            !seen.insert(positions)
        })
    }

    /// Whether a triangle of `corners` draws nothing in every pose: two of them at one position,
    /// and in a skin of the same joints and weights, a repeated vertex among them, as
    /// meshoptimizer's index filter drops.
    fn draws_nothing(corners: [VertexBits; 3]) -> bool {
        let [a, b, c] = corners.map(|vertex| (vertex.position, vertex.skin));
        a == b || b == c || a == c
    }

    /// Gives each vertex whose normal is zero, which glTF forbids, the sum of its triangles'
    /// normals by area, made unit; up if they sum to zero or it has none.
    fn fill_zero_normals(positions: &[[f32; 3]], triangles: &[[u32; 3]], normals: &mut [[f32; 3]]) {
        const UP: [f32; 3] = [0.0, 1.0, 0.0];
        if !normals.contains(&[0.0; 3]) {
            return;
        }
        let zero: Vec<bool> = normals
            .iter()
            .map(|normal| normal.iter().all(|&axis| axis == 0.0))
            .collect();
        for triangle in triangles {
            let corners = triangle.map(|vertex| usize::try_from(vertex).expect("a u32 fits usize"));
            if !corners.iter().any(|&corner| zero[corner]) {
                continue;
            }
            let along = |to: usize| {
                [0, 1, 2].map(|axis| positions[corners[to]][axis] - positions[corners[0]][axis])
            };
            let [first, second] = [along(1), along(2)];
            let face = [
                first[1] * second[2] - first[2] * second[1],
                first[2] * second[0] - first[0] * second[2],
                first[0] * second[1] - first[1] * second[0],
            ];
            for vertex in corners.into_iter().filter(|&vertex| zero[vertex]) {
                for axis in 0..3 {
                    normals[vertex][axis] += face[axis];
                }
            }
        }
        for (normal, _) in normals.iter_mut().zip(&zero).filter(|(_, zero)| **zero) {
            let length =
                (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
            *normal = if length > 0.0 {
                normal.map(|axis| axis / length)
            } else {
                UP
            };
        }
    }
}

impl PrimitiveGeometry {
    /// Its accessors, written to `glb`: the only accessors a primitive draws with.
    pub(crate) fn write(&self, glb: &mut GlbBuilder) -> PrimitiveAccessors {
        let skin = self.skin.as_ref();
        let attributes = [
            (Semantic::Positions, Some(glb.positions(&self.positions))),
            (Semantic::Normals, Some(glb.vectors(&self.normals))),
            (
                Semantic::TexCoords(0),
                self.coordinates.as_ref().map(|list| glb.coordinates(list)),
            ),
            (
                Semantic::Colors(0),
                self.colors.as_ref().map(|list| glb.colors(list)),
            ),
            (
                Semantic::Joints(0),
                skin.map(|skin| glb.joints(&skin.joints)),
            ),
            (
                Semantic::Weights(0),
                skin.map(|skin| glb.weights(&skin.weights)),
            ),
        ]
        .into_iter()
        .filter_map(|(semantic, accessor)| Some((Checked::Valid(semantic), accessor?)))
        .collect();
        PrimitiveAccessors {
            attributes,
            indices: glb.indices(&self.indices),
        }
    }
}

/// Puts the triangles of `indices`, each three of the vertices `sources`, in the vertex cache's
/// order, and the vertices in the order of their first use in it.
fn cache_order(indices: &mut [u32], sources: &mut Vec<usize>) {
    let ordered = vertex_cache::order(indices.as_chunks().0, sources.len());
    let mut places: Vec<Option<u32>> = vec![None; sources.len()];
    let mut renumbered = Vec::with_capacity(sources.len());
    for (index, &old) in indices.iter_mut().zip(ordered.as_flattened()) {
        let old = usize::try_from(old).expect("a u32 fits usize");
        *index = *places[old].get_or_insert_with(|| {
            renumbered.push(sources[old]);
            u32::try_from(renumbered.len() - 1).expect("a primitive's vertices fit u32")
        });
    }
    *sources = renumbered;
}

/// The items of `list` at `sources`, in their order.
fn gather<T: Copy>(list: &[T], sources: &[usize]) -> Vec<T> {
    sources.iter().map(|&at| list[at]).collect()
}

/// Texture coordinates with 0 for each that is not finite.
fn finite(coordinates: [f32; 2]) -> [f32; 2] {
    coordinates.map(|value| if value.is_finite() { value } else { 0.0 })
}

mod vertex_cache;

#[cfg(test)]
mod tests;
