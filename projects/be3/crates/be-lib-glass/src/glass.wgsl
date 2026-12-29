// Slabs of glass over a picture of what is behind them, after github.com/pfgithub/glassui. A slab
// is cut into pieces: opaque plates that content lies on, and clear or frosted glass. Lengths are
// in units of the glass's own space: the eye is at the origin looking down +z, and a display's
// height is 1 at distance FOCAL.
struct Globals {
  size: vec4f,   // the picture's width and height in points, then in pixels
  reach: vec4f,  // how far from the pixel it draws glass reads, the blurriest copy it reads, how far
                 // light goes on sideways, in pixels
};
// The slabs, bottom first, and then the parts of them that are drawn: each is its slab with the pieces
// near it alone, all that a ray there may meet.
struct Slab {
  rect: vec4f,   // centre and half size
  depth: vec4f,  // middle z, half thickness, first piece, pieces
  soft: vec4f,   // the frost `soft` is of, 0 none; how far that scatters light on the floor, and how far
                 // from the pixel it draws glass reads it, in pixels; how many slabs are under it
  scatter: vec4f, // how wide its frost scatters light at its face, and how much wider with distance;
                  // whether it is but the edge of a page, which slabs over it take for the page
};
struct Piece {
  rect: vec4f,        // centre and half size
  corners: vec4f,     // top left, top right, bottom left, bottom right
  shape: vec4f,       // bevel, one pixel, whether a plate, whether its face reflects
  glow: vec4f,        // its light; frost
  edge: vec4f,        // its edges' colour; stain: over 0 at most, under 0 at least, 0 none
  absorption: vec4f,  // and how much of its edges' colour they have
  passes: vec4f,      // what it lets through of each colour, however thick
  outline: vec4f,     // what is left of each colour at its rim, and less so along its sides
  around: vec4f,      // the light round about, linear
  plate: vec4f,       // linear
};
const FOCAL = 1.2;
const FLOOR = 6.15;
const IOR = 1.52;
const SHINE = 0.27;
const NEVER = 1e5;
// The most rays a pixel takes.
const RAYS = 6u;
@group(0) @binding(0) var<uniform> G: Globals;
@group(0) @binding(1) var<storage, read> slabs: array<Slab>;
@group(0) @binding(2) var<storage, read> pieces: array<Piece>;
@group(0) @binding(3) var smooth_: sampler;
@group(1) @binding(0) var behind: texture_2d<f32>;
// What is behind a slab as its frost shows it, one pixel of it for `SOFT` by `SOFT` of the picture.
@group(2) @binding(0) var soft: texture_2d<f32>;
const SOFT = 4.0;
// The pixel being drawn, and how far from it is read.
var<private> here: vec2f;
var<private> reads: f32;

fn linear(c: vec3f) -> vec3f { return pow(max(c, vec3f(0.0)), vec3f(2.2)); }
fn encoded(c: vec3f) -> vec3f { return pow(clamp(c, vec3f(0.0), vec3f(1.0)), vec3f(0.4545)); }
fn luminance(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }
// Whether `p` is further from the pixel than glass reads. Nothing shown may depend on what is there,
// not even on whether a slab is, since the pixel is not drawn again when that changes.
fn far(p: vec2f) -> bool { return any(abs(p - here) > vec2f(reads)); }
// What is behind at the pixel `p`, or as near it as glass reads. The copy may be larger than the
// picture, and holds nothing past its edges.
fn picture(p: vec2f, lod: f32) -> vec3f {
  let level = clamp(lod, 0.0, G.reach.y);
  let near = clamp(p, here - reads, here + reads);
  let last = max(G.size.zw - 0.5 * exp2(ceil(level)), vec2f(0.5));
  let at = clamp(near, vec2f(0.0), last) / vec2f(textureDimensions(behind));
  return linear(textureSampleLevel(behind, smooth_, at, level).rgb);
}

