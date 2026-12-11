# Model meshes — research

How the import stores a model's meshes, how Bevy loads them, and what mesh tools do to a mesh before a GPU draws it, for [the importer's models](../design/09-zero-hour.md#the-importer). Facts only.

## The Zero Hour import

Measured on 9 December 2026 in the package an import of 22 November 2026 wrote from the Steam install of Zero Hour and Generals, each GLB's JSON and buffer read by a script: 8,351 files of 310.5 MiB, 5,673 models and 2,678 animations.

| Part | MiB |
| --- | --- |
| JSON chunks | 127.4 |
| Animation keys and times | 67.6 |
| Positions | 32.8 |
| Normals | 32.8 |
| Texture coordinates | 26.1 |
| Indices | 22.9 |
| Colors, joints, weights, inverse bind matrices | 0.7 |

- **The JSON.** Its accessors are 34.1 MiB, its nodes 25.3, its buffer views 23.6, its animations 18.5, its materials 12.5 and its meshes 8.7; the files hold 440,498 accessors, each with a buffer view of its own.
- **Meshes.** 58,309 meshes of 73,900 primitives: 50,434 meshes of one primitive, 6,818 of two, and 1,057 of more. The largest mesh holds 1,592 vertices, so every index fits 16 bits, and each is written in 32.
- **A primitive's vertices.** A mesh's primitives share its position, normal and color accessors, 2,868,025 vertices in all. Counted for each primitive, those accessors hold 10,634,846 vertices, 325.1 MiB with their other attributes, of which its triangles draw 3,435,957, 105.2 MiB; 3,423,009, 104.8 MiB, once the vertices equal in every attribute are one. The largest primitive draws 1,260 vertices in 982 triangles; 71,240 primitives draw at most 255.
- **Unused and repeated vertices.** No triangle of its mesh draws 5,294 vertices; 13,074 repeat another of their mesh in every attribute.
- **Triangles.** 2,001,348. None repeats an index and none has two corners at one position; 181 have three positions in a line, an `f32` cross product of exactly zero; one repeats another of its primitive in the same winding.
- **Normals.** All 2,868,025 are of length 1 within 10⁻⁴.
- **Vertex cache.** A cache of 32 vertices, first in first out, misses 1.791 vertices a triangle in the 54,226 primitives of at most 32 vertices, their floor, a vertex drawn once; and 1.703 in the 19,674 larger ones, whose floor is 1.698. A cache of 16 misses 1.794 and 1.710.
- **Layers.** 307 meshes hold two blended primitives or more. In none do two of different depth biases have bounds, each of the vertices its own triangles draw, whose centres lie further apart than their biases differ.
- **Tops.** No model's highest position is a vertex that no triangle draws.
- **The same files, laid out again.** A script that gave each primitive accessors of the vertices it draws, welded, wrote each index in 16 bits, and one buffer view for each kind of data in a file, counted 301.5 MiB: 117.2 of JSON and 184.1 of buffers.
- **Nodes.** Of 265,503 nodes, 76,143 write a rotation of identity and 12,691 a translation of zero.
- **Animation keys.** Of 182,006 channels, 154,212 hold one value in every key; of 4,750,273 keys, 267,728 are a constant channel's past its first, and 654,927 more lie between two keys equal to them.

## The Zero Hour import, each primitive of its own vertices

Measured on 9 December 2026 in the package of the import's output version 99, of the same install, by the same script: 8,351 files of 301.2 MiB, 117.0 of JSON and 184.0 of buffers.

- **Vertices.** The primitives' accessors hold 3,423,032 vertices, 104.8 MiB with their attributes, each drawn by a triangle of its primitive, and no two primitives share an accessor; 23 equal another of their primitive in every value and differ from it in the sign of a zero.
- **Indices.** Every primitive's are 16 bits, 11.45 MiB.
- **Views and accessors.** 20,000 buffer views, five in a file at most, and 482,180 accessors.
- **Triangles.** 2,001,348, as before; none has two corners at one position.
- **The check.** The Zero Hour check's plays do not move; its golden moves by the game package's fingerprint alone.

## The Zero Hour import, its triangles in vertex cache order

Measured on 9 December 2026 in the packages of the import's output versions 99 and 100, of the same install.

- **Triangles that draw over each other.** Of version 99's 32,809 primitives of more than 16 vertices whose material is opaque or alpha-tested and writes its depth, 2,101 hold two triangles on the same three positions, 21,558 triangles past the first of each; in 187 of them the two face the same way or the material is two-sided, 2,609 triangles, so both draw and the later shows.
- **Vertex cache.** In version 100 a cache of 16 vertices, first in first out, misses 1.718 vertices a triangle in those 32,809 primitives, whose floor is 1.713, and a cache of 32 misses 1.715; in the 4,765 primitives of more than 16 vertices that blend or write no depth, which keep their order, 1.698 and 1.689 over a floor of 1.680. Every primitive's vertices stand in the order of their first use.
- **The check.** The Zero Hour check's plays do not move; its golden moves by the game package's fingerprint alone. The files measure 301.2 MiB, as in version 99.

## The model files' JSON

Measured on 11 December 2026 in the package the Zero Hour check imported, after the slice's buffers, by scripts that read each GLB's JSON and its buffer: 8,339 files of 292.8 MiB, 117.3 of JSON, written compact, and 175.3 of buffers.

| Member | MiB |
| --- | --- |
| Accessors | 46.4 |
| Nodes | 25.3 |
| Animations | 18.5 |
| Materials | 12.5 |
| Meshes | 8.7 |
| Images | 1.6 |
| Buffer views | 1.3 |
| The rest | 2.9 |

- **Accessors.** 485,458, some 100 bytes each; only those of a position or an animation's times hold bounds, as glTF asks; the slice's files hold 19,964 buffer views, their accessors sharing them.
- **Defaults written.** Of 265,455 nodes, 76,121 write a rotation of identity, some as `[-0.0,-0.0,0.0,1.0]`, 2.11 MiB, and 12,676 a translation of zero, 0.34 MiB. The 34,939 materials, no two alike, write glTF's defaults for 5.47 MiB: `specularColorFactor` 1.20, `baseColorFactor` 1.03, `emissiveFactor` 0.99, `roughnessFactor` 0.73, `doubleSided` 0.66, `alphaMode` 0.45, a texture's `texCoord` 0.41.
- **Floats.** Of 2,381,176 numbers with a point, 432,120 are written as an `f64`'s shortest text of an `f32`, as an accessor's bounds are, 3.61 MiB longer than the `f32`'s own shortest text.
- **Names.** The nodes' names are 5.64 MiB.
- **Samplers.** All 182,006 animation samplers write their linear interpolation, glTF's default, 4.34 MiB, and the 5,659 texture samplers a wrap of `REPEAT`, 0.15 MiB.
- **Animations.** All 182,006 samplers interpolate linearly; 154,212 of their channels hold one value in every key, 45,688 of them the node's own rest value. The keys a constant run makes redundant are 2.0 MiB of the 56.1 MiB of the outputs; 5,505 time accessors serve several samplers.

## The model files' JSON with no default

Measured on 11 December 2026 in the package of the import's output version 115, of the same install, by the same scripts: 8,339 files of 276.6 MiB, 101.1 of JSON and 175.3 of buffers, the JSON 16.2 MiB smaller: its nodes 22.7 MiB, its accessors 42.8, its animations 14.1 and its materials 7.1. The Zero Hour check's plays do not move; its golden moves by the game package's fingerprint alone.

## Bevy

Read from `bevy_gltf` 0.20.1 and `wgpu-types` 27.

- **A primitive is a mesh.** The glTF loader makes one `Mesh` for each primitive and reads each of its attribute accessors whole into it, whatever its indices draw (`loader/mod.rs`, the loop over `gltf_mesh.primitives()`), so an accessor two primitives share is loaded twice.
- **A primitive's bounds are its position accessor's.** The loader gives each primitive's entity an `Aabb` of its position accessor's `min` and `max` (`primitive.bounding_box()`).
- **Indices.** The loader keeps 16-bit indices as `Indices::U16` and widens 8-bit ones to 16; `wgpu::IndexFormat` is `Uint16` or `Uint32` alone.
- **No quantized or compressed meshes.** The loader's table of extensions marks `KHR_mesh_quantization`, `EXT_meshopt_compression` and `KHR_draco_mesh_compression` unsupported.
- **The client keeps each mesh twice.** The client loads its models with `RenderAssetUsages::all()`, in the main world for picking and on the GPU ([Unit picking](unit-picking.md)).

## glTF 2.0

Read on 9 December 2026 from the [specification](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html), version 2.0.1.

- **Shared buffer views.** "When two or more vertex attribute accessors use the same `bufferView`, its `byteStride` MUST be defined", a multiple of 4; a buffer view of other data must not define one, and "the same buffer view MUST NOT be used both for vertex indices and vertex attributes".
- **Alignment.** An accessor's offset into its view and into its buffer is a multiple of its component's size, and each element of a vertex attribute starts on a 4-byte boundary.
- **Indices.** An indices accessor "MUST NOT contain the maximum possible value for the component type used", 65535 for 16 bits, which some graphics APIs read as a primitive restart.
- **Degenerate triangles.** "Mesh geometry SHOULD NOT contain degenerate lines or triangles."

## Mesh tools

Read on 9 December 2026.

- **meshoptimizer's order.** Its README gives the steps in order, "the order is important": indexing, vertex cache optimization, overdraw optimization (optional), vertex fetch optimization, vertex quantization, index filtering ([README](https://github.com/zeux/meshoptimizer/blob/master/README.md)). gltfpack, its tool for glTF files, runs them.
- **Indexing by bits.** `meshopt_generateVertexRemap` makes its table "based on binary equivalence of the input vertices"; a comparison with a tolerance is a second function a caller asks for. glTF-Transform's `weld` merges "bitwise identical vertices" ([weld](https://gltf-transform.dev/modules/functions/functions/weld)).
- **Degenerate by position.** "If any two vertices of a triangle result in the same position after vertex shader, the triangle is degenerate and will be skipped by the rasterizer", and `meshopt_filterIndexBuffer` removes such triangles, with a second form for deformable meshes.
- **Vertex cache.** `meshopt_optimizeVertexCache` orders triangles for the reuse of transformed vertices: "Historically, GPUs used a small fixed-size post-transform cache (16-32 vertices)", and "Modern GPUs still perform vertex reuse, but with substantially different mechanics". Its source builds on Forsyth's Linear-Speed Vertex Cache Optimisation (2006) and Sander, Nehab and Barczak's Fast Triangle Reordering (2007): each vertex scores by its place in a simulated cache of 16 and by the count of its triangles left, from two tables "tuned to minimize the ACMR of a GPU that has a cache profile similar to NVidia and AMD"; the triangle of the highest sum of its vertices' scores among those that touch the cache is drawn next, and the first one left in input order when none touches it ([`vcacheoptimizer.cpp`](https://github.com/zeux/meshoptimizer/blob/master/src/vcacheoptimizer.cpp)). The library is under the MIT license.
- **Vertex fetch.** `meshopt_optimizeVertexFetch` "just orders vertices in the order of use".
- **Crates.** `meshopt-rs`, MIT, ports the library to Rust at its version 0.15, last released as 0.1.2 on 12 November 2022 ([repository](https://github.com/yzsolt/meshopt-rs)); `meshopt`, 0.6.2 of 9 October 2025, binds the C++ library ([docs.rs](https://docs.rs/crate/meshopt/0.6.2)).
