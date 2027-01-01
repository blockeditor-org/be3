// Geometry kit: a growable mesher, a transform stack in quarter turns, colliders, light rooms and signs.
// The page, the checks and the simulation of a day all start from here: `game` is what the scripts keep for one another, MAT what things are drawn with.
const game = window.game = { done: 0, time: 0, job: null }, MAT = {};
/** Metres in a window bay, metres to a floor, and how far the line runs over a platform's own ground. */
const M = 2.74, FH = 4, HALF = 87;
const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), lerp = (a, b, t) => a + (b - a) * t;
/** What a floor is called: G on the ground, B1 below it, R for the roof. */
const flo = (f, b) => b.cage ? f ? String(f) : 'G' : f === b.g ? 'G' : f === b.hi ? attic(b) ? 'A' : 'R' : f < b.g ? 'B' + (b.g - f) : String(f - b.g);
const SCREENS = []; // {k, ...} placed while the city is built, turned into meshes at boot
const putScreen = (k, x, y, z, w, h, o) => TRYING || SCREENS.push({ ...o, k, x: wx(x, z), y: T.y + y, z: wz(x, z), r: T.r, w, h });
const rng = s => { const f = () => { s |= 0; s = s + 0x6D2B79F5 | 0; let t = Math.imul(s ^ s >>> 15, 1 | s); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; }; f.get = () => s; f.set = v => { s = v; }; return f; };
const COS = [1, 0, -1, 0], SIN = [0, 1, 0, -1], HPI = Math.PI / 2;
/** A frame is a placed, rotated local space: world = (x,z) + R(a)*local. Buildings and bridges each have one. */
/** Browsers do not agree on the last digits of a sine, and rooms are furnished by rules that a last digit can tip. */
const cos9 = a => Math.round(Math.cos(a) * 1e9) / 1e9, sin9 = a => Math.round(Math.sin(a) * 1e9) / 1e9, tan9 = a => Math.round(Math.tan(a) * 1e9) / 1e9, pow9 = (a, k) => Math.round(Math.pow(a, k) * 1e9) / 1e9;
const mkFrame = (x, z, a) => ({ x, z, a, c: cos9(a), s: sin9(a) }), F_WORLD = mkFrame(0, 0, 0);
const toW = (F, x, z) => [F.x + x * F.c + z * F.s, F.z - x * F.s + z * F.c], toL = (F, x, z) => { const u = x - F.x, v = z - F.z; return [u * F.c - v * F.s, u * F.s + v * F.c]; };
/** Everything that is built knows what it is called: named(...) wraps a builder, piece(...) names a few lines. The outermost name counts as the object; the mesher notes where each one begins, which is what pointing at things and the overlap checks go by. */
let TAG = '', TAGN = 0, TAGK = 0, TAGC = 0;
const piece = (k, fn) => { const t = TAG, n = TAGN, q = TAGK; TAGK = ++TAGC; if (!t) TAGN = TAGK; TAG = t ? t + ', ' + k : k; const r = fn(); TAG = t; TAGN = n; TAGK = q; return r; }, NAMED = new Set(), BUILT = new Set(), /* what has a name, and what of it really stands somewhere */ named = (k, fn) => { NAMED.add(k); return (...a) => { if (!TRYING) BUILT.add(k); return piece(k, () => fn(...a)); }; };
class Mesher {
  constructor(cap = 4096) { this.marks = []; this.mk = -1; this.cap = cap; this.nv = 0; this.ni = 0; this.p = new Float32Array(cap * 3); this.n = new Int8Array(cap * 4); this.c = new Uint8Array(cap * 4); this.r = new Float32Array(cap); this.i = new Uint32Array(cap * 2); }
  room(v, i) {
    if (this.mk !== TAGK) { this.mk = TAGK; this.marks.push(this.ni, TAGN, TAG); }
    if (this.nv + v > this.cap) { this.cap = Math.max(this.cap * 2, this.nv + v); for (const [k, m] of [['p', 3], ['n', 4], ['c', 4], ['r', 1]]) { const o = this[k]; this[k] = new o.constructor(this.cap * m); this[k].set(o); } }
    if (this.ni + i > this.i.length) { const o = this.i; this.i = new Uint32Array(Math.max(o.length * 2, this.ni + i)); this.i.set(o); }
  }
  v(x, y, z, nx, ny, nz, c, m, r) {
    const k = this.nv++; this.p[k * 3] = x; this.p[k * 3 + 1] = y; this.p[k * 3 + 2] = z;
    this.n[k * 4] = nx * 127; this.n[k * 4 + 1] = ny * 127; this.n[k * 4 + 2] = nz * 127; const w = this.sway; this.n[k * 4 + 3] = w ? clamp((w[0] - y) / w[1], 0, 1) * w[2] : 0; /* how far the wind moves it: see hanging() below */
    this.c[k * 4] = c >> 16; this.c[k * 4 + 1] = c >> 8 & 255; this.c[k * 4 + 2] = c & 255; this.c[k * 4 + 3] = m; this.r[k] = r; return k;
  }
  q(a, b, c, d) { const i = this.i, n = this.ni; i[n] = a; i[n + 1] = b; i[n + 2] = c; i[n + 3] = a; i[n + 4] = c; i[n + 5] = d; this.ni += 6; }
  geo() {
    const g = new THREE.BufferGeometry(), A = THREE.BufferAttribute, n = this.nv;
    g.setAttribute('position', new A(this.p.slice(0, n * 3), 3)); g.setAttribute('anrm', new A(this.n.slice(0, n * 4), 4, true));
    g.setAttribute('acol', new A(this.c.slice(0, n * 4), 4, true)); g.setAttribute('room', new A(this.r.slice(0, n), 1));
    g.setIndex(new A(n < 65536 ? new Uint16Array(this.i.subarray(0, this.ni)) : this.i.slice(0, this.ni), 1)); g.computeBoundingSphere(); g.userData.marks = this.marks; return g;
  }
  reset() { this.nv = this.ni = 0; this.marks = []; this.mk = -1; return this; }
}
/** Stands in for a mesher when only the plan of a room is wanted: who can sit, sleep or work where. */
const DRY = { dry: 1, nv: 0, ni: 0, i: new Uint32Array(1), room() { }, v() { return 0; }, q() { }, reset() { return this; } };
let G = null, C = null, S = null, R = 0, CH = null, T = { r: 0, c: 1, s: 0, x: 0, y: 0, z: 0 }, FR = F_WORLD;
const wx = (x, z) => T.x + x * T.c + z * T.s, wz = (x, z) => T.z - x * T.s + z * T.c;
/** Nested transform; r is in quarter turns and may be fractional. */
function at(x, y, z, r, fn) { const o = T; let q = o.r + r; const w = Math.round(q); if (Math.abs(q - w) < 1e-6) q = w & 3; T = { r: q, c: q === w || Number.isInteger(q) ? COS[q & 3] : cos9(q * HPI), s: Number.isInteger(q) ? SIN[q & 3] : sin9(q * HPI), x: wx(x, z), y: o.y + y, z: wz(x, z) }; fn(); T = o; }
/** The same around something that is built bit by bit. */
function* atBits(x, y, z, r, fn) { const o = T; at(x, y, z, r, () => { x = T; }); T = x; yield* fn(); T = o; }
// corner bits: x | y<<1 | z<<2
const FACES = [[5, 1, 3, 7], [0, 4, 6, 2], [6, 7, 3, 2], [0, 1, 5, 4], [4, 5, 7, 6], [1, 0, 2, 3]];
const FN = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
function solid(x0, y0, z0, x1, y1, z1) {
  if (!Number.isInteger(T.r)) { const [x, z] = toW(FR, T.x, T.z); C.push([x0, T.y + y0, z0, x1, T.y + y1, z1, mkFrame(x, z, FR.a + T.r * HPI)]); return; }
  const a = wx(x0, z0), b = wz(x0, z0), c = wx(x1, z1), d = wz(x1, z1);
  C.push([Math.min(a, c), T.y + y0, Math.min(b, d), Math.max(a, c), T.y + y1, Math.max(b, d), FR]);
}
/** A colour between two others. */
const mixCol = (a, b, k) => (lerp(a >> 16, b >> 16, k) << 16) | (lerp(a >> 8 & 255, b >> 8 & 255, k) << 8) | lerp(a & 255, b & 255, k);
/** Box from min to max corner. alt = {f:face bitmask,r:room,c:colour,m:material} repaints chosen faces. */
function box(x0, y0, z0, x1, y1, z1, c, m = 0, col = 0, mask = 63, alt = null) {
  if (x1 - x0 < 1e-4 || y1 - y0 < 1e-4 || z1 - z0 < 1e-4) return; noteBox(x0, y0, z0, x1, y1, z1); if (G.dry) { if (col) solid(x0, y0, z0, x1, y1, z1); return; }
  G.room(24, 36); const cs = T.c, sn = T.s;
  if (CH && R && T.y + y0 < CH.y + .03) mask &= ~8; // nobody sees what a thing in a room stands on
  for (let f = 0; f < 6; f++) if (mask >> f & 1) {
    const N = FN[f], nx = N[0] * cs + N[2] * sn, nz = -N[0] * sn + N[2] * cs, F = FACES[f], al = alt && alt.f >> f & 1, k = G.nv;
    for (let j = 0; j < 4; j++) { const b = F[j], x = b & 1 ? x1 : x0, y = b & 2 ? y1 : y0, z = b & 4 ? z1 : z0; G.v(wx(x, z), T.y + y, wz(x, z), nx, N[1], nz, al ? alt.c : c, al ? alt.m : m, al ? alt.r : R); }
    G.q(k, k + 1, k + 2, k + 3);
  }
  if (col) solid(x0, y0, z0, x1, y1, z1);
}
/** Box by base centre and size. */
const bx = (x, y, z, w, h, d, c, m = 0, col = 0) => box(x - w / 2, y, z - d / 2, x + w / 2, y + h, z + d / 2, c, m, col);
/** Build something that hangs from a line at height top and is len long; k is how light it is, 0 to 1. */
const hanging = (top, len, k, fn) => { const o = G.sway; G.sway = [T.y + top, len, k * 127]; fn(); G.sway = o; };
/** Eight arbitrary corners, same order as the box corner bits. */
function hex(P, c, m = 0, mask = 63, lining = false) {
  noteHex(P);
  if (G.dry) return;
  G.room(24, 36); const e = k => P[k].map((v, j) => v - P[0][j]), [X, Y, Z] = [e(1), e(2), e(4)], left = X[0] * (Y[1] * Z[2] - Y[2] * Z[1]) - X[1] * (Y[0] * Z[2] - Y[2] * Z[0]) + X[2] * (Y[0] * Z[1] - Y[1] * Z[0]) < 0 !== lining; // the faces look outwards, however the corners are given; those of a lining look inwards
  for (let f = 0; f < 6; f++) if (mask >> f & 1) {
    const F = FACES[f].map(i => [wx(P[i][0], P[i][2]), T.y + P[i][1], wz(P[i][0], P[i][2])]); if (left) F.reverse(); const [a, b, d, e] = F;
    const u = [d[0] - a[0], d[1] - a[1], d[2] - a[2]], v = [e[0] - b[0], e[1] - b[1], e[2] - b[2]];
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]; const l = Math.hypot(...n) || 1; n = n.map(q => q / l);
    const k = G.nv; for (const p of F) G.v(...p, ...n, c, m, R); G.q(k, k + 1, k + 2, k + 3);
  }
}
function cyl(x, y, z, r0, r1, h, c, m = 0, seg = 12, col = 0) {
  if (SP) { const n = Math.abs(r0 - r1) > .2 ? 4 : 1; for (let i = 0; i < n; i++) { const r = (r0 + (r1 - r0) * (i + .5) / n) * .86; noteBox(x - r, y + h * i / n, z - r, x + r, y + h * (i + 1) / n, z + r); } }
  if (G.dry) { if (col) { const r = Math.max(r0, r1) * .85; solid(x - r, y, z - r, x + r, y + h, z + r); } return; }
  G.room(seg * 6 + 12, seg * 18); const s = (r0 - r1) / h, l = Math.hypot(1, s), k = G.nv;
  for (let i = 0; i <= seg; i++) { const a = i / seg * 6.28319, u = Math.cos(a), v = Math.sin(a); for (const [r, q] of [[r0, 0], [r1, h]]) G.v(wx(x + u * r, z + v * r), T.y + y + q, wz(x + u * r, z + v * r), (u * T.c + v * T.s) / l, s / l, (-u * T.s + v * T.c) / l, c, m, R); }
  for (let i = 0; i < seg; i++) G.q(k + i * 2, k + i * 2 + 1, k + i * 2 + 3, k + i * 2 + 2);
  for (const [r, q, n] of [[r0, 0, -1], [r1, h, 1]]) if (r > .01) {
    const o = G.nv; for (let i = 0; i < seg; i++) { const a = -n * i / seg * 6.28319; G.v(wx(x + Math.cos(a) * r, z + Math.sin(a) * r), T.y + y + q, wz(x + Math.cos(a) * r, z + Math.sin(a) * r), 0, n, 0, c, m, R); }
    for (let i = 1; i < seg - 1; i++) { G.i[G.ni++] = o; G.i[G.ni++] = o + i; G.i[G.ni++] = o + i + 1; }
  }
  if (col) { const r = Math.max(r0, r1) * .85; solid(x - r, y, z - r, x + r, y + h, z + r); }
}
let ICO = null;
function blob(x, y, z, r, c, m = 7, sy = 1) {
  if (SP) { const q = r * .72; noteBox(x - q, y - q * sy, z - q, x + q, y + q * sy, z + q); }
  if (G.dry) return;
  if (!ICO) { const g = new THREE.IcosahedronGeometry(1, 1).attributes.position, map = {}, v = [], f = []; for (let i = 0; i < g.count; i++) { const p = [g.getX(i), g.getY(i), g.getZ(i)], k = p.map(q => q.toFixed(3)).join(); if (!(k in map)) { map[k] = v.length; v.push(p); } f.push(map[k]); } ICO = { v, f }; }
  G.room(ICO.v.length, ICO.f.length); const k = G.nv;
  for (const p of ICO.v) { const w = m === 7 ? r * (.86 + .28 * Math.abs(Math.sin(p[0] * 9.1 + x * 3 + p[1] * 5.3 + z))) : r; G.v(wx(x + p[0] * w, z + p[2] * w), T.y + y + p[1] * w * sy, wz(x + p[0] * w, z + p[2] * w), p[0] * T.c + p[2] * T.s, p[1], -p[0] * T.s + p[2] * T.c, c, m, R); }
  for (const i of ICO.f) G.i[G.ni++] = k + i;
}
/** Ring of blocks in the local YZ plane, centred at (x,y,z). */
function ringYZ(x, y, z, r, th, w, c, m, a0 = 0, a1 = 6.28319, seg = 20, ry = r) {
  for (let i = 0; i < seg; i++) {
    const a = a0 + (a1 - a0) * i / seg, b = a0 + (a1 - a0) * (i + 1) / seg, P = [];
    // x: width, y: radial, z: along the arc
    for (let k = 0; k < 8; k++) { const t = k & 4 ? a : b, o = k & 2 ? th : 0; P.push([x + (k & 1 ? w / 2 : -w / 2), y + Math.sin(t) * (ry + o), z + Math.cos(t) * (r + o)]); }
    hex(P, c, m);
  }
}
// ---- rooms (lighting volumes)
const ROOMS = 8192, roomData = new Float32Array(ROOMS * 12), freeRooms = []; for (let i = ROOMS - 1; i > 0; i--) freeRooms.push(i);
let roomsDirty = true; const roomRows = [];
function newRoom(x0, y0, z0, x1, y1, z1, col = 0xfff0dc, inten = 1, closed = 1) {
  const a = wx(x0, z0), b = wz(x0, z0), c = wx(x1, z1), d = wz(x1, z1); if (RBS) RBS.push([Math.min(a, c), T.y + y0, Math.min(b, d), Math.max(a, c), T.y + y1, Math.max(b, d)]); if (G && G.dry) return 0; const id = freeRooms.pop() || 0, o = id * 12, f = v => Math.pow(v / 255, 2.2);
  roomData.set([Math.min(a, c), T.y + y0, Math.min(b, d), inten, Math.max(a, c), T.y + y1, Math.max(b, d), closed, f(col >> 16), f((col >> 8 & 255) * .8 + 51), f((col & 255) * .7 + 76), 1], o);
  openData.fill(0, id * OPENN, id * OPENN + OPENN); openData[id * OPENN + 3] = -1; noteLook(id); openRow(id); if (roomRows.length < 200) roomRows.push(id); else roomsDirty = true; if (CH) { CH.rooms.push(id); (CH.unit ??= {})[id] = UN; } return id;
}
/** The rooms of a storey that is drawn, as a ring, smallest first. A wall is painted as part of the storey, of the stairwell or
 * the corridor, or of the flat on one side of it, and each point of it finds the room it looks into along the ring; where it
 * looks into none it keeps its own light. The storey, the stairwell and the corridor carry 1 + the first of the ring, the
 * stairwell .25 more, as whatever it holds is its own; those of the ring carry -(1 + the next), and what they hold is their
 * own too. The fragment shader and lightAt() follow it. */
