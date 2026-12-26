// Slabs of glass over a picture of what is behind them, after github.com/pfgithub/glassui. A slab
// is cut into pieces: opaque plates that content lies on, and clear or frosted glass. Lengths are
// in units of the glass's own space: the eye is at the origin looking down +z, and a display's
// height is 1 at distance FOCAL.
struct Globals {
  view: vec4f,   // width and height in points, pixels a point, the most rays a pixel takes
  size: vec4f,   // the picture's size in pixels, slabs, -
};
struct Slab { rect: vec4f, depth: vec4f };  // centre and half size; middle z, half thickness, first piece, pieces
struct Piece {
  rect: vec4f,        // centre and half size
  corners: vec4f,     // top left, top right, bottom left, bottom right
  shape: vec4f,       // bevel, one point, whether a plate, whether its face reflects
  glow: vec4f,        // its light; frost
  edge: vec4f,        // its edges' colour; stain: over 0 at most, under 0 at least, 0 none
  absorption: vec4f,
  plate: vec4f,       // linear
};
const FOCAL = 1.2;
const FLOOR = 6.15;
const IOR = 1.52;
const SHINE = 0.27;
const NEVER = 1e5;
@group(0) @binding(0) var<uniform> G: Globals;
@group(0) @binding(1) var<storage, read> slabs: array<Slab>;
@group(0) @binding(2) var<storage, read> pieces: array<Piece>;
@group(0) @binding(3) var smooth_: sampler;
@group(1) @binding(0) var behind: texture_2d<f32>;
// Where the pixel being drawn is in the picture.
var<private> here: vec2f;

fn linear(c: vec3f) -> vec3f { return pow(max(c, vec3f(0.0)), vec3f(2.2)); }
fn encoded(c: vec3f) -> vec3f { return pow(clamp(c, vec3f(0.0), vec3f(1.0)), vec3f(0.4545)); }
fn luminance(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }
fn smallest() -> f32 { return f32(textureNumLevels(behind)) - 1.0; }
fn picture(uv: vec2f, lod: f32) -> vec3f {
  return linear(textureSampleLevel(behind, smooth_, clamp(uv, vec2f(0.0), vec2f(1.0)), lod).rgb);
}

