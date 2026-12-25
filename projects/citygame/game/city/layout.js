// Where everything stands. Lantern: a terraced hill town on an irregular deck. Mast: ring streets on a disc round a central spire.
// Warren, halfway along the line, is one building as large as a whole platform: see giant.js.
const PX = 300, B = [], BRIDGES = [], JOINS = [];
const PLAT = [
  { name: 'Lantern', cx: -PX, s: 1, stop: 50, lamp: '1.,.62,.32', glow: '255,185,110', bulb: 0xffd9a0, ground: 0xb59a7c, way: 0xc8b08c, soffit: 0x8a6a4c, edge: 0xe0cfae, metal: 0x3a4a52, acc: [0xb5452c, 0x2f6f63, 0xd79a2b], pal: [0xb4583c, 0xe9cf9f, 0xf0e4cc, 0x9c4a35, 0xd9a07c, 0xc7cba6, 0xe6b98f, 0xcf7a52], names: ['Juniper House', 'Marmalade Court', 'The Pantry', 'Saltbox', 'Wicker Row', 'Halfmoon House', 'Copper Kettle', 'Pilot Lofts', 'Orchard Stack', 'Teasel House', 'The Drapery', 'Finch Building', 'Sunday Tower', 'Quince Court', 'Lamplighter', 'Bellwether', 'Paper Mill', 'The Terraces', 'Honeycomb', 'Larder Lane', 'Old Customs', 'Thimble Tower', 'Cooper Yard', 'Rookery', 'Tin Whistle', 'Hearthside', 'Candlewick', 'Mustard House', 'The Loft', 'Pepper Pot', 'Nine Elms', 'Swift House', 'Button Works', 'Treacle Mill', 'Inkwell', 'Fennel House', 'Crook House', 'The Buttery', 'Acorn Stack', 'Starling', 'Plum Tower', 'Weathervane', 'Dovecote', 'Bramble', 'Kiln House', 'Barley Loft'] },
  { name: 'Mast', cx: PX, s: -1, stop: 50, lamp: '.62,.82,1.', glow: '180,215,255', bulb: 0xeaf4ff, ground: 0xc2cacd, way: 0xa9b8bf, soffit: 0xaebcc4, edge: 0xf4f6f6, metal: 0xf4f6f6, acc: [0x2b5a9c, 0xdfe5e8, 0xe8703a], pal: [0xf4f6f6, 0xdbe3e6, 0xaebcc4, 0xf4f6f6, 0x8fa3ae, 0xcfe0e2, 0x5b6b76, 0xe8ecec], names: ['The Mast', 'Meridian Labs', 'Apogee House', 'Tether Works', 'The Institute', 'Gyre Building', 'Plumbline', 'Northlight', 'Vernier Tower', 'Ballast House', 'Kestrel Point', 'The Assay', 'Halyard', 'Syncline', 'Parallax Tower', 'Cooling Hall', 'Lodestar', 'Isobar House', 'Sextant', 'Greenframe', 'Windlass', 'Bowline Court', 'Quadrant', 'Heliograph', 'Tidal House', 'Zenith', 'Albedo', 'Caisson', 'Perigee', 'Gantry', 'Spindle House', 'Datum', 'Airlock One', 'Umbra', 'Catenary', 'Ratchet', 'Solstice', 'Node Nine', 'Keystone', 'Ecliptic', 'Pinion', 'Vantage', 'Truss House', 'Cirrus', 'Fathom'] },
  { name: 'Warren', cx: 0, s: 1, stop: 0, lamp: '1.,.74,.45', glow: '255,212,160', bulb: 0xffe6c0, ground: 0x9c8b78, way: 0xc7ad86, soffit: 0x6f7f7a, edge: 0xc2552d, metal: 0x3f5a57, acc: [0xc2552d, 0x1f6f6b, 0xd9a13a], pal: [0xb8a48a, 0x7d8a86, 0xd6c3a0, 0x9a5a3c, 0x55706c, 0xc9b48c, 0x8b7f73, 0xe0cfae], names: ['The Larder', 'Flue House', 'Mitre Block', 'Cistern', 'The Bindery', 'Hopper', 'Third Kitchen', 'Coil Works', 'Pantechnicon', 'The Ledger', 'Damper', 'Saltcellar', 'Ropewalk', 'The Dumbwaiter', 'Boiler Row', 'Treadle', 'The Archive', 'Loom End', 'Skylight', 'Gasket', 'Wainscot', 'The Knot', 'Muffle House', 'Crosshead', 'Tumbler', 'The Banister', 'Kettledrum', 'Mezzanine', 'Clinker', 'The Undercroft', 'Rafter', 'Scullery', 'Bobbin', 'Landing Nine', 'The Vestibule', 'Dovetail'] }];
/** The numbers of all platforms, one empty list for each, and the platform a place belongs to: the one it is nearest to. */
const PS = PLAT.map((_, p) => p), perPlat = () => PLAT.map(() => []), platAt = x => { let b = 0; for (const p of PS) if (Math.abs(PLAT[p].cx - x) < Math.abs(PLAT[b].cx - x)) b = p; return b; };
const GATES = perPlat(), SKY = perPlat();
const REG = perPlat(); // walkable regions per platform: {h, pts}
const WALLS = perPlat(); // terrace fronts: {hi, lo, pts}
const STAIRS = perPlat(); // {x, z, a (downhill), hi}
const CLIMBS = []; // stair streets: {p, name, F (z runs uphill from the first step), y0, n (storeys), w, len, ends: the houses on both sides}
const RIM = perPlat();
const HB = {}; // houses near a point are found through the plain list
const area = P => Math.abs(P.reduce((s, p, i) => { const q = P[(i + 1) % P.length]; return s + p[0] * q[1] - q[0] * p[1]; }, 0)) / 2;
/** Deck height at a world position, or null off the edge. */
function deckH(x, z) { const p = platAt(x); for (const r of REG[p]) if (x > r.bb[0] && x < r.bb[2] && z > r.bb[1] && z < r.bb[3] && inPoly(r.pts, x, z)) return r.h; return null; }
const norm = a => Math.atan2(Math.sin(a), Math.cos(a));

