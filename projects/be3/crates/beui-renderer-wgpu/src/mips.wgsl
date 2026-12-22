@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Out {
    let weight = vec2<f32>(f32(index & 1u), f32((index >> 1u) & 1u));
    var out: Out;
    out.position = vec4<f32>(weight * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
    out.uv = weight;
    return out;
}

@fragment
fn fragment(input: Out) -> @location(0) vec4<f32> {
    return textureSample(source, source_sampler, input.uv);
}
