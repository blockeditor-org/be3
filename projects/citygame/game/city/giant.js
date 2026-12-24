// Warren: one building as large as a platform, piled up like a crag. crag.js decides where everything is; this puts it up. Its
// blocks are towers like any other, with stairs and a lift of their own, that all stand on one grid of window bays and have a
// rectangle of their own on every floor. The lanes between them are decks (UPS) on the levels in LEVELS, and what neither a lane
// nor a block has taken is machinery behind panels. Unlike the other two it has no bubble of air around it: whatever people use lies
// behind a hull with portholes, and the trains run right through it in the open, along an old station with doors of its own.
const GIANT = { p: 2, X: 0 };
/** From the middle of the station: half its length, half its width between the doors, and the height of its vault above the platforms. */
const OLDST = { x: 10.5 * M, z: 2.5 * M, h: 3.55 };
/** The wall between a platform and the track: from the middle of the line, and how thick. */
const SCREEN = { z: 3.72, w: .16 };
/** The corners of a rectangle of whole bays (last ones included), in the same order as the walls of a tower. */
const rectP = ([u0, v0, u1, v1]) => [[u0 - .5, v1 + .5], [u1 + .5, v1 + .5], [u1 + .5, v0 - .5], [u0 - .5, v0 - .5]].map(([u, v]) => [u * M, v * M]);
const isGiant = b => b.p === GIANT.p;
function planGiant() {
  const { p } = GIANT, r = rng(2718), grp = []; for (const b of crag().blocks) {
    const F = mkFrame(b.u * M, b.v * M, b.turn ? HPI : 0), T = []; let was = ''; b.floors.forEach((q, f) => { if (was === (was = q.join())) return; const P = rectP(q).map(c => toL(F, ...c)), X = P.map(c => c[0]), Z = P.map(c => c[1]), [x0, x1, z0, z1] = [Math.min(...X), Math.max(...X), Math.min(...Z), Math.max(...Z)]; T.push([f, x1 - x0, z1 - z0, (x0 + x1) / 2, (z0 + z1) / 2]); });
    const o = mkBuilding(p, PLAT[p].names[b.id], b.u * M, b.v * M, F.a, { grp, hi: b.hi, lo: b.lo, hang: [5 * M, 5 * M], hat: 'hull', tiers: T }, r), low = b.floors.slice(0, 2); grp.push(o); o.mp = rectP([0, 1, 2, 3].map(k => Math[k < 2 ? 'min' : 'max'](...low.map(q => q[k])))); }
}
/** Is floor f of this bay the open top of something, other than of a block? */
const ledge = (f, u, v) => { if (bayKind(f, u, v) || !bayKind(f - 1, u, v) || oldBore(f, u, v) || inBooks(f, u, v)) return false; return !lidAt(f, u, v); };
/** The lanes above the ground. At the height of the trains the line keeps the two sides apart. */
function giantStreets() {
  const { p } = GIANT, r = rng(1213 + p); coarse(p);
  LEVELS[p].forEach((f, tier) => { const { way } = crag().floors[f]; for (const s of PARTS[f] ? [1, -1] : [0]) {
    const on = (u, v, i) => way[i] && partOf(f, u, v) === s, gates = f === 3 ? GATES[p].filter(g => Math.sign(g.z) === s) : [];
    for (const g of gates) g.used = true; const name = WALKS[p][tier] + (s ? ' ' + PARTS[f][s > 0 ? 1 : 0] : ''); if (!finishDeck({ p, f, h: f * FH, tier, parts: bayRuns(on).map(q => ({ P: rectP(q) })), gates, net: 1, name }, r)) console.warn('no way round ' + name);
  } SKY[p].push(f); });
}
/** Stairs down from a deck through the stairwells that end at it. */
function giantStairs(u) {
  for (const w of crag().wells) if (w[2] === u.f && inUp(u, (w[3] + w[5]) / 2 * M, (w[4] + w[6]) / 2 * M)) {
    const a = [0, 1, 2, 3][w.k] * HPI, F0 = mkFrame((w[3] + w[5]) / 2 * M, (w[4] + w[6]) / 2 * M, a), [x, z] = toW(F0, 0, 2 * M - 3.45), base = UPS.find(o => o.p === u.p && o.f === w[1] && hullD(o, x, z) < 0) || null, s = { p: u.p, x, z, F: mkFrame(x, z, a), u, base, y0: w[1] * FH, y1: u.h }; u.wells.push(s); raster(u); if (joined(u)) STEPS.push(s); else { console.warn('no room for stairs on ' + u.name); u.wells.pop(); raster(u); }
  }
}
/** Is this bay taken up by a flight of stairs? A door there would open onto the side of it. */
function besideStairs(f, x, z) { const u = Math.round(x / M), v = Math.round(z / M); return crag().wells.some(w => (w[1] === f || w[2] === f) && u >= w[3] && u <= w[5] && v >= w[4] && v <= w[6] && !w.front.includes(bayAt(u, v))); }
/** Where people walk: from the middle of one bay to the middle of the next. u is a deck, or null for the ground. */
function giantNav(u) {
  const { p } = GIANT, f = u ? u.f : 0, { way } = crag().floors[f], room = (x, z) => u ? clearUp(u, x, z) : clear(p, x, z), at4 = new Map(), y = f * FH; for (let i = 0; i < CN; i++) if (way[i]) { const x = bayU(i) * M, z = bayV(i) * M; if (room(x, z) > .7) at4.set(i, { x, z, y, e: [], ...(u && { up: u }) }); }
  const link = (a, b) => { if (!a || !b) return; for (let t = 1; t < 6; t++) if (room(lerp(a.x, b.x, t / 6), lerp(a.z, b.z, t / 6)) < .6) return; a.e.push(b); b.e.push(a); }; for (const [i, a] of at4) for (const [x, z] of [[1, 0], [0, 1], [1, 1], [1, -1]]) if (inRock(bayU(i) + x, bayV(i) + z)) link(a, at4.get(bayAt(bayU(i) + x, bayV(i) + z))); return [...at4.values()].filter(n => n.e.length);
}