// ---------- building shapes. rect: tiers of whole window bays. poly: n sides, radius and twist per floor, always one open room.
const rh = (r, a, b) => a + (Math.pow(r(), 1.7) * (b - a + 1) | 0); // mostly low, now and then a giant
const ri = (r, a, b) => a + (r() * (b - a + 1) | 0);
const SHAPES = {
  round: (r, hi) => { const R = 9.6 + r() * 2.4; return { n: 20, R: () => R, tw: () => 0 }; },
  drum: (r, hi) => ({ n: 16, R: f => f < 4 ? 12.4 : f < hi * .6 ? 10.4 : 9, tw: () => 0 }),
  hex: r => { const R = 10.6 + r() * 1.6; return { n: 6, R: () => R, tw: () => 0 }; },
  oct: (r, hi) => { const R = 11.6; return { n: 8, R: f => f > hi * .66 ? R - 2 : R, tw: () => Math.PI / 8 }; },
  twist: r => { const k = (r() < .5 ? -1 : 1) * (.05 + r() * .03); return { n: 4, R: () => 13.2, tw: f => Math.PI / 4 + f * k }; },
  twist6: r => ({ n: 6, R: () => 11.4, tw: f => f * .09 }),
  spindle: (r, hi) => ({ n: 14, R: f => 8.6 + 4.2 * Math.sin(Math.PI * Math.min(1, (f + 1) / (hi + 2))), tw: () => 0 }),
  trumpet: (r, hi) => ({ n: 16, R: f => 8.4 + 4.4 * Math.pow(f / hi, 3) + (f < 2 ? 1.6 - f * .8 : 0), tw: () => 0 }),
  pent: r => { const R = 11.4 + r(); return { n: 5, R: () => R, tw: () => .3 }; },
  tri: () => ({ n: 3, R: () => 16.4, tw: () => Math.PI / 3 }),
  stack: r => { const s = r() * 9 | 0; return { n: 4, R: f => [13, 11.9, 13, 12.4][(f + s >> 2) & 3], tw: f => Math.PI / 4 + (((f + 40 >> 2) + s) % 3 - 1) * .16 }; },
  mast: () => ({ n: 18, R: f => f < 2 ? 11.5 : f >= 18 && f <= 20 ? [14.5, 17, 14.5][f - 18] : f >= 31 && f <= 33 ? [12, 14, 12][f - 31] : 8.3, tw: () => 0 }),
};
/** A rectangle W by D whose middle lies ox, oz from the lift core: [x0, z0, x1, z1]. */
const rectAt = (W, D, ox = 0, oz = 0) => [ox - W / 2, oz - D / 2, ox + W / 2, oz + D / 2];
/** Where the walls of a square floor stand, measured from the core. Every floor may have its own rectangle, off the middle too, as long as the core is inside. */
const ext = (b, f) => { if (f >= b.hi || f < b.lo) return [0, 0, 0, 0]; if (f < b.g - 1) return rectAt(...b.hang); let t = b.tiers[0]; for (const q of b.tiers) if (f >= q[0]) t = q; return rectAt(t[1], t[2], t[3], t[4]); };
/** One side of a rectangle as a wall sees it: r quarter turns from +z, h from the core, x0..x1 along it. */
const side = (E, r) => r === 0 ? { h: E[3], x0: E[0], x1: E[2] } : r === 1 ? { h: E[2], x0: -E[3], x1: -E[1] } : r === 2 ? { h: -E[1], x0: -E[2], x1: -E[0] } : { h: -E[0], x0: E[1], x1: E[3] };
/** How far each side of a floor steps in from the floor below; negative where it hangs over. */
const setbacks = (b, f) => { const A = ext(b, f), D = ext(b, f - 1); return [0, 1, 2, 3].map(r => side(D, r).h - side(A, r).h); };
const SHUT = { shut: 1 };
/** The block of the same building that stands right against bay i of a wall, if there is one, or SHUT where something else does. */
/** The bay of Warren behind bay i of a wall. */
const bayPast = (b, w, i) => { const u = w.x0 + (i + .5) * (w.x1 - w.x0) / w.n, h = w.h + .4, c = Math.cos(w.a), s = Math.sin(w.a); return toW(b.F, u * c + h * s, h * c - u * s).map(v => Math.round(v / M)); };
const mate = (b, f, w, i) => { if (!b.grp) return null; const u = w.x0 + (i + .5) * (w.x1 - w.x0) / w.n, h = w.h + .4, c = Math.cos(w.a), s = Math.sin(w.a), q = toW(b.F, u * c + h * s, h * c - u * s); if (isGiant(b)) { const [i, j] = q.map(v => Math.round(v / M)); if (bayKind(f, i, j) === 2 || oldBore(f, i, j) || inBooks(f, i, j) || lidAt(f, i, j)) return SHUT; } return b.grp.find(o => o !== b && f >= o.g && f < o.hi && inPoly(footAt(o, f), ...q)) || null; };
/** The stretches of one side of a roof or terrace that no neighbouring block closes: those need a railing. */
function openRuns(b, f, s, r) { if (!b.grp) return [[s.x0, s.x1]]; const n = Math.round((s.x1 - s.x0) / M), w = { ...s, a: r * HPI, n }, o = []; for (let i = 0; i < n; i++) if (!mate(b, f, w, i) && !mate(b, f - 1, w, i)) { const x = s.x0 + i * M, l = o[o.length - 1]; l && Math.abs(l[1] - x) < .01 ? l[1] = x + M : o.push([x, x + M]); } return o; }
/** Outer polygon of a floor in building space, clockwise from +z. */
const pts = (b, f, grow = 0) => { if (b.poly) { const g = Math.max(b.g, Math.min(b.hi - 1, f)), R = b.poly.R(g) + grow / Math.cos(Math.PI / b.poly.n), t = b.poly.tw(g), out = []; for (let i = 0; i < b.poly.n; i++) { const a = t + i * 2 * Math.PI / b.poly.n; out.push([Math.sin(a) * R, Math.cos(a) * R]); } return out; } const [x0, z0, x1, z1] = ext(b, Math.min(f, b.hi - 1)); return [[x0 - grow, z1 + grow], [x1 + grow, z1 + grow], [x1 + grow, z0 - grow], [x0 - grow, z0 - grow]]; };
/** Outer walls of a floor: a = facing angle, h = distance from the core axis, x0..x1 along it, n window bays. */
function walls(b, f) {
  if (!b.poly) { const E = ext(b, f); return [0, 1, 2, 3].map(r => { const s = side(E, r); return { r, a: r * HPI, ...s, n: Math.round((s.x1 - s.x0) / M) }; }); }
  const { n } = b.poly, R = b.poly.R(f), t = b.poly.tw(f), hl = R * Math.sin(Math.PI / n), h = R * Math.cos(Math.PI / n); return Array.from({ length: n }, (_, i) => ({ r: i, a: t + (i + .5) * 2 * Math.PI / n, h, x0: -hl, x1: hl, n: Math.max(1, Math.round(2 * hl / M)) }));
}
/** The window bay a direction from the core passes through: position and facing in building space. */
function doorAt(b, f, ang) { for (const w of walls(b, f)) { const d = norm(ang - w.a); if (Math.abs(d) > 1.55) continue; const x = w.h * Math.tan(d); if (x < w.x0 - 1e-6 || x > w.x1 + 1e-6) continue; const m = (w.x1 - w.x0) / w.n, i = Math.min(w.n - 1, Math.max(0, Math.floor((x - w.x0) / m + 1e-6))), cx = w.x0 + (i + .5) * m, c = Math.cos(w.a), s = Math.sin(w.a); return { r: w.r, i, x: cx * c + w.h * s, z: -cx * s + w.h * c, a: w.a }; } return null; }
/** Every window bay of a floor that could hold a door. */
const bays = (b, f) => walls(b, f).flatMap(w => { const m = (w.x1 - w.x0) / w.n, c = Math.cos(w.a), s = Math.sin(w.a); return Array.from({ length: w.n }, (_, i) => { const u = w.x0 + (i + .5) * m, x = u * c + w.h * s, z = -u * s + w.h * c; return { ang: Math.atan2(x, z), x, z, a: w.a, r: w.r, i, off: Math.abs(u) }; }); });
/** On a floor of shops the only ways in and out are the ends of the corridor and, in a slim house, the wall along it. */
const shopWall = (b, f, d) => !!b.shops?.includes(f) && intoRooms(b, f, d);
/** Would a door here open against the shaft of the second lift? */
const byShaft = (b, d) => { const R = coreEnd(b), x = d.x - Math.sin(d.a) * 1.1, z = d.z - Math.cos(d.a) * 1.1; return R > CW && x > CW - .9 && x < R + .9 && z > .3 && z < 4.9; };
/** One door for every stretch of wall where the floor outside is good: the middle of each wall, or of each run round a many-sided tower. */
function doorsWhere(b, f, ok) {
  const L = bays(b, f), good = L.map(d => { const q = toW(b.F, d.x + Math.sin(d.a) * 1.5, d.z + Math.cos(d.a) * 1.5); d.q = q; return ok(q, d) && !byShaft(b, d) && !(isGiant(b) && besideStairs(f, ...q)); }), out = [];
  if (!b.poly) { for (let r = 0; r < 4; r++) { const c = L.filter((d, i) => d.r === r && good[i]).sort((p, q) => p.off - q.off); if (c.length) out.push(c[0]); } return out; }
  const n = L.length; if (good.every(Boolean)) return [0, 1, 2, 3].map(k => L[Math.round(k * n / 4) % n]); const s = good.indexOf(false); for (let i = 1; i <= n;) { if (!good[(s + i) % n]) { i++; continue; } let j = i; while (j <= n && good[(s + j) % n]) j++; const l = j - i, m = Math.hypot(L[0].x, L[0].z) * 6.28 / n * l, k = m > 14 ? 2 : 1; for (let q = 0; q < k; q++) out.push(L[(s + i + Math.floor(l * (q + .5) / k)) % n]); i = j; } return out;
}
const openings = (b, f) => (b.doors[f] || []).map(d => ({ ...doorAt(b, f, d.ang), to: d.to, deck: d.deck, sky: d.sky, join: d.join, climb: d.climb }));
const foot = b => pts(b, b.g).map(p => toW(b.F, ...p));
/** Widest outline over all floors, used to keep neighbours apart; twisting towers get their full circle. */
const widest = b => { let best = null, R = 0; for (let f = b.g; f < b.hi; f++) { const P = pts(b, f), q = Math.max(...P.map(p => Math.hypot(...p))); if (q > R + .01) { R = q; best = P; } } if (b.shape && /twist|stack/.test(b.shape)) best = Array.from({ length: 14 }, (_, i) => [Math.sin(i / 14 * 6.28319) * R, Math.cos(i / 14 * 6.28319) * R]); if (b.grp) { const E = b.tiers.reduce((e, t) => { const q = rectAt(...t.slice(1)); return [Math.min(e[0], q[0]), Math.min(e[1], q[1]), Math.max(e[2], q[2]), Math.max(e[3], q[3])]; }, [0, 0, 0, 0]); best = [0, 1, 2, 3].map(r => { const s = side(E, r), c = Math.cos(r * HPI), n = Math.sin(r * HPI); return [s.x0 * c + s.h * n, s.h * c - s.x0 * n]; }); } return best.map(p => toW(b.F, ...p)); };
const footAt = (b, f) => pts(b, f).map(p => toW(b.F, ...p));

