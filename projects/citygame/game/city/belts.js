// Escalators: beside the steps at the busiest stairs of Lantern, one up and one down, and one on each flight of the stations,
// running the way people go there. The steps themselves are drawn as they move (game/player/live.js); here are the frame, the
// balustrades and what stands in the way, and where the slope is, for everybody who rides.
const BELTS = [], BELT_V = .8, BELT_D = .4; // metres a second along the ground, and how deep a step is
/** Which stairs of Lantern have them. */
const MOVING = new Set([0, 2, 4]);
/** `F` has its origin in the middle of the top edge and z downhill; `up` is 1 for a belt that goes up. */
const newBelt = (p, F, y0, rise, len, hw, up) => { const v = -up * BELT_V, b = { p, F, y0, rise, len, hw, up, vx: F.s * v, vz: F.c * v, v: BELT_V * Math.hypot(1, rise / len), room: 0, top: 0 }; BELTS.push(b); return b; };
/** The escalators of a platform: `stairs` by stair and side, `station` by side of the tracks. */
function beltsOf(p) {
  if (BELTS['p' + p]) return BELTS['p' + p]; const o = BELTS['p' + p] = { stairs: new Map(), station: {} };
  STAIRS[p].forEach((s, i) => { if (!p && MOVING.has(i)) o.stairs.set(s, [1, -1].map(k => newBelt(p, mkFrame(...toW(s.F, k * 1.15, 0), s.F.a), s.lo, s.hi - s.lo, 7, .47, k))); });
  if (!through(p)) for (const s of [1, -1]) o.station[s] = newBelt(p, mkFrame(...stationXZ(p, 55, s * 10.78), -PLAT[p].s * HPI), 0, 12, 18, .6, s);
  return o;
}
const beltY = (b, z) => b.y0 + b.rise * clamp(1 - z / b.len, 0, 1);
/** The escalator under somebody's feet. */
const beltAt = (x, y, z) => { for (const b of BELTS) if (!b.off && Math.abs(x - b.F.x) + Math.abs(z - b.F.z) < b.len + 3 && y > b.y0 - .4 && y < b.y0 + b.rise + .4) { const [u, v] = toL(b.F, x, z); if (Math.abs(u) < b.hw + .05 && v > 0 && v < b.len && Math.abs(beltY(b, v) - y) < .5) return b; } return null; };
/** Everything of one that stands still, in its own frame with y from the foot. `deep` fills the space below it down to the ground. */
function escalator(...a) { piece('escalator', () => escalator2(...a)); }
function escalator2(b, col, deep) {
  const { rise: H, len: L, hw } = b, k = H / L, y = z => H - z * k, slab = (x0, x1, lo, hi, z0, z1, c, m) => hex([z0, z1].flatMap(z => [lo, hi].flatMap(h => [x0, x1].map(x => [x, h === null ? 0 : y(z) + h, z]))), c, m), w = hw + .1;
  b.room = R; slab(-w + .05, w - .05, deep ? null : -.6, -.24, 0, L - (deep ? .7 : 1.05), 0x4a5257, 11);
  for (const s of [-1, 1]) { const a = s < 0 ? -w : hw, c = a + .1; deep ? slab(a, c, null, .8, .04, L, col, 11) : (slab(a, c, -.62, .8, 0, L - .62 / k, col, 11), slab(a, c, null, .8, L - .62 / k, L, col, 11)); slab(a - .012, c + .012, .8, .88, 0, L, 0x1c2024, 0); slab(s < 0 ? c : a - .02, s < 0 ? c + .02 : a, .16, .2, .1, L - .1, 0xffe2b8, 14);
    for (const [z0, z1, h] of [[-.36, .04, H], [L, L + .36, 0]]) { box(a, h + .004, z0, c, h + .8, z1, col, 11, 1); box(a - .012, h + .8, z0 - .02, c + .012, h + .88, z1 + .02, 0x1c2024, 0); }
    // green to get on, red where the others come off
    for (const [z, h, on] of [[-.38, H, b.up < 0], [L + .36, 0, b.up > 0]]) box(a + .02, h + .5, z, c - .02, h + .7, z + .02, on ? 0x52e08a : 0xff4a3a, 14);
    for (let z = 0; z < L; z++) solid(a, y(z + 1) - .5, z, c, y(z) + .88, Math.min(L, z + 1)); }
  for (const [z0, z1, h] of [[-.45, .08, H], [L - .08, L + .45, 0]]) box(-hw, h, z0, hw, h + .012, z1, 0x9aa4a9, 11);
  const n = Math.round(H / .2), d = L / n; for (let i = 0; i < n; i++) solid(-hw, y(i * d) - .5, i * d, hw, y((i + 1) * d), (i + 1) * d)
}
/** Hand every step within sight to put(x, y, z, turn, width, height, depth, colour, material, room). */
function beltSteps(put, tm, cx, cz) {
  for (const b of BELTS) { if (Math.hypot(b.F.x - cx, b.F.z - cz) > 75) continue; const n = Math.ceil(b.len / BELT_D) + 1, o = b.off ? .3 : (tm * BELT_V / BELT_D) % 1; for (let i = 0; i < n; i++) { const z = (i + (b.up > 0 ? -o : o)) * BELT_D; if (z < -.15 || z > b.len + .15) continue; const y = beltY(b, z), [x, w] = toW(b.F, 0, z), e = toW(b.F, 0, z + BELT_D / 2 - .02), r = y > 11 ? b.top : b.room; put(x, y - .3, w, b.F.a, b.hw * 2 - .02, .3, BELT_D, 0x6a7378, 11, r); put(e[0], y - .03, e[1], b.F.a, b.hw * 2 - .02, .034, .03, 0xffc23a, 0, r); } }
}