// ---------- everything that is neither a block nor a deck
const HULLC = [0x9a5a3c, 0x7d8a86, 0x4d6b67, 0xb8a48a, 0x5b6460];
/** Runs of equal neighbours: [value, from, to]. */
const runsOf = L => { const o = []; L.forEach((k, i) => { const q = o[o.length - 1]; if (q && q[0] === k) q[2] = i + 1; else o.push([k, i, i + 1]); }); return o; };
/** A box over a rectangle of whole bays. */
const bayBox = ([u0, v0, u1, v1], y0, y1, c, m, col = 1, mask) => box((u0 - .5) * M, y0, (v0 - .5) * M, (u1 + .5) * M, y1, (v1 + .5) * M, c, m, col, mask);
function giantRock() {
  R = 0; const { inside, floors, deep, blocks } = crag(), all = floors.length;
  for (const q of bayRects((u, v) => inside(u, v, 0) && bayKind(0, u, v) !== 1)) { bayBox(q, -4, 0, PLAT[GIANT.p].ground, 18); }
  for (let f = 0; f < all; f++) {
    const { way, rock } = floors[f], y = f * FH; for (const q of bayRects((u, v, i) => rock[i], 6)) { const c = HULLC[hsh(q[0] >> 2, f >> 1, q[1] >> 2) * 5 | 0]; bayBox(q, f ? y - .3 : 0, y + FH - .3, c, 1); }
    if (!f) continue; for (const street of [0, 1]) for (const q of bayRects((u, v, i) => !!way[i] === !!street && ledge(f, u, v), 5)) { const air = !street && airAt(f, q[0], q[1]); if (street) { const [u0, v0, u1, v1] = q; box((u0 - .5) * M + .02, y - .28, (v0 - .5) * M + .02, (u1 + .5) * M - .02, y - .03, (v1 + .5) * M - .02, 0x5b6460, 1, 1); } /* within the deck that is laid over it */ else bayBox(q, y - .3, y - .012, air ? 0xb9ab98 : HULLC[hsh(...q) * 5 | 0], air ? 2 : 1); }
  }
  giantHull();
  // under the ground it goes on for a few floors, and thins out; the blocks that hang there stand free
  const pods = blocks.filter(b => b.lo < 0), thick = (u, v) => pods.some(b => Math.abs(b.u - u) < 4 && Math.abs(b.v - v) < 4) || !inside(u, v, 0) ? 0 : deep(u, v);
  for (let k = 0; k < 8; k++) for (const q of bayRects((u, v) => thick(u, v) * 1.4 - 1 > k + (hsh(u >> 2, v >> 2, k) - .5), 9)) { const y = -4 - k * 3, c = HULLC[hsh(q[0], q[1], k) * 5 | 0]; { const [u0, v0, u1, v1] = q; box((u0 - .5) * M + .02, y - 3, (v0 - .5) * M + .02, (u1 + .5) * M - .02, y - (k ? 0 : .02), (v1 + .5) * M - .02, c, hsh(...q) < .3 ? 11 : 1, 1); } if (q[2] - q[0] > 2 && hsh(q[1], k) < .5) box((q[0] - .52) * M, y - 1.7, (q[1] + .2) * M, (q[2] + .52) * M, y - 1.4, (q[1] + .4) * M, 0xffd9a0, 14); }
  detail(giantWalls); detail(giantSkin);
}
/** A wall over x0..x1, y0..y1 with a round hole in it, one side only: s says which way it faces. */
function holed(x0, y0, x1, y1, cx, cy, r, z, s, c, m, rm = R, n = 16) {
  const at4 = [[x1, y1], [x0, y1], [x0, y0], [x1, y0]].map(p => (Math.atan2(p[1] - cy, p[0] - cx) + 6.28319) % 6.28319), A = [...Array.from({ length: n }, (_, i) => i / n * 6.28319), ...at4].sort((p, q) => p - q); A.push(6.28319); G.room(A.length * 2, A.length * 6); const k = G.nv;
  A.forEach((a, i) => { const C = Math.cos(a), Q = Math.sin(a), e = Math.min((C > 0 ? x1 - cx : cx - x0) / Math.max(1e-6, Math.abs(C)), (Q > 0 ? y1 - cy : cy - y0) / Math.max(1e-6, Math.abs(Q))); for (const d of [r, e]) G.v(wx(cx + C * d, z), T.y + cy + Q * d, wz(cx + C * d, z), s * T.s, 0, s * T.c, c, m, rm); if (i) { const p = k + i * 2 - 2; for (const q of s > 0 ? [0, 1, 3, 0, 3, 2] : [0, 3, 1, 0, 2, 3]) G.i[G.ni++] = p + q; } });
}
/** The inside of a round hole from z0 to z1, or with out the outside of a tube. */
function sleeve(cx, cy, r, z0, z1, c, m, out, n = 16) { G.room(n * 2 + 2, n * 6); const k = G.nv, s = out ? 1 : -1; for (let i = 0; i <= n; i++) { const a = i / n * 6.28319, C = Math.cos(a), Q = Math.sin(a), x = cx + C * r; for (const z of [z0, z1]) G.v(wx(x, z), T.y + cy + Q * r, wz(x, z), s * C * T.c, s * Q, -s * C * T.s, c, m, R); if (i) { const p = k + i * 2 - 2; for (const q of out ? [0, 3, 1, 0, 2, 3] : [0, 1, 3, 0, 3, 2]) G.i[G.ni++] = p + q; } } }
/** A stretch of pressure hull with portholes: x0..x1 along it, from z0 inside to z1 outside. holes: [x, y, r, corners]; inner: colour, material and room of its inner side. */
function hullWall(x0, x1, y0, y1, z0, z1, c, m, inner, holes, seed) {
  const N = holes.length, X = i => i <= 0 ? x0 : i >= N ? x1 : (holes[i - 1][0] + holes[i][0]) / 2; { const e = y0 < 0 ? .008 : .004; box(x0 + e, y0 + .01, z0, x1 - e, y1 - .01, z1, c, m, 0, 3); } if (!N) { box(x0, y0, z0, x1, y1, z1, c, m, 0, 48, { f: 32, r: inner[2], c: inner[0], m: inner[1] }); return; }
  holes.forEach(([x, y, r, n = 16], i) => { holed(X(i), y0, X(i + 1), y1, x, y, r, z1, 1, c, m, R, n); holed(X(i), y0, X(i + 1), y1, x, y, r, z0, -1, inner[0], inner[1], inner[2], n); sleeve(x, y, r, z0, z1 + .07, 0x8f979d, 11, 0, n); pane(x - r, y - r, x + r, y + r, z1 - .12, seed); detail(() => { const e = r + .11; G.room(n * 2 + 2, n * 6); const k = G.nv; for (let j = 0; j <= n; j++) { const a = j / n * 6.28319; for (const d of [r, e]) G.v(wx(x + Math.cos(a) * d, z1 + .07), T.y + y + Math.sin(a) * d, wz(x + Math.cos(a) * d, z1 + .07), T.s, 0, T.c, 0x3b4644, 11, R); if (j) for (const q of [0, 1, 3, 0, 3, 2]) G.i[G.ni++] = k + j * 2 - 2 + q; } sleeve(x, y, e, z1, z1 + .07, 0x3b4644, 11, 1, n); }); });
}
/** One window bay of a block that looks out into space. */
function portholes(b, f, a, c, z0, h, sd, inner, m) {
  const k = (b.id * 7 + (f >> 2)) % 4, x = (a + c) / 2; if (sd < .14 || c - a < 1.3) { hullWall(a, c, 0, 3.7, z0, h, b.c, m, inner, [], sd); if (c - a > .8) detail(() => { if (sd < .07) for (let y = .5; y < 3.2; y += .3) box(a + .15, y, h, c - .15, y + .1, h + .16, 0xdfe3e4, 11); else { box(a + .2, .6, h, c - .2, 2.4, h + .06, b.acc, 11); cyl(a + .5, 2.4, h + .14, .08, .08, 1.3, 0x8f979d, 11, 7); } }); return; }
  hullWall(a, c, 0, 3.7, z0, h, b.c, m, inner, k === 0 ? [[x, 1.65, .55]] : k === 1 ? [-1, 1].map(s => [x + s * (c - a) / 4, 1.65, Math.min(.34, (c - a) / 4 - .07)]) : k === 2 ? [[x, 1.6, .42]] : [[x, 1.75, .48]], sd); if (k > 1) detail(() => box(a + .06, k === 2 ? 2.7 : .35, h, c - .06, k === 2 ? 3.1 : .75, h + .05, b.acc, 0));
}
/** What closes the lanes and the carved rooms wherever they meet the void: a wall with a porthole beside them, a lid above them. */
function giantHull() {
  const { floors } = crag(), w = .26, st = 0x3b4644, tile = [0xd6cdb8, 0xc9bda4, 0xb9c4bb]; for (let f = 0; f < floors.length; f++) { const y = f * FH;
    for (const q of bayRects((u, v) => airAt(f, u, v) && !bayKind(f + 1, u, v) && !airAt(f + 1, u, v))) { bayBox(q, y + FH - .3, y + FH, HULLC[hsh(...q) * 5 | 0], 1); detail(() => { for (let u = q[0]; u <= q[2] + 1; u += 2) box((u - .5) * M - .08, y + FH - .42, (q[1] - .5) * M + .01, (u - .5) * M + .08, y + FH - .31, (q[3] + .5) * M - .01, st, 11); if (q[2] - q[0] > 1 && q[3] - q[1] > 1) cyl((q[0] + q[2]) / 2 * M, y + FH, (q[1] + q[3]) / 2 * M, .7, .5, .5, 0x8f979d, 11, 12); }); }
    for (let i = 0; i < CN; i++) { const u = bayU(i), v = bayV(i); if (!airAt(f, u, v)) continue; const open = BESIDE.map(([a, b]) => voidAt(f, u + a, v + b)); BESIDE.forEach(([a, b], k) => { const lid = lidAt(f, u + a, v + b); if (!open[k] && !lid) return; at(u * M, y, v * M, [1, 3, 0, 2][k], () => { const h = M / 2, e = open[[3, 2, 0, 1][k]] ? w : 0, s = hsh(u, v, f, k), c = HULLC[hsh(u >> 2, v >> 2, f, k) * 5 | 0], z = h - .02; hullWall(-h, h, -.3, FH - .3, z, h + w, c, 1, [tile[f % 3], 17, 0], lid ? [] : [[0, 1.65, s < .3 ? .62 : .48, 20]], s); if (e) box(h, -.29, h, h + e, FH - .3, h + e, c, 1); solid(-h, -.3, z, h, FH - .3, h + w); detail(() => { box(-h, 0, h - .05, h, .22, z, st, 11); box(-h - .07, -.29, h + w, -h + .07, FH - .3, h + w + .08, st, 11); }); }); }); }
  }
}
/** Ribs, louvres, radiators and portholes on the machinery one sees from outside. */
function giantSkin() {
  const { floors } = crag(), st = 0x3b4644; floors.forEach(({ rock }, f) => { for (let i = 0; i < CN; i++) if (rock[i]) { const u = bayU(i), v = bayV(i); for (const [k, [a, b]] of BESIDE.entries()) { if (!voidAt(f, u + a, v + b)) continue; const s = hsh(u, v, f, k + 9), wide = hsh(u >> 1, v >> 1, f >> 1, k), h = M / 2, y = f ? -.29 : 0; at(u * M, f * FH, v * M, [1, 3, 0, 2][k], () => {
    box(-h + .012, y, h, -h + .16, FH - .31, h + .16, st, 11, 0, 31); box(-h + .16, FH - .55, h, h, FH - .31, h + .1, st, 11);
    if (wide < .22) for (let q = .3; q < 3.3; q += .24) box(-h + .3, q, h, h - .14, q + .09, h + .12, 0x6b7672, 11); else if (wide < .4) for (let q = -h + .3; q < h - .1; q += .2) box(q, .2, h, q + .05, 3.2, h + .3, 0xe4e6e0, 11);
    else if (s < .16) { box(-.5, 1.2, h, .5, 2.2, h + .08, st, 11); box(-.4, 1.3, h + .08, .4, 2.1, h + .09, s < .1 ? 0xffd9a0 : 0x20282c, s < .1 ? 14 : 11); } else if (s < .26) cyl(.3, y, h + .2, .16, .16, FH, pick([0xc2552d, 0x1f6f6b, 0xb8a48a]), 11, 8);
  }); } } });
}
/** What shows on the panels where machinery stands beside a lane. */
function giantWalls() {
  const { floors } = crag(), st = 0x2f3a38; for (const f of STREETS) { const { way, rock } = floors[f]; for (let i = 0; i < CN; i++) if (way[i]) for (const [k, [a, b]] of BESIDE.entries()) { const u = bayU(i) + a, v = bayV(i) + b; if (!inRock(u, v) || !rock[bayAt(u, v)] && !(f === 3 && oldBore(f, u, v) && Math.abs(Math.abs(u) - 6) > 1)) continue; const s = hsh(u, v, f, k), t = hsh(v, u, k, f); at(bayU(i) * M, f * FH, bayV(i) * M, [1, 3, 0, 2][k], () => at(0, 0, M / 2, 2, () => {
    box(.01 - M / 2, 0, 0, M / 2 - .01, .3, .04, st, 11); box(.01 - M / 2, 3.3, 0, M / 2 - .01, 3.42, .07, st, 11);
    if (s < .16) { box(-.95, .5, 0, .95, 2.3, .05, 0x7d8a86, 11); for (let y = .62; y < 2.2; y += .17) box(-.85, y, .05, .85, y + .06, .1, 0x5b6460, 11); }
    else if (s < .3) for (let j = 0; j < 4 + t * 3; j++) cyl(-.8 + j * .27, .04, .13, .05 + hsh(j, u) * .05, .05 + hsh(j, u) * .05, 3.6, [0xc2552d, 0x1f6f6b, 0xd9a13a, 0xb8a48a][(j + u) & 3], 11, 7);
    else if (s < .42) for (let j = 0; j < 3; j++) { box(-.95 + j * .65, 1.1, 0, -.4 + j * .65, 1.9, .16, 0x8b7f73, 11); box(-.87 + j * .65, 1.55, .16, -.48 + j * .65, 1.8, .17, j === (t * 3 | 0) ? 0xffd98a : 0xdfe5e8, j === (t * 3 | 0) ? 14 : 0); }
    else if (s < .53) { box(-.62, .02, 0, .62, 2.12, .03, st, 11); box(-.54, .06, .03, .54, 2.04, .07, HULLC[t * 5 | 0], 1); box(.34, .95, .07, .42, 1.15, .12, 0xd8dcdc, 11); }
    else if (s < .62) { for (const z of [-.42, .42]) box(z - .04, .3, 0, z + .04, 3.3, .05, 0xd9a13a, 11); for (let y = .5; y < 3.2; y += .34) box(-.4, y, .02, .4, y + .04, .06, 0xd9a13a, 11); }
    else if (s < .74) for (const x of [-.7, 0, .7]) box(x - .03, .3, 0, x + .03, 3.3, .05, st, 11);
  })); } }
}
/** Lamps under the ceilings of the lanes, and what a building this size needs beside them: ducts and pipes, wherever nothing is in their way. */
function giantPipes(mesh) {
  G = mesh; R = 0; const r = rng(4711), { p } = GIANT; for (const f of STREETS) { const { way } = crag().floors[f], y = (f + 1) * FH - .3, over = (u, v) => inRock(u, v) && way[bayAt(u, v)] === 1 && !airAt(f + 1, u, v);
    for (let i = 0; i < CN; i++) { const u = bayU(i), v = bayV(i); if (over(u, v) && (u + 2 * v + 300) % 3 === 0 && !besideStairs(f, u * M, v * M)) { const go = () => { box(u * M - .3, y - .07, v * M - .12, u * M + .3, y, v * M + .12, 0x3b4644, 11); box(u * M - .26, y - .09, v * M - .09, u * M + .26, y - .07, v * M + .09, 0xffe0b0, 14); }; if (!clash(tryOn(go), .01)) go(); LIGHTS[p].push([u * M, v * M, 7, PLAT[p].glow, y - .3]); }
      else if (way[i] === 2 && (u + 300) % 3 === 0 && (v + 300) % 2 === 0) { const Y = rockTop(u * M, v * M, f * FH), b = [u * M, Y - 1.1, v * M]; if (inWall(p, b[0], b[2], b[1], .5) || clash(tryOn(() => bx(...b, .6, .3, .6, 0)))) continue; beam([b[0], b[1], b[2]], [b[0], Y, b[2]], .04, .04, 0x2f3a38, 11); cyl(b[0], b[1] - .12, b[2], .34, .1, .3, 0x2f4a4a, 11, 12); cyl(b[0], b[1] - .16, b[2], .28, .28, .04, 0xffe0b0, 14, 12); LIGHTS[p].push([b[0], b[2], 13, PLAT[p].glow, b[1] - .4]); } }
    for (const along of [0, 1]) for (let b = -CU; b <= CU; b++) for (const o of [-1, 1]) for (const n of [0, 1]) { if (r() < .4) continue; const duct = !n && r() < .35, w = duct ? .24 : .07, h = duct ? .15 : .07, c = duct ? 0x9aa8a4 : pickR(r, [0xc2552d, 0x1f6f6b, 0xd9a13a, 0xb8a48a]), q = b * M + o * (duct ? 1.02 : 1.05 - n * .22), Y = y - (duct ? .2 : .1), bx2 = (a0, a1, d0, d1, y0, y1, c) => along ? box(d0, y0, a0, d1, y1, a1, c, 11) : box(a0, y0, d0, a1, y1, d1, c, 11), one = (a, e) => bx2(a, e, q - w, q + w, Y - h, Y + h, c), L = [];
      for (let a = -CU; a <= CU; a++) L.push((along ? over(b, a) : over(a, b)) && !clash(tryOn(() => one((a - .5) * M, (a + .5) * M)), .01)); for (const [ok, a, e] of runsOf(L)) if (ok && e - a > 2) piece(duct ? 'air duct' : 'pipe', () => { const x0 = (a - CU - .5) * M, x1 = (e - CU - .5) * M; one(x0, x1); for (let x = x0 + .4; x < x1; x += 1.5 * M) bx2(x - .03, x + .03, q - w - .04, q + w + .04, Y - h - .03, y, 0x2f3a38); }); } }
}
/** The bore through the rock that the trains use, and the station in it. It is as old as the platform, from the days when every cubic metre of air was
 * paid for: one low vault, platforms no wider than they need to be, a wall with doors of its own between them and the tracks, where there is none, and a
 * pressure door at every way in. */