const KIT = { arcade: { pw: .62, sill: .5, head: 3.35 }, timber: { pw: .7, sill: 1, head: 2.9 }, bay: { pw: .55, sill: .55, head: 3 }, shutter: { pw: .86, sill: .75, head: 2.95 }, plain: { pw: .5, sill: .85, head: 3 }, stone: { pw: .8, sill: .9, head: 2.8 }, pagoda: { pw: .3, sill: .7, head: 2.9 }, green: { pw: .4, sill: .8, head: 3 }, patch: { pw: .35, sill: .7, head: 2.9 }, fins: { pw: .12, sill: .4, head: 3.4 }, louver: { pw: .1, sill: .3, head: 3.3 }, grid: { pw: .3, sill: 0, head: 3.3 }, diagrid: { pw: .08, sill: .2, head: 3.5 }, curtain: { pw: .06, sill: 0, head: 3.62 }, ribbon: { pw: .04, sill: 1.05, head: 3 }, capsule: { pw: .42, sill: .8, head: 2.9 } };
// colour districts: Lantern by quarter, Mast by sector
const QUARTER = [
  [{ c: [0x9c4a35, 0xb4583c, 0x7d4038, 0xc47a55], a: [0x2f6f63, 0xf0e4cc, 0x23282e] }, { c: [0xe8b04a, 0xf0d9a0, 0xd9785a, 0xf0e4cc], a: [0xb5452c, 0x2f6f63, 0x3f5f8a] }, { c: [0x7fa8a0, 0x9dbcc8, 0xf4f1e6, 0xc9d8c0], a: [0x2b5a7c, 0xe0a030, 0xf4efe4] }, { c: [0xc96a7a, 0xe9b0a0, 0x8a5a78, 0xf0dcd0], a: [0x5b3f2c, 0xe0b04c, 0x3a4a52] }, { c: [0x8f8a80, 0xb0a890, 0x6f7a6a, 0xd8cdb0], a: [0xb5452c, 0x4f6a4a, 0x3f5f8a] }],
  [{ c: [0xf4f6f6, 0xe8ecec, 0xdbe3e6], a: [0x2b5a9c, 0xe8703a, 0xf0c84a] }, { c: [0x23282e, 0x3a434c, 0x5b6b76], a: [0x3fc4b0, 0xe8703a, 0xdfe5e8] }, { c: [0xc88a5a, 0xa86a48, 0xe0c0a0], a: [0x2f6a5a, 0xf4f6f6, 0x23282e] }, { c: [0x6fa89a, 0x4f8a80, 0xcfe0d8], a: [0xf4f6f6, 0xc88a5a, 0xe9a8a0] }, { c: [0xf0c84a, 0xe9a8a0, 0xf4e0c0, 0xe8703a], a: [0x2b5a9c, 0xf4f6f6, 0x23282e] }, { c: [0x3f6fae, 0x9fb8d8, 0xe8ecf4], a: [0xe8703a, 0xf0c84a, 0xf4f6f6] }],
  [{ c: [0xb8a48a, 0xd6c3a0, 0x9c8a74], a: [0xc2552d, 0x1f6f6b, 0xe0cfae] }, { c: [0x4d6b67, 0x6f8c86, 0x2f4a4a], a: [0xd9a13a, 0xe0cfae, 0xc2552d] }, { c: [0x9a4a30, 0xb8653f, 0x7a3f30], a: [0xe0cfae, 0x1f6f6b, 0x23282e] }, { c: [0xd9a13a, 0xe6c070, 0xc48a3a], a: [0x2f4a4a, 0x9a4a30, 0xf0e4cc] }, { c: [0x7d8a86, 0xa8b0a6, 0x5b6460], a: [0xc2552d, 0xd9a13a, 0xf0e4cc] }, { c: [0xc7a9a0, 0x9a6a70, 0xe0cfc0], a: [0x2f4a4a, 0xd9a13a, 0x23282e] }]];
