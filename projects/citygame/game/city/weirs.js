// The Weirs: the hanging quarter of Lantern, as old as its hull. Where the Rigging is steel and rope, this is stone, turf and timber:
// five gardens that wind down round a lift like the steps of a stair, each a storey below the one before and a quarter turn further on.
// The water the platform has used comes in at the top. It runs through reeds, falls over a weir into the reeds of the next garden, and at
// the bottom it is clean: the last fall turns a wheel, and the wheel pumps it back up to the waterworks. People cut the reeds and make
// baskets of them, live in cottages with grass on the roofs, and drink tea at the lowest pond.
//
// Every garden is laid out in the same frame of its own: u runs outwards from the lift, v along the edge, and the next one lies towards
// -v. `weirPt` and `weirBox` turn that into the frame of the place, whose origin is the lift. city/weirs-build.js builds it, with the
// tools of city/rigging-build.js.
const WEIR = {
  Y: [-16, -20, -24, -28, -32], at: [-52.82, -18.59], turn: -.84, top: -10.02, run: .28,
  /** The stair from the street: where its pit is, and the two lanes of it. */
  pit: [6.5, 2.2, 12.5, 5.8], well: [4.95, 2.2, 12.5, 5.8], lanes: [3.1, 4.9],
  hoists: [{ u: 0, z: 0, side: 1, y: [-32, -28, -24, -20, -16, 0], name: 'Weirs' }], bubble: { x: 0, z: 0, a: 21, b: 21, y: -10, h: 34 },
  /** What each garden is made of: stone that is walked on, and the two halves of the reed bed with a footbridge between. */
  stone: [[.9, -6.5, 3.9, 6.5], [3.9, 5.1, 7.9, 6.5], [7.9, -6.5, 13.6, 6.5]], walk: [3.9, -.9, 7.9, .9], lip: [12.1, -8.2, 13.6, -6.5], reeds: [[3.9, -6.5, 7.9, -.9], [3.9, .9, 7.9, 5.1]], hut: [9.7, -4.9, 13.5, -.3],
  /** What stands in the hut of each: [name, height, where the door is along its wall]. */
  names: ['baskets', 'home0', 'home1', 'keeper', 'tea'],
};
/** From the frame of garden k to that of the place. */
const weirPt = (k, u, v) => [u * COS[k & 3] + v * SIN[k & 3], v * COS[k & 3] - u * SIN[k & 3]];
const weirBox = (k, [a, b, c, d]) => { const p = weirPt(k, a, b), q = weirPt(k, c, d); return [Math.min(p[0], q[0]), Math.min(p[1], q[1]), Math.max(p[0], q[0]), Math.max(p[1], q[1])]; };
{ const w = WEIR, all = [0, 1, 2, 3, 4], n = w.Y.length;
  w.floors = all.flatMap(k => [...w.stone.map(q => [...weirBox(k, q), k, 'stone']), [...weirBox(k, w.walk), k, 'walk'], ...k < n - 1 ? [[...weirBox(k, w.lip), k, 'stone']] : []]);
  w.floors.push([.9, -.9, 2.7, 1.1, 1, 'walk'], [.9, -2.7, 2.7, 1.1, 2, 'walk'], [-.9, -2.7, .9, -.9, 2, 'walk'], [.9, -1.1, 2.7, .9, 3, 'walk']); // from the lift round to the garden, where that lies on another side
  w.beds = all.flatMap(k => w.reeds.map(q => [...weirBox(k, q), w.Y[k]])); w.pits = [w.pit, [-.9, -.9, .9, .9]];
  w.flights = [0, 1, 2, 3, 4].map(i => [i & 1 ? w.pit[0] + 4.48 : w.pit[0], w.lanes[i & 1], -i * 3.2, i & 1 ? 2 : 0, 16, +(i === 4)]); w.landings = [0, 1, 2, 3].map(i => i & 1 ? [w.well[0], 2.3, w.pit[0], 5.7, -(i + 1) * 3.2] : [w.pit[0] + 4.48, 2.3, w.pit[2], 5.7, -(i + 1) * 3.2]);
  for (let k = 0; k < n - 1; k++) w.flights.push([...weirPt(k, 12.1, -7.35), w.Y[k], k + 2 & 3, 20]);
  const S9 = { e: [1, 0], w: [-1, 0], s: [0, 1], n: [0, -1] }, name9 = (x, z) => Object.keys(S9).find(q => Math.abs(S9[q][0] - x) + Math.abs(S9[q][1] - z) < .01);
  /** A side of a hut in garden k, and a place along it, as rigHut wants them. */
  w.side = (k, q) => name9(...weirPt(k, ...S9[q])); w.along = (k, q, t) => { const p = weirPt(k, ...q === 'w' || q === 'e' ? [0, t] : [t, 0]); return Math.abs(p[0]) > Math.abs(p[1]) ? p[0] : p[1]; };
  w.huts = all.map(k => [w.names[k], ...weirBox(k, w.hut), k, 2.55, w.side(k, 'w'), w.along(k, 'w', k === 4 ? -1.2 : -2.6)]);
}
const HUNGS = [RIG, WEIR], hungOf = p => HUNGS.find(q => q.site?.p === p), deckFloors = q => q.Y.map(y => Math.round(y / FH));
LATE_PLANS.push(() => {
  const w = WEIR, F = mkFrame(PLAT[0].cx + w.at[0], w.at[1], w.turn), W = (x, z) => toW(F, x, z), rect = q => sitePoly(F, ...q), [A, B9] = w.pits, Y = w.Y, near9 = (q, e) => [q[0] - e, q[1] - e, q[2] + e, q[3] + e];
  const nodes = { gatea: [5.2, w.lanes[0], 0], gateb: [2.1, 0, 0], land: [12.2, 3.1, Y[0]] }, ways = [], N = (k, n, u, v) => { nodes[n + k] = [...weirPt(k, u, v), Y[k]]; };
  for (let k = 0; k < 5; k++) {
    N(k, 'q', 2.4, 0); N(k, 'p', 2.4, -4.4); N(k, 'c', 8.8, 0); N(k, 'd', 8.8, -2.6); N(k, 'e', 8.8, -5.7); N(k, 'h', 11.2, k === 4 ? -1.2 : -2.6); N(k, 'g', 12.2, .75); ways.push(`q${k} p${k}`, `q${k} c${k}`, `c${k} d${k}`, `d${k} e${k}`, k === 4 ? ['c4', 'h4', [[...weirPt(4, 8.9, -1.2), Y[4]]]] : `d${k} h${k}`, `c${k} g${k}`);
    if (k) { N(k, 'f', 8.8, 5.9); N(k, 'm', 8.8, 3.2); N(k, 'j', 12.4, 3.4); N(k, 'a', 7.4, 5.9); N(k, 'r', 2.4, 4.6); ways.push(`c${k} m${k}`, `m${k} f${k}`, `f${k} a${k}`, `m${k} j${k}`, `j${k} g${k}`, `q${k} r${k}`); if (k < 4) ways.push([`r${k}`, `a${k}`, [[...weirPt(k, 3.75, 5.55), Y[k]]]]); /* the wheel stands in the way of the last */ }
    if (k < 4) { N(k, 'x', 12.85, -5.7); N(k, 'y', 12.85, -7.35); ways.push(`e${k} x${k}`, `x${k} y${k}`, [`y${k}`, `a${k + 1}`, [[...weirPt(k, 12.1, -7.35), Y[k]], [...weirPt(k, 6.5, -7.35), Y[k + 1]]]]); }
  }
  N(4, 'i', 12.9, -1.3); ways.push('h4 i4'); nodes.l1 = [1.8, 0, Y[1]]; nodes.l2 = [1.8, 0, Y[2]]; nodes.l3 = [1.8, 0, Y[3]]; ways.push('land g0', ['l1', 'q1', [[1.8, -2.4, Y[1]]]], ['l2', 'q2', [[1.8, -1.8, Y[2]], [-2.4, -1.8, Y[2]]]], ['l3', 'q3', [[1.8, 2.4, Y[3]]]]);
  const [a, b] = w.lanes, x0 = w.pit[0], x1 = x0 + 4.48, xa = 11.74, xb = 5.72; ways.push(['gatea', 'land', [0, 1, 2, 3, 4].flatMap(i => { const y = -i * 3.2, e = y - 3.2; return i & 1 ? [[xa, b, y], [x1, b, y], [x0, b, e], [xb, b, e]] : [...i ? [[xb, a, y]] : [], [x0, a, y], [x1, a, e], ...i < 4 ? [[xa, a, e]] : []]; })]);
  const SITE = w.site = { p: 0, name: 'The Weirs', bg: '#4f7a3f', type: 'out', F, mid: W(0, 0), dug: 1, y0: -40, y1: 3.6, ground: rect(near9(A, .3)), keep: [rect(near9(B9, .3))], nodes, ways, hoists: w.hoists, homes: [], worth: 190, look: n => ({ room: n === 'baskets' || n === 'keeper' ? 0xffe6bc : 0xffd29a, light: 1.15 }) };
  SITE.cut = w.pits.map(q => [0, rect(q)]); SITE.through = [rect(w.well), rect(near9(B9, .12))]; SITE.gates = [[...W(5.2, a), 0], [...W(2.1, 0), 0]]; SITE.shut = [SITE.ground, ...SITE.keep]; SITE.free = [[...W(5.1, a), 1.4], [...W(2.2, 0), 1.3]];
  SITE.air = [['stairs', ...w.well, -16, -3.9, 'own up sky'], ['stairs', ...w.pit, -8, 0, 'own up sky'], ['shaft', ...B9, -14, 0, 'own up sky'], ...w.huts.map(([n, p, q, c, d, k, h]) => [n, p, q, c, d, Y[k], Y[k] + h, 'own']), ...w.floors.map(q => ['deck', ...q.slice(0, 4), Y[q[4]], Y[q[4]] + 3.2, 'own up sky'])];
  for (const q of w.pits) for (const [x, z] of [[q[0], q[1]], [q[2], q[1]], [q[0], q[3]], [q[2], q[3]], [(q[0] + q[2]) / 2, (q[1] + q[3]) / 2]]) if (clear(0, ...W(x, z)) < .3) console.warn('no room for the way down to the Weirs at', x, z);
  SITES.push(SITE); SITE.parts = weirParts(SITE).map(q => ({ ...q, build: inHung(w, q.build) }));
});
