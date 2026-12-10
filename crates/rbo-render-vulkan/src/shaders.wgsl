// Legacy transformed XYZRHW vertices. Preserve perspective-correct UV/color
// interpolation by reconstructing clip.w from the source reciprocal W.
struct Params {
    viewport: vec4<f32>,
    alpha: vec4<u32>, // enabled, comparison, reference, texture enabled
};
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var filtering: sampler;
@group(0) @binding(2) var<uniform> params: Params;
struct Vertex {
    @location(0) position: vec4<f32>,
    @location(1) diffuse: vec4<f32>,
    @location(2) specular: vec4<f32>,
    @location(3) uv: vec2<f32>,
};
struct Interpolated {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) specular: vec3<f32>,
};
@vertex fn vertex_main(v: Vertex) -> Interpolated {
    var out: Interpolated;
    let reciprocal = 1.0 / v.position.w;
    // D3D's pixel-center convention: integer coordinates address pixel centers.
    let normalized = (v.position.xy + vec2<f32>(0.5) - params.viewport.xy)
        / params.viewport.zw;
    out.position = vec4<f32>((normalized * 2.0 - 1.0) * reciprocal,
        v.position.z * reciprocal, reciprocal);
    out.color = v.diffuse.bgra; // packed D3DCOLOR bytes arrive as B,G,R,A
    out.uv = v.uv;
    out.specular = v.specular.bgr;
    return out;
}
fn compare_alpha(value: u32, reference: u32, comparison: u32) -> bool {
    switch comparison {
        case 1u: { return false; }
        case 2u: { return value < reference; }
        case 3u: { return value == reference; }
        case 4u: { return value <= reference; }
        case 5u: { return value > reference; }
        case 6u: { return value != reference; }
        case 7u: { return value >= reference; }
        default: { return true; }
    }
}
@fragment fn fragment_main(v: Interpolated) -> @location(0) vec4<f32> {
    var color = v.color;
    if params.alpha.w != 0u {
        color *= textureSample(image, filtering, v.uv);
    }
    let alpha = u32(round(clamp(color.a, 0.0, 1.0) * 255.0));
    if params.alpha.x != 0u && !compare_alpha(alpha, params.alpha.z, params.alpha.y) {
        discard;
    }
    color = vec4<f32>(clamp(color.rgb + v.specular, vec3<f32>(0.0), vec3<f32>(1.0)), color.a);
    return color;
}