const quarter = b => { const x = b.x - PLAT[b.p].cx, q = QUARTER[b.p]; if (b.p) return q[Math.hypot(x, b.z) < 14 ? 0 : (Math.floor((Math.atan2(x, b.z) / 6.28319 + 1) * 6 + (Math.hypot(x, b.z) > 71 ? 2 : 0))) % 6]; return q[b.z < -58 ? 2 : b.z < -24 ? x < 5 ? 1 : 3 : b.z > 50 ? 4 : x < -20 ? 0 : x < 25 ? 1 : 3]; };
/** One vertical stretch of a tower with its own façade, colours and material. */
function section(b, r, f0, last, kit) {
  const L = !b.p, pool = L ? ['arcade', 'timber', 'bay', 'shutter', 'plain', 'stone', 'pagoda', 'green', 'patch', 'shutter', 'bay'] : b.poly ? ['curtain', 'fins', 'louver', 'ribbon', 'capsule', 'green', 'patch', 'plain'] : ['fins', 'louver', 'grid', 'diagrid', 'curtain', 'ribbon', 'capsule', 'green', 'patch', 'arcade']; if (b.p === 2) pool[pool.indexOf('capsule')] = 'plain'; if (b.p) for (const k of ['stone']) if (r() < .3) pool.push(k); let k = kit; while (!k || !kit && last && k === last.kit) k = pickR(r, pool);
  const Q = r() < .82 ? quarter(b) : pickR(r, QUARTER[b.p]); let c = last && r() < .3 ? last.c : pickR(r, Q.c), acc = pickR(r, Q.a), m = L ? { arcade: 15, stone: 19, pagoda: 17, green: r() < .5 ? 15 : 17, patch: 1, bay: r() < .5 ? 15 : 17, plain: r() < .6 ? 15 : 17 }[k] ?? 17 : k === 'ribbon' ? 0 : k === 'stone' ? 19 : k === 'arcade' ? 17 : r() < .3 ? 11 : 1;
  if (k === 'timber') { c = pickR(r, [0xf3ead6, 0xf0dcb4, 0xe9c9b0, 0xdfe0cc, 0xd9a878]); acc = 0x5b3f2c; } return { f0, kit: k, st: KIT[k], c, acc, m, trim: L ? m === 15 ? 0xeadfca : c : c, balc: L ? !['bay', 'pagoda', 'stone'].includes(k) && r() < .8 : ['ribbon', 'plain', 'green', 'patch'].includes(k), solid: r() < .3 && !['timber', 'capsule'].includes(k) ? 1 << ri(r, 0, 8) : 0 };
}
/** The tower as it looks at floor f. */
const view = (b, f) => { let s = b.seg[0]; for (const q of b.seg) if (f >= q.f0) s = q; return Object.assign(Object.create(b), s); };
function mkBuilding(p, name, x, z, a, o, r) {
  const L = !p, b = { id: B.length, p, name, x: PLAT[p].cx + x, z, a, g: 0, lo: 0, hang: [SIZES[1], SIZES[2]], doors: {}, rooms: {}, ext: [], seed: r() * 1e6 | 0, c: pickR(r, PLAT[p].pal), acc: pickR(r, PLAT[p].acc), solid: 0, ...o };
  b.F = mkFrame(b.x, b.z, a); if (b.shape) { b.poly = SHAPES[b.shape](r, b.hi); b.tiers = [[0, SIZES[0], SIZES[0]]]; }
  const need = b.hi - b.g, cuts = [b.lo], secs = need < 8 || r() < .22 ? 1 : need < 15 || r() < .4 ? 2 : 3; for (let i = 1; i < secs; i++) cuts.push(b.g + Math.round(need * (i + (r() - .5) * .5) / secs)); let last = null; b.seg = cuts.map(f0 => last = section(b, r, f0, last)); if (o.kit) b.seg[0] = section(b, r, b.lo, null, o.kit); Object.assign(b, b.seg[0]);
  b.roof = r() * 5 | 0; b.use = o.use || (p ? pickR(r, [['lab', 'office', 'flat'], ['office', 'lab'], ['school', 'office'], ['clinic', 'lab', 'hotel'], ['flat', 'office'], ['lab', 'studio']]) : pickR(r, [['flat'], ['flat', 'hotel'], ['studio', 'flat'], ['hotel', 'flat'], ['flat', 'school', 'flat'], ['studio', 'flat']]));
  B.push(b); b.fp = foot(b); b.mp = widest(b); b.rad = Math.max(...Array.from({ length: b.hi - b.lo }, (_, i) => Math.max(...pts(b, b.lo + i).map(q => Math.hypot(...q))))); return b;
}
const pickR = (r, a) => a[r() * a.length | 0];
/** Free distance around a point at deck level: to buildings, station, stairs, edges. Negative = blocked. */
function clear(p, x, z, skip, own) {
  let d = 1e9; const fk = skip && !own ? 'mp' : 'fp'; for (const b of B) if (b.p === p && b !== skip && (own || !skip?.grp || b.grp !== skip.grp) && Math.abs(b.x - x) + Math.abs(b.z - z) < 70) d = Math.min(d, sdPoly(b[fk], x, z)); for (const h of HOUSES) if (h.p === p && !h.host && Math.abs(h.x - x) + Math.abs(h.z - z) < 24) d = Math.min(d, sdPoly(h.fp, x, z)); for (const w of WALLS[p]) for (let i = 0; i < w.pts.length - 1; i++) d = Math.min(d, sdSeg(w.pts[i], w.pts[i + 1], x, z) + (skip && !own ? .4 : 0)); for (let i = 0; i < RIM[p].length; i++) d = Math.min(d, sdSeg(RIM[p][i], RIM[p][(i + 1) % RIM[p].length], x, z));
  const lx = stationX(p, x); if (p === GIANT.p) d = Math.min(d, rockD(0, x, z)); else d = Math.min(d, Math.max(20.67 - lx, lx - 78.4, Math.abs(z) - 12.33)); for (const s of STAIRS[p]) { const [u, v] = toL(s.F, x, z); d = Math.min(d, Math.max(Math.abs(u) - 2.4, -v - 2.5, v - 8.5)); } d = Math.min(d, obst(p, x, z), climbD(p, x, z), siteD(p, x, z), belowD(p, x, z)); return deckH(x, z) === null ? -1 : d;
}
/** The same, read between its grid points. */
const softly = (p, x, z) => { const u = x - PLAT[p].cx + 101, v = z + 101, i = Math.floor(u), k = Math.floor(v), a = u - i, b = v - k, g = CG[p], q = (I, K) => g[K * 202 + I] ?? -1; return lerp(lerp(q(i, k), q(i + 1, k), a), lerp(q(i, k + 1), q(i + 1, k + 1), a), b); };
/** Coarse grid of clear(), to throw out hopeless spots cheaply. */
const CG = []; function coarse(p) { const g = CG[p] = new Float32Array(202 * 202); for (let k = 0; k < 202; k++) for (let i = 0; i < 202; i++) g[k * 202 + i] = clear(p, PLAT[p].cx - 101 + i, k - 101); }
const rough = (p, x, z) => (CG[p][Math.round(z + 101) * 202 + Math.round(x - PLAT[p].cx + 101)] ?? -9) + .75;
function placeable(b, gap, rim) { // sample the footprint outline and inside
  const P = b.mp, h = deckH(b.x, b.z); if (h === null) return false; for (let i = 0; i < P.length; i++) { const q = P[(i + 1) % P.length], n = Math.ceil(Math.hypot(q[0] - P[i][0], q[1] - P[i][1]) / 3); for (let k = 0; k < n; k++) { const x = lerp(P[i][0], q[0], k / n), z = lerp(P[i][1], q[1], k / n); if (deckH(x, z) !== h || clear(b.p, x, z, b) < gap || (b.keep && Math.hypot(x - PLAT[b.p].cx, z) < b.keep)) return false; if (sdPoly(RIM[b.p], x, z) > -rim) return false; } }
  for (const w of WALLS[b.p]) if (w.hi === h) for (let i = 0; i < w.pts.length - 1; i++) if (Math.min(sdPoly(P, ...w.pts[i]), sdPoly(P, ...w.pts[i + 1]), ...P.map(q => sdSeg(w.pts[i], w.pts[i + 1], ...q))) < 2) return false; // up here the wall has a parapet, and a way fits between
  for (const o of B) if (o !== b && o.p === b.p && !(b.grp && o.grp === b.grp) && (inPoly(o.mp, b.x, b.z) || o.mp.some(q => inPoly(P, ...q)))) return false; b.g = h / FH; return true;
}
function planDecks() {
  // Lantern: hand-drawn outline, scaled to exactly 0.03 km²
  const out = [[86, -16], [87, 18], [80, 52], [58, 80], [22, 93], [-20, 90], [-58, 84], [-86, 60], [-97, 22], [-94, -18], [-84, -52], [-60, -80], [-18, -95], [24, -92], [62, -78], [82, -50]], k = Math.sqrt(30000 / area(out)), sc = P => P.map(([x, z]) => [x * k - PX, z * k]), O = sc(out);
  const e1 = sc([[-62, -23], [-20, -28], [18, -24], [54, -26]]), e2 = sc([[-46, -58], [-4, -63], [36, -57]]), e3 = sc([[-40, 50], [4, 60]]); RIM[0] = O;
  REG[0] = [{ h: 0, pts: [O[9], ...e1, O[0], O[1], O[2], O[3], O[4], ...[...e3].reverse(), O[7], O[8]] }, { h: 4, pts: [O[10], ...e2, O[15], O[0], ...[...e1].reverse(), O[9]] }, { h: 4, pts: [O[7], ...e3, O[4], O[5], O[6]] }, { h: 8, pts: [O[10], ...e2, O[15], O[14], O[13], O[12], O[11]] }];
  WALLS[0] = [{ lo: 0, hi: 4, pts: [O[9], ...e1, O[0]], up: -1 }, { lo: 4, hi: 8, pts: [O[10], ...e2, O[15]], up: -1 }, { lo: 0, hi: 4, pts: [O[7], ...e3, O[4]], up: 1 }];
  const stair = (w, i, t) => { const W = WALLS[0][w], a = W.pts[i], b = W.pts[i + 1], x = lerp(a[0], b[0], t), z = lerp(a[1], b[1], t); let n = Math.atan2(-(b[1] - a[1]), b[0] - a[0]); if (Math.cos(n) * W.up > 0) n += Math.PI; STAIRS[0].push({ w, i, t, x, z, F: mkFrame(x, z, n), hi: W.hi, lo: W.lo }); }; stair(0, 1, .42); stair(0, 2, .5); stair(0, 3, .55); stair(0, 0, .12); stair(1, 1, .5); stair(1, 0, .6); stair(1, 3, .5); stair(2, 1, .4); stair(2, 0, .5); stair(2, 2, .6);
  const r = Math.sqrt(30000 / Math.PI), C2 = Array.from({ length: 72 }, (_, i) => [PX + Math.sin(i / 72 * 6.283185) * r * 1.0013, Math.cos(i / 72 * 6.283185) * r * 1.0013]); RIM[1] = C2; REG[1] = [{ h: 0, pts: C2 }]; RIM[2] = rockRim(0); REG[2] = [{ h: 0, pts: RIM[2] }];
  for (const R of REG.flat()) { const X = R.pts.map(q => q[0]), Z = R.pts.map(q => q[1]); R.bb = [Math.min(...X), Math.min(...Z), Math.max(...X), Math.max(...Z)]; }
}
/** Slide a new tower towards its nearest neighbour until only an alley is left. */
function snug(b, gap, rim) { let o = null, d = 1e9; for (const q of B) if (q !== b && q.p === b.p) { const e = Math.hypot(q.x - b.x, q.z - b.z); if (e < d) { d = e; o = q; } } if (!o) return; const ux = (o.x - b.x) / d, uz = (o.z - b.z) / d, g = b.g; for (const [dx, dz] of [[ux, uz], [-uz, ux], [uz, -ux]]) for (let i = 0; i < 24; i++) { const x = b.x, z = b.z; if (dx !== ux && Math.hypot(o.x - x - dx * .5, o.z - z - dz * .5) > d + 3) break; moveTower(b, x + dx * .5, z + dz * .5); if (!placeable(b, gap, rim) || b.g !== g) { moveTower(b, x, z); b.g = g; break; } } }
function moveTower(b, x, z) { b.x = x; b.z = z; b.F = mkFrame(x, z, b.a); b.fp = foot(b); b.mp = widest(b); }
// ---------- buildings of several blocks. Every block is a tower with stairs and a lift of its own, turned by quarters (k), whose
// core stands on a grid of window bays (u, v) and whose walls run halfway between the lines of that grid. So blocks that touch
// share whole bays, and where a corridor ends at one of them there is a door (joinBlocks).
/** Four slim wings round a court of w by d bays. Below floor `lift` a wing stops one bay short of the next: those are the ways in.
 *  Two of the four do so, or all of them, and then the ring stands on four separate feet. */