function giantStation() {
  const { p } = GIANT, P = PLAT[p], y = 12, { x: hx, z: hz, h } = OLDST, x0 = 50 - hx, x1 = 50 + hx, st = 0x2f4a4a, wall = 0xd6cdb8, tile = 0x1f6f6b, X = GIANT.X; SPOTS = P.spots; const rn = RN = rng(900 + p), air = newRoom(x0, y - 1.8, -hz, x1, y + h, hz, 0xffe2b8, 1.1, 0), bore = newRoom(50 - X, 8, -4.1, 50 + X, y + 3.7, 4.1, 0xffd0a0, .35, 0);
  // the vault, from the wall over the platform to the crown, as points [z, height above the platform]
  const V = [[hz - .3, 2.35], [6, 3.05], [4.9, 3.42], [3.2, h], [0, h]], arch = (a, b, t, c, m) => { for (const s of [-1, 1]) V.forEach((q, i) => { const n = V[i + 1]; if (n) hex((s > 0 ? [n, q] : [q, n]).flatMap(e => [[a, y + e[1], s * e[0]], [b, y + e[1], s * e[0]], [a, y + e[1] + t, s * e[0]], [b, y + e[1] + t, s * e[0]]]), c, m); }); };
  R = bore; box(50 - X - 1, 10.2, -3.7, 50 + X + 1, 10.8, 3.7, 0x8f979d, 1, 1); for (const z of [-2.6, -1.1, 1.1, 2.6]) box(50 - X - 1, 10.8, z - .06, 50 + X + 1, 10.95, z + .06, 0xd8dcdc, 11);
  for (const s of [-1, 1]) { const a = Math.min(s * 3.75, s * 4.1), b = Math.max(s * 3.75, s * 4.1); for (const [e, w] of [[50 - X, x0], [x1, 50 + X]]) { box(e, 8, a, w, y + 3.7, b, 0x6f7f7a, 1, 1); for (let x = e + 1; x < w; x += M) box(x - .12, 8.01, s > 0 ? 3.6 : -3.75, x + .12, y + 3.6, s > 0 ? 3.75 : -3.6, st, 11); for (let x = e + 3; x < w; x += 9) { bx(x, y + 1.9, s * 3.64, .5, .12, .12, 0xffd9a0, 14); glow(x, s * 3.2, 7, P.glow, y + 1.9); } } box(x0, 8, a, x1, y - .6, b, 0x8f979d, 1, 1); }
  for (const [e, w] of [[50 - X, x0], [x1, 50 + X]]) box(e, y + 3.55, -4.08, w, y + 3.69, 4.08, 0x5b6460, 1, 1, 60);
  R = 0; for (const e of [50 - X, 50 + X]) { for (const s of [-1, 1]) { box(e - .7, 7.96, s > 0 ? 3.5 : -4.4, e + .7, y + 4, s > 0 ? 4.4 : -3.5, 0xe8553a, 11, 1); box(e - .74, y + .2, s > 0 ? 3.44 : -3.5, e + .74, y + 3.2, s > 0 ? 3.5 : -3.44, 0xffd9a0, 14); } box(e - .7, y + 3.5, -4.4, e + .7, y + 4, 4.4, 0xe8553a, 11, 1); }
  R = air; arch(x0 + .02, x1 - .02, .1, 0xe6dfcd, 17); for (let x = x0 + M / 2; x < x1; x += M) arch(x - .11, x + .11, -.09, st, 11);
  // where the bore comes in: a frame with the leaves of a gate drawn back into it
  for (const [e, s] of [[x0, 1], [x1, -1]]) { const f = (z0, y0, z1, y1, d, c, m, o = 0) => box(Math.min(e - s * o, e + s * d), y0 - o, z0, Math.max(e - s * o, e + s * d), y1, z1, c, m, 1); /* the last lies o in front of the others */ for (const q of [-1, 1]) { f(q > 0 ? 3.7 : .02 - hz, y, q > 0 ? hz - .02 : -3.7, y + h, .25, wall, 17); f(q > 0 ? 3.66 : -4.3, y, q > 0 ? 4.3 : -3.66, y + 3.3, .5, st, 11, .012); f(q > 0 ? 3.5 : -3.7, y - .5, q > 0 ? 3.7 : -3.5, y + 3.2, .2, 0xd9a13a, 11, .024); } f(-4.3, y + 3.25, 4.3, y + h, .5, st, 11); for (let z = -3.9; z < 4; z += .65) bx(e + s * .52, y + 3.33, z, .06, .09, .09, 0x8fa3ae, 11); }
  for (const s of [-1, 1]) {
    const bz = (a, ya, za, b, yb, zb, ...o) => box(a, ya, Math.min(s * za, s * zb), b, yb, Math.max(s * za, s * zb), ...o), face = s > 0 ? 2 : 0, doors = [-6 * M, 6 * M].map(q => 50 + q), in0 = hz - .3;
    bz(x0, y - .6, 3.7, x1, y, hz, 0xc9bda4, 5, 1); bz(x0, y, 3.7, x1, y + .012, 4.02, 0xffd05a, 0, 0, 4); bz(x0 + .03, y - .16, 3.69, x1 - .03, y - .06, 3.7, 0xffd9a0, 6); for (const x of [x0 + .1, x1 - .1]) at(x, 0, 0, 0, () => { });
    // the screen that keeps the air in: steel below, thick round panes above, and a collar at every door that the train stops against
    const sz = SCREEN.z, sw = SCREEN.w, at5 = TRAIN_DOORS.map(d => 50 + d * s).sort((a, b) => a - b); let q0 = x0; for (const d of [...at5, 1e3]) { const q1 = Math.min(d - .86, x1); at(0, y, 0, s > 0 ? 0 : 2, () => { const [L, H] = s > 0 ? [q0, q1] : [-q1, -q0], n = Math.max(1, Math.round((H - L) / 1.55)); hullWall(L, H, 0, h - .02, sz, sz + sw, 0x4d6b67, 11, [0x4d6b67, 11, R], Array.from({ length: n }, (_, i) => [lerp(L, H, (i + .5) / n), 1.6, Math.min(.5, (H - L) / n / 2 - .12), 24]), .4); solid(L, 0, sz, H, h, sz + sw); });
      if (d < 1e3) { bz(d - .86, y + 2.25, sz, d + .86, y + h - .02, sz + sw, 0x4d6b67, 11, 1); for (const e of [-1, 1]) bz(d + e * .86 - .05, y, 3.47, d + e * .86 + .05, y + 2.35, sz + sw + .05, 0xd9a13a, 11); bz(d - .91, y + 2.24, 3.47, d + .91, y + 2.35, sz + sw + .05, 0xd9a13a, 11); bz(d - .86, y - .1, 3.47, d + .86, y + .014, 3.75, 0x3b4644, 11, 1); bz(d - .3, y + 2.5, sz + sw, d + .3, y + 2.62, sz + sw + .05, 0xffd9a0, 14); } q0 = d + .86; }
    // walls: tiles below, plaster above, and a round-shouldered steel frame at each way in
    let a = x0 + .02; for (const d of [...doors, 1e3]) { const e = Math.min(d - 1.05, x1 - .02); bz(a, y, in0, e, y + 1.15, hz, tile, 17, 1); bz(a, y + 1.15, in0, e, y + 1.22, hz - .02, 0xe0cfae, 0); bz(a, y + 1.22, in0, e, y + 3.7, hz, wall, 17, 1); a = d + 1.05; } for (const d of doors) {
      bz(d - 1.05, y + 2.35, in0, d + 1.05, y + 3.7, hz, wall, 17, 1); bz(d - 1.3, y, in0 - .2, d - .95, y + 2.6, hz + .06, st, 11, 1); bz(d + .95, y, in0 - .2, d + 1.3, y + 2.6, hz + .06, st, 11, 1); bz(d - 1.3, y + 2.3, in0 - .2, d + 1.3, y + 2.6, hz + .06, st, 11, 1); for (const q of [-1, 1]) for (const k of [0, 1]) bz(d + (q > 0 ? .75 - k * .0 + k * .1 : -.95), y + 2.1 + k * .1, in0 - .2, d + (q > 0 ? .95 : -.75 - k * .1), y + 2.2 + k * .1, hz + .06, st, 11); bz(d - .95, y, in0 - .2, d + .95, y + .013, hz, 0xd9a13a, 11, 0, 4);
      // its leaf stands open against the wall, thick as an arm, with the wheel that pulls the bolts
      const lx = d - 2.32; piece('pressure door', () => { bz(lx - .98, y + .06, in0 - .26, lx + .98, y + 2.26, in0 - .06, 0x4d6b67, 11, 1); bz(lx - .8, y + .24, in0 - .29, lx + .8, y + 2.08, in0 - .26, 0x3f5a57, 11); at(lx, y + 1.2, s * (in0 - .34), face, () => { for (let i = 0; i < 12; i++) { const u = i / 12 * 6.28319, w = (i + 1) / 12 * 6.28319; beam([Math.cos(u) * .3, Math.sin(u) * .3, 0], [Math.cos(w) * .3, Math.sin(w) * .3, 0], .04, .04, 0xd9a13a, 11); } for (const u of [.4, 2.5, 4.6]) beam([0, 0, 0], [Math.cos(u) * .3, Math.sin(u) * .3, 0], .035, .035, 0xd9a13a, 11); }); });
      at(d, y + 2.86, s * (in0 - .02), face, () => { const e = sign('Third Street ' + (s > 0 ? 'South' : 'North'), 0, 0, .05, .26, { bg: '#2f4a4a', fg: '#ffe2b0', em: 1.4 }); box(-e[0] / 2 - .05, -.19, 0, e[0] / 2 + .05, .19, .04, st, 11); });
      at(d + 1.75, y + 1.6, s * in0, face, () => { cyl(0, 0, .06, .02, .02, .01, st); box(-.17, -.17, 0, .17, .17, .06, 0xb8a48a, 11); box(-.13, -.13, .06, .13, .13, .07, 0xf4efe4, 0); beam([0, 0, .08], [.07, .08, .08], .016, .016, 0xc2552d); }); }
    // folding seats, name plates, the time of the next train
    at(0, y, 0, 0, () => { for (const x of [24.5, 40.5, 46, 57, 61.2, 74]) F.seatBench(x, s * (in0 - .3), face, 1.7, 0x8a5a38, .4); for (let i = 0; i < 9; i++) spot(25 + rn() * 50, 0, s * (4.5 + rn() * .9), face, 'platform'); });
    for (const x of [28, 50, 72]) at(x, y + 1.85, s * (in0 - .01), face, () => { const e = sign(P.name, 0, 0, .05, .62, { bg: '#c2552d' }); box(-e[0] / 2 - .08, -.42, 0, e[0] / 2 + .08, .42, .04, 0xf4efe4, 11); });
    for (const x of [38, 62]) at(x, y + 2.82, s * 5.15, 1, () => { box(-.95, -.29, -.05, .95, .29, .05, 0x23282e, 11); for (const k of [0, 2]) at(0, 0, 0, k, () => putScreen(p, 0, 0, .07, 1.84, .46)); for (const q of [-.8, .8]) box(q - .02, .29, -.02, q + .02, .62, .02, st, 11); });
    at(53.2, y + 2.4, s * (in0 - .01), face, () => { box(-.3, -.16, 0, .3, .16, .05, 0x23282e, 11); putScreen('clock', 0, 0, .06, .54, .26); });
    at(43.2, y + 1.62, s * (in0 - .01), face, () => { box(-1.1, -.62, 0, 1.1, .62, .04, 0x23282e, 11); putScreen('plan', 0, 0, .05, 2.05, 1.1); });
    for (let x = x0 + M; x < x1 - 1; x += 2 * M) { box(x - .8, y + 3.2, s * 5.35 - .07, x + .8, y + 3.27, s * 5.35 + .07, 0xffe6c4, 6); glow(x, s * 5.1, 6, P.glow, y + 3); }
    for (const [q, r2, c] of [[in0 - .13, .07, 0xc2552d], [in0 - .3, .045, 0xb8a48a]]) box(x0 + .04, y + 2.68 - r2 + (r2 < .05 ? .18 : 0), s * q - r2, x1 - .04, y + 2.68 + r2 + (r2 < .05 ? .18 : 0), s * q + r2, c, 11);
  }
  SPOTS = null;
}