fn corner(p: vec2f, c: vec4f) -> f32 {
  return select(select(c.z, c.w, p.x >= 0.0), select(c.x, c.y, p.x >= 0.0), p.y >= 0.0);
}
fn profile(p: vec2f, b: vec2f, c: vec4f) -> f32 {
  let r = corner(p, c);
  let q = abs(p) - b + vec2f(r);
  return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - r;
}
fn solid(p: vec3f, b: vec3f, c: vec4f, bevel: f32) -> f32 {
  let s = vec2f(profile(p.xy, b.xy, c) + bevel, abs(p.z) - b.z + bevel);
  return length(max(s, vec2f(0.0))) + min(max(s.x, s.y), 0.0) - bevel;
}
fn solidNormal(p: vec3f, b: vec3f, c: vec4f, bevel: f32) -> vec3f {
  let r = corner(p.xy, c);
  let q = abs(p.xy) - b.xy + vec2f(r);
  var side = max(q, vec2f(0.0)) * sign(p.xy);
  if (dot(side, side) > 1e-8) { side = normalize(side); }
  else { side = select(vec2f(0.0, sign(p.y)), vec2f(sign(p.x), 0.0), q.x > q.y); }
  let s = vec2f(length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - r + bevel, abs(p.z) - b.z + bevel);
  var w = max(s, vec2f(0.0));
  if (dot(w, w) > 1e-8) { w = normalize(w); } else { w = select(vec2f(0.0, 1.0), vec2f(1.0, 0.0), s.x > s.y); }
  return normalize(vec3f(side * w.x, sign(p.z) * w.y) + vec3f(0.0, 0.0, 1e-9));
}
// How far along the ray a piece's surface is, and its normal there.
fn pieceHit(ro: vec3f, rd: vec3f, slab: u32, j: u32) -> vec4f {
  let P = pieces[j];
  let D = slabs[slab].depth;
  let b = vec3f(P.rect.zw, D.y);
  let bevel = P.shape.x;
  let p = ro - vec3f(P.rect.xy, D.x);
  let inv = 1.0 / select(rd, vec3f(1e-5), abs(rd) < vec3f(1e-5));
  let a = (-b - p) * inv;
  let c = (b - p) * inv;
  let lo = min(a, c);
  let hi = max(a, c);
  let h1 = max(lo.x, max(lo.y, lo.z));
  let h2 = min(hi.x, min(hi.y, hi.z));
  if (max(h1, 0.001) > h2) { return vec4f(NEVER, 0.0, 0.0, 0.0); }
  // Flat faces are met exactly; only bevels and rounded corners are marched.
  let inside = h1 < 0.001;
  if (!inside || solid(p, b, P.corners, bevel) < -0.00012) {
    let t = select(h1, h2, inside);
    let at = p + rd * t;
    if (abs(abs(at.z) - b.z) < 0.00003 && profile(at.xy, b.xy, P.corners) < -bevel - 0.00012) {
      return vec4f(t, 0.0, 0.0, sign(at.z));
    }
  }
  var t = max(h1, 0.001);
  for (var i = 0; i < 40; i++) {
    let v = p + rd * t;
    let d = abs(solid(v, b, P.corners, bevel));
    if (d < 0.00012) { return vec4f(t, solidNormal(v, b, P.corners, bevel)); }
    t += max(d, 0.00009);
    if (t > h2 + 0.001) { break; }
  }
  return vec4f(NEVER, 0.0, 0.0, 0.0);
}
fn within(p: vec2f, j: u32) -> f32 {
  let P = pieces[j];
  return profile(p - P.rect.xy, P.rect.zw, P.corners);
}
struct Hit { at: vec4f, piece: u32 };
fn slabHit(ro: vec3f, rd: vec3f, slab: u32) -> Hit {
  let first = u32(slabs[slab].depth.z);
  var best = Hit(vec4f(NEVER, 0.0, 0.0, 0.0), first);
  for (var j = first; j < first + u32(slabs[slab].depth.w); j++) {
    let h = pieceHit(ro, rd, slab, j);
    var nearer = h.x < best.at.x - 1e-4;
    // Where pieces overlap, as a shown tab does its panel, the one whose edge is further away, so
    // that no seam shows between them.
    if (!nearer && h.x < best.at.x + 1e-4 && h.x < NEVER) {
      let p = (ro + rd * h.x).xy;
      nearer = within(p, j) < within(p, best.piece);
    }
    if (nearer) { best = Hit(h, j); }
  }
  return best;
}

fn uvOf(p: vec3f) -> vec2f {
  let st = p.xy / p.z * FOCAL;
  return vec2f(st.x * G.view.y / G.view.x + 0.5, 0.5 - st.y);
}
// Glass has a cool cast, which a piece that doesn't reflect goes without.
fn cool(c: vec3f, on: f32) -> vec3f { return mix(vec3f(luminance(c)), c, on); }
// The light round about, from the colours near the pixel.
fn around(rd: vec3f) -> vec3f { return picture(here + vec2f(rd.x, -rd.y) * 0.05, smallest()); }
fn softLight(rd: vec3f, tinted: f32) -> vec3f {
  let sky = smoothstep(-0.25, 0.65, rd.y);
  let strip = pow(max(dot(rd, normalize(vec3f(-0.5, 0.75, -0.35))), 0.0), 14.0);
  return around(rd) * 0.52 + cool(vec3f(0.16, 0.22, 0.28) * (0.4 + sky * 0.8) + vec3f(0.72, 0.78, 0.83) * strip, tinted);
}
// What a polished edge mirrors: the light round about, and two lamps overhead, the right one fainter.
fn lamps(r: vec3f, tinted: f32) -> vec3f {
  let near = around(r);
  let across = smoothstep(-0.62, -0.57, r.x) * (1.0 - smoothstep(0.02, 0.07, r.x))
    + 0.6 * smoothstep(0.17, 0.22, r.x) * (1.0 - smoothstep(0.50, 0.55, r.x));
  let lamp = smoothstep(0.34, 0.40, r.y) * (1.0 - smoothstep(0.84, 0.98, r.y)) * across * step(r.z, 0.3);
  return mix(vec3f(dot(near, vec3f(0.333))), near, 0.75 * tinted) * (0.55 + 0.6 * smoothstep(-0.5, 0.7, r.y))
    + vec3f(1.9, 1.85, 1.78) * lamp;
}

