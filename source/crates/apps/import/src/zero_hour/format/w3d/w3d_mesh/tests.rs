use super::*;
use crate::zero_hour::format::w3d::w3d_chunks::samples::chunk;
use crate::zero_hour::format::w3d::w3d_mesh::material_pass::{
    SHADER_IDS, STAGE_COORDINATES, TEXTURE_IDS, TEXTURE_STAGE,
};
use crate::zero_hour::format::w3d::w3d_mesh::shader::{
    DestBlend, DetailColor, PrimaryGradient, SrcBlend,
};

/// A textured skin of three vertices and two triangles, of every list the reader reads.
fn skin() -> W3dMesh {
    W3dMesh {
        flags: SKIN | TWO_SIDED,
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        normals: vec![[0.0, 0.0, 1.0]; 3],
        bones: Some(vec![0, 1, 1]),
        triangles: vec![[0, 1, 2], [2, 1, 0]],
        shaders: vec![Shader::DEFAULT],
        materials: vec![VertexMaterial {
            ambient: [40, 50, 60],
            diffuse: [10, 20, 30],
            emissive: [1, 2, 3],
            opacity: 0.5,
        }],
        textures: vec![Texture {
            name: "rock.tga".to_owned(),
            flags: 0x8,
        }],
        passes: vec![MaterialPass {
            materials: Some(Indexing::One(0)),
            shaders: Indexing::Each(vec![0, 0]),
            colors: Some(vec![[1, 2, 3, 4]; 3]),
            stage: Some(Stage {
                textures: Some(Indexing::Each(vec![0, Stage::NONE])),
                coordinates: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
            }),
            detail: None,
        }],
        ..W3dMesh::named("tank.skin")
    }
}

fn stage_of(mesh: &mut W3dMesh) -> &mut Stage {
    mesh.passes[0].stage.as_mut().unwrap()
}

/// The skin, changed by `change`, refused for `error`.
fn refused(change: impl FnOnce(&mut W3dMesh), error: W3dError) {
    let mut mesh = skin();
    change(&mut mesh);
    assert_eq!(W3dMesh::read(&mesh.chunk()[8..]), Err(error), "{mesh:?}");
}

#[test]
fn a_mesh_reads_as_written_and_its_lists_are_checked() {
    let mesh = skin();
    assert_eq!(W3dMesh::read(&mesh.chunk()[8..]).unwrap(), mesh);
    assert!(mesh.is_two_sided() && !mesh.is_hidden());
    let stage = mesh.passes[0].stage.as_ref().unwrap();
    assert_eq!([stage.texture(0), stage.texture(1)], [Some(0), None]);
    // An empty container's mesh is named by its own name alone; a stage may hold no
    // coordinates.
    let mut alone = W3dMesh {
        name: "rock01".to_owned(),
        ..skin()
    };
    stage_of(&mut alone).coordinates.clear();
    assert_eq!(W3dMesh::read(&alone.chunk()[8..]).unwrap(), alone);
    // A shader's primary gradient reads back; off, it draws its texture unlit, and with no
    // texture the vertices' light.
    let mut decal = skin();
    decal.shaders[0].primary_gradient = PrimaryGradient::Disable;
    assert_eq!(W3dMesh::read(&decal.chunk()[8..]).unwrap(), decal);
    assert!(decal.shaders[0].is_unlit() && !Shader::DEFAULT.is_unlit());
    let bare = Shader {
        texturing: false,
        ..decal.shaders[0]
    };
    assert!(!bare.is_unlit());

    // Each refusal names the first list that fails: a list that is not its header's count, which
    // the sample writes of its positions and its triangles, a float that is not finite, a skin
    // of no bone and a mesh of bones that is no skin.
    let counts = W3dError::Counts;
    refused(|mesh| mesh.normals.truncate(2), counts(W3dList::Normals));
    refused(|mesh| mesh.bones = None, counts(W3dList::Influences));
    refused(
        |mesh| mesh.bones = Some(vec![0; 2]),
        counts(W3dList::Influences),
    );
    refused(|mesh| mesh.flags = TWO_SIDED, counts(W3dList::Influences));
    refused(
        |mesh| mesh.positions[1][2] = f32::NAN,
        W3dError::NotFinite(W3dList::Positions),
    );
    refused(
        |mesh| mesh.normals[0][0] = f32::INFINITY,
        W3dError::NotFinite(W3dList::Normals),
    );
    refused(
        |mesh| mesh.materials[0].opacity = f32::NAN,
        W3dError::NotFinite(W3dList::Opacities),
    );
    refused(
        |mesh| mesh.flags = 0x0001_0000,
        W3dError::Geometry(0x0001_0000),
    );
    // An index past what it names, by its list: a triangle's vertex 3 in a mesh of 3, and a
    // pass's vertex material 1 of 1.
    let index = |list, index| W3dError::Index { list, index };
    refused(
        |mesh| mesh.triangles[1] = [0, 1, 3],
        index(W3dList::Triangles, 3),
    );
    refused(
        |mesh| mesh.passes[0].materials = Some(Indexing::One(1)),
        index(W3dList::MaterialIds, 1),
    );
    refused(
        |mesh| mesh.passes[0].shaders = Indexing::Each(vec![0, 7]),
        index(W3dList::ShaderIds, 7),
    );
    // One id is one for all, as `read_shader_ids` reads it; else one for each triangle.
    refused(
        |mesh| mesh.passes[0].shaders = Indexing::Each(vec![0; 3]),
        counts(W3dList::ShaderIds),
    );
    refused(
        |mesh| mesh.passes[0].materials = Some(Indexing::Each(vec![0; 2])),
        counts(W3dList::MaterialIds),
    );
    refused(
        |mesh| mesh.passes[0].colors = Some(vec![[0; 4]; 2]),
        counts(W3dList::Colors),
    );
    // A triangle's texture `NONE` is untextured; one past the list, and `NONE` for all, are
    // refused, as `Peek_Texture` would read past its array.
    refused(
        |mesh| stage_of(mesh).textures = Some(Indexing::Each(vec![0, 1])),
        index(W3dList::TextureIds, 1),
    );
    refused(
        |mesh| stage_of(mesh).textures = Some(Indexing::One(Stage::NONE)),
        index(W3dList::TextureIds, Stage::NONE),
    );
    refused(
        |mesh| stage_of(mesh).textures = Some(Indexing::Each(vec![0; 3])),
        counts(W3dList::TextureIds),
    );
    refused(
        |mesh| stage_of(mesh).coordinates.truncate(2),
        counts(W3dList::Coordinates),
    );
    // The first list that fails is the one named: normals short and a triangle past its
    // vertices name the normals.
    refused(
        |mesh| {
            mesh.normals.truncate(2);
            mesh.triangles[1] = [0, 1, 3];
        },
        counts(W3dList::Normals),
    );
    assert_eq!(
        W3dMesh::read(&chunk(VERTICES, false, &[])),
        Err(W3dError::Missing(W3dPart::MeshHeader))
    );
    // A texture of no name, and a list of ids that holds none.
    assert_eq!(
        W3dMesh::read(&chunk(TEXTURES, true, &chunk(TEXTURE, true, &[]))),
        Err(W3dError::Missing(W3dPart::TextureName))
    );
    assert_eq!(
        MaterialPass::read(&chunk(SHADER_IDS, false, &[])),
        Err(W3dError::Missing(W3dPart::Ids))
    );
    // A mesh of no material pass: the skin's chunk without its last, the pass.
    let mesh = skin();
    let bytes = mesh.chunk();
    let pass = chunk(MATERIAL_PASS, true, &mesh.passes[0].chunks());
    assert_eq!(
        W3dMesh::read(&bytes[8..bytes.len() - pass.len()]),
        Err(W3dError::Missing(W3dPart::MaterialPass))
    );
}