function courtyard(w, d, hi, lift = 1, all = false) {
  const X = w / 2, Z = d / 2, wing = (part, k, u, v, l, h) => { const L = l >> 2, to = R => [-L - .5, -.5, R, 2.5], R = l - L - .5; return { part, k, u, v, hi: h, tiers: k & 1 && !all ? [[0, ...to(R)]] : [[0, ...to(R - 1)], [lift, ...to(R)]] }; }, sx = w + 3, sz = d + 3;
  return [wing('South', 0, X - sx + (sx >> 2) + .5, Z + .5, sx, hi[0]), wing('East', 1, X + .5, Z + 3 - (sz >> 2) - .5, sz, hi[1]), wing('North', 2, sx - X - (sx >> 2) - .5, -Z - .5, sx, hi[2]), wing('West', 3, -X - .5, (sz >> 2) + .5 - Z - 3, sz, hi[3])];
}
/** Separate houses in a row with alleys between them, so many bays wide each, and one long deeper block across them all from floor f on. */
const row = (names, gaps, f, hi, tall) => { let u = -(names.length * 5 + gaps.reduce((s, g) => s + g, 0)) / 2 + 2.5; const k = [-2.5, -2.5, 2.5, 2.5]; return names.map((part, i) => { const q = { part, k: 0, u, v: 0, own: 1, hi: tall[i] || hi, tiers: [[0, ...k], [f, -2.5, -3.5, 2.5 + (gaps[i] || 0), 3.5], ...(tall[i] ? [[hi, ...k]] : [])] }; u += 5 + (gaps[i] || 0); return q; }); };
/** Two slim houses of n bays along a street one bay wide that climbs between them, three bays to a storey. */
const climb = (n, hi) => ['South', 'North'].map((part, i) => { const l = (n >> 2) + .5, s = i ? -1 : 1; return { part, k: i * 2, u: s * (l - n / 2), v: s, hi: hi[i], tiers: [[0, -l, -.5, n - l, 2.5]] }; });
/** A wide house on a narrow foot: from floor f on it hangs over the square before it and stands on pillars. */
const stilts = (f, hi) => [{ k: 0, u: 0, v: 0, hi, tiers: [[0, -2.5, -2.5, 2.5, 2.5], [f, -4.5, -4.5, 4.5, 2.5]], legs: [[-4.5, -4.5], [-1.5, -4.5], [1.5, -4.5], [4.5, -4.5], [-4.5, -1], [4.5, -1], [-4.5, 2.5], [4.5, 2.5]] }];
/** Put up a building of several blocks as near to x, z as there is room for all of them. */
function cluster(p, name, x, z, a, parts, seed, kits) {
  for (let R = 0; R <= 9; R++) for (let i = 0; i < (R ? R * 6 : 1); i++) { const g = clusterAt(p, name, x + Math.sin(i / R / 6 * 6.2832 || 0) * R, z + (R && Math.cos(i / R / 6 * 6.2832) * R), a, parts, seed, kits); if (g) return g; }
  console.warn('no room for ' + name); return null;
}
function clusterAt(p, name, x, z, a, parts, seed, kits) {
  const g = (deckH(PLAT[p].cx + x, z) || 0) / FH, r = rng(seed), F = mkFrame(PLAT[p].cx + x, z, a), grp = [], first = B.length;
  for (const q of parts) { const [X, Z] = toW(F, q.u * M, q.v * M); grp.push(mkBuilding(p, q.part ? name + ' ' + q.part : name, X - PLAT[p].cx, Z, a + q.k * HPI, { grp, g, lo: g, hi: g + q.hi, hat: 'none', keep: 8, kit: kits && kits[grp.length % kits.length], own: q.own, tiers: q.tiers.map(([f, x0, z0, x1, z1]) => [f && g + f, (x1 - x0) * M, (z1 - z0) * M, (x0 + x1) / 2 * M, (z0 + z1) / 2 * M]), legs: q.legs }, r)); }
  const top = section(grp[0], r, 0, grp[0].seg[0]); for (const b of grp) { const t = b.tiers[1]; b.seg = !t && kits ? [b.seg[0]] : b.own ? [b.seg[0], { ...top, f0: t[0] }] : grp[0].seg; Object.assign(b, b.seg[0]); if (oneSided(ext(b, b.hi - 1))) b.roof = 9; }
  if (!grp.every(b => placeable(b, 1.7, 1.9))) { B.length = first; return null; }
  for (const b of grp) for (const [u, v] of b.legs || []) { const [X, Z] = toW(b.F, (u - Math.sign(u) * .26) * M, (v - Math.sign(v) * .26) * M); POSTS.push({ p, x: X, z: Z, y0: g * FH, y1: b.tiers[1][0] * FH - .3, base: null, leg: 1, u: { cut: [], a0: b.a } }); }
  return grp;
}
/** The street between two houses put up by climb(): from the ground at one end up to floor n. */
function stairStreet(name, grp, n) {
  if (!grp) return; const [S, N] = grp, w = side(ext(S, S.g), 2), len = w.x1 - w.x0, x = (S.x + N.x) / 2, z = (S.z + N.z) / 2, a = S.a + HPI, F = mkFrame(x - Math.sin(a) * len / 2, z - Math.cos(a) * len / 2, a);
  CLIMBS.push({ p: S.p, name, F, y0: S.g * FH, f0: S.g, n, w: M / 2, len, ends: grp });
}
/** Metres to the part of a stair street that stands on the ground, with the space before its first step. */
const climbD = (p, x, z) => { let d = 1e9; for (const c of CLIMBS) if (c.p === p) { const [u, v] = toL(c.F, x, z); d = Math.min(d, Math.max(Math.abs(u) - c.w, -3 - v, v - STEPM)); } return d; };
/** Every landing leads into the houses on both sides. */
function climbDoors() {
  for (const c of CLIMBS) for (let k = 1; k <= c.n; k++) for (const b of c.ends) { const f = c.f0 + k, q = toW(c.F, 0, (k - 1) * STEPM + FLIGHT + (STEPM - FLIGHT) / 2 - .2), d = bays(b, f).filter(d => d.r === 2).map(d => [Math.hypot(...toW(b.F, d.x, d.z).map((v, i) => v - q[i])), d]).sort((u, v) => u[0] - v[0])[0][1]; (b.doors[f] ??= []).push({ ang: d.ang, to: c.name, deck: 1, sky: 1, climb: 1 }); }
}
/** Doors between the blocks of a building, wherever the corridor of one ends at the corridor of the next. */
function joinBlocks() {
  const halls = (b, f) => { const W = walls(b, f), one = oneSided(ext(b, f)); return bays(b, f).filter(d => (d.r & 1 ? Math.abs(d.z) < .1 : d.r === 2 && one)).map(d => ({ d, o: mate(b, f, W[d.r], d.i), q: toW(b.F, d.x, d.z) })).filter(e => e.o); };
  for (const b of B) if (b.grp) for (const o of b.grp) if (b.id < o.id) for (let f = b.g + 1; f < Math.min(b.hi, o.hi); f++) for (const A of halls(b, f)) for (const Z of halls(o, f)) if (A.o === o && Z.o === b && Math.hypot(A.q[0] - Z.q[0], A.q[1] - Z.q[1]) < .1) { (b.doors[f] ??= []).push({ ang: A.d.ang, to: o.name, join: 1 }); (o.doors[f] ??= []).push({ ang: Z.d.ang, to: b.name, join: 1 }); JOINS.push({ p: b.p, f, a: b, b: o }); }
}
/** Where one block of a building is on a sky level, its neighbours are too: the ways there lead on through the doors between them. */
function openBlocks() { for (const j of JOINS) if (j.a.shops?.includes(j.f) || j.a.grp.some(b => (b.doors[j.f] || []).some(d => d.deck || d.sky))) { j.sky = 1; for (const [b, o] of [[j.a, j.b], [j.b, j.a]]) b.doors[j.f].find(d => d.join && d.to === o.name).sky = 1; } }
function plan() {
  planDecks(); const P0 = PLAT[0], r = rng(4242); let k = 0;
  const S9 = M * 9, S7 = M * 7, S5 = M * 5, S11 = M * 11, lantern = (x, z, a, W, D, hi, o = {}) => { const g = (deckH(x - PX, z) || 0) / FH, t = [[0, W, D]]; hi += g; const h2 = g + 4 + (r() * 3 | 0) + (o.up || 0); if (hi - g > 8 && !o.flat) { const a = Math.max(S5, W - 2 * M), c = Math.max(S5, D - 2 * M); if (a < W && c < D) t.push([h2, a, c]); else if (a < W && c === D) t.push([h2, a, c]); } const b = mkBuilding(0, P0.names[k], x, z, a, { hi, tiers: t, g, lo: g, keep: 8, ...o }, r); b.hat ??= pickR(r, ['hip', 'gable', 'none', 'none', 'hip', 'gable', 'none', 'spire']); if (!placeable(b, 2, 1.9)) { B.pop(); return null; } b.lo = b.g; k++; return b; };
  // landmarks first, then every gap that can hold a tower gets one, slid up against its neighbours
  lantern(-34, 3, 0, 1, 1, 21, { shape: 'drum', hat: 'dome', kit: 'arcade' }); lantern(2, -76, 0, 1, 1, 13, { shape: 'oct', hat: 'cone', kit: 'shutter' }); lantern(6, 23, .06, S9, S5, 7, { hat: 'gable', kit: 'bay' }); lantern(3, -19.5, -.05, S7, S5, 14, { hat: 'spire', kit: 'timber' }); lantern(35, 23.5, -.05, S7, S5, 9, { hat: 'hip', kit: 'timber' });
  // buildings of several blocks, one after the other from the west rim to the south: a stair street, a deep court, a ring on four feet, a street indoors over three houses, a house on pillars
  stairStreet('Tallow Steps', cluster(0, 'Tallow House', -70, -9, .12, climb(11, [9, 13]), 34, ['stone', 'timber']), 3); for (const c of CLIMBS) for (const b of c.ends) b.shops = [1, 2];
  cluster(0, 'Wellhouse', -74, 16, .06, courtyard(3, 5, [12, 10, 13, 9]), 31); cluster(0, 'Fourways', -46, 31, .06, courtyard(3, 3, [8, 7, 8, 11], 2, true), 35); cluster(0, 'Long House', 12, 45, .04, row(['West', 'Middle', 'East'], [1, 2], 2, 7, [16, 0, 11]), 32)?.forEach(b => b.shops = [3]); cluster(0, 'Stilt House', 55, 45, -.05, stilts(2, 10), 33);
  for (const [n, W, D, lo, hi] of [[3, S11, S5, 3, 9], [5, S7, S7, 5, 30], [6, S9, S5, 3, 17], [18, S7, S5, 3, 34], [40, S5, S5, 3, 42]]) for (let i = 0, t = 0; i < n && t < (W === S5 ? 26000 : 9000); t++) { const an = r() * 6.2832, R = 14 + Math.sqrt(r()) * 84, x = Math.sin(an) * R, z = Math.cos(an) * R; if (deckH(x - PX, z) === null || clear(0, x - PX, z, 1) < D * .45) continue; let near = null, nd = 1e9; for (const o of B) if (!o.p && !o.poly) { const d = Math.hypot(o.x + PX - x, o.z - z); if (d < nd) { nd = d; near = o; } } const ang = near && nd < 34 && r() < .85 ? near.a + (r() - .5) * .16 + (r() < .4 ? HPI : 0) : an + (r() - .5) * .5; if (lantern(x, z, ang, W, D, rh(r, lo, hi), W === S5 && r() < .16 ? { shape: pickR(r, ['round', 'hex', 'oct']), hat: pickR(r, ['cone', 'dome']) } : {})) { i++; snug(B[B.length - 1], [2, 1.65, 1.8][i % 3], 1.9); } }
  // Mast: spire, inner ring, outer ring, all facing the centre
  const P1 = PLAT[1], q = rng(99); k = 0; const mast = (x, z, a, o) => { const b = mkBuilding(1, P1.names[k], x, z, a, { tiers: [[0, S7, S5]], ...o }, q); b.hat ??= 'none'; if (!placeable(b, 2.1, 1.9)) { B.pop(); return null; } k++; return b; };
  mast(0, 0, 0, { shape: 'mast', hi: 45, hat: 'needle', kit: 'curtain', c: 0xf4f6f6, acc: 0x2b5a9c, m: 1 });
  const shapes = ['twist', 'rect', 'round', 'hex', 'trumpet', 'rect', 'twist6', 'spindle', 'pent', 'rect', 'stack', 'tri'], hats = ['halo', 'none', 'turbine', 'none', 'dish', 'wing'];
  const ring = (R, n, off, hs) => { for (let i = 0; i < n; i++) { const an = off + i / n * 6.283185, x = Math.sin(an) * R, z = Math.cos(an) * R; if (x < -12 && Math.abs(z) < 26 && R > 30 && R < 60 && Math.abs(z) < 14) continue; const sh = shapes[(i + (R > 50 ? 3 : 0) + (R > 70 ? 4 : 0)) % 12], hi = Math.round(hs[0] + Math.pow(q(), 1.6) * hs[1] + (i % 4 === 0 ? 7 : 0)), hang = R > 58 && q() < .85 ? -3 - (q() * 6 | 0) : 0; const o = { hi, hat: hats[(i * 5 + (R | 0)) % 6] };
    if (sh === 'rect') { const W = pickR(q, [S9, S7, S5]), t = [[0, W, S5]]; if (q() < .5) t.push([5 + (q() * 5 | 0), W === S5 ? S7 : W - 2 * M, S5]); if (q() < .5 && hi > 16) t.push([14, S5, S5]); o.tiers = t; o.lo = hang; } else o.shape = sh; mast(x, z, an, o) || (o.shape && mast(x, z, an, { ...o, shape: 'round' })) || mast(x, z, an, { hi, tiers: [[0, S5, S5]], hat: o.hat, lo: hang }); } };
  ring(33, 8, -HPI + .62, [9, 24]); ring(59, 15, -HPI + .4, [5, 32]); ring(84.5, 22, -HPI + .15, [4, 28]);
  for (let t = 0, i = 0; t < 9000 && i < 26; t++) { const an = q() * 6.2832, R = 24 + Math.sqrt(q()) * 70, x = Math.sin(an) * R, z = Math.cos(an) * R; if (deckH(x + PX, z) === null || clear(1, x + PX, z) < 6) continue; if (mast(x, z, an, i % 3 === 1 ? { hi: rh(q, 4, 36), shape: 'round', hat: 'halo' } : { hi: rh(q, 4, 41), tiers: [[0, S5, S5]], hat: hats[i % 6], lo: R > 58 ? -3 - (q() * 5 | 0) : 0 })) { i++; snug(B[B.length - 1], 2.1, 1.9); } }
  planGiant(); GIANT.X = (crag().floors[2].held.reduce((m, h, i) => h && !bayV(i) ? Math.max(m, Math.abs(bayU(i))) : m, 0) + .5) * M;
}
// ---------- skybridges between doors that face each other
/** Not every building joins in on every level. A building that stays out has no door there, and is reached from the street or from
 * another level. The blocks of one building decide together. */
