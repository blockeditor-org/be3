// Below the streets. The deck is four metres thick, and in it lies a service level: passages, plant rooms and stores, with an
// oxygen plant hanging under the middle of the platform and a way out onto the hull. A platform has one if UNDER has an entry
// for it. Everything here is in the platform's own metres: u runs from its middle towards the other platform, z across, y is
// the height above the main street.
//
// `air` is the list of all there is to stand in: boxes [name, u0, z0, u1, z1, y0, y1, flags]. Two boxes that touch are open to
// each other where they touch, everything else gets a wall, floor and ceiling (city/under-build.js). Flags: 'sky' for what the
// street can be seen from, 'up' for no ceiling, 'pit' for no floor of its own, 'own' for walls of its own.
const FLOOR9 = -3.6, RUN9 = .28, STEPS9 = 18;
const UNDER = [
  {
    p: 0, name: 'the pantry pipes', hall: { u0: -11, z0: -9, u1: 11, z1: 9, y0: -14.4, y1: -1 },
    air: [
      ['hall', -11, -9, 11, 9, -14.4, -1], ['passage', 11, -5.3, 20, -3.7, -3.6, -1], ['foyer', 20, -6.5, 26.4, -1, -3.6, -1, 'sky'], ['stairs', 26.4, -5.3, 31.44, -3.7, -3.6, 0, 'sky up'],
      ['passage', 26.4, -2.9, 38, -1.3, -3.6, -1, 'sky'], ['landing', 29.2, -1.3, 30.8, 9.2, -3.6, -1, 'sky'], ['shaft', 29.2, 9.2, 30.8, 10.8, -3.6, 0, 'sky up'],
      ['water', 38, -8, 49, 1, -3.6, -.9], ['passage', 49, -7.4, 60, -5.8, -3.6, -1], ['workshop', 60, -7.4, 68, -.5, -3.6, -.9], ['passage', 68, -2.1, 74, -.5, -3.6, -1],
      ['suits', 74, -9, 80.7, -.5, -3.6, -1, 'sky'], ['passage', 75.8, -14.8, 77.4, -9, -3.6, -1, 'sky'], ['stairs', 77.4, -14.8, 82.44, -13.2, -3.6, 0, 'sky up'],
      ['door', 80.7, -6.2, 81, -4.8, -3.6, -1.4], ['lock', 81, -7, 84.2, -4, -3.6, -1.1],
      ['passage', 11, -.8, 18, .8, -14.4, -11.9], ['suits', 18, -3, 23.6, 3, -14.4, -11.7], ['door', 23.6, -.7, 23.9, .7, -14.4, -12.2], ['lock', 23.9, -1.6, 27.6, 1.6, -14.4, -11.8], ['port', 27.6, -.7, 29, .7, -14.4, -12.2],
    ],
    stairs: [{ u: 26.4, z: -4.5 }, { u: 77.4, z: -14 }],
    hoists: [{ u: 30, z: 10, side: 2, y: [-3.6, 0], name: 'Street' }, { u: 7.9, z: 6.6, side: 1, y: [-14.4, -3.6], name: 'Oxygen' }],
    locks: [{ room: 'suits', u0: 81, z0: -7, u1: 84.2, z1: -4, y: -3.6, hatch: [82.7, -5.5], down: 1, suits: [74.25, -5.5, 1], panel: [81, -4.35, 1], name: 'Rim lock' }, { u0: 23.9, z0: -1.6, u1: 27.6, z1: 1.6, y: -14.4, hatch: [27.6, 0], suits: [20.8, -2.9, 0], panel: [23.9, 1.2, 1], name: 'Hall lock' }],
    // the way outside: where the middle of the body goes [u, y, z], and where the handrail is from there
    rail: [[82.7, -1.98, -5.5, 0, 0, .55], [82.7, -5.5, -5.5, 0, .3, .5], [81.4, -5.6, -5.5, 0, .75, 0], ['edge', -5.6, -5.5, 0, .75, 0], ['edge', -6.6, -5.5, -.6, .1, 0], ['edge', -11.1, -5.5, -.5, .5, 0], ['edge-', -11.4, -5, 0, .75, 0], [31.4, -11.4, 1, 0, .75, 0], [30.2, -11.9, 1.1, -.55, .3, 0], [30.1, -12.7, 1, -.6, 0, .1], [29.6, -12.78, 0, 0, 0, .95], [26.4, -12.78, 0, 0, 0, .95]],
    nodes: { gate: [32.3, -4.5, 0], foot: [25.6, -4.5], foyer: [23, -4.3], mid: [26, -2.1], turn: [30, -2.1], west: [19.6, -4.5], gallery: [10, -4.5], pass: [38.4, -2.1], pump: [43.4, -4.15], round: [48.25, -4.9], out: [48.5, -6.6], shop: [60.6, -6.6], bench: [64, -3.6], end: [67.4, -1.3], suits: [76.6, -1.9], hang: [77, -6], neck: [76.6, -9.4], foot2: [76.6, -14], gate2: [83.2, -14, 0], top: [9.9, -8.2], floor: [-9.9, -8.2, -14.4], aisle: [-9.2, -1.2, -14.4], desk: [-9, 4.6, -14.4], plant: [0, -1.2, -14.4], east: [9, -1.2, -14.4], low: [20.8, 0, -14.4] },
    ways: ['gate foot *stairs0', 'foot foyer', 'foyer west', 'west gallery', 'foyer mid', 'mid turn', 'turn pass', 'pass pump', 'pump round', 'round out', 'out shop', 'shop bench', 'bench end', 'end suits', 'suits hang', 'hang neck', 'neck foot2', 'foot2 gate2 *stairs1', 'gallery top', 'top floor *hall', 'floor aisle', 'aisle desk', 'aisle plant', 'plant east', 'east low'],
  },
  {
    p: 1, name: 'the drum', round: { r: 13, y0: -17.6, y1: -1 },
    air: [
      ['passage', 12.6, -.8, 30, .8, -3.6, -1], ['filters', 30, -5, 38, 5, -3.6, -.9, 'sky'], ['landing', 36.8, -7.8, 38.4, -5, -3.6, -1, 'sky'], ['stairs', 38.4, -7.8, 43.44, -6.2, -3.6, 0, 'sky up'],
      ['passage', 38, -.8, 54, .8, -3.6, -1], ['water', 54, -4.5, 63, 5, -3.6, -.9, 'sky'], ['landing', 55.2, -11.2, 56.8, -4.5, -3.6, -1, 'sky'], ['shaft', 55.2, -12.8, 56.8, -11.2, -3.6, 0, 'sky up'],
      ['passage', 61.2, 5, 62.8, 18.3, -3.6, -1, 'sky'], ['landing', 62.8, 16.7, 64.5, 18.3, -3.6, -1, 'sky'], ['stairs', 64.5, 16.7, 69.54, 18.3, -3.6, 0, 'sky up'],
      ['passage', 63, -.8, 78, .8, -3.6, -1], ['suits', 78, -4, 85.7, 4, -3.6, -.9], ['door', 85.7, -.7, 86, .7, -3.6, -1.4], ['lock', 86, -1.6, 90, 1.6, -3.6, -1.1],
      ['passage', 12.4, -.8, 14, .8, -17.6, -15], ['door', 14, -.7, 14.3, .7, -17.6, -15.4], ['lock', 14.3, -1.5, 17.9, 1.5, -17.6, -15], ['port', 17.9, -.7, 19, .7, -17.6, -15.4],
    ],
    stairs: [{ u: 38.4, z: -7 }, { u: 64.5, z: 17.5 }],
    hoists: [{ u: 56, z: -12, side: 0, y: [-3.6, 0], name: 'Street' }, { u: 0, z: 9.9, side: 0, y: [-17.6, -3.6], name: 'Oxygen' }],
    locks: [{ u0: 86, z0: -1.6, u1: 90, z1: 1.6, y: -3.6, hatch: [88.6, 0], down: 1, suits: [80.5, -3.9, 0], panel: [86, 1.15, 1], name: 'Rim lock' }, { u0: 14.3, z0: -1.5, u1: 17.9, z1: 1.5, y: -17.6, hatch: [17.9, 0], suits: [11.9, 4.4, 3], panel: [14.3, 1.15, 1], name: 'Hall lock' }],
    rail: [[88.6, -1.98, 0, 0, 0, .55], [88.6, -5.5, 0, 0, .3, .5], [87.4, -5.6, 0, 0, .75, 0], [60.5, -5.6, 0, 0, .75, 0], [58.2, -5.9, 1.1, 0, .6, -.35], [56, -5.5, 1.35, 0, 0, -.72], [21.5, -13, 1.45, 0, 0, -.72], [20.3, -14.6, 1.2, -.7, 0, 0], [19.8, -15.98, .3, 0, 0, .85], [17, -15.98, 0, 0, 0, .95]],
    nodes: { gate: [44.4, -7, 0], foot: [37.6, -7], filt: [37.4, -3], mid: [33.8, 0], west: [29.6, 0], gallery: [12.1, 0], pass: [54.4, 0], pump: [58.4, 0], side: [62, 4.4], bend: [62, 17.5], foot2: [63.8, 17.5], gate2: [70.5, 17.5, 0], out: [63, 0], suits: [78.6, 0], hang: [81.8, -1], floor: [0, 0, -17.6] },
    ways: ['gate foot *stairs0', 'foot filt', 'filt mid', 'mid west', 'west gallery', 'mid pass', 'pass pump', 'pump side', 'side bend', 'bend foot2', 'foot2 gate2 *stairs1', 'pump out', 'out suits', 'suits hang', 'gallery floor *spiral'],
  },
];
/** The stairs in the round hall: down along the wall from angle a0, `per` steps to a flight, then a landing. */
const SPIRAL = { a0: -.2, r0: 11, r1: 12.9, n: 70, per: 18, step: .3 / 12, land: 1.3 / 12 };
const spiralAt = i => SPIRAL.a0 - i * SPIRAL.step - Math.floor(i / SPIRAL.per) * SPIRAL.land;
{ const d = UNDER[1], a = spiralAt(SPIRAL.n - 1) - SPIRAL.step - .07, on = (r, w) => [Math.cos(w) * r, Math.sin(w) * r, -17.6]; d.nodes.floor = on(11.7, a); for (let k = 0; k < 10; k++) { d.nodes['ring' + k] = on(8.3, k * .62832); d.ways.push(`ring${k} ring${(k + 1) % 10}`); } d.ways.push('floor ring6'); }
const underOf = p => UNDER.find(u => u.p === p);
/** From the platform's own metres to the world and back; a place of city/sites.js has a frame of its own instead. */
const underW = (d, u, z) => { if (d.F) return toW(d.F, u, z); const P = PLAT[d.p]; return [P.cx + P.s * u, P.s * z]; }, underL = (d, x, z) => { if (d.F) return toL(d.F, x, z); const P = PLAT[d.p]; return [(x - P.cx) * P.s, z * P.s]; };
/** How far a point of the street is from the ways down to the service level, the step in front of them included: no house may stand there. */
const belowD = (p, x, z) => { const d = UNDER.find(q => q.p === p); if (!d) return 1e9; const [u, v] = underL(d, x, z), to = (a, b, c, e) => Math.max(a - u, u - c, b - v, v - e); return Math.min(...d.stairs.map(q => to(q.u - .2, q.z - 1, q.u + RUN9 * STEPS9 + 2, q.z + 1)), ...d.hoists.filter(h => h.y[1] === 0).map(h => { const [a, b] = [[0, 1], [1, 0], [0, -1], [-1, 0]][h.side]; return to(h.u - .95 + Math.min(0, a * 1.5), h.z - .95 + Math.min(0, b * 1.5), h.u + .95 + Math.max(0, a * 1.5), h.z + .95 + Math.max(0, b * 1.5)); })); };
/** Which piece of air below the deck holds this point of the world: its name, box and flags, or null. `e` lets the floor lie a little higher. */
function underAir(x, y, z, e = 0) {
  if (y > .02 || y < -20) return null; for (const d of UNDER) { const [u, w] = underL(d, x, z); if (Math.abs(u) > 100) continue; const r = d.round; if (r && y >= r.y0 - e && y <= r.y1 && Math.hypot(u, w) < r.r) return r.air ??= ['hall', -r.r, -r.r, r.r, r.r, r.y0, r.y1];
    for (const a of d.air) if (u >= a[1] && u <= a[3] && w >= a[2] && w <= a[4] && y >= a[5] - e && y <= a[6]) return a; } return null;
}
/** Openings in the deck slab: what is cut out of the street, and what out of the underside. */
function underHoles(p, h) {
  const d = underOf(p); if (!d || h !== 0) return { top: [], low: [] }; const R = (a, b, c, e) => [underW(d, a, b), underW(d, c, b), underW(d, c, e), underW(d, a, e)], H = d.hall, q = d.round;
  return { top: d.air.filter(a => a[7]?.includes('up')).map(a => R(a[1], a[2], a[3], a[4])), low: [H ? R(H.u0, H.z0, H.u1, H.z1) : Array.from({ length: 36 }, (_, i) => underW(d, Math.sin(i / 18 * Math.PI) * q.r, Math.cos(i / 18 * Math.PI) * q.r)), ...d.locks.filter(l => l.down).map(l => R(l.hatch[0] - .6, l.hatch[1] - .6, l.hatch[0] + .6, l.hatch[1] + .6))] };
}
/** The deck slab of a region, with those openings in it. */
function slabUnder(p, g, holes, c, m, side) { const U9 = underHoles(p, g.h); polySlab(g.pts, -4, g.h, c, m, holes, 1, null, [...U9.top, ...siteCuts(p, g.h)]); slabSides(p, g, ...(side || [c, m])); polySlab(g.pts, -4, g.h, c, m, holes, 2, null, g.h ? [] : [...U9.low, ...SITES.filter(s => s.p === p).flatMap(s => s.through || [])]); }
/** What comes up into the street, stairs and lift housings, as rectangles in the world, and where one steps off. */
function mouthsOf(p) {
  const d = underOf(p); if (!d) return { taken: [], off: [] }; const sides = [[0, 1], [1, 0], [0, -1], [-1, 0]], H = d.hoists.filter(h => h.y[1] === 0), rect = (u0, z0, u1, z1) => { const a = underW(d, u0, z0), b = underW(d, u1, z1); return [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[0], b[0]), Math.max(a[1], b[1])]; };
  return { taken: [...d.stairs.map(q => rect(q.u - .2, q.z - .95, q.u + RUN9 * STEPS9 - .1, q.z + .95)), ...H.map(h => rect(h.u - .85, h.z - .85, h.u + .85, h.z + .85))], off: [...d.stairs.map(q => underW(d, q.u + RUN9 * STEPS9 + 1, q.z)), ...H.map(h => underW(d, h.u + sides[h.side][0] * 1.7, h.z + sides[h.side][1] * 1.7))] };
}
/** The first step of Lantern's hull and the rest of it, as outlines from the top down: [outline, y1, y0]. */
const hullSteps = d => d.hull ??= (() => {
  const cx = PLAT[d.p].cx, o = [[RIM[d.p].map(([x, z], j) => { const k = .86 * (1 + .03 * Math.sin(j * 2.3)); return [cx + (x - cx) * k, z * k]; }), -4, -10]]; let k = 1;
  for (let i = 0; i < 6; i++) { const y1 = -10 - i * 6.5, n = 12, ap = 29 * k; o.push([Array.from({ length: n }, (_, j) => { const a = (j + .5) / n * 6.28319, r = ap / Math.cos(Math.PI / n) * (j === 0 || j === n - 1 ? 1 : 1 + .06 * Math.sin(j * 2.7 + i)); return [cx + Math.cos(a) * r, Math.sin(a) * r]; }), y1, y1 - (i ? 6.5 : 7.5)]); k *= .8 - i * .02; } for (let i = 2; i < o.length; i++) { o[i][1] = o[i - 1][2]; o[i][2] = o[i][1] - 6 + i * .4; } return o;
})();
/** How far out the first step of the hull reaches from the line u = 0, starting at z and going in direction a. */
const hullEdge = (d, z, a = 0) => { const P = hullSteps(d)[0][0], c = Math.cos(a), s = Math.sin(a); let q = 45; while (inPoly(P, ...underW(d, c * q, z + s * q))) q += .05; return q; };
/** The way along the outside, in the platform's metres, finely enough to follow: {at: [u, y, z], rail: [u, y, z] of the handrail, s: metres from the start}. */
function hullWay(d) {
  if (d.way) return d.way; const e = d.rail.some(q => q[0] === 'edge') ? hullEdge(d, -5.5) : 0, Q = d.rail.map(q => [q[0] === 'edge' ? e + .85 : q[0] === 'edge-' ? e - .3 : q[0], ...q.slice(1)]), out = []; let s = 0;
  for (let i = 0; i < Q.length - 1; i++) { const a = Q[i], b = Q[i + 1], L = Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]), n = Math.max(1, Math.ceil(L / .25)); for (let k = i ? 1 : 0; k <= n; k++) { const t = k / n, v = j => lerp(a[j], b[j], t); out.push({ at: [v(0), v(1), v(2)], rail: [v(0) + v(3), v(1) + v(4), v(2) + v(5)] }); } }
  for (let k = 0; k < 6; k++) for (const w of ['at', 'rail']) { const o = out.map(q => q[w]); for (let i = 1; i < out.length - 1; i++) out[i][w] = o[i].map((v, j) => (o[i - 1][j] + 2 * v + o[i + 1][j]) / 4); }
  out.forEach((q, i) => { if (i) s += Math.hypot(...q.at.map((v, j) => v - out[i - 1].at[j])); q.s = s; }); return d.way = out;
}
/** On the signposts of the streets nearby, the way down. It is no place the posts are put up for, so it stays out of their tables. */
function lowSign(w, i, add) {
  const t = 'Service level', d = !w.u && underOf(w.p); if (!d) return; if (!w.low) { w.add(t, d.stairs.map(q => [underW(d, q.u + RUN9 * STEPS9 + 1.4, q.z), 0])); w.low = w.tab.get(t) || { d: [] }; }
  if (w.low.d[i] < 40) { w.tab.set(t, w.low); add(t, [t, { bg: d.p ? '#2a5c8a' : '#7a4a2c' }]); } w.tab.delete(t);
}
