use super::*;

#[test]
fn a_house_color_mesh_tints_and_a_zhca_texture_masks_its_wearer_s_hue() {
    let paint = |mesh, pass, texture| {
        let paint = wearer_paint(mesh, pass, texture);
        (paint.tint, paint.hue_mask)
    };
    // The mesh's own name past its container's, of either case; a detail stage, of no vertex
    // material, is not tinted; a texture of `ZHCA`, of either case, masks; `ZHCD`, a name of
    // `HOUSECOLOR` in the container's part, or none, does neither.
    assert_eq!(paint("AVTANK.HouseColor01", true, None), (true, false));
    assert_eq!(
        paint("HOUSECOLOR", true, Some("zhca_tank.tga")),
        (true, true)
    );
    assert_eq!(paint("AVTANK.HOUSECOLOR", false, None), (false, false));
    assert_eq!(
        paint("HOUSECOLOR.HULL", true, Some("ZHCD_X.tga")),
        (false, false)
    );
    assert_eq!(
        paint("AVTANK.HULL", true, Some("ZHCA_X.tga")),
        (false, true)
    );
    assert_eq!(paint("AVTANK.HULL", true, Some("ZH")), (false, false));
}

#[test]
fn a_tinted_material_is_white_under_its_wearer_s_color_and_says_so_in_its_extras() {
    // A lit pass of a diffuse of (255, 128, 0), on a texture no archive holds: its color is the
    // diffuse times `MissingTexture`'s, (1, 0, 0) of red and blue full and no green; tinted,
    // white times it, (1, 0, 1), and its extras name the tint.
    let key = |wearer| MaterialKey {
        material_texture: MaterialTexture::Missing,
        source: Source::Pass {
            shader: Shader::DEFAULT,
            material: VertexMaterial {
                diffuse: [255, 128, 0],
                ..VertexMaterial::DEFAULT
            },
        },
        two_sided: false,
        depth_bias: 0,
        wearer,
    };
    let model = PackagePath::parse("client/models/tank.glb").unwrap();
    let tint = WearerPaint {
        tint: true,
        hue_mask: false,
    };
    let plain = key(WearerPaint::NONE)
        .convert("plain", &model)
        .unwrap()
        .gltf;
    let tinted = key(tint).convert("tinted", &model).unwrap().gltf;
    let color = |material: &Material| material.pbr_metallic_roughness.base_color_factor.0;
    assert_eq!(color(&plain)[..3], [1.0, 0.0, 0.0]);
    assert_eq!(color(&tinted)[..3], [1.0, 0.0, 1.0]);
    let extras = |material: &Material| -> Option<MaterialExtras> {
        let others = &material.extensions.as_ref()?.others;
        Some(Json::convert(others.get(MaterialExtras::EXTENSION)?).unwrap())
    };
    assert_eq!(extras(&plain), None);
    assert_eq!(extras(&tinted).map(|extras| extras.wearer), Some(tint));

    // An alpha-tested pass on a hue-mask texture is opaque, with no cutoff, and its extras
    // say so beside its paint.
    let hue = WearerPaint {
        tint: false,
        hue_mask: true,
    };
    let tested = MaterialKey {
        source: Source::Pass {
            shader: Shader {
                alpha_test: true,
                ..Shader::DEFAULT
            },
            material: VertexMaterial::DEFAULT,
        },
        ..key(hue)
    };
    let tested = tested.convert("tested", &model).unwrap().gltf;
    assert_eq!(tested.alpha_mode, Checked::Valid(AlphaMode::Opaque));
    assert!(tested.alpha_cutoff.is_none());
    assert_eq!(
        extras(&tested).map(|extras| (extras.blend, extras.wearer)),
        Some((Blend::Opaque, hue))
    );
}

