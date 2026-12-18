// The match's fade: a gray of its level over the world's view, its blend the pipeline's
// (03-game-scripting.md, A fade is the match's).
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct FadeMaterial {
    gray: vec4<f32>,
}

@group(1) @binding(0)
var<uniform> material: FadeMaterial;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    return material.gray;
}
