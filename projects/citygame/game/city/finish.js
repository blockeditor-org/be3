// How a room is finished: what is on its walls, how its ceiling is made and which lamps hang there. The walls of a storey are plain boxes
// of the materials 20 (wall) and 21 (ceiling), 22 are doors; what is on them is drawn by page/finishes.js, which finds here, for every
// room, a look: { w, c, l, a, v }. It is worked out from what the room is for and where, so that a home or a café keeps its own.
/** Walls: 0 plaster, 1 panels up to the waist, 2 wallpaper, 3 tiles, 4 boards, 5 two colours of paint, 6 concrete, 7 painted brick.
 *  Ceilings: 0 plaster, 1 acoustic tiles, 2 boards with beams, 3 pressed tin, 4 concrete with ducts, 5 plaster with a painted margin.
 *  Lamps: 0 panels, 1 shades on a cord, 2 tubes, 3 bowls at the ceiling, 4 spots. */
const LAMPS9 = [[.04, 3, 1], [1.17, 3.6, .55], [.42, 3, .9], [.14, 3.6, 1], [.16, 2.2, 1]]; // how far below the ceiling, metres from one to the next, how strong
const WOODS9 = [0x8a5f3c, 0x6d4630, 0x9a7048, 0x5b4636], GREENS = [0x4f6f63, 0x5f7a5f, 0x3f5f66, 0x7a8a6a], WARMS = [0xb0604a, 0xc08a4a, 0x9c4f42, 0xc79a86], BLUES = [0x5f8296, 0x4a6a86, 0x7f9aa6, 0x6f8f8a], TILES = [0x9cc4c0, 0xe4e0d4, 0xd8c4a0, 0x8fb0bc, 0xb9cbb4], CLAYS = [0xb9836a, 0xc9a27c, 0x8f7a68, 0xa9927a];
const FINISHES = {
  lobby: [[1, 6, 4], [3, 5], [1], [WOODS9, GREENS]], cafe: [[1, 4, 7, 1, 3], [2, 3, 0], [1], [WOODS9, GREENS, WARMS]], market: [[7, 3], [4, 2], [2], [TILES, WARMS]], library: [[1], [2, 5], [1], [WOODS9, GREENS]], gallery: [[0], [0, 4], [4], [CLAYS]],
  gym: [[5, 6], [4], [2], [BLUES, WARMS]], arcade: [[5], [4], [4], [[0x5a3f78, 0x3f4a86, 0x7a3f6a]]], farm: [[3, 0], [0], [2], [TILES]], garden: [[7, 4], [2], [3], [GREENS]], pool: [[3], [0], [3], [TILES]], works: [[5, 6], [4], [2], [GREENS, BLUES]], cinema: [[1], [5], [3], [[0x6a2630, 0x4a2436]]],
  flat: [[0, 2, 1, 2, 5, 4], [0, 5, 0, 2], [1, 1, 3], [CLAYS, GREENS, WARMS, BLUES, WOODS9]], shared: [[5, 1, 4], [0, 2], [1, 3], [WARMS, BLUES, GREENS, WOODS9]], hotel: [[2, 1], [5], [3], [WARMS, GREENS]], office: [[0, 6, 4], [1, 1, 4], [0, 2], [BLUES, WOODS9, CLAYS]], lab: [[3, 0], [1], [0], [[0xd4e0e2, 0xb8d0d4]]],
  clinic: [[5, 3], [1], [0], [[0x8fc0b0, 0xa8c4d0]]], school: [[5, 4], [1, 2], [2], [WARMS, GREENS, BLUES]], studio: [[7, 6], [4, 2], [2, 1], [CLAYS, BLUES]], shops: [[4, 1, 7], [2, 3], [1], [WOODS9, GREENS, WARMS]], store: [[6, 7], [4], [2], [CLAYS]],
  hall: [[1, 5], [5, 0], [3], [WOODS9, GREENS, WARMS, BLUES]], bath: [[3], [0], [3], [TILES]], attic: [[4], [0], [3], [WOODS9]], house: [[0, 2, 4, 7, 1], [2], [3], [CLAYS, GREENS, WARMS, BLUES, WOODS9]],
};
const PLAINROOM = { w: 0, c: 0, l: 0, a: 0xe8e4da, v: 0 };
/** What a room for `kind` looks like; `s` says which of several it is, and where. */
function lookOf(kind, ...s) { const q = FINISHES[kind]; if (!q) return PLAINROOM; const at9 = (A, k) => A[hsh(...s, k) * A.length | 0]; const w = at9(q[0], 91), a = at9(at9(q[3], 94), 95); return { w, c: at9(q[1], 92), l: at9(q[2], 93), a: w === 4 ? at9(WOODS9, 96) : w === 1 && a === undefined ? WOODS9[0] : a, v: hsh(...s, 97) * 8 | 0 }; }
/** From here on rooms are finished like this; gives back what was before. */
const finishAs = look => { const o = CH?.look; if (CH) CH.look = look; return o; };
/** Writes the look of a new room down for the shaders: the lamps with its light, all else after its windows. */
function noteLook(id) { const q = CH?.look || PLAINROOM; roomData[id * 12 + 3] += 16 * q.l; openData.set([q.w + 16 * q.c, q.a, q.v, 0], id * OPENN + 48); }
/** Tiles on the walls of a room that is made already. */
function tileHere(id) { const q = lookOf('bath', FR.x | 0, FR.z | 0, T.y | 0), o = id * OPENN + 48; openData[o] = q.w + 16 * (openData[o] / 16 | 0); openData[o + 1] = q.a; openData[o + 2] = q.v; openRow(id); }
/** Where the lamps of a room from a to b are, along one side of it: what the shaders work out too. */
const lampRow = (a, b, l) => { const n = Math.max(1, Math.floor((b - a) / LAMPS9[l][1] + .5)); return Array.from({ length: n }, (_, i) => a + (b - a) * (i + .5) / n); };
/** One lamp. */
function hangLamp(x, z, top, light, { l, a, v }) {
  if (l === 1) { const y = top - LAMPS9[1][0], k = v % 3; cyl(x, y + .2, z, .007, .007, top - y - .2, 0x2a2a2a, 0, 4); if (k === 2) { blob(x, y + .1, z, .15, light, 6); cyl(x, y + .22, z, .05, .04, .06, 0x3a3a3a, 11, 7); } else { cyl(x, y, z, k ? .24 : .19, k ? .22 : .05, k ? .2 : .19, k ? 0xefe4cc : a, k ? 4 : 11, 10); cyl(x, y - .012, z, k ? .2 : .15, k ? .2 : .15, .014, light, 6, 10); } }
  else if (l === 2) { box(x - .72, top - .36, z - .05, x + .72, top - .3, z + .05, 0xdfe3e4, 11, 0, 59); box(x - .7, top - .4, z - .035, x + .7, top - .36, z + .035, light, 6, 0, 59); for (const s of [-.5, .5]) box(x + s - .008, top - .3, z - .008, x + s + .008, top, z + .008, 0x8f979d, 11, 0, 51); }
  else if (l === 3) { cyl(x, top - .03, z, .2, .2, .03, 0xd8c9a0, 11, 10); cyl(x, top - .12, z, .1, .18, .09, light, 6, 10); }
  else if (l === 4) { box(x - .02, top - .06, z - .02, x + .02, top, z + .02, 0x23282e, 11, 0, 51); cyl(x, top - .2, z, .05, .06, .15, 0x23282e, 11, 8); cyl(x, top - .205, z, .042, .042, .006, light, 6, 8); }
  else box(x - .35, top - .02, z - .35, x + .35, top, z + .35, light, 6, 0, 59);
}
/** What hangs from a ceiling waits until the rooms within this one are walled off, and hangs only where none of them is. */
function hangHere(x0, y0, z0, x1, z1, fn) { if (!CH?.hang) return fn(); const a = wx(x0, z0), b = wz(x0, z0), c = wx(x1, z1), d = wz(x1, z1); CH.hang.push({ T, R, n: RBS ? RBS.length : 0, q: [Math.min(a, c) - .08, T.y + y0, Math.min(b, d) - .08, Math.max(a, c) + .08, Math.max(b, d) + .08], fn }); }
function hangAll() { const L = CH.hang; CH.hang = null; if (!L) return; const o = T, r = R; for (const { T: t, R: rm, n, q, fn } of L) { if (RBS && RBS.slice(n).some(b => b[0] < q[3] && b[3] > q[0] && b[2] < q[4] && b[5] > q[2] && b[4] > q[1])) continue; T = t; R = rm; if (SP && tryOn(fn).some(b => SP[SP.length - 1].hit(b, .01))) continue; /* something tall is in its way */ fn(); } T = o; R = r; }
/** All that is overhead in a room: lamps, and beams between them or ducts beside. `keep(x, z)`: where nothing may hang. */
function overhead(x0, z0, x1, z1, top, light, keep) {
  const q = CH?.look || PLAINROOM, X = lampRow(x0, x1, q.l), Z = lampRow(z0, z1, q.l), free = (x, z) => !keep || keep(x, z);
  for (const x of X) for (const z of Z) if (free(x, z)) { const r = q.l === 2 ? [.72, .05] : [.25, .25]; hangHere(x - r[0], q.l === 1 ? 2.3 : 3, z - r[1], x + r[0], z + r[1], () => hangLamp(x, z, top, light, q)); }
  if (q.c === 2 && !keep) { const deep = NEST ? .13 : .09, long = x1 - x0 >= z1 - z0, [a, b] = long ? [x0, x1] : [z0, z1], n = Math.max(1, Math.round((b - a) / 1.8)); for (let i = 1; i < n; i++) { const c = a + (b - a) * i / n; box(...(long ? [c - .06, top - deep, z0] : [x0, top - deep, c - .06]), ...(long ? [c + .06, top, z1] : [x1, top, c + .06]), 0x5b3f2c, 3, 0, long ? 11 : 56); } }
  if (q.c === 4 && x1 - x0 > 4) for (const [z, r, c] of [[z1 - .55, .17, 0xb4bcc0], [z1 - .95, .05, q.a]]) { const n = Math.max(1, Math.round((x1 - x0) / 3)); for (let i = 0; i < n; i++) { const a = x0 + (x1 - x0) * i / n, b = x0 + (x1 - x0) * (i + 1) / n; if (!free(a, z) || !free(b, z)) continue; hangHere(a, 2.9, z - r, b, z + r, () => { at(a, top - .12 - r, z, 0, () => duct(b - a, r, c)); }); } }
}
/** A round pipe along x from here, l long, on a hanger. */
function duct(l, r, c) { const n = 8; G.room(n * 4, n * 6); for (let i = 0; i < n; i++) { const a = i / n * 6.28319, b = (i + 1) / n * 6.28319; hexSide(l, r, a, b, c); } bx(l / 2, r - .02, 0, .04, .14 + .02, .04, 0x5a6268, 11); }
function hexSide(l, r, a, b, c) { const k = G.nv; for (const [x, t] of [[0, a], [l, a], [l, b], [0, b]]) { const y = sin9(t), z = cos9(t); G.v(wx(x, z * r), T.y + y * r, wz(x, z * r), z * T.s, y, z * T.c, c, 11, R); } G.q(k, k + 1, k + 2, k + 3); }
/** Round a door: a frame on both sides of a wall that runs along x. */
function doorFrame(w, h) { const q = CH?.look || PLAINROOM, c = q.w === 4 || q.w === 6 ? 0x4a4038 : q.w === 1 ? shade9(q.a, .75) : 0xf2ede0, d = .068, e = w / 2; for (const s of [-1, 1]) box(s < 0 ? -e - .07 : e - .012, 0, -d, s < 0 ? -e + .012 : e + .07, h + .07, d, c, 0, 0, 51); box(-e + .012, h - .012, -d, e - .012, h + .07, d, c, 0, 0, 60); switches(w); }
/** A light switch beside a door, on either side of the wall, by the hand that comes in. */
const switches = named('light switch', w => { for (const s of [-1, 1]) { const x = s * (w / 2 + .17); box(x - .04, 1.06, s < 0 ? -.058 : .05, x + .04, 1.16, s < 0 ? -.05 : .058, 0xf7f3ea, 0); box(x - .014, 1.09, s < 0 ? -.064 : .058, x + .014, 1.13, s < 0 ? -.058 : .064, 0xd8d0c0, 0); } });
/** A wireless with a cloth front and one knob. */
const wireless = named('radio', (x, y, z) => { const c = WOODS9[hsh(wx(x, z) * 8 | 0, 5) * 4 | 0]; box(x - .15, y, z - .07, x + .15, y + .19, z + .07, c, 3); box(x - .13, y + .03, z + .07, x + .04, y + .16, z + .076, 0xd8c49a, 4); box(x + .06, y + .1, z + .07, x + .13, y + .15, z + .076, 0xffe2a8, 9); cyl(x + .095, y + .035, z + .08, .018, .018, .03, 0x2a2a2a, 11, 7); beam([x + .12, y + .19, z - .04], [x + .2, y + .46, z - .04], .006, .006, 0xc8ced0, 11); });
/** Curtains at a window from a to c along a wall whose inside is at z0: a rail and what is gathered at the sides. Drawn ones: player/opened.js. */
function curtains(a, c, y0, y1, z0, col) { const w = c - a, z = z0 - .06; piece('curtains', () => { box(a - .06, y1 + .03, z - .012, c + .06, y1 + .055, z + .012, 0x4a4038, 11); for (const s of [-1, 1]) for (let i = 0; i < 2; i++) { const g = w * .16, x = s < 0 ? a + (i + .5) * g / 2 : c - (i + .5) * g / 2; box(x - g / 4, y0, z - .02 - i * .012, x + g / 4, y1 + .03, z + .012 - i * .012, col, 4); } }); moving((a + c) / 2, (y0 + y1) / 2 + .015, z0 - .005, 'curtains', { w, h: y1 - y0 + .03, c: col }); }
/** Curtains at every window of the homes of a storey, one colour to a home. */
function homeCurtains(b, f) {
  if (['bay', 'capsule'].includes(b.kit)) return; const D = roomData, U = units(b, f), keep = R; for (const q of PANES.get(b.F) || []) { const y = q[1] - f * FH; if (y < 0 || y > FH || q[3] < .4) continue; const x = q[0] - q[5] * .55, z = q[2] - q[6] * .55;
    let id = 0, bv = 1e9; for (const r of CH.rooms) { const o = r * 12, u = CH.unit?.[r]; if (!(u >= 0) || x < D[o] || x > D[o + 4] || z < D[o + 2] || z > D[o + 6]) continue; const v = (D[o + 4] - D[o]) * (D[o + 6] - D[o + 2]); if (v < bv) { bv = v; id = r; } }
    const u = id && U[CH.unit[id]]; if (!u || u.bare) continue; R = id; const c = CLOTH[hsh(b.id, f, CH.unit[id], 3) * CLOTH.length | 0], o = id * 12; let u0 = -q[3], u1 = q[3]; if (Math.min(Math.abs(q[5]), Math.abs(q[6])) < .01) { const [m, lo, hi] = Math.abs(q[6]) > .5 ? [q[0], D[o], D[o + 4]] : [q[2], D[o + 2], D[o + 6]], g = Math.sign(q[6] || 0) * (Math.abs(q[6]) > .5) || -Math.sign(q[5]); const k = [(lo + .09 - m) * g, (hi - .09 - m) * g].sort((x, y) => x - y); u0 = Math.max(u0, k[0]); u1 = Math.min(u1, k[1]);
      const X = Math.abs(q[6]) > .5; for (const r of CH.rooms) { const e = r * 12; if (r === id || !(CH.unit?.[r] >= 0) || (X ? z < D[e + 2] || z > D[e + 6] : x < D[e] || x > D[e + 4])) continue; const [a, b] = (X ? [D[e], D[e + 4]] : [D[e + 2], D[e + 6]]).map(v => (v - m) * g).sort((v, w) => v - w); if (b < 0) u0 = Math.max(u0, b + .19); else if (a > 0) u1 = Math.min(u1, a - .19); } } if (u1 - u0 < .6) continue; /* a wall may end at the middle of a window */ at(q[0], y - q[4], q[2], Math.atan2(q[5], q[6]) / HPI, () => curtains(u0, u1, Math.max(.06 - y + q[4], -.12), q[4] * 2, -.15, c)); } R = keep;
}
const shade9 = (c, k) => ((c >> 16) * k << 16) | ((c >> 8 & 255) * k << 8) | (c & 255) * k;
