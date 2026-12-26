struct Placed {
    rect: vec4<f32>,
    uv: vec4<f32>,
    clip: vec4<f32>,
    screen: vec2<f32>,
    turn: vec2<f32>,
    opacity: f32,
    opaque: f32,
    decode_srgb: f32,
    padding: f32,
    // The rounding of the quad's corners, from its top left clockwise.
    corner_radii: vec4<f32>,
};

@group(0) @binding(0)
var quad_texture: texture_2d<f32>;
@group(0) @binding(1)
var quad_sampler: sampler;
@group(1) @binding(0)
var<uniform> placed: Placed;

struct Output {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Output {
    let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u));
    let center = (placed.rect.xy + placed.rect.zw) * 0.5;
    let offset = (corner * 2.0 - vec2<f32>(1.0)) * (placed.rect.zw - placed.rect.xy) * 0.5;
    let point = center + vec2<f32>(
        offset.x * placed.turn.x - offset.y * placed.turn.y,
        offset.x * placed.turn.y + offset.y * placed.turn.x,
    );
    var output: Output;
    output.position = vec4<f32>(
        point.x / placed.screen.x * 2.0 - 1.0,
        1.0 - point.y / placed.screen.y * 2.0,
        0.0,
        1.0,
    );
    output.uv = mix(placed.uv.xy, placed.uv.zw, corner);
    return output;
}

fn to_linear(gamma: vec3<f32>) -> vec3<f32> {
    let low = gamma / 12.92;
    let high = pow((gamma + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, low, gamma <= vec3<f32>(0.04045));
}

// How much of the pixel at `uv` the quad's rounded rect covers: the rect is the quad itself,
// each of its corners rounded by its own radius.
fn covered(uv: vec2<f32>) -> f32 {
    let size = abs(placed.rect.zw - placed.rect.xy);
    let half = size * 0.5;
    let along = (uv - placed.uv.xy) / (placed.uv.zw - placed.uv.xy);
    let point = along * size - half;
    let radii = placed.corner_radii;
    var radius = select(
        select(radii.x, radii.y, point.x > 0.0),
        select(radii.w, radii.z, point.x > 0.0),
        point.y > 0.0,
    );
    radius = min(radius, min(half.x, half.y));
    let inside = abs(point) - (half - vec2<f32>(radius));
    let distance = length(max(inside, vec2<f32>(0.0))) + min(max(inside.x, inside.y), 0.0) - radius;
    let pixel = max(fwidth(distance), 0.0001);
    return select(1.0, clamp(0.5 - distance / pixel, 0.0, 1.0), radius > 0.0);
}

@fragment
fn fragment(input: Output) -> @location(0) vec4<f32> {
    let coverage = covered(input.uv);
    let at = input.position.xy;
    if any(at < placed.clip.xy) || any(at >= placed.clip.zw) {
        discard;
    }
    // Sampled no nearer the edge of what the quad shows than half a texel: a texture may hold
    // more than it shows (a canvas at the top left of a larger texture, a cropped screen), and
    // an edge not on whole pixels would otherwise blend in the texels beyond it.
    let half = vec2<f32>(0.5) / vec2<f32>(textureDimensions(quad_texture));
    let low = min(placed.uv.xy, placed.uv.zw) + half;
    let high = max(placed.uv.xy, placed.uv.zw) - half;
    let uv = clamp(input.uv, min(low, high), max(low, high));
    let color = textureSampleLevel(quad_texture, quad_sampler, uv, 0.0);
    var rgb = color.rgb;
    var alpha = color.a;
    if placed.decode_srgb > 0.5 && alpha > 0.0 {
        rgb = to_linear(rgb / alpha) * alpha;
    }
    if placed.opaque > 0.5 {
        alpha = 1.0;
    }
    return vec4<f32>(rgb, alpha) * placed.opacity * coverage;
}
