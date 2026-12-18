// The smudges' material: what lies behind each square, as the opaque pass left it, drawn again
// tinted by its vertices' color, its middle showing what lies behind a point moved from it by its
// vertices' jitter, a share of the square's side along each of its sides, and mixed in by its
// vertices' alpha there; the move and the mix fall to none at its edges, as Zero Hour's smudge
// fans its square from a middle vertex. A move along an axis of the screen past whose edge a
// corner of the square lies is none, so no sample leaves the screen (02-engine-core.md, A smudge
// bends what lies behind it).
import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings as view_bindings,
};

@if(VIEW_TRANSMISSION_TEXTURE)
fn smudge(in: VertexOutput) -> vec4<f32> {
    // The square's coordinates per pixel across the screen and down it, and their inverse, the
    // pixels each of its coordinates spans.
    let across = dpdx(in.uv);
    let down = dpdy(in.uv);
    let span = across.x * down.y - down.x * across.y;
    let per_u = vec2(down.y, -across.y) / span;
    let per_v = vec2(-down.x, across.x) / span;
    // The share of the middle's vertex at the fragment, as the fan of four triangles from it
    // gives it.
    let off_middle = abs(in.uv * 2.0 - 1.0);
    let middle = 1.0 - max(off_middle.x, off_middle.y);
    let least = view_bindings::view.viewport.xy;
    let most = least + view_bindings::view.viewport.zw;
    var kept = vec2(1.0);
    for (var corner = 0u; corner < 4u; corner++) {
        let at = vec2(f32(corner & 1u), f32(corner >> 1u)) - in.uv;
        let pixel = in.position.xy + per_u * at.x + per_v * at.y;
        kept = select(kept, vec2(0.0), (pixel < least) | (pixel > most));
    }
    let moved = (per_u * in.uv_b.x + per_v * in.uv_b.y) * middle * kept;
    let size = vec2<f32>(textureDimensions(view_bindings::view_transmission_texture));
    let behind = textureSampleLevel(
        view_bindings::view_transmission_texture,
        view_bindings::view_transmission_sampler,
        (in.position.xy + moved) / size,
        0.0,
    );
    return vec4(behind.rgb * in.color.rgb, in.color.a * middle);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // A view that copies nothing of what lies behind draws no smudge.
    var color = vec4(0.0);
    @if(VIEW_TRANSMISSION_TEXTURE)
    color = smudge(in);
    return color;
}