#[test]
fn a_shaders_codes_read_as_their_names_and_an_unknown_one_keeps_its_code() {
    assert_eq!(
        [0, 1, 2, 3, 4].map(SrcBlend::of),
        [
            SrcBlend::Zero,
            SrcBlend::One,
            SrcBlend::SrcAlpha,
            SrcBlend::OneMinusSrcAlpha,
            SrcBlend::Other(4)
        ]
    );
    // The destination's codes are not the source's: 2 is the source's color, and 4 its alpha.
    assert_eq!(
        [0, 1, 2, 3, 4, 5, 6].map(DestBlend::of),
        [
            DestBlend::Zero,
            DestBlend::One,
            DestBlend::SrcColor,
            DestBlend::OneMinusSrcColor,
            DestBlend::SrcAlpha,
            DestBlend::OneMinusSrcAlpha,
            DestBlend::Other(6)
        ]
    );
    assert_eq!(
        [0, 1, 2, 3].map(PrimaryGradient::of),
        [
            PrimaryGradient::Disable,
            PrimaryGradient::Modulate,
            PrimaryGradient::Add,
            PrimaryGradient::Other(3)
        ]
    );
    assert_eq!(
        [0, 1, 2, 3, 4, 5].map(DetailColor::of),
        [
            DetailColor::Disable,
            DetailColor::Detail,
            DetailColor::Scale,
            DetailColor::InvScale,
            DetailColor::Add,
            DetailColor::Other(5)
        ]
    );
    // A shader's record: its depth write in byte 1, its destination in byte 3, its gradient in
    // 5, its source in 7, its texturing in 8, its detail color in 9 and its alpha test in 12.
    let mut record = [0; 16];
    [record[1], record[3], record[5], record[7]] = [1, 5, 2, 2];
    [record[8], record[9], record[12]] = [1, 4, 1];
    let shader = Shader {
        depth_write: true,
        dest_blend: DestBlend::OneMinusSrcAlpha,
        primary_gradient: PrimaryGradient::Add,
        src_blend: SrcBlend::SrcAlpha,
        texturing: true,
        detail_color: DetailColor::Add,
        alpha_test: true,
    };
    assert_eq!(Shader::read(&record), shader);
    // An unknown code reads back, as its loss names it.
    let mut odd = skin();
    odd.shaders[0].src_blend = SrcBlend::Other(9);
    odd.shaders[0].detail_color = DetailColor::Other(7);
    assert_eq!(W3dMesh::read(&odd.chunk()[8..]).unwrap(), odd);
}

