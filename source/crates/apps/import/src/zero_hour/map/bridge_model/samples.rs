use crate::zero_hour::format::w3d::hierarchy::{Hierarchy, Pivot};
use crate::zero_hour::format::w3d::hlod::{Hlod, SubObject};
use crate::zero_hour::format::w3d::w3d_mesh::W3dMesh;
use crate::zero_hour::format::w3d::w3d_mesh::material_pass::Stage;

/// A quad of `name` from `x` to `x + length` along `x` and from −2 to 6 along `y`, at height 0,
/// facing up, of the texture coordinates of each corner as its file holds them.
fn quad(name: &str, x: f32, length: f32) -> W3dMesh {
    let mut mesh = W3dMesh {
        positions: vec![
            [x, -2.0, 0.0],
            [x + length, -2.0, 0.0],
            [x, 6.0, 0.0],
            [x + length, 6.0, 0.0],
        ],
        normals: vec![[0.0, 0.0, 1.0]; 4],
        triangles: vec![[0, 1, 2], [2, 1, 3]],
        ..W3dMesh::named(name)
    };
    mesh.passes[0].stage = Some(Stage {
        textures: None,
        coordinates: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]],
    });
    mesh
}

/// `Span.w3d`: the HLOD `SPAN` on its hierarchy of a root and a pivot `(−10, 0, 1)` from it. Its
/// sub-objects: on the pivot, `SPAN.BRIDGE_LEFT01`, a quad 10 long from 0; on the root,
/// `SPAN.BRIDGE_LEFT02`, a quad 5 long from 0, which `W3DBridge::load` passes over, as its name
/// does not start with the first left section's; `SPAN.BRIDGE_SPAN`, 20 long from 0; and
/// `SPAN.BRIDGE_RIGHT`, 10 long from 20. In the model, its left section runs from −10 to 0 at
/// height 1, its span from 0 to 20 and its right section from 20 to 30, each from −2 to 6 across.
pub(crate) fn span() -> Vec<u8> {
    let pivot = |name: &str, parent, translation| Pivot {
        name: name.to_owned(),
        parent,
        translation,
        rotation: [0.0, 0.0, 0.0, 1.0],
    };
    let hierarchy = Hierarchy {
        name: "SPAN".to_owned(),
        pivots: vec![
            pivot("ROOTTRANSFORM", None, [0.0; 3]),
            pivot("LEFT", Some(0), [-10.0, 0.0, 1.0]),
        ],
    };
    let sub = |pivot, name: &str| SubObject {
        pivot,
        name: name.to_owned(),
    };
    let hlod = Hlod {
        name: "SPAN".to_owned(),
        hierarchy: "SPAN".to_owned(),
        sub_objects: vec![
            sub(1, "SPAN.BRIDGE_LEFT01"),
            sub(0, "SPAN.BRIDGE_LEFT02"),
            sub(0, "SPAN.BRIDGE_SPAN"),
            sub(0, "SPAN.BRIDGE_RIGHT"),
        ],
        aggregates: Vec::new(),
    };
    [
        quad("SPAN.BRIDGE_LEFT01", 0.0, 10.0).chunk(),
        quad("SPAN.BRIDGE_LEFT02", 0.0, 5.0).chunk(),
        quad("SPAN.BRIDGE_SPAN", 0.0, 20.0).chunk(),
        quad("SPAN.BRIDGE_RIGHT", 20.0, 10.0).chunk(),
        hierarchy.chunk(),
        hlod.chunk_of(1),
    ]
    .concat()
}
