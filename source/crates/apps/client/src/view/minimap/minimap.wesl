// The minimap: the terrain lit by the fog, the units and the radar events' marks laid over it by
// their alpha, and the camera's view over both, as the original's radar draws its view box as
// lines over its textures (12-client.md, The minimap draws in layers). Its textures hold the bytes
// of sRGB colors, which it mixes as the original mixes them, and decodes once mixed.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

// Each side of the camera's view within the minimap, from the center of its first texel to its
// last's, in texels across and down, those of `shown` alone; and its color.
struct ViewBox {
    sides: array<vec4<f32>, 4>,
    shown: vec4<u32>,
    color: vec4<f32>,
}

@group(1) @binding(0) var ground_texture: texture_2d<f32>;
@group(1) @binding(1) var ground_sampler: sampler;
@group(1) @binding(2) var overlay_texture: texture_2d<f32>;
@group(1) @binding(3) var overlay_sampler: sampler;
@group(1) @binding(4) var<uniform> view: ViewBox;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let ground = textureSample(ground_texture, ground_sampler, in.uv).rgb;
    // The overlay's colors are multiplied by their alpha.
    let overlay = textureSample(overlay_texture, overlay_sampler, in.uv);
    var color = ground * (1.0 - overlay.a) + overlay.rgb;
    let texels = vec2<f32>(textureDimensions(overlay_texture));
    let at = floor(in.uv * texels) + 0.5;
    for (var side = 0u; side < 4u; side += 1u) {
        let ends = view.sides[side];
        if view.shown[side] != 0u && on_side(at, ends.xy, ends.zw) {
            color = view.color.rgb;
        }
    }
    return vec4(decoded(color), 1.0);
}

// Whether the texel whose center is `at` lies on the side from `start` to `end`, both texels'
// centers, as Bresenham steps it: one texel at each step along the axis it runs most along, the
// one nearest it across: the texels the minimap's `line` paints.
fn on_side(at: vec2<f32>, start: vec2<f32>, end: vec2<f32>) -> bool {
    let way = end - start;
    if abs(way.x) >= abs(way.y) {
        return on_line(at.x, at.y, start.x, start.y, way.x, way.y);
    }
    return on_line(at.y, at.x, start.y, start.x, way.y, way.x);
}

// Whether the texel at `along` and `across` lies on the line from `start_along` and
// `start_across` that runs `way_along`, its longer span, and `way_across`: within its span, and
// within half a texel of the line across, a texel half a texel off on its end's side, as
// Bresenham's error steps across at a tie. The distance is taken times twice the span, so every
// term is a whole number of texels and the tie is exact.
fn on_line(
    along: f32,
    across: f32,
    start_along: f32,
    start_across: f32,
    way_along: f32,
    way_across: f32,
) -> bool {
    let end_along = start_along + way_along;
    if along < min(start_along, end_along) || along > max(start_along, end_along) {
        return false;
    }
    if way_along == 0.0 {
        return across == start_across;
    }
    let span = abs(way_along);
    let off = 2.0 * ((across - start_across) * way_along - (along - start_along) * way_across)
        * sign(way_along);
    if way_across > 0.0 {
        return off > -span && off <= span;
    }
    return off >= -span && off < span;
}

// The light of `color`, a color as sRGB's bytes give it, as sRGB's transfer function decodes it.
fn decoded(color: vec3<f32>) -> vec3<f32> {
    let low = color / 12.92;
    let high = pow((color + 0.055) / 1.055, vec3(2.4));
    return select(high, low, color <= vec3(0.04045));
}