function chainRooms(storey, stairs, hall, rooms) {
  const D = roomData, size = id => (D[id * 12 + 4] - D[id * 12]) * (D[id * 12 + 6] - D[id * 12 + 2]), heads = [storey, stairs, hall], L = rooms.filter(id => id && !heads.includes(id)).sort((a, b) => size(a) - size(b)), set = (id, v) => { if (id) { D[id * 12 + 7] = v; roomRows.push(id); } };
  L.forEach((id, i) => set(id, -1 - L[(i + 1) % L.length])); heads.forEach((id, i) => set(id, 1 + (L[0] || 0) + (L.length && i === 1 ? .25 : 0)));
}
/** The room whose light a point has that is painted as part of room id: what the fragment shader does. */
function lightAt(id, x, y, z) {
  const D = roomData, holds = r => { const o = r * 12; return x > D[o] && y > D[o + 1] && z > D[o + 2] && x < D[o + 4] && y < D[o + 5] && z < D[o + 6]; }, w = D[id * 12 + 7]; if (!id || Math.abs(w) < 1.5 || (w < 0 || w % 1) && holds(id)) return id;
  const first = Math.floor(Math.abs(w) - .5); let r = first; do { if (holds(r)) return r; r = Math.floor(-D[r * 12 + 7] - .5); } while (r > 0 && r !== first); return id;
}
const newRoomBox = (x0, y0, z0, x1, y1, z1) => { const a = wx(x0, z0), b = wz(x0, z0), c = wx(x1, z1), d = wz(x1, z1); RBS.push([Math.min(a, c), T.y + y0, Math.min(b, d), Math.max(a, c), T.y + y1, Math.max(b, d)]); };
// ---- signs
const atlas = document.createElement('canvas'); atlas.width = 3072; atlas.height = 8192; /* signs beyond this stay blank: the menu check looks */ const actx = atlas.getContext('2d'), signs = {}; let ax = 0, ay = 0;
/** Paints one sign into its place in the atlas. */
function drawSign([x, y, w, , txt, bg, fg, pad]) { x--; y--; w += 2; actx.font = '600 44px Jost,Futura,sans-serif'; actx.fillStyle = bg; actx.fillRect(x, y, w, 64); actx.fillStyle = fg; actx.textBaseline = 'middle'; actx.textAlign = 'left'; textAt(actx, txt, x + 32 * pad, y + 34, fg); }
function sign(txt, x, y, z, h, o = {}) {
  if (G && G.dry && !TRYING) return [1, 1];
  const { bg = '#0d5456', fg = '#fff', em = 1, vert = 0, pad = .5 } = o, k = txt + bg + fg;
  if (!signs[k]) {
    const w = Math.ceil(signTextW(txt) + 64 * pad); if (ax + w > atlas.width) { ax = 0; ay += 66; }
    drawSign(signs[k] = [ax + 1, ay + 1, w - 2, 62, txt, bg, fg, pad]); ax += w + 2;
  }
  const [u, v, w, H] = signs[k], asp = w / H, sw = vert ? h : h * asp, sh = vert ? h * asp : h; noteBox(x - sw / 2, y - sh / 2, z - .006, x + sw / 2, y + sh / 2, z + .002); if (TRYING) return [sw, sh]; const U0 = u / atlas.width, U1 = (u + w) / atlas.width, V0 = 1 - (v + H) / atlas.height, V1 = 1 - v / atlas.height;
  const P = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([a, b]) => [wx(x + a * sw / 2, z), T.y + y + b * sh / 2, wz(x + a * sw / 2, z)]);
  const UV = vert ? [[U1, V0], [U1, V1], [U0, V1], [U0, V0]] : [[U0, V0], [U1, V0], [U1, V1], [U0, V1]];
  for (const i of [0, 1, 2, 0, 2, 3]) { S.p.push(...P[i]); S.u.push(...UV[i]); S.e.push(em); } { const t = 'sign "' + (txt.replace(/[\ue000-\ue02f] ?/g, '') || 'symbol') + '"'; S.k.push(TAG ? TAG + ', ' + t : t); }
  return [sw, sh];
}
const signSink = () => ({ p: [], u: [], e: [], k: [] });
function signGeo(s) { const g = new THREE.BufferGeometry(), A = THREE.Float32BufferAttribute; g.setAttribute('position', new A(s.p, 3)); g.setAttribute('auv', new A(s.u, 2)); g.setAttribute('em', new A(s.e, 1)); if (s.r) g.setAttribute('room', new A(s.r, 1)); g.userData.names = s.k; return g; }
// ---- global collider hash (8 m cells)
const HASH = new Map(), hk = (x, y, z) => (x + 512) * 1048576 + (y + 512) * 1024 + (z + 512);
function worldBox(b) { const F = b[6]; if (!F || F === F_WORLD) return b; let r = [1e9, b[1], 1e9, -1e9, b[4], -1e9]; for (const x of [b[0], b[3]]) for (const z of [b[2], b[5]]) { const [u, v] = toW(F, x, z); r[0] = Math.min(r[0], u); r[3] = Math.max(r[3], u); r[2] = Math.min(r[2], v); r[5] = Math.max(r[5], v); } return r; }
function addStatic(list) { for (const b of list) { const w = worldBox(b); for (let x = Math.floor(w[0]) >> 3; x <= Math.floor(w[3]) >> 3; x++) for (let y = Math.floor(w[1]) >> 3; y <= Math.floor(w[4]) >> 3; y++) for (let z = Math.floor(w[2]) >> 3; z <= Math.floor(w[5]) >> 3; z++) { const k = hk(x, y, z); let a = HASH.get(k); if (!a) HASH.set(k, a = []); a.push(b); } } }
/** Railing along local x at z. */
function rail(x0, x1, z, c) { piece('railing', () => railing(x0, x1, z, c)); }
function railing(x0, x1, z, c = 0xe9e6de) {
  const L = x1 - x0; if (L < .1) return; box(x0, 1.0, z - .035, x1, 1.07, z + .035, c, 11); box(x0, .12, z - .02, x1, .17, z + .02, c, 11, 0, 60); box(x0, .55, z - .015, x1, .58, z + .015, c, 11, 0, 60);
  const n = Math.max(1, Math.round(L / 1.9)); for (let i = 0; i <= n; i++) { const x = x0 + .03 + (L - .06) * i / n; box(x - .025, 0, z - .025, x + .025, 1, z + .025, c, 11, 0, 51); }
  solid(x0, 0, z - .05, x1, 1.1, z + .05);
}
const railZ = (z0, z1, x, c) => at(x, 0, 0, 1, () => rail(-z1, -z0, 0, c)); // r=1 maps local x to world -z