#[test]
fn a_stage_that_names_no_texture_holds_none() {
    // The skin's first pass with a second stage, and a second pass, whose stages hold no texture
    // ids: each holds none, the first stage of the first pass as any other, though the mesh
    // holds a texture.
    let bare = Stage {
        textures: None,
        coordinates: Vec::new(),
    };
    let mut mesh = skin();
    mesh.passes[0].stage = Some(bare.clone());
    mesh.passes[0].detail = Some(bare.clone());
    mesh.passes.push(MaterialPass {
        detail: None,
        ..mesh.passes[0].clone()
    });
    assert_eq!(mesh.textures.len(), 1);
    let read = W3dMesh::read(&mesh.chunk()[8..]).unwrap();
    let stages = |pass: &MaterialPass| [pass.stage.clone(), pass.detail.clone()];
    assert_eq!(
        stages(&read.passes[0]),
        [Some(bare.clone()), Some(bare.clone())]
    );
    assert_eq!(stages(&read.passes[1]), [Some(bare.clone()), None]);
    assert_eq!(read.passes[0].stage.as_ref().unwrap().texture(0), None);
    assert_eq!(read.passes[0].detail.as_ref().unwrap().texture(1), None);
    // A mesh of no texture reads, each of its stages of none.
    mesh.textures.clear();
    let read = W3dMesh::read(&mesh.chunk()[8..]).unwrap();
    assert_eq!(read.passes[0].stage, Some(bare));
    assert_eq!(read.passes[0].stage.as_ref().unwrap().texture(0), None);
}

#[test]
fn a_pass_keeps_the_first_chunk_of_each_list_and_its_second_stage_as_its_detail() {
    // Two of each list: the second is the game's alternate material, and the first is kept;
    // the second stage is the next one, the detail stage, as `read_texture_stage` counts.
    let first = MaterialPass {
        materials: Some(Indexing::One(1)),
        shaders: Indexing::Each(vec![2, 3]),
        colors: Some(vec![[9; 4]]),
        stage: Some(Stage {
            textures: Some(Indexing::One(4)),
            coordinates: vec![[0.5, 0.25]],
        }),
        detail: None,
    };
    let second = MaterialPass {
        materials: Some(Indexing::One(5)),
        shaders: Indexing::One(6),
        colors: Some(vec![[7; 4]]),
        stage: Some(Stage {
            textures: Some(Indexing::One(8)),
            coordinates: vec![[1.0, 1.0]],
        }),
        detail: None,
    };
    let mut body = first.chunks();
    body.extend(second.chunks());
    let detailed = MaterialPass {
        detail: second.stage.clone(),
        ..first.clone()
    };
    assert_eq!(MaterialPass::read(&body).unwrap(), detailed);
    // A third stage, which the game cannot hold, is refused.
    body.extend(second.stage.as_ref().unwrap().chunk());
    assert_eq!(MaterialPass::read(&body), Err(W3dError::Stages));
    // Within one stage, the first texture ids and the first coordinates.
    let coordinates = |u: f32, v: f32| {
        chunk(
            STAGE_COORDINATES,
            false,
            &[u.to_le_bytes(), v.to_le_bytes()].concat(),
        )
    };
    let doubled = [
        chunk(TEXTURE_IDS, false, &4_u32.to_le_bytes()),
        chunk(TEXTURE_IDS, false, &8_u32.to_le_bytes()),
        coordinates(0.5, 0.25),
        coordinates(1.0, 1.0),
    ]
    .concat();
    let staged = [
        chunk(SHADER_IDS, false, &0_u32.to_le_bytes()),
        chunk(TEXTURE_STAGE, true, &doubled),
    ]
    .concat();
    assert_eq!(MaterialPass::read(&staged).unwrap().stage, first.stage);
    // A pass of shader ids alone names no vertex material, and each of its vertices takes the
    // white one, of a mesh that holds none too; a pass of no shader ids is refused.
    let bare = MaterialPass::read(&chunk(SHADER_IDS, false, &0_u32.to_le_bytes())).unwrap();
    assert_eq!(
        (&bare.materials, &bare.shaders, &bare.colors, &bare.stage),
        (&None, &Indexing::One(0), &None, &None)
    );
    assert_eq!(bare.material(0), None);
    let mut white = skin();
    white.materials.clear();
    white.passes[0].materials = None;
    let read = W3dMesh::read(&white.chunk()[8..]).unwrap();
    assert_eq!(read, white);
    let material = read.material(read.passes[0].material(0));
    assert_eq!(
        (material.ambient, material.diffuse, material.emissive),
        ([255; 3], [255; 3], [0; 3])
    );
    assert_eq!(material.opacity.to_bits(), 1.0_f32.to_bits());
    assert_eq!(
        MaterialPass::read(&[]),
        Err(W3dError::Missing(W3dPart::ShaderIds))
    );
}