// Where a ray lands: on the nearest slab under this one that it meets, else on the floor under them all.
fn landing(ro: vec3f, rd: vec3f, slab: u32) -> f32 {
  let dz = select(min(rd.z, -1e-4), max(rd.z, 1e-4), rd.z >= 0.0);
  for (var k = i32(slab) - 1; k >= 0; k--) {
    let r = slabs[k].rect;
    let D = slabs[k].depth;
    let t = (D.x - sign(dz) * D.y - ro.z) / dz;
    if (t > 0.0 && all(abs(ro.xy + rd.xy * t - r.xy) < r.zw)) { return t; }
  }
  return select(-1.0, (FLOOR - ro.z) / dz, rd.z > 0.001);
}
fn beyond(ro: vec3f, rd: vec3f, slab: u32, tinted: f32) -> vec3f {
  let t = landing(ro, rd, slab);
  let p = ro + rd * t;
  if (t <= 0.0 || p.z < 0.05) { return softLight(rd, tinted); }
  let uv = uvOf(p);
  // Far past the picture's edge there is only the light round about.
  let past = max(abs(uv.x - 0.5), abs(uv.y - 0.5)) - 0.5;
  if (past > 0.5) { return softLight(rd, tinted); }
  return picture(uv, 0.0);
}
// Through clear glass, its colours apart where it bends light most.
fn beyondClear(ro: vec3f, rd: vec3f, orig: vec3f, slab: u32, tinted: f32) -> vec3f {
  let t = landing(ro, rd, slab);
  let p = ro + rd * t;
  if (t <= 0.0 || p.z < 0.05) { return softLight(rd, tinted); }
  let limit = vec2f(0.65) / G.view.y;
  let shift = clamp((p.xy / p.z - orig.xy / orig.z) * FOCAL * 0.012, -limit, limit) * vec2f(G.view.y / G.view.x, -1.0);
  let uv = uvOf(p);
  return vec3f(picture(uv - shift, 0.0).x, picture(uv, 0.0).y, picture(uv + shift, 0.0).z);
}
// Frost scatters light, so each of its samples is a ray of its own that may meet another slab than
// the rest do: one choice for them all would leave the edge of a window behind the frost sharp. They
// also start apart, so that a window the glass lies right on is blurred too. A slab's edge is as
// soft to a sample as the samples are apart, or each would draw a faint edge of its own.
const SCATTERED = 12;
fn covers(p: vec2f, k: i32, soft: f32) -> f32 {
  let r = slabs[k].rect;
  let d = abs(p - r.xy) - r.zw;
  return 1.0 - smoothstep(-soft, soft, max(d.x, d.y));
}
fn scattered(i: i32, spread: f32) -> vec3f {
  let r = sqrt((f32(i) + 0.5) / f32(SCATTERED)) * spread * 1.1;
  let a = f32(i) * 2.39996323;
  return vec3f(cos(a), sin(a), 0.0) * r;
}
fn blurred(p: vec3f, radius: f32) -> vec3f {
  let shown = radius / max(p.z, 0.05) * FOCAL * G.size.y;
  return picture(uvOf(p), clamp(log2(max(shown * 0.45, 1.0)), 0.0, smallest()));
}
// How far what all the samples meet is, where no slab's edge is within their reach. Else -1.
fn meets(ro: vec3f, rd: vec3f, slab: u32, spread: f32) -> f32 {
  if (rd.z <= 0.05) { return -1.0; }
  for (var k = i32(slab) - 1; k >= 0; k--) {
    let D = slabs[k].depth;
    let t = (D.x - D.y - ro.z) / rd.z;
    if (t <= 0.0) { return -1.0; }
    let q = abs((ro + rd * t).xy - slabs[k].rect.xy) - slabs[k].rect.zw;
    let d = max(q.x, q.y);
    if (abs(d) < spread * (1.0 + 0.35 * t) * 1.6) { return -1.0; }
    if (d < 0.0) { return t; }
  }
  return (FLOOR - ro.z) / rd.z;
}
fn beyondFrost(ro: vec3f, rd: vec3f, slab: u32, spread: f32, tinted: f32) -> vec3f {
  let all_ = meets(ro, rd, slab, spread);
  var sum = vec3f(0.0);
  if (all_ > 0.0) {
    let wide = 1.0 + 0.35 * all_;
    for (var i = 0; i < SCATTERED; i++) {
      sum += blurred(ro + rd * all_ + scattered(i, spread) * wide, spread * wide);
    }
    return sum / f32(SCATTERED);
  }
  for (var i = 0; i < SCATTERED; i++) {
    let off = scattered(i, spread);
    let start = ro + off;
    let way = rd + off * 0.35;
    var left = 1.0;
    for (var k = i32(slab) - 1; k >= 0 && left > 0.01; k--) {
      let D = slabs[k].depth;
      let t = (D.x - sign(way.z) * D.y - start.z) / way.z;
      if (t <= 0.0) { continue; }
      let radius = spread * (1.0 + 0.35 * t);
      let p = start + way * t;
      let c = covers(p.xy, k, radius * 0.35);
      if (c > 0.0) { sum += left * c * blurred(p, radius); left *= 1.0 - c; }
    }
    if (left <= 0.01) { continue; }
    let t = (FLOOR - start.z) / way.z;
    if (rd.z <= 0.001 || t <= 0.0) { sum += left * softLight(way, tinted); continue; }
    sum += left * blurred(start + way * t, spread * (1.0 + 0.35 * t));
  }
  return sum / f32(SCATTERED);
}