// Which of the corners `p` is nearest, as the signs of where it is from the middle: a corner larger
// than half a side goes on past the middle of it.
fn quarter(p: vec2f, b: vec2f, c: vec4f) -> vec2f {
  let row = select(c.zw, c.xy, p.y >= 0.0);
  let column = select(c.xz, c.yw, p.x >= 0.0);
  let x = max(row.x - b.x, 0.0) + min(b.x - row.y, 0.0);
  let y = max(column.y - b.y, 0.0) + min(b.y - column.x, 0.0);
  return select(vec2f(-1.0), vec2f(1.0), p >= vec2f(x, y));
}
fn corner(at: vec2f, c: vec4f) -> f32 {
  return select(select(c.z, c.w, at.x > 0.0), select(c.x, c.y, at.x > 0.0), at.y > 0.0);
}
fn profile(p: vec2f, b: vec2f, c: vec4f) -> f32 {
  let at = quarter(p, b, c);
  let r = corner(at, c);
  let q = p * at - b + vec2f(r);
  return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - r;
}
fn solid(p: vec3f, b: vec3f, c: vec4f, bevel: f32) -> f32 {
  let s = vec2f(profile(p.xy, b.xy, c) + bevel, abs(p.z) - b.z + bevel);
  return length(max(s, vec2f(0.0))) + min(max(s.x, s.y), 0.0) - bevel;
}
fn solidNormal(p: vec3f, b: vec3f, c: vec4f, bevel: f32) -> vec3f {
  let at = quarter(p.xy, b.xy, c);
  let r = corner(at, c);
  let q = p.xy * at - b.xy + vec2f(r);
  var side = max(q, vec2f(0.0)) * at;
  if (dot(side, side) > 1e-8) { side = normalize(side); }
  else { side = select(vec2f(0.0, at.y), vec2f(at.x, 0.0), q.x > q.y); }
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

// The pixel `p` is seen at.
fn pixelOf(p: vec3f) -> vec2f {
  return 0.5 * G.size.zw + vec2f(p.x, -p.y) / p.z * FOCAL * G.size.w;
}
// Glass has a cool cast, which a piece that doesn't reflect goes without.
fn cool(c: vec3f, on: f32) -> vec3f { return mix(vec3f(luminance(c)), c, on); }
// The light round about the piece being looked at.
var<private> around: vec3f;
// What is left of each colour where the ray met the glass first.
var<private> outline: vec3f;
fn softLight(rd: vec3f, tinted: f32) -> vec3f {
  let sky = smoothstep(-0.25, 0.65, rd.y);
  let strip = pow(max(dot(rd, normalize(vec3f(-0.5, 0.75, -0.35))), 0.0), 14.0);
  return around * 0.52 + cool(vec3f(0.16, 0.22, 0.28) * (0.4 + sky * 0.8) + vec3f(0.72, 0.78, 0.83) * strip, tinted);
}
// What a polished edge mirrors: the light round about, and two lamps overhead, the right one fainter.
fn lamps(r: vec3f, tinted: f32) -> vec3f {
  let across = smoothstep(-0.62, -0.57, r.x) * (1.0 - smoothstep(0.02, 0.07, r.x))
    + 0.6 * smoothstep(0.17, 0.22, r.x) * (1.0 - smoothstep(0.50, 0.55, r.x));
  let lamp = smoothstep(0.34, 0.40, r.y) * (1.0 - smoothstep(0.84, 0.98, r.y)) * across * step(r.z, 0.3);
  return mix(vec3f(dot(around, vec3f(0.333))), around, 0.75 * tinted) * (0.55 + 0.6 * smoothstep(-0.5, 0.7, r.y))
    + vec3f(1.9, 1.85, 1.78) * lamp;
}

// Where a ray lands: on the nearest slab under this one that it meets, else on the floor under them all.
fn landing(ro: vec3f, rd: vec3f, slab: u32) -> f32 {
  let dz = select(min(rd.z, -1e-4), max(rd.z, 1e-4), rd.z >= 0.0);
  for (var k = i32(slabs[slab].soft.w) - 1; k >= 0; k--) {
    if (slabs[k].scatter.z > 0.5) { continue; }
    let r = slabs[k].rect;
    let D = slabs[k].depth;
    let t = (D.x - sign(dz) * D.y - ro.z) / dz;
    let p = ro + rd * t;
    if (t > 0.0 && (all(abs(p.xy - r.xy) < r.zw) || p.z < 0.05 || far(pixelOf(p)))) { return t; }
  }
  return select(-1.0, (FLOOR - ro.z) / dz, rd.z > 0.001);
}
// What a face mirrors.
fn beyond(ro: vec3f, rd: vec3f, slab: u32, tinted: f32) -> vec3f {
  let t = landing(ro, rd, slab);
  let p = ro + rd * t;
  if (t <= 0.0 || p.z < 0.05) { return softLight(rd, tinted); }
  let at = pixelOf(p);
  // Far past the picture's edge there is only the light round about.
  if (any(abs(at - 0.5 * G.size.zw) > G.size.zw)) { return softLight(rd, tinted); }
  return picture(at, 0.0);
}
// Through clear glass, its colours apart where it bends light most.
fn beyondClear(ro: vec3f, rd: vec3f, orig: vec3f, slab: u32, tinted: f32) -> vec3f {
  let t = landing(ro, rd, slab);
  let p = ro + rd * t;
  if (t <= 0.0 || p.z < 0.05) { return softLight(rd, tinted); }
  let limit = vec2f(0.65) * G.size.w / G.size.y;
  let at = pixelOf(p);
  let shift = clamp((at - pixelOf(orig)) * 0.012, -limit, limit);
  return vec3f(picture(at - shift, 0.0).x, picture(at, 0.0).y, picture(at + shift, 0.0).z);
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
  let shown = radius / max(p.z, 0.05) * FOCAL * G.size.w;
  return picture(pixelOf(p), log2(max(shown * 0.45, 1.0)));
}
// How far apart the samples are this far along, of what they are at the slab's face.
fn wide(t: f32, slab: u32) -> f32 { return slabs[slab].scatter.x + slabs[slab].scatter.y * t; }
// How far what all the samples meet is, where no slab's edge is within their reach. Else -1.
fn meets(ro: vec3f, rd: vec3f, slab: u32, spread: f32) -> f32 {
  if (rd.z <= 0.05) { return -1.0; }
  for (var k = i32(slabs[slab].soft.w) - 1; k >= 0; k--) {
    if (slabs[k].scatter.z > 0.5) { continue; }
    let D = slabs[k].depth;
    let t = (D.x - D.y - ro.z) / rd.z;
    if (t <= 0.0) { return -1.0; }
    let p = ro + rd * t;
    if (p.z < 0.05 || far(pixelOf(p))) { return -1.0; }
    let q = abs(p.xy - slabs[k].rect.xy) - slabs[k].rect.zw;
    let d = max(q.x, q.y);
    if (abs(d) < spread * wide(t, slab) * 1.6) { return -1.0; }
    if (d < 0.0) { return t; }
  }
  return (FLOOR - ro.z) / rd.z;
}
// What all of the samples show together around `at`, read at once, where the slab has that.
fn softly(at: vec2f, slab: u32, spread: f32) -> vec4f {
  let S = slabs[slab].soft;
  if (S.x != spread || any(abs(at - here) > vec2f(S.z - SOFT))) { return vec4f(0.0); }
  let last = (ceil(G.size.zw / SOFT) - 0.5) * SOFT;
  let read = clamp(at, vec2f(0.0), last) / SOFT / vec2f(textureDimensions(soft));
  return vec4f(linear(textureSampleLevel(soft, smooth_, read, 0.0).rgb), 1.0);
}
fn beyondFrost(ro: vec3f, rd: vec3f, slab: u32, spread: f32, tinted: f32) -> vec3f {
  let all_ = meets(ro, rd, slab, spread);
  var sum = vec3f(0.0);
  if (all_ > 0.0) {
    let once = softly(pixelOf(ro + rd * all_), slab, spread);
    if (once.a > 0.0) { return once.rgb; }
    let wide_ = wide(all_, slab);
    for (var i = 0; i < SCATTERED; i++) {
      sum += blurred(ro + rd * all_ + scattered(i, spread) * wide_, spread * wide_);
    }
    return sum / f32(SCATTERED);
  }
  for (var i = 0; i < SCATTERED; i++) {
    let off = scattered(i, spread);
    let start = ro + off * slabs[slab].scatter.x;
    let way = rd + off * slabs[slab].scatter.y;
    var left = 1.0;
    for (var k = i32(slabs[slab].soft.w) - 1; k >= 0 && left > 0.01; k--) {
      if (slabs[k].scatter.z > 0.5) { continue; }
      let D = slabs[k].depth;
      let t = (D.x - sign(way.z) * D.y - start.z) / way.z;
      if (t <= 0.0) { continue; }
      let radius = spread * wide(t, slab);
      let p = start + way * t;
      let c = select(covers(p.xy, k, radius * 0.35), 1.0, p.z < 0.05 || far(pixelOf(p)));
      if (c > 0.0) { sum += left * c * blurred(p, radius); left *= 1.0 - c; }
    }
    if (left <= 0.01) { continue; }
    let t = (FLOOR - start.z) / way.z;
    if (rd.z <= 0.001 || t <= 0.0) { sum += left * softLight(way, tinted); continue; }
    sum += left * blurred(start + way * t, spread * wide(t, slab));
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
    let held = -stain + (0.98 + stain) * pow(clamp(light, 0.0, 1.0), 0.7);
    return clamp(vec3f(held) + (c - vec3f(light)) * min(1.9, 0.55 * held / max(light, 0.02)), vec3f(0.0), vec3f(1.0));
  }
  return c;
}

struct Traced { color: vec3f, hit: bool };
// Whether the flat of a plate is there, a little of its bevel's end too: a ray that meets where the two
// meet would otherwise go either way from pixel to pixel.
fn inPlate(at: vec2f, piece: u32) -> bool { return within(at, piece) < pieces[piece].shape.x * -0.98; }
fn trace(dir: vec3f, slab: u32) -> Traced {
  var ro = vec3f(0.0);
  var rd = dir;
  var sum = vec3f(0.0);
  var left = vec3f(1.0);
  var stain = 0.0;
  var tinted = 1.0;
  var entry = vec2f(0.0);
  for (var layer = 0; layer < 4; layer++) {
    let h = slabHit(ro, rd, slab);
    if (h.at.x >= NEVER) { if (layer == 0) { return Traced(vec3f(0.0), false); } break; }
    let P = pieces[h.piece];
    let n = h.at.yzw;
    let p = ro + rd * h.at.x;
    if (layer == 0) {
      entry = p.xy;
      // Strongest at the rim of the face, it clears along the side, where the page is seen through it.
      let D = slabs[slab].depth;
      let along = clamp((p.z - D.x + D.y - P.shape.x) / (2.0 * D.y - P.shape.x), 0.0, 1.0);
      let strength = smoothstep(0.02, 0.45, 1.0 - abs(n.z)) * (1.0 - sqrt(along));
      outline = mix(vec3f(1.0), P.outline.rgb, strength);
    }
    // Light that leaves one piece's side goes into another beside it, but no further along.
    if (any(abs(p.xy - entry) > vec2f(G.reach.z * P.shape.y))) { break; }
    tinted = P.shape.w;
    around = P.around.rgb;
    // A plate keeps its own colour: nothing is reflected over it.
    if (P.shape.z > 0.5 && abs(n.z) > 0.9999 && inPlate(p.xy, h.piece)) {
      return Traced(sum + left * P.plate.rgb, true);
    }
    let fr = fresnel(-dot(rd, n));
    let edge = clamp(1.0 - abs(n.z), 0.0, 1.0);
    // Seen straight on, a face that doesn't reflect keeps black black.
    let shine = select(smoothstep(0.02, 0.35, edge), 1.0, P.shape.w > 0.5);
    sum += left * fr * shine * beyond(p + n * 0.003, reflect(rd, n), slab, tinted)
      * mix(vec3f(1.0), P.edge.rgb, clamp(pow(edge, 0.6) * P.absorption.w, 0.0, 0.95));
    // A polished edge: bright where it faces a lamp, so the light slides along it as a window moves.
    if (layer == 0 && edge > 0.001) {
      let polished = smoothstep(0.0, 0.12, edge) * SHINE;
      sum += left * polished * lamps(reflect(rd, n), tinted) * 1.05;
      left *= 1.0 - 0.55 * polished;
    }
    left *= 1.0 - fr;
    if (max(left.r, max(left.g, left.b)) < 0.0005) { return Traced(sum, true); }
    sum += left * P.glow.rgb;
    left *= P.passes.rgb;
    if (layer == 0) { stain = P.edge.w; }
    // Frost scatters light whichever face it comes in by, so each shows what is straight behind it,
    // as the flat of the glass beside it does. Its underside mirrors the light above.
    if (P.glow.w > 0.0) {
      let back = fresnel(abs(refract(rd, n, 1.0 / IOR).z));
      left *= exp(-P.absorption.rgb * (2.0 * slabs[slab].depth.y + 1.35 * edge));
      sum += left * back * shine * softLight(vec3f(rd.xy, -rd.z), tinted);
      left *= 1.0 - back;
      return Traced(sum + left * stained(beyondFrost(p, rd, slab, P.glow.w, tinted), stain), true);
    }
    rd = normalize(refract(rd, n, 1.0 / IOR));
    ro = p + rd * 0.00055;
    var escaped = false;
    for (var i = 0; i < 4; i++) {
      let ex = pieceHit(ro, rd, slab, h.piece);
      if (ex.x >= NEVER) { break; }
      let e = ro + rd * ex.x;
      left *= exp(-P.absorption.rgb * (ex.x + 1.35 * (edge + clamp(1.0 - abs(ex.w), 0.0, 1.0))));
      // The front of a plate, seen from inside the glass.
      if (P.shape.z > 0.5 && ex.w < -0.9999 && inPlate(e.xy, h.piece)) {
        return Traced(sum + left * P.plate.rgb, true);
      }
      let out = refract(rd, -ex.yzw, IOR);
      if (dot(out, out) > 1e-5) {
        let back = fresnel(dot(rd, ex.yzw));
        let aside = smoothstep(0.02, 0.35, 1.0 - abs(ex.w));
        let shines = select(aside, 1.0, P.shape.w > 0.5);
        sum += left * back * shines * beyond(e + ex.yzw * 0.003, reflect(rd, -ex.yzw), slab, tinted);
        left *= 1.0 - back;
        rd = normalize(out);
        ro = e + rd * 0.00065;
        escaped = true;
        break;
      }
      rd = normalize(reflect(rd, -ex.yzw));
      ro = e + rd * 0.00065;
    }
    if (!escaped) { return Traced(sum + left * softLight(rd, tinted) * cool(vec3f(0.57, 0.78, 0.95), tinted), true); }
  }
  return Traced(sum + left * stained(beyondClear(ro, rd, dir, slab, tinted), stain), true);
}
// Whether one ray will do: flat glass, clear of any edge the pixel could show.
fn plain(rd: vec3f, slab: u32) -> bool {
  let h = slabHit(vec3f(0.0), rd, slab);
  if (h.at.x >= NEVER || abs(h.at.w) < 0.9999) { return false; }
  let shape = pieces[h.piece].shape;
  let pixel = h.at.x / (FOCAL * G.size.w);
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
// The flat inside of a plate, which no ray goes through.
@fragment fn plateFragment(in: Vertex) -> @location(0) vec4f {
  return vec4f(encoded(pieces[in.which].plate.rgb), 1.0);
}
fn ray(at: vec2f) -> vec3f {
  let off = at / G.size.w - 0.5 * vec2f(G.size.z / G.size.w, 1.0);
  return normalize(vec3f(off.x, -off.y, FOCAL));
}
@fragment fn glassFragment(in: Vertex) -> @location(0) vec4f {
  let texel = textureLoad(behind, vec2i(in.at.xy), 0);
  let under = linear(texel.rgb);
  here = in.at.xy;
  reads = G.reach.x;
  var count = RAYS;
  if (plain(ray(in.at.xy), in.which)) { count = 1u; }
  var sum = vec3f(0.0);
  var low = vec3f(9.0);
  var high = vec3f(-9.0);
  var taken = 0.0;
  var met = 0.0;
  for (var s = 0u; s < count; s++) {
    var j = vec2f(fract(f32(s) * 0.754877666 + 0.5), fract(f32(s) * 0.569840296 + 0.5)) - vec2f(0.5);
    if (count == 1u) { j = vec2f(0.0); }
    let rd = ray(in.at.xy + j);
    let one = trace(rd, in.which);
    var seen = select(under, one.color, one.hit);
    // A highlight is brighter than white, and would hide the outline.
    if (one.hit && any(outline < vec3f(1.0))) { seen = min(seen, vec3f(1.0)) * outline; }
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
// Halves the copy of what is behind that `which` halvings made, within the picture.
@fragment fn shrinkFragment(in: Vertex) -> @location(0) vec4f {
  let size = vec2f(textureDimensions(behind));
  let last = ceil(G.size.zw / exp2(f32(in.which))) - 0.5;
  var sum = vec4f(0.0);
  for (var i = 0u; i < 4u; i++) {
    let tap = in.at.xy * 2.0 + vec2f(select(-1.0, 1.0, (i & 1u) == 1u), select(-1.0, 1.0, i > 1u));
    sum += textureSampleLevel(behind, smooth_, min(tap, last) / size, 0.0);
  }
  return sum * 0.25;
}
// What the frost of slab `which` shows of what is behind around a pixel, all its samples meeting that
// on one plane.
@fragment fn softFragment(in: Vertex) -> @location(0) vec4f {
  let S = slabs[in.which].soft;
  here = in.at.xy * SOFT;
  // No further than the pixels that read this may.
  reads = G.reach.x - S.z;
  let level = log2(max(S.y * 0.45, 1.0));
  var sum = vec3f(0.0);
  for (var i = 0; i < SCATTERED; i++) {
    sum += picture(here + scattered(i, S.y).xy * vec2f(1.0, -1.0), level);
  }
  return vec4f(encoded(sum / f32(SCATTERED)), 1.0);
}
@fragment fn clearFragment() -> @location(0) vec4f { return vec4f(0.0); }