const staysOut = (b, f) => { const l = LEVELS[b.p].indexOf(f); return l >= 0 && !b.shops?.includes(f) && !CLIMBS.some(c => c.ends.includes(b) && c.f0 + c.n === f) && hsh(b.grp ? b.grp[0].id : b.id, f, 77) < [[.36, .2, 0], [.42, .3, .2], [0, 0, 0]][b.p][Math.min(l, 2)]; };
/** Skybridges tie no more buildings than this together on one level, so that most levels fall into several networks. */
const NETMAX = [11, 13, 0];
/** A few buildings have no door on the street. The way in is from a deck or a bridge that can be reached through another building
 * or by stairs; `entry` is the floor. Where the street leads to them it leads to that way up. */
function shutStreets() {
  for (const p of PS) {
    const shut = [], keep = new Set(), doorsUp = b => { const o = []; for (let f = b.g + 2; f < b.hi; f++) if ((b.doors[f] || []).some(d => d.deck || d.sky)) o.push(f); return o; };
    const C = B.filter(b => b.p === p && !b.grp && b.hi - b.g > 5 && Math.abs(stationX(p, b.x) - 48) + Math.abs(b.z) > 45).map(b => [b, doorsUp(b)]).filter(q => q[1].length).sort((u, v) => (v[1][0] > LEVELS[p][0] ? 1 : 0) - (u[1][0] > LEVELS[p][0] ? 1 : 0) || hsh(u[0].id, 78) - hsh(v[0].id, 78));
    for (const [b, F] of C) {
      if (shut.length >= 5 + p) break; if (keep.has(b) || shut.some(o => Math.hypot(o.x - b.x, o.z - b.z) < 34)) continue;
      const f = F[0], via = [...levelFrom(b, f)].filter(([o]) => o !== b && !o.sealed).sort((x, y) => x[1][0] - y[1][0])[0]?.[0]; if (!via) continue;
      keep.add(via); shut.push(b); b.sealed = openings(b, b.g); b.entry = f; b.via = via; delete b.doors[b.g]; b.front = b.dp; b.dp = via.dp;
    }
  }
}
function planBridges() {
  planDoors(); joinBlocks(); climbDoors();
  for (const p of PS) { const P = PLAT[p]; for (const s of [-1, 1]) for (const x of through(p) ? [50 - 6 * M, 50 + 6 * M] : [33, 66]) { const [X, Z] = stationXZ(p, x, s * (through(p) ? OLDST.z : 12.33)); GATES[p].push({ key: s + ',' + x, x: X, z: Z, a: s * P.s > 0 ? 0 : Math.PI, f: 3 }); } if (!through(p)) GATES[p].push({ key: 'end', x: stationXZ(p, 20.67, 0)[0], z: 0, a: -P.s * HPI, f: 3, end: 1 }); }
  const badFloor = (b, f) => { if (f <= b.g || f >= b.hi - (b.poly ? 1 : 0)) return true; return b.poly ? b.poly.R(f - 1) - b.poly.R(f) > .4 : setbacks(b, f).some(d => d > .2); };
  /** Every window that could become a bridge door, with the point outside it. */
  const ends = (b, f) => bays(b, f).filter(d => !shopWall(b, f, d) && !byShaft(b, d) && !mate(b, f, walls(b, f)[d.r], d.i) && !(b.doors[f] || []).some(o => { const e = doorAt(b, f, o.ang); return Math.hypot(e.x - d.x, e.z - d.z) < 4; })).map(d => { const [x, z] = toW(b.F, d.x, d.z); return { x, z, n: d.a + b.a, ang: d.ang, b, f, thru: b.poly ? 1 : Math.abs(Math.abs(d.ang) - HPI) < .01 ? 0 : 1 }; });
  const fits = (A, Z, p) => { const l = Math.min(1.6, Math.hypot(A.x - Z.x, A.z - Z.z) * .32), a = [A.x + Math.sin(A.n) * l, A.z + Math.cos(A.n) * l], b = [Z.x + Math.sin(Z.n) * l, Z.z + Math.cos(Z.n) * l], L = Math.hypot(b[0] - a[0], b[1] - a[1]), rise = Math.abs(A.f - Z.f); if (L < .6 || L > (rise ? 34 : 38) || (rise && L < rise * 6.2 + 2.6)) return null; const w = Math.atan2(b[0] - a[0], b[1] - a[1]); if (Math.abs(norm(w - A.n)) > .62 || Math.abs(norm(w + Math.PI - Z.n)) > .62) return null; const D = Math.hypot(A.x - Z.x, A.z - Z.z); let post = null; if (D > 10 && D > spans(A.f * FH - Math.min(...[.3, .5, .7].map(t => floorBelow(p, lerp(A.x, Z.x, t), lerp(A.z, Z.z, t), A.f * FH, true)))) && !(post = pierUnder(p, A, Z, D))) return null;
    for (let t = 0; t <= L; t += 1) { const x = lerp(a[0], b[0], t / L), z = lerp(a[1], b[1], t / L), y0 = Math.min(A.f, Z.f), y1 = Math.max(A.f, Z.f); for (const o of B) if (o.p === p && Math.abs(o.x - x) + Math.abs(o.z - z) < 40) for (let f = y0 - 1; f <= y1 + 1; f++) if (f >= o.lo && f <= o.hi && sdPoly(footAt(o, f), x, z) < (o === A.b || o === Z.b ? .35 : 1.95)) return null; const lx = stationX(p, x); if (y0 < 7 && lx > 20.7 && lx < 90 && Math.abs(z) < 13.4 && !A.gate && !Z.gate) return null; const h = deckH(x, z); if (h !== null && h / FH > y0 - 1.5) return null; }
    for (const q of BRIDGES) if (Math.min(q.A.f, q.Z.f) - 1 <= Math.max(A.f, Z.f) + .5 && Math.max(q.A.f, q.Z.f) + 1 >= Math.min(A.f, Z.f) - .5 && q.p === p) { const s = (u, v, c) => (v[0] - u[0]) * (c[1] - u[1]) - (v[1] - u[1]) * (c[0] - u[0]); if (Math.min(sdSeg(a, b, ...q.a), sdSeg(a, b, ...q.b), sdSeg(q.a, q.b, ...a), sdSeg(q.a, q.b, ...b)) < 3.6 || s(a, b, q.a) * s(a, b, q.b) < 0 && s(q.a, q.b, a) * s(q.a, q.b, b) < 0) return null; } if (deckBlocks(p, a, b, Math.min(A.f, Z.f), Math.max(A.f, Z.f))) return null; return { a, b, L, D, post }; };
  // Skybridges run from one tower to the next. The floor they arrive on is public right through, so the towers themselves join
  // the bridges into one network, together with the decks on the same level: bridges go where those leave towers apart.
  const styles = [['house', 'plank', 'arch', 'garden', 'house'], ['tube', 'truss', 'cable', 'blade', 'tube']];
  const net = (p, f, first = false) => { // first: only the short links, before the decks are planned round them
    const T = B.filter(b => b.p === p && !badFloor(b, f) && !staysOut(b, f)), C = [], came = BRIDGES.filter(q => q.p !== p || q.A.f !== f).length, tie = new Map(T.map(b => [b, b])), root = b => { while (tie.get(b) !== b) b = tie.get(b); return b; }, next = new Map(T.map(b => [b, []]));
    for (const q of BRIDGES) if (q.p === p && q.A.f === f) { tie.set(root(q.A.b), root(q.Z.b)); next.get(q.A.b).push([q.Z.b, q.L]); next.get(q.Z.b).push([q.A.b, q.L]); }
    for (const j of JOINS) if (j.p === p && j.f === f && tie.has(j.a) && tie.has(j.b)) { tie.set(root(j.a), root(j.b)); next.get(j.a).push([j.b, 0]); next.get(j.b).push([j.a, 0]); }
    for (const c of CLIMBS) if (c.p === p && c.f0 + c.n === f) { const [a, b] = c.ends; tie.set(root(a), root(b)); next.get(a).push([b, 0]); next.get(b).push([a, 0]); }
    for (const u of UPS) if (u.p === p && u.f === f && !u.under) { const on = T.filter(b => (b.doors[f] || []).some(d => d.to === u.name)); on.forEach((b, i) => { if (i) tie.set(root(b), root(on[0])); for (const o of on) if (o !== b) next.get(b).push([o, Math.hypot(o.x - b.x, o.z - b.z)]); }); }
    for (const a of T) for (const b of T) if (a.id < b.id && !(a.grp && a.grp === b.grp) && Math.hypot(a.x - b.x, a.z - b.z) < 38 + a.rad + b.rad) { const w = Math.atan2(b.x - a.x, b.z - a.z); C.push([Math.hypot(a.x - b.x, a.z - b.z) - a.rad - b.rad, a, b, w]); } C.sort((x, y) => x[0] - y[0]);
    const lay = (a, b) => { const E = ends(b, f), O = []; for (const A of ends(a, f)) for (const Z of E) { const dx = Z.x - A.x, dz = Z.z - A.z, l = Math.hypot(dx, dz), w = Math.atan2(dx, dz), u = Math.abs(norm(w - A.n)), v = Math.abs(norm(w + Math.PI - Z.n)); if (l > 38 || u > .6 || v > .6) continue; O.push([l * (1 + (u + v) * .5) + (A.thru + Z.thru) * 2.5, A, Z]); } O.sort((x, y) => x[0] - y[0]);
      let best = null; for (const [, A, Z] of O.slice(0, 14)) { const m = fits(A, Z, p); if (m && (!first || m.D < 8)) { best = { A, Z, m }; break; } } if (!best) return false;
      const { A, Z, m } = best, n = BRIDGES.length, S = styles[p]; for (const [u, v] of [[A, Z], [Z, A]]) { (u.b.doors[f] ??= []).push({ ang: u.ang, to: v.b.name, sky: 1 }); next.get(u.b).push([v.b, m.L]); } if (m.post) POSTS.push(m.post); BRIDGES.push({ A, Z, p, post: m.post, a: m.a, b: m.b, L: m.L, style: m.D < 8 ? 'link' : (s => m.post && (s === 'cable' || s === 'blade') ? 'truss' : s)(S[(n - came + f) % 5]), n }); return true; };
    const way = (a, b) => { const D = new Map([[a, 0]]), Q = [a]; while (Q.length) { Q.sort((x, y) => D.get(x) - D.get(y)); const c = Q.shift(); if (c === b) return D.get(c); for (const [o, l] of next.get(c)) { const d = D.get(c) + l + 14; if (!(D.get(o) <= d)) { D.set(o, d); Q.push(o); } } } return 1e9; };
    const spanned = b => (b.doors[f] || []).filter(d => d.sky).length;
    const many = b => T.filter(o => root(o) === root(b)).length; for (const [, a, b, w] of C) if (root(a) !== root(b) && many(a) + many(b) <= NETMAX[p] && lay(a, b)) tie.set(root(a), root(b)); if (first) return;
    const n = new Map(); for (const b of T) n.set(root(b), (n.get(root(b)) || 0) + 1); const big = b => n.get(root(b)) > 2;
    for (const [l, a, b, w] of C) if (big(a) && spanned(a) < 4 && spanned(b) < 4 && root(a) === root(b) && way(a, b) > (Math.max(l, 2) + 14) * (l < 7 ? 1.5 : 2.4)) lay(a, b);
    for (let i = BRIDGES.length - 1; i >= came; i--) { const q = BRIDGES[i]; if (big(q.A.b)) continue; for (const [u, v] of [[q.A, q.Z], [q.Z, q.A]]) u.b.doors[f] = u.b.doors[f].filter(d => !(d.sky && d.ang === u.ang)); if (q.post) POSTS.splice(POSTS.indexOf(q.post), 1); OBST.n = -1; BRIDGES.splice(i, 1); }
    SKY[p].push(f);
  };
  planUpper(net); openBlocks(); shutStreets();
  planUses();
}
// ---------- walking graph: points in open ground joined by clear lines, plus the terrace stairs
const NAV = [];
function planNav(p) {
  if (p === GIANT.p) return NAV[p] = giantNav(null);
  coarse(p); const r = rng(8 + p), N = [], P = PLAT[p]; for (let t = 0; t < 14000 && N.length < 230; t++) { const x = P.cx + (r() * 2 - 1) * 100, z = (r() * 2 - 1) * 100, h = deckH(x, z); if (h === null || rough(p, x, z) < 1 || softly(p, x, z) < 1 || (!p && Math.hypot(x - P.cx, z) < 6.5) || N.some(n => Math.hypot(n.x - x, n.z - z) < 5)) continue; N.push({ x, z, y: h, e: [] }); }
  for (let t = 0; t < 16000 && N.length < 460; t++) { const x = P.cx + (r() * 2 - 1) * 100, z = (r() * 2 - 1) * 100, h = deckH(x, z); if (h === null || (!p && Math.hypot(x - P.cx, z) < 6.5) || N.some(n => Math.abs(n.x - x) < 3.2 && Math.hypot(n.x - x, n.z - z) < 3.2) || rough(p, x, z) < .78 || softly(p, x, z) < .78) continue; N.push({ x, z, y: h, e: [] }); }
  const link = (a, b) => { a.e.push(b); b.e.push(a); }; for (const s of STAIRS[p]) { const up = toW(s.F, 0, -1.4), dn = toW(s.F, 0, 7.4), u = { x: up[0], z: up[1], y: s.hi, e: [], st: 1 }, d = { x: dn[0], z: dn[1], y: s.lo, e: [], st: 1 }; link(u, d); N.push(u, d); }
  const ok = (a, b) => { const L = Math.hypot(a.x - b.x, a.z - b.z); if (L > 19 || a.y !== b.y) return false; for (let t = 1; t < L; t++) { const x = lerp(a.x, b.x, t / L), z = lerp(a.z, b.z, t / L); if (deckH(x, z) !== a.y) return false; if (softly(p, x, z) < .75 && !((a.st && t < 4) || (b.st && t > L - 4))) return false; if (!p && Math.hypot(x - P.cx, z) < 6.3) return false; } return true; };
  N.forEach((a, i) => N.slice(i + 1).filter(b => !(a.st && b.st)).map(b => [Math.hypot(a.x - b.x, a.z - b.z), b]).sort((x, y) => x[0] - y[0]).slice(0, 16).forEach(([, b]) => { if (a.e.length < 6 && b.e.length < 8 && ok(a, b)) link(a, b); })); return NAV[p] = N.filter(n => n.e.length);
}
/** Where the middle of a train stands at a platform. */
const stopX = p => PLAT[p].cx + PLAT[p].stop * PLAT[p].s;
/** The outline of a station, and a point in one, measured the way station() is built: the train stands round x = 50 and leaves towards larger x. */
const hallP = p => { const [a, b, c] = through(p) ? [50 - OLDST.x, 50 + OLDST.x, OLDST.z] : [20.67, 78.4, 12.33]; return [[a, -c], [b, -c], [b, c], [a, c]].map(q => stationXZ(p, ...q)); }, stationXZ = (p, x, z) => [stopX(p) + (x - 50) * PLAT[p].s, z * PLAT[p].s], stationX = (p, x) => (x - stopX(p)) * PLAT[p].s + 50;
/** Do the trains run on at both ends of this station? */
const through = p => PLAT[p].stop === 0;