fn fresnel(c: f32) -> f32 {
  let x = (1.0 - IOR) / (1.0 + IOR);
  return x * x + (1.0 - x * x) * pow(1.0 - clamp(c, 0.0, 1.0), 5.0);
}
// What is behind keeps its hue, made stronger, while its brightness is held to where text on the
// glass can be read. Nothing is laid over it, so colour comes through and black stays black.
fn stained(c: vec3f, stain: f32) -> vec3f {
  let light = luminance(c);
  if (stain > 0.0) {
    let held = stain * (1.0 - exp(-light * 1.15 / stain));
    return max(vec3f(held) + (c - vec3f(light)) * (held / max(light, 1e-4)) * 1.45, vec3f(0.0));
  }
  if (stain < 0.0) {
    let held = -stain + (0.90 + stain) * pow(clamp(light, 0.0, 1.0), 0.7);
    return clamp(vec3f(held) + (c - vec3f(light)) * min(1.9, 0.55 * held / max(light, 0.02)), vec3f(0.0), vec3f(1.0));
  }
  return c;
}

struct Traced { color: vec3f, hit: bool };
fn trace(dir: vec3f, slab: u32) -> Traced {
  var ro = vec3f(0.0);
  var rd = dir;
  var sum = vec3f(0.0);
  var left = vec3f(1.0);
  var frost = 0.0;
  var stain = 0.0;
  var tinted = 1.0;
  for (var layer = 0; layer < 4; layer++) {
    let h = slabHit(ro, rd, slab);
    if (h.at.x >= NEVER) { if (layer == 0) { return Traced(vec3f(0.0), false); } break; }
    let P = pieces[h.piece];
    let n = h.at.yzw;
    let p = ro + rd * h.at.x;
    tinted = P.shape.w;
    // A plate keeps its own colour: nothing is reflected over it.
    if (P.shape.z > 0.5 && abs(n.z) > 0.9999 && within(p.xy, h.piece) < -P.shape.x) {
      return Traced(sum + left * P.plate.rgb, true);
    }
    let fr = fresnel(-dot(rd, n));
    let edge = clamp(1.0 - abs(n.z), 0.0, 1.0);
    // Seen straight on, a face that doesn't reflect keeps black black.
    let shine = select(smoothstep(0.02, 0.35, edge), 1.0, P.shape.w > 0.5);
    sum += left * fr * shine * beyond(p + n * 0.003, reflect(rd, n), slab, tinted)
      * mix(vec3f(1.0), P.edge.rgb, clamp(pow(edge, 0.6) * 0.87, 0.0, 0.95));
    // A polished edge: bright where it faces a lamp, so the light slides along it as a window moves.
    if (layer == 0 && edge > 0.001) {
      let polished = smoothstep(0.0, 0.12, edge) * SHINE;
      sum += left * polished * lamps(reflect(rd, n), tinted) * 1.05;
      left *= 1.0 - 0.55 * polished;
    }
    left *= 1.0 - fr;
    if (max(left.r, max(left.g, left.b)) < 0.0005) { return Traced(sum, true); }
    sum += left * P.glow.rgb;
    if (layer == 0) { stain = P.edge.w; }
    rd = normalize(refract(rd, n, 1.0 / IOR));
    ro = p + rd * 0.00055;
    var escaped = false;
    for (var i = 0; i < 4; i++) {
      let ex = pieceHit(ro, rd, slab, h.piece);
      if (ex.x >= NEVER) { break; }
      let e = ro + rd * ex.x;
      left *= exp(-P.absorption.rgb * (ex.x + 1.35 * (edge + clamp(1.0 - abs(ex.w), 0.0, 1.0))));
      // The front of a plate, seen from inside the glass.
      if (P.shape.z > 0.5 && ex.w < -0.9999 && within(e.xy, h.piece) < -P.shape.x) {
        return Traced(sum + left * P.plate.rgb, true);
      }
      let out = refract(rd, -ex.yzw, IOR);
      if (dot(out, out) > 1e-5) {
        let back = fresnel(dot(rd, ex.yzw));
        let shines = select(smoothstep(0.02, 0.35, 1.0 - abs(ex.w)), 1.0, P.shape.w > 0.5);
        sum += left * back * shines * beyond(e + ex.yzw * 0.003, reflect(rd, -ex.yzw), slab, tinted);
        left *= 1.0 - back;
        rd = normalize(out);
        ro = e + rd * 0.00065;
        if (abs(ex.w) > 0.85 && rd.z * ex.w > 0.0) { frost = max(frost, P.glow.w); }
        escaped = true;
        break;
      }
      rd = normalize(reflect(rd, -ex.yzw));
      ro = e + rd * 0.00065;
    }
    if (!escaped) { return Traced(sum + left * softLight(rd, tinted) * cool(vec3f(0.57, 0.78, 0.95), tinted), true); }
  }
  if (frost > 0.0) { return Traced(sum + left * stained(beyondFrost(ro, rd, slab, frost, tinted), stain), true); }
  return Traced(sum + left * stained(beyondClear(ro, rd, dir, slab, tinted), stain), true);
}
// Whether one ray will do: flat glass, clear of any edge the pixel could show.
fn plain(rd: vec3f, slab: u32) -> bool {
  let h = slabHit(vec3f(0.0), rd, slab);
  if (h.at.x >= NEVER || abs(h.at.w) < 0.9999) { return false; }
  let shape = pieces[h.piece].shape;
  let pixel = h.at.x / (FOCAL * G.size.y);
  let edge = within((rd * h.at.x).xy, h.piece);
  if (shape.z > 0.5) { return edge < -shape.x - shape.y - pixel * 1.45; }
  let s = length(rd.xy) / IOR;
  return edge < -shape.x * 2.0 - 2.0 * slabs[slab].depth.y * s / sqrt(1.0 - s * s) - pixel * 1.5;
}