#[test]
fn an_emissive_light_lights_the_texture_and_a_full_one_draws_it_alone() {
    // A lit pass of a diffuse of (255, 128, 0) at half opacity, adding its texture over what is
    // behind, on `Rock.tga`, of `emissive` light.
    let key = |emissive, wearer, material_texture| MaterialKey {
        material_texture,
        source: Source::Pass {
            shader: Shader {
                dest_blend: DestBlend::One,
                depth_write: false,
                ..Shader::DEFAULT
            },
            material: VertexMaterial {
                diffuse: [255, 128, 0],
                emissive,
                opacity: 0.5,
                ..VertexMaterial::DEFAULT
            },
        },
        two_sided: false,
        depth_bias: 0,
        wearer,
    };
    let rock = || MaterialTexture::Texture {
        path: ArchivePath::of("Art\\Textures\\Rock.tga"),
        flags: 0,
    };
    let model = PackagePath::parse("client/models/light.glb").unwrap();
    let tint = WearerPaint {
        tint: true,
        hue_mask: false,
    };
    // Each material's base color, emissive light, whether it is unlit, whether its emissive light
    // samples its texture, and the wearer's paint its extras name.
    let convert = |key: MaterialKey| {
        let converted = key.convert("light", &model).unwrap();
        let gltf = converted.gltf;
        let others = &gltf.extensions.as_ref().unwrap().others;
        let extras: MaterialExtras =
            Json::convert(others.get(MaterialExtras::EXTENSION).unwrap()).unwrap();
        (
            gltf.pbr_metallic_roughness.base_color_factor.0,
            gltf.emissive_factor.0,
            gltf.extensions.as_ref().unwrap().unlit.is_some(),
            converted.emissive_textured,
            extras.wearer,
        )
    };
    let half = f32::from(u16::try_from(srgb::light(128)).unwrap()) / 65_536.0;
    // No emissive light: lit by the diffuse, and its emissive light samples nothing.
    assert_eq!(
        convert(key([0; 3], WearerPaint::NONE, rock())),
        (
            [1.0, half, 0.0, 0.5],
            [0.0; 3],
            false,
            false,
            WearerPaint::NONE
        )
    );
    // Red emissive light, full in one channel alone: lit, and red times the texture added.
    assert_eq!(
        convert(key([255, 0, 0], WearerPaint::NONE, rock())),
        (
            [1.0, half, 0.0, 0.5],
            [1.0, 0.0, 0.0],
            false,
            true,
            WearerPaint::NONE
        )
    );
    // White: the vertex's light clamped to white whatever the diffuse and the wearer's tint, so
    // the texture alone at the pass's opacity, unlit.
    assert_eq!(
        convert(key([255; 3], tint, rock())),
        (
            [1.0, 1.0, 1.0, 0.5],
            [0.0; 3],
            true,
            false,
            WearerPaint::NONE
        )
    );
    // In place of a texture no archive holds, `MissingTexture`'s `0x7FFF00FF` multiplies the
    // emissive light as the color: red and blue kept, green gone.
    assert_eq!(
        convert(key(
            [255, 255, 0],
            WearerPaint::NONE,
            MaterialTexture::Missing
        )),
        (
            [1.0, 0.0, 0.0, 0.5 * 127.0 / 255.0],
            [1.0, 0.0, 0.0],
            false,
            false,
            WearerPaint::NONE
        )
    );
}

#[test]
fn each_shipped_blend_is_a_mode_and_another_is_none() {
    let shader = |src_blend, dest_blend, alpha_test| Shader {
        dest_blend,
        src_blend,
        alpha_test,
        ..Shader::DEFAULT
    };
    let blend = |src, dest, alpha_test| pass_blend(shader(src, dest, alpha_test));
    let cutoff = 96.0 / 255.0;
    assert_eq!(
        blend(SrcBlend::One, DestBlend::Zero, false),
        Some(Blend::Opaque)
    );
    assert_eq!(
        blend(SrcBlend::One, DestBlend::Zero, true),
        Some(Blend::Mask { cutoff })
    );
    assert_eq!(
        blend(SrcBlend::SrcAlpha, DestBlend::OneMinusSrcAlpha, false),
        Some(Blend::Alpha)
    );
    assert_eq!(
        blend(SrcBlend::SrcAlpha, DestBlend::OneMinusSrcAlpha, true),
        Some(Blend::AlphaMask { cutoff })
    );
    assert_eq!(
        blend(SrcBlend::One, DestBlend::One, false),
        Some(Blend::Add)
    );
    assert_eq!(
        blend(SrcBlend::Zero, DestBlend::SrcColor, false),
        Some(Blend::Multiply)
    );
    assert_eq!(
        blend(SrcBlend::One, DestBlend::OneMinusSrcColor, false),
        Some(Blend::Screen)
    );
    assert_eq!(blend(SrcBlend::One, DestBlend::One, true), None);
    assert_eq!(blend(SrcBlend::SrcAlpha, DestBlend::One, false), None);
    // The source's alpha is code 2 among the sources and 4 among the destinations, where 2 is
    // the source's color: a destination of the source's alpha is no shipped blend.
    assert_eq!(blend(SrcBlend::Zero, DestBlend::SrcAlpha, false), None);
    assert_eq!(blend(SrcBlend::Other(4), DestBlend::Other(6), false), None);
    // The order of its triangles shows but for an opaque or alpha-tested shader that writes
    // its depth.
    let order = |src, dest, alpha_test, depth_write| {
        triangle_order(Shader {
            depth_write,
            ..shader(src, dest, alpha_test)
        })
    };
    let (free, given) = (TriangleOrder::Free, TriangleOrder::Given);
    assert_eq!(order(SrcBlend::One, DestBlend::Zero, false, true), free);
    assert_eq!(order(SrcBlend::One, DestBlend::Zero, true, true), free);
    assert_eq!(order(SrcBlend::One, DestBlend::Zero, false, false), given);
    assert_eq!(
        order(SrcBlend::SrcAlpha, DestBlend::OneMinusSrcAlpha, false, true),
        given
    );
    assert_eq!(
        order(SrcBlend::SrcAlpha, DestBlend::OneMinusSrcAlpha, true, true),
        given
    );
    assert_eq!(order(SrcBlend::One, DestBlend::One, false, true), given);
    assert_eq!(
        order(SrcBlend::SrcAlpha, DestBlend::One, false, true),
        given
    );
    // A hue mask's texture tests and blends by no alpha of its own: the two blends that test
    // lose their test, and the others stay.
    let masked = [
        Blend::Opaque,
        Blend::Mask { cutoff },
        Blend::Alpha,
        Blend::AlphaMask { cutoff },
        Blend::Add,
        Blend::Multiply,
        Blend::Screen,
    ]
    .map(hue_mask_blend);
    assert_eq!(
        masked,
        [
            Blend::Opaque,
            Blend::Opaque,
            Blend::Alpha,
            Blend::Alpha,
            Blend::Add,
            Blend::Multiply,
            Blend::Screen,
        ]
    );
}
