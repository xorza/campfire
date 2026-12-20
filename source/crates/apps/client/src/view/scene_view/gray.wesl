// The world in shades of gray, as `ScreenBWFilter` draws it: each color as the screen shows it
// goes by the share towards its gray of three parts of ten red, fifty-nine of a hundred green and
// eleven blue (03-game-scripting.md, A scene takes the screen).
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_render::color_operations::{linear_to_srgb, srgb_to_linear};

struct GrayView {
    share: f32,
}

@group(0) @binding(0)
var view_texture: texture_2d<f32>;
@group(0) @binding(1)
var view_sampler: sampler;
@group(0) @binding(2)
var<uniform> gray: GrayView;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let seen = textureSample(view_texture, view_sampler, in.uv);
    let shown = linear_to_srgb(seen.rgb);
    let level = dot(shown, vec3<f32>(0.3, 0.59, 0.11));
    return vec4<f32>(srgb_to_linear(mix(shown, vec3<f32>(level), gray.share)), seen.a);
}