struct Vertex { @builtin(position) at: vec4f, @location(0) @interpolate(flat) which: u32 };
@vertex fn cover(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Vertex {
  let xy = array<vec2f, 3>(vec2f(-1.0, -1.0), vec2f(3.0, -1.0), vec2f(-1.0, 3.0));
  return Vertex(vec4f(xy[v], 0.5, 1.0), i);
}
// The flat inside of a plate, clear of its corners, which no ray goes through.
@vertex fn plate(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Vertex {
  let P = pieces[i];
  let z = P.plate.w;
  let inset = P.shape.x + max(2.5 * P.shape.y, 3.0 * z / (FOCAL * G.size.y));
  let low = P.rect.xy - P.rect.zw + vec2f(inset, inset + max(P.corners.z, P.corners.w));
  let high = max(P.rect.xy + P.rect.zw - vec2f(inset, inset + max(P.corners.x, P.corners.y)), low);
  let p = vec2f(select(low.x, high.x, (v & 1u) == 1u), select(low.y, high.y, v > 1u)) / z * FOCAL * 2.0;
  return Vertex(vec4f(p.x * G.view.y / G.view.x, p.y, 0.0, 1.0), i);
}
@fragment fn plateFragment(in: Vertex) -> @location(0) vec4f {
  return vec4f(encoded(pieces[in.which].plate.rgb), 1.0);
}
fn ray(at: vec2f) -> vec3f {
  let uv = at / G.size.xy;
  return normalize(vec3f((uv.x - 0.5) * G.view.x / G.view.y, 0.5 - uv.y, FOCAL));
}
@fragment fn glassFragment(in: Vertex) -> @location(0) vec4f {
  let texel = textureLoad(behind, vec2i(in.at.xy), 0);
  let under = linear(texel.rgb);
  here = in.at.xy / G.size.xy;
  var count = u32(G.view.w);
  if (plain(ray(in.at.xy), in.which)) { count = 1u; }
  var sum = vec3f(0.0);
  var low = vec3f(9.0);
  var high = vec3f(-9.0);
  var taken = 0.0;
  var met = 0.0;
  for (var s = 0u; s < count; s++) {
    var j = vec2f(fract(f32(s) * 0.754877666 + 0.5), fract(f32(s) * 0.569840296 + 0.5)) - vec2f(0.5);
    if (count == 1u) { j = vec2f(0.0); }
    let one = trace(ray(in.at.xy + j), in.which);
    let seen = select(under, one.color, one.hit);
    sum += seen;
    taken += 1.0;
    met += select(0.0, 1.0, one.hit);
    // Three samples that agree speak for the rest.
    let shown = encoded(seen);
    low = min(low, shown);
    high = max(high, shown);
    if (s == 2u && all(high - low < vec3f(0.035))) { break; }
  }
  if (met == 0.0) { discard; }
  return vec4f(encoded(sum / taken), mix(texel.a, 1.0, met / taken));
}
@fragment fn shrinkFragment(in: Vertex) -> @location(0) vec4f {
  let px = 1.0 / vec2f(textureDimensions(behind));
  let at = in.at.xy * 2.0 * px;
  return (textureSampleLevel(behind, smooth_, at - px, 0.0) + textureSampleLevel(behind, smooth_, at + px, 0.0)
    + textureSampleLevel(behind, smooth_, at + px * vec2f(1.0, -1.0), 0.0)
    + textureSampleLevel(behind, smooth_, at + px * vec2f(-1.0, 1.0), 0.0)) * 0.25;
}
@fragment fn clearFragment() -> @location(0) vec4f { return vec4f(0.0); }