/** What is left of a convex outline when convex ones are cut out of it, as convex pieces. They may overlap in any way. */
function cutOut(P, holes) {
  const part = (Q, a, b, k) => { const s = q => ((b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])) * k, o = []; Q.forEach((p, i) => { const q = Q[(i + 1) % Q.length], u = s(p), v = s(q); if (u >= 0) o.push(p); if (u > 0 && v < 0 || u < 0 && v > 0) { const t = u / (u - v); o.push(p.map((w, j) => lerp(w, q[j], t))); } }); return o; }, area = Q => Q.reduce((s, p, i) => { const q = Q[(i + 1) % Q.length]; return s + p[0] * q[1] - q[0] * p[1]; }, 0) / 2;
  let L = [P]; for (const H of holes) { const k = Math.sign(area(H)); L = L.flatMap(Q => { const out = []; let rest = Q; for (let i = 0; i < H.length && rest.length > 2; i++) { const a = H[i], b = H[(i + 1) % H.length], o = part(rest, a, b, -k); if (o.length > 2 && Math.abs(area(o)) > 1e-6) out.push(o); rest = part(rest, a, b, k); } return rest.length > 2 && Math.abs(area(rest)) > 1e-6 ? out : [Q]; }); } return L;
}
/** Flat polygon prism with holes. pts: [x,z]. mask: 1 top, 2 bottom, 4 sides. `cut` are convex outlines taken out of the top and bottom, wherever they lie. */
function polySlab(pts, y0, y1, c, m, holes = [], mask = 7, side = null, cut = []) {
  const V = a => a.map(p => new THREE.Vector2(p[0], p[1])), all = [pts, ...holes].flat();
  if (mask & 3) { const tri = THREE.ShapeUtils.triangulateShape(V(pts), holes.map(V)); for (const up of [1, 0]) if (mask & (up ? 1 : 2)) { if (cut.length) { const y = T.y + (up ? y1 : y0); for (const t of tri) for (const Q of cutOut(t.map(i => all[i]), cut)) { const A = Q[0], cr = Q.reduce((s, p, i) => { const q = Q[(i + 1) % Q.length]; return s + (p[0] - A[0]) * (q[1] - A[1]) - (q[0] - A[0]) * (p[1] - A[1]); }, 0), f = cr < 0 === !!up; G.room(Q.length, Q.length * 3); const k = G.nv; for (const p of Q) G.v(wx(p[0], p[1]), y, wz(p[0], p[1]), 0, up ? 1 : -1, 0, c, m, R); for (let i = 1; i < Q.length - 1; i++) { G.i[G.ni++] = k; G.i[G.ni++] = k + (f ? i : i + 1); G.i[G.ni++] = k + (f ? i + 1 : i); } } continue; } G.room(all.length, tri.length * 3); const k = G.nv, y = T.y + (up ? y1 : y0); for (const p of all) G.v(wx(p[0], p[1]), y, wz(p[0], p[1]), 0, up ? 1 : -1, 0, c, m, R); for (const [a, b, d] of tri) { const A = all[a], B = all[b], D = all[d], cr = (B[0] - A[0]) * (D[1] - A[1]) - (B[1] - A[1]) * (D[0] - A[0]), f = cr < 0 === !!up; G.i[G.ni++] = k + a; G.i[G.ni++] = k + (f ? b : d); G.i[G.ni++] = k + (f ? d : b); } } }
  if (mask & 8) for (const H of holes) { const ar = H.reduce((s, p, i) => { const q = H[(i + 1) % H.length]; return s + p[0] * q[1] - q[0] * p[1]; }, 0); H.forEach((p, i) => { const q = H[(i + 1) % H.length]; wallQuad(ar > 0 ? p : q, ar > 0 ? q : p, y0, y1, 0x999999, 1); }); }
  if (mask & 4) { const [sc, sm] = side || [c, m]; let ar = 0; pts.forEach((p, i) => { const q = pts[(i + 1) % pts.length]; ar += p[0] * q[1] - q[0] * p[1]; }); pts.forEach((p, i) => { const q = pts[(i + 1) % pts.length]; wallQuad(ar > 0 ? q : p, ar > 0 ? p : q, y0, y1, sc, sm); }); }
}
/** Vertical quad from p to q, facing left of travel seen from above in x,z (outside of a clockwise polygon). */
function wallQuad(p, q, y0, y1, c, m) {
  const dx = q[0] - p[0], dz = q[1] - p[1], l = Math.hypot(dx, dz) || 1, nx = -dz / l * 1, nz = dx / l; G.room(4, 6); const k = G.nv, NX = nx * T.c + nz * T.s, NZ = -nx * T.s + nz * T.c;
  for (const [a, y] of [[p, y0], [q, y0], [q, y1], [p, y1]]) G.v(wx(a[0], a[1]), T.y + y, wz(a[0], a[1]), NX, 0, NZ, c, m, R); const A = [q[0] - p[0], 0, q[1] - p[1]]; // (q-p) x up = (-dz, 0, dx)
  G.q(k, k + 1, k + 2, k + 3);
}
const inPoly = (P, x, z) => { let c = false; for (let i = 0, j = P.length - 1; i < P.length; j = i++) { const a = P[i], b = P[j]; if (a[1] > z !== b[1] > z && x < (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]) + a[0]) c = !c; } return c; };
const sdSeg = (a, b, x, z) => { const ux = x - a[0], uz = z - a[1], dx = b[0] - a[0], dz = b[1] - a[1], q = (ux * dx + uz * dz) / (dx * dx + dz * dz || 1), t = q > 0 ? q < 1 ? q : 1 : 0, p = ux - dx * t, r = uz - dz * t; return Math.sqrt(p * p + r * r); };
/** Distance to the edge of an outline, negative inside. The city asks this tens of millions of times while it is planned, so it does both tests in one pass and takes one root. */
const sdPoly = (P, x, z) => { let d = 1e18, c = false; for (let i = 0, n = P.length, a = P[n - 1]; i < n; i++) { const b = P[i], ax = a[0], az = a[1], bx = b[0], bz = b[1], dx = bx - ax, dz = bz - az, ux = x - ax, uz = z - az, q = (ux * dx + uz * dz) / (dx * dx + dz * dz || 1), t = q > 0 ? q < 1 ? q : 1 : 0, p = ux - dx * t, r = uz - dz * t, e = p * p + r * r; if (e < d) d = e; if (az > z !== bz > z && x < (ax - bx) * (z - bz) / (az - bz) + bx) c = !c; a = b; } d = Math.sqrt(d); return c ? -d : d; };
/** Collider strips for a convex polygon floor, leaving the core hole [x0,z0,x1,z1] open. */
function polySolid(pts, y0, y1, hole) {
  const xs = pts.map(p => p[0]), a = Math.min(...xs), b = Math.max(...xs), n = Math.ceil((b - a) / .8), w = (b - a) / n;
  for (let i = 0; i < n; i++) { const x = a + (i + .5) * w; let lo = 1e9, hi = -1e9; pts.forEach((p, k) => { const q = pts[(k + 1) % pts.length]; if (p[0] > x !== q[0] > x) { const z = p[1] + (q[1] - p[1]) * (x - p[0]) / (q[0] - p[0]); lo = Math.min(lo, z); hi = Math.max(hi, z); } }); if (hi <= lo) continue; const x0 = x - w / 2, x1 = x + w / 2; if (hole && x1 > hole[0] && x0 < hole[2]) { solid(x0, y0, lo, x1, y1, hole[1]); solid(x0, y0, hole[3], x1, y1, hi); if (x0 < hole[0]) solid(x0, y0, lo, hole[0], y1, hi); if (x1 > hole[2]) solid(hole[2], y0, lo, x1, y1, hi); } else solid(x0, y0, lo, x1, y1, hi); }
}
/** Railing between two points in the current space. */
const railTo = (p, q, c) => at(p[0], 0, p[1], -Math.atan2(q[1] - p[1], q[0] - p[0]) / HPI, () => rail(0, Math.hypot(q[0] - p[0], q[1] - p[1]), 0, c));
/** Straight beam between two 3D points, w wide and h tall. */
function beam(a, b, w, h, c, m = 0) { const L = Math.hypot(b[0] - a[0], b[2] - a[2]); if (L < 1e-3) return box(a[0] - w / 2, Math.min(a[1], b[1]), a[2] - w / 2, a[0] + w / 2, Math.max(a[1], b[1]), a[2] + w / 2, c, m); at(a[0], 0, a[2], -Math.atan2(b[2] - a[2], b[0] - a[0]) / HPI, () => { const P = []; for (let k = 0; k < 8; k++) P.push([k & 1 ? L : 0, (k & 1 ? b[1] : a[1]) + (k & 2 ? h / 2 : -h / 2), k & 4 ? w / 2 : -w / 2]); hex(P, c, m); }); }
