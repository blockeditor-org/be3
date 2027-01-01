// The Rigging: a quarter hung under Mast, between the drum of the oxygen plant and the feet of the towers that reach down through the
// deck. A second bubble of air closes round it from below, so it can be open: decks on rods at four depths, catwalks between them, a rope
// walk, huts that people live and work in, a bridge that hangs from two cables, gardens in nets, and at the very bottom a
// café with a floor of glass. The street has two ways down: a stair, and a lift along the wall of the drum, which stops at three of
// the depths; a second lift, on a cable, goes on to the café. So every deck can be reached without a step.
//
// x is measured from the middle of the platform, away from Lantern; z as in the world. What a way is walked on is one of FLOORS;
// where two of the same height touch one can walk across, and every other edge gets a railing by itself. city/rigging-build.js builds it.
const RIG = {
  Y: [-12.8, -19.2, -25.6, -28.8], run: .28,
  /** [x0, z0, x1, z1, depth, what lies on it] */
  floors: [
    [27.5, 5, 38.9, 14, 0, 'boards'], [38.9, 9, 40.6, 18.7, 0, 'steel'], [38.9, 7.2, 41.7, 9, 0, 'steel'], [39.9, 1.5, 41.7, 7.2, 0, 'steel'], [39.8, -24, 43.4, 1.5, 0, 'boards'], [22.1, -5.8, 39.8, -4, 0, 'steel'], [36.6, -4, 38.4, 5, 0, 'steel'],
    [27, 18, 37, 27, 1, 'boards'], [37, 24.56, 38.9, 26.3, 1, 'steel'], [25.2, 25.9, 27, 27.5, 1, 'steel'], [30, -22, 38, -12, 1, 'boards'], [28.2, -22.6, 30, -21, 1, 'steel'], [22.1, -5.8, 26.3, -4, 1, 'steel'], [24.5, -14.1, 26.3, -5.8, 1, 'steel'], [26.3, -14.1, 30, -12.3, 1, 'steel'],
    [22.1, -10.44, 30, -1, 2, 'boards'], [22.9, -1, 24.7, 8, 2, 'steel'], [22, 8, 30, 15.34, 2, 'boards'], [34.48, -8.9, 36.2, -5.54, 3, 'steel'],
  ],
  /** Flights of sixteen steps: [x, z of the middle of the first edge, height there, quarter turns, width]. They go down along +x, turned. */
  flights: [
    [40.6, 16.1, 0, 0], [45.08, 17.9, -3.2, 2], [40.6, 16.1, -6.4, 0], [45.08, 17.9, -9.6, 2],
    [38, 14, -12.8, 3], [38, 20.08, -16, 3], [26, 25.9, -19.2, 1], [26, 19.82, -22.4, 1], [29, -21, -19.2, 3], [29, -14.92, -22.4, 3], [30, -8, -25.6, 0],
  ],
  /** Landings between them, [x0, z0, x1, z1, y]. */
  landings: [[45.08, 15.3, 46.6, 18.7, -3.2], [39.05, 15.3, 40.6, 18.7, -6.4], [45.08, 15.3, 46.6, 18.7, -9.6], [37.2, 18.48, 38.8, 20.08, -16], [25.2, 19.82, 26.8, 21.42, -22.4], [28.2, -16.52, 29.8, -14.92, -22.4]],
  /** Huts: [name, x0, z0, x1, z1, depth, height, side of the door, where along it]. Sides: n -z, s +z, w -x, e +x. */
  huts: [['shop', 32.7, 18.15, 36.95, 22.6, 1, 2.7, 'w', 21.3], ['home0', 28.6, 27, 34.2, 30.9, 1, 2.6, 'n', 29.7], ['home1', 34.3, -21.4, 38.7, -16.8, 1, 2.6, 'w', -17.7], ['home2', 30.8, -26.2, 36.6, -22, 1, 2.6, 's', 32], ['ropes', 25.4, -8.7, 28.3, -5.3, 2, 2.55, 'w', -6.2]],
  bridge: { x: 31.5, w: 1.8, z0: -12, z1: 18, sag: .6 }, cafe: { x: 35, z: .8, r: 6.4, glass: [35, -.6, 2.7] },
  hoists: [{ u: 21.2, z: -4.9, side: 1, y: [-25.6, -19.2, -12.8, 0], name: 'Rigging' }, { u: 35, z: 4.1, side: 0, y: [-28.8, -12.8], name: 'Low Point' }],
  pits: [[40.6, 15.2, 46.6, 18.8], [20.3, -5.8, 22.1, -4]], bubble: { x: 33, z: 2, a: 21, b: 39, y: -4, h: 31 },
};
/** The floors of the maps that its decks are on. */
const rigFloors = () => RIG.Y.map(y => Math.round(y / FH));
/** How deep the bridge hangs at z. */
const rigSag = z => { const { z0, z1, sag } = RIG.bridge, t = clamp((z - z0) / (z1 - z0), 0, 1); return RIG.Y[1] - sag * 4 * t * (1 - t); };
LATE_PLANS.push(() => {
  const F = mkFrame(PLAT[1].cx, 0, 0), [Y1, Y2, Y3, Y4] = RIG.Y, W = (x, z) => toW(F, x, z), rect = q => sitePoly(F, ...q), [A, B9] = RIG.pits;
  const nodes = {
    gatea: [39.3, 16.1, 0], gateb: [23.2, -4.9, 0], t7: [39.8, 17.9, Y1], w1: [39.8, 10, Y1],
    d1: [38, 10.6, Y1], d2: [33.4, 10, Y1], d3: [29.4, 10, Y1], d7: [28.2, 10.35, Y1], d4: [35, 6.2, Y1], d5: [37.5, 6.2, Y1], d6: [38, 13.2, Y1], d8: [31.2, 6.7, Y1], j1: [40.8, 8.2, Y1], r1: [40.8, 1, Y1], r2: [40.8, -4.9, Y1], r3: [40.8, -13, Y1], r4: [40.8, -22.8, Y1], c1: [37.5, -4.9, Y1], c2: [23, -4.9, Y1],
    a1: [38, 25.4, Y2], a2: [35, 25, Y2], a3: [30, 25, Y2], a4: [31.5, 19, Y2], a5: [26, 26.7, Y2], sh: [34, 21.3, Y2], h0: [29.7, 28.4, Y2], hh: [32.1, 28.25, Y2], b1: [31.5, -13, Y2], b5: [36.2, -13.4, Y2], b2: [32.4, -17.7, Y2], b3: [32, -20.8, Y2], b4: [29, -21.8, Y2], h1: [35.3, -17.7, Y2], h2: [32, -23.4, Y2], k1: [25.4, -13.2, Y2], k2: [25.4, -4.9, Y2], k3: [23, -4.9, Y2],
    e1: [23.8, -4.9, Y3], e2: [23.8, -1.8, Y3], e3: [25.6, -3, Y3], e4: [29, -9.7, Y3], e5: [25.4, -9.7, Y3], e6: [24.5, -6.4, Y3], g1: [23.8, 8.8, Y3], g2: [26, 13.9, Y3], g3: [23.8, 13.9, Y3], g4: [26.4, 9, Y3],
    k5: [35.3, -4.2, Y4], k6: [31.2, -2.6, Y4], k7: [30.8, 2.4, Y4], k8: [32.6, 5.5, Y4], k9: [35, 5.95, Y4], ka: [37.6, 5.2, Y4], kb: [40.1, 2.6, Y4], kc: [38.3, -3.4, Y4],
  };
  const two = (a, b, x, z0, d, y) => [a, b, [[x, z0, y], [x, z0 + d * 4.48, y - 3.2], [x, z0 + d * 6.08, y - 3.2], [x, z0 + d * 10.56, y - 6.4]]], sway = [...Array(9)].map((_, i) => { const z = lerp(-12, 18, i / 8); return [31.5, z, rigSag(z)]; });
  const ways = [['gatea', 't7', [0, 1, 2, 3].flatMap(i => { const y = -i * 3.2, up = i & 1, z = up ? 17.9 : 16.1; return up ? [[45.84, z, y], [45.08, z, y], [40.6, z, y - 3.2], ...i < 3 ? [[39.8, z, y - 3.2]] : []] : [...i ? [[39.8, z, y]] : [], [40.6, z, y], [45.08, z, y - 3.2], [45.84, z, y - 3.2]]; })], 't7 w1', 'w1 d1', 'd1 d2', 'd2 d3', 'd3 d7', 'd2 d4', 'd4 d5', 'd4 d8', 'd5 d1', 'd1 d6', ['w1', 'j1', [[39.8, 8.1, Y1]]], 'j1 r1', 'r1 r2', 'r2 r3', 'r3 r4', 'r2 c1', 'c1 c2', 'c1 d5',
    two('d6', 'a1', 38, 14, 1, Y1), 'a1 a2', 'a2 a3', 'a3 a4', 'a3 a5', ['a4', 'sh', [[31.6, 21.3, Y2]]], 'a3 h0', 'h0 hh', two('a5', 'g2', 26, 25.9, -1, Y2), ['b1', 'a4', sway], 'b1 b2', 'b1 b5', 'b2 b3', 'b3 b4', 'b2 h1', 'b3 h2', ['b1', 'k1', [[30, -13.2, Y2]]], 'k1 k2', 'k2 k3', two('b4', 'e4', 29, -21, 1, Y2),
    'e1 e2', 'e2 e3', 'e1 e6', 'e6 e5', 'e5 e4', 'e1 e5', 'e2 g1', 'g1 g3', 'g3 g2', 'g1 g4', ['e4', 'k5', [[29.15, -8, Y3], [30, -8, Y3], [34.48, -8, Y4], [35.3, -8, Y4]]], 'k5 k6', 'k6 k7', 'k7 k8', 'k8 k9', 'k9 ka', 'ka kb', 'k5 kc'];
  const SITE = RIG.site = { p: 1, name: 'The Rigging', bg: '#c4602c', type: 'out', F, mid: W(33, 2), dug: 1, y0: -34, y1: 3.4, ground: rect([A[0] - .3, A[1] - .3, A[2] + .3, A[3] + .3]), keep: [rect([B9[0] - .3, B9[1] - .3, B9[2] + .2, B9[3] + .3])], nodes, ways, hoists: RIG.hoists, homes: [], worth: 210, look: n => ({ room: n === 'shop' || n === 'ropes' ? 0xffe2b8 : 0xffd6a0, light: 1.15 }) };
  SITE.cut = RIG.pits.map(q => [0, rect(q)]); SITE.through = RIG.pits.map(rect); SITE.gates = [[...W(39.3, 16.1), 0], [...W(23.2, -4.9), 0]]; SITE.shut = [SITE.ground, ...SITE.keep]; SITE.free = [[...W(39.2, 16.1), 1.4], [...W(23.4, -4.9), 1.3]];
  SITE.air = [...RIG.pits.map((q, i) => [i ? 'shaft' : 'stairs', ...q, -8, 0, 'own up sky']), ...RIG.huts.map(([n, a, b, c, d, y, h]) => [n, a, b, c, d, RIG.Y[y], RIG.Y[y] + h, 'own']), ...RIG.floors.map(q => ['deck', ...q.slice(0, 4), RIG.Y[q[4]], RIG.Y[q[4]] + 3, 'own up sky']), ['deck', RIG.bridge.x - .9, RIG.bridge.z0, RIG.bridge.x + .9, RIG.bridge.z1, Y2 - 1, Y2 + 2.6, 'own up sky'], ['cafe', 28.6, -5.6, 41.4, 7.2, Y4, Y4 + 3.4, 'own up sky']];
  for (const q of [A, B9]) for (const [x, z] of [[q[0], q[1]], [q[2], q[1]], [q[0], q[3]], [q[2], q[3]], [(q[0] + q[2]) / 2, (q[1] + q[3]) / 2]]) if (clear(1, ...W(x, z)) < .3) console.warn('no room for the way down to the Rigging at', x, z);
  SITES.push(SITE); SITE.parts = rigParts(SITE);
});
