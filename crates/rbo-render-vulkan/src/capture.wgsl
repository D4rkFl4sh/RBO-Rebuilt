@group(0) @binding(0) var image_in: texture_2d<f32>;
@group(0) @binding(1) var<uniform> indices: array<vec4<u32>, 281>;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(i & 1u) * 4.0 - 1.0, f32(i & 2u) * 2.0 - 1.0, 0.0, 1.0);
}

@fragment fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<u32>(pos.xy) - indices[0].xy;
    let x = indices[1u + p.x / 4u][p.x % 4u];
    let y = indices[161u + p.y / 4u][p.y % 4u];
    return textureLoad(image_in, vec2<i32>(i32(x), i32(y)), 0);
}
