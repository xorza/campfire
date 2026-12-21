use bevy::shader::{ShaderCacheError, ShaderDefVal};

use super::*;
use crate::test_shaders::Shaders;

#[test]
fn the_shader_composes_and_validates_with_what_lies_behind_and_draws_nothing_without_it() {
    // The definitions of the smudges' mesh's pipeline, of positions, two sets of UVs and colors,
    // seen in perspective, and its bind group, 3, as Bevy's mesh pipeline gives them; and the
    // view's copy of what lies behind, which Bevy's transmissive phase gives a camera of screen
    // space transmission.
    let flags = [
        "MESH_PIPELINE",
        "VERTEX_OUTPUT_INSTANCE_INDEX",
        "VERTEX_POSITIONS",
        "VERTEX_UVS",
        "VERTEX_UVS_A",
        "VERTEX_UVS_B",
        "VERTEX_COLORS",
        "VIEW_PROJECTION_PERSPECTIVE",
    ];
    let mut without: Vec<ShaderDefVal> = flags.into_iter().map(ShaderDefVal::from).collect();
    without.push(ShaderDefVal::UInt("MATERIAL_BIND_GROUP".into(), 3));
    let mut with = without.clone();
    with.push("VIEW_TRANSMISSION_TEXTURE".into());
    let mut shaders = Shaders::new(());
    let shader = include_str!("smudge.wesl");
    for (at, defs) in [(1, &without), (2, &with)] {
        let composed = shaders.compose(at, shader, SHADER, defs);
        assert!(composed.is_ok(), "{defs:?}: {composed:?}");
    }
    // A coordinate its jitter lacks fails it, as wgpu's validation does.
    let misspelled = shader.replace("in.uv_b.y", "in.uv_b.z");
    assert!(matches!(
        shaders.compose(3, &misspelled, SHADER, &with),
        Err(ShaderCacheError::CreateShaderModule(_))
    ));
}

#[test]
fn a_smudge_reads_what_lies_behind_in_the_transmissive_phase_and_mixes_by_its_alpha() {
    let smudge = SmudgeMaterial::default();
    assert!(smudge.reads_view_transmission_texture());
    assert_eq!(smudge.alpha_mode(), AlphaMode::Blend);
    assert!(!SmudgeMaterial::enable_prepass());
    assert!(!SmudgeMaterial::enable_shadows());
}
