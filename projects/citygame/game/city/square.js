// The Pinwheel: four small squares of Mast stacked in place of a row of houses. Each lies one storey above the last and a quarter
// turn on, with a flight of stairs between them, so that every square looks down on the one before, and the top one on all of
// them. The top one is a way into Skyway 3. Under each square, at the level of the one below it, is an arcade with something in it. A lift in
// the middle stops at all four. x runs along the row, z across it; the skyway is on the side of -z.
SITE_PLANS.push(() => {
  const AT = mkFrame(PLAT[1].cx - 29.3, 24.1, 0), X = 9, Z = 5.5, IN = -.4, CORAL = 0xe0705c, PINK = 0xefa79a, BLUE = 0x3f6fae, SKY9 = 0x8fc0dc, SUN = 0xf0b83a, TEAL = 0x2f9a90, WHITE = 0xf4efe6, LIFT = { x: .1, z: -1.6 };
  const nodes = {
    gatew: [-10.3, 1.8, 0], gates: [-6.8, 6.9, 0], gatee: [10.3, 1.8, 0], gaten: [-6, -6.9, 0], gatetop: [-2, -9.7, 12],
    a0: [-6.8, 1.8, 0], b0: [-1.4, 1.4, 0], c0: [-6, -2.6, 0], d0: [-1.7, -3.9, 0], e0: [2.2, -3.9, 0], f0: [2.2, -1.6, 0], g0: [2.4, 1.6, 0], h0: [7.6, 1.8, 0], i0: [6, -2.6, 0], s0: [-5.4, 4.6, 0],
    t4: [1.8, 4.6, 4], u4: [8, 4.6, 4], m4: [5.4, 1.3, 4], n4: [6.6, 4.3, 4], q0: [-8.3, -3, 0], q4: [-8.3, -3, 4], q8: [-8.3, -3, 8], j4: [2.2, 1.4, 4], f4: [2.2, -1.6, 4], e4: [2.2, -3.9, 4], i4: [5.4, -3, 4], d4: [-1.7, -3.9, 4], c4: [-6, -2.6, 4],
    v8: [8, -2.7, 8], w8: [7.5, -4.6, 8], k8: [5, -2, 8], f8: [2.2, -1.6, 8], e8: [1.9, -3.2, 8], d8: [-1.7, -3.7, 8], c8: [-6, -2.6, 8],
    x12: [.3, -4.6, 12], y12: [-2, -3.6, 12], z12: [-6.4, -2.8, 12], f12: [1.9, -1.6, 12],
  };
  const ways = ['a0 gatew', 'a0 gates', ['a0', 'b0', [[-5.6, .6, 0], [-2.8, .6, 0]]], 'a0 c0', 'c0 gaten', ['c0', 'd0', [[-4.7, -3.45, 0]]], 'd0 e0', 'e0 f0', 'f0 g0', 'b0 g0', 'g0 h0', 'h0 gatee', 'e0 i0', 'a0 s0', ['s0', 't4', [[-4.6, 4.6, 0], [1, 4.6, 4]]], 't4 u4', 't4 j4', 'j4 f4', 'j4 m4', 'u4 n4', 'c0 q0', 'c4 q4', 'c8 q8', 'f4 e4', 'e4 i4', 'e4 d4', ['d4', 'c4', [[-4.7, -3.45, 4]]],
    ['u4', 'v8', [[8, 3.7, 4], [8, -1.9, 8]]], 'v8 w8', 'v8 k8', 'k8 f8', 'f8 e8', 'e8 d8', ['d8', 'c8', [[-4.7, -3.45, 8]]], ['w8', 'x12', [[6.6, -4.6, 8], [1, -4.6, 12]]], 'x12 y12', 'y12 z12', ['x12', 'f12', [[.4, -3.05, 12], [1.7, -3.05, 12]]], ['y12', 'gatetop', [[-2, -5.5, 12]]]];
  const SITE = { p: 1, name: 'The Pinwheel', bg: '#c9503c', type: 'out', F: AT, y0: 0, y1: 16, ground: sitePoly(AT, -X - .2, -Z - .2, X + .2, Z + .2), nodes, ways, hoists: [{ u: LIFT.x, z: LIFT.z, side: 1, y: [0, 4, 8, 12], name: 'Pinwheel' }] };
  SITE.gates = Object.keys(nodes).filter(k => k.startsWith('gate')).map(k => { const [x, z, y] = nodes[k]; return [...toW(AT, x, z), y]; }); SITE.shut = [SITE.ground]; SITES.push(SITE);
  /** What is above the open ground: for whoever asks whether it rains, or stars shine, here. */
  COVER.push(coverBox(AT, -X, X, 0, 11.8, -Z, IN), coverBox(AT, 1, X, 0, 3.8, IN, Z));
  /** A wall with a round arch between x = a and b, the crown at y1 - .25. */
  const arch = (a, b, y0, y1, z, t, c) => { const w = (b - a) / 2, m = (a + b) / 2, top = y1 - .22, k = Math.min(w, .9), low = q => { const u = Math.max(0, Math.abs(q - m) - (w - k)) / k; return top - k + Math.sqrt(Math.max(0, 1 - u * u)) * k; }; const N = 12; for (let i = 0; i < N; i++) { const p = lerp(a, b, i / N), q = lerp(a, b, (i + 1) / N), P = []; for (let j = 0; j < 8; j++) P.push([j & 1 ? q : p, j & 2 ? y1 : Math.min(y1 - .02, low(j & 1 ? q : p)), j & 4 ? z + t / 2 : z - t / 2]); hex(P, c, 1); } };
  /** Parapets are thick and plastered, with a flat rail on top. */
  const wall9 = (a, b, c, d, y, k, h = .98) => { box(a, y - .2, b, c, y + h, d, k, 1, 1); box(a - .03, y + h, b - .03, c + .03, y + h + .07, d + .03, WHITE, 1, 1); };
  const slab = (a, b, c, d, y, k, under = WHITE) => { box(a, y - .2, b, c, y, d, k, 20, 1); box(a, y - .22, b, c, y - .2, d, under, 1, 0, 8); };
  const stairs = (n, rise, run, w, k, y) => { for (let i = 0; i < n; i++) { const h = (i + 1) * rise; box(i * run, Math.max(0, h - .42), 0, (i + 1) * run + .012, h - .03, w, k, 1, 1); box(i * run - .03, h - .03, 0, (i + 1) * run + .012, h, w, WHITE, 19, 1); } };
  /** The stepped wall beside a flight. */
  const cheek = (n, rise, run, z0, z1, k) => { for (let i = 0; i < n; i += 2) { const h = (i + 2) * rise; box(i * run, Math.max(0, h - 1.1), z0, (i + 2) * run, h + .85, z1, k, 1, 1); box(i * run, h + .85, z0 - .02, (i + 2) * run, h + .9, z1 + .02, WHITE, 1); } };
  const lamp = (x, y, z, r = 5.5) => { cyl(x, y - .22, z, .13, .13, .2, 0xffdca8, 6, 10); glow(x, z, r, '255,196,120', y - .3); };
  const bench = (x, y, z, r, w, c) => at(x, y, z, r, () => { box(-w / 2, 0, -.2, w / 2, .44, .2, WHITE, 1, 1); box(-w / 2 + .03, .44, -.18, w / 2 - .03, .48, .18, c, 4); for (let i = 0, n = Math.max(1, Math.floor(w / .75)); i < n; i++) seat((i - (n - 1) / 2) * .75, .48, 0, 0, 'bench'); });
  const table = (x, y, z, c, n = 3) => at(x, y, z, 0, () => { cyl(0, 0, 0, .22, .22, .03, 0x3a4048, 11, 10); cyl(0, .03, 0, .035, .035, .68, 0x3a4048, 11, 6); cyl(0, .71, 0, .42, .42, .035, WHITE, 0, 16); solid(-.22, 0, -.22, .22, .74, .22); for (let i = 0; i < n; i++) at(0, 0, 0, i * 4 / n + .5, () => F.chair(0, -.72, 0, c)); });
  /** A counter to buy something at, its keeper behind it; it faces +z. */
  const counter = (x, y, z, r, w, t, c) => at(x, y, z, r, () => { const q = rng(x * 77 + y * 13 + 900 | 0); box(-w / 2, 0, -.3, w / 2, .92, .25, c, 1, 1); box(-w / 2 - .04, .92, -.34, w / 2 + .04, .98, .3, WHITE, 19); for (const h of [1.2, 1.65, 2.1]) { box(-w / 2, h, -1.42, w / 2, h + .03, -1.16, 0xa9764a, 3); for (let i = -w / 2 + .12; i < w / 2 - .1; i += .2 + q() * .1) cyl(i, h + .03, -1.29, .06, .05, .14 + q() * .12, pickR(q, [CORAL, TEAL, SUN, WHITE, BLUE]), 0, 8); } bx(w / 2 - .35, .98, -.05, .42, .34, .34, 0x9aa6ac, 11); if (WARES[t]) for (let i = 0; i < 6; i++) good(-w / 2 + .25 + i * .17, 1.03, .05, 'show', WARES[t][1]); spot(0, 0, -.72, 0, 'staff'); SPOTS[SPOTS.length - 1].trade = t; slot(0, 0, .72, 2, 0, 'buy'); sign(t, 0, 2.62, -1.2, .3, { bg: '#' + c.toString(16).padStart(6, '0'), em: 1.2 }); });
  const tub = (x, y, z, s, k) => { cyl(x, y, z, s * .42, s * .5, .5 * s + .1, k, 1, 12); solid(x - s * .42, y, z - s * .42, x + s * .42, y + .5 * s + .1, z + s * .42); };
  const tree = (x, y, z, h, c, seed) => { const q = rng(seed); beam([x, y, z], [x + .1, y + h * .62, z + .05], .11, .11, 0x7a5a42, 3); for (let i = 0; i < 9; i++) { const w = i * 2.4, e = .25 + .42 * q(); blob(x + .1 + Math.cos(w) * e, y + h * (.62 + .36 * q()), z + Math.sin(w) * e, .3 + q() * .16, c[i % c.length], 7); } };
  SITE.build = () => {
    R = 0; const r = rng(4412), W = .22; box(-X, -.2, -Z, X, .012, Z, 0xe6d8c4, 20, 1, 4);
    // what stands: the north side is a wall with square holes, three storeys of it in the west and two in the east, each its own colour
    const north = [[-X, 0, 1, 11.8, CORAL], [1, 0, X, 7.8, BLUE]], HOLES = [[-6.9, 0, -5.1, 2.6], [-3.6, 1, -2.7, 1.9], [-1.4, 1.5, -.7, 2.2], [-7.6, 5, -6.4, 6.4], [-4.9, 5.4, -4.2, 6.1], [-2.6, 4.9, -1.2, 6.3], [-7, 9.1, -6.2, 9.9], [-4.8, 9, -3.2, 10.6], [-1.6, 9.5, -.9, 10.2], [2.4, 1.1, 3.6, 2.3], [5.6, 1.4, 6.3, 2.1], [2, 5.4, 2.7, 6.1], [4.4, 5, 5.8, 6.4], [7.2, 5.5, 7.9, 6.2]];
    for (const [a, y0, b, y1, c] of north) for (const q of lessRects([a, y0, b, y1], HOLES)) box(q[0], q[1], -Z, q[2], q[3], -Z + W, c, 1, 1);
    for (const h of HOLES) if (h[1]) { solid(h[0], h[1], -Z, h[2], h[1] + .2, -Z + W); box(h[0] - .03, h[1] - .04, -Z - .05, h[2] + .03, h[1] + .012, -Z + W + .06, WHITE, 1); }
    at(-X, 0, -Z, 3, () => { for (const q of lessRects([W, 0, Z + IN, 11.8], [[1.3, 0, 3.5, 2.5], [1.2, 5, 2.2, 6], [3, 5.6, 3.6, 6.2], [1.6, 9, 3.4, 10.4]])) box(q[0], q[1], -W, q[2], q[3], 0, PINK, 1, 1); });
    at(X, 0, -Z, 3, () => { for (const q of lessRects([W, 0, Z + IN, 7.79], [[1, 1.1, 2, 2.1], [3, 1.4, 3.7, 2.1], [1.6, 5, 3, 6.4]])) box(q[0], q[1], 0, q[2], q[3], W, SKY9, 1, 1); });
    // floors, which end a finger behind the walls they lie on, or the edge would flicker in the plaster
    const SH = [LIFT.x - .85, LIFT.z - .85, LIFT.x + .9, LIFT.z + .85], e = .012, hole = q => [q[0] - e, q[1] - e, q[2] + e, q[3] + e], floor9 = (y, k, u, rects, gone) => { for (const [i, q] of rects.entries()) for (const o of lessRects(q, [hole(SH), ...gone])) slab(o[0], o[1], o[2], o[3], y, k, u[i]); }, west = [-X, -Z, -X + e, IN];
    floor9(4, 0xefc9b8, [SUN, SUN, SKY9], [[-X, -Z, 1, IN], [1, -Z, X, 0], [1, 0, X, Z]], [west, [-X, -Z, X, -Z + e], [X - e, -Z, X, Z], [1, Z - e, X, Z], [1, IN, 1 + e, Z], [-X, IN - e, 1, IN]]);
    floor9(8, 0xcfe0e4, [TEAL, CORAL], [[-X, -Z, 1, IN], [1, -Z, X, IN]], [west, [-X, -Z, X, -Z + e], [-X, IN - e, X, IN], [X - e, -Z, X, IN], hole([7.2, -1.9, X, 0])]);
    floor9(12, 0xf2e2b4, [CORAL, TEAL], [[-X, -Z, 1, IN], [1, -3.7, 2.7, IN]], [west, [-X, -Z, -3, -Z + e], [-1, -Z, 1, -Z + e], [-X, IN - e, 2.7, IN], [1 - e, -Z, 1, -3.7], [1, -3.7, 2.7, -3.7 + e], [2.7 - e, -3.7, 2.7, IN]]);
    // arcades towards the lower squares
    const pier = (x, y0, y1, z, c) => box(x - .18, y0, z - .17, x + .18, y1, z + .17, c, 1, 1); for (const [y, c] of [[0, PINK], [4, CORAL], [8, PINK]]) { const xs = [-X + .1, -5.95, -2.95, -.6]; for (const x of xs) pier(x, y, y + 3.8, IN - .15, c); xs.slice(1).forEach((x, i) => arch(xs[i] + .18, x - .18, y, y + 3.8, IN - .15, .3, c)); }
    { const xs = [1.18, 4.9, X - .18]; for (const x of xs) { pier(x, 0, 3.8, Z - .18, BLUE); pier(x, 0, 3.8, -.2, SKY9); } xs.slice(1).forEach((x, i) => { arch(xs[i] + .18, x - .18, 0, 3.8, Z - .18, .3, BLUE); arch(xs[i] + .18, x - .18, 0, 3.8, -.2, .3, SKY9); }); for (const x of [3.5, 7.05]) pier(x, 4, 7.8, IN - .15, SKY9); arch(3.68, 6.87, 4, 7.8, IN - .15, .3, SKY9); arch(1.02, 3.32, 4, 7.8, IN - .15, .3, SKY9); at(X, 0, Z, 1, () => { pier(.18, 0, 3.8, -.18, BLUE); arch(.36, 2.5, 0, 3.8, -.18, .3, BLUE); pier(2.68, 0, 3.8, -.18, BLUE); arch(2.86, Z - .1, 0, 3.8, -.18, .3, BLUE); }); }
    at(1, 0, 3.55, 1, () => arch(0, 3.6, 0, 3.8, .16, .3, BLUE));
    // the three flights
    at(-4.6, 0, 3.7, 0, () => { stairs(20, .2, .28, 1.8, CORAL); cheek(20, .2, .28, -.16, 0, CORAL); cheek(20, .2, .28, 1.8, 1.96, CORAL); box(2.2, 0, .02, 5.6, 1.2, 1.78, CORAL, 1, 1); });
    at(7.2, 4, 3.7, 1, () => { stairs(20, .2, .28, 1.8, BLUE); cheek(20, .2, .28, -.16, 0, BLUE); cheek(20, .2, .28, 1.8, 1.96, SKY9); box(2.2, 0, .02, 4.6, 1.2, 1.78, BLUE, 1, 1); });
    at(6.6, 8, -3.7, 2, () => { stairs(20, .2, .28, 1.8, TEAL); cheek(20, .2, .28, -.16, 0, TEAL); cheek(20, .2, .28, 1.8, 1.96, TEAL); box(1.6, 0, .02, 3.6, .9, 1.78, TEAL, 1, 1); });
    // parapets, second to fourth square
    wall9(1.0, Z - W, X, Z, 4, SUN); wall9(X - W, 3.7, X, Z, 4, SUN); wall9(1, IN + .5, 1 + W, 3.54, 4, SUN); wall9(-X, IN - W, -.75, IN, 4, CORAL, .8); wall9(-X, IN - W, -.75, IN, 8, PINK, .8);
    wall9(1, IN - W, 7.04, IN, 8, SKY9); wall9(X - W, -Z, X, -1.9, 8, SKY9); wall9(6.82, -1.9, 7.04, IN, 8, SKY9); wall9(6.8, -Z, X, -Z + W, 8, SKY9);
    wall9(-X, IN - W, -.8, IN, 12, SUN); wall9(-X, -Z, -X + W, IN, 12, SUN); wall9(-X, -Z, -3.05, -Z + W, 12, SUN); wall9(-.95, -Z, 1, -Z + W, 12, SUN); wall9(2.7 - W, -3.688, 2.7, IN, 12, SUN); wall9(1, IN - W, 2.7, IN, 12, SUN);
    // over to the skyway
    { const D = UPS.filter(u => u.p === 1 && u.h === 12), end = x => { let z = -Z - .3; while (z > -8.8 && !D.some(u => hullD(u, ...toW(AT, x, z)) < 0)) z -= .02; return z; }, [a, b, c, d] = [-3.2, -3, -1, -.8].map(end), deck9 = (y0, y1, k, m, mask) => polySlab([[-3, -Z], [-1, -Z], [-1, c], [-3, b]], y0, y1, k, m, [], mask);
      deck9(11.8, 12, 0xf2e2b4, 20, 5); deck9(11.78, 11.8, CORAL, 1, 6); solid(-3, 11.8, Math.max(b, c), -1, 12, -Z); wall9(-3.2, Math.max(a, b) + .04, -3, -Z, 12, SUN); wall9(-1, Math.max(c, d) + .04, -.8, -Z, 12, SUN); }
    // the tower of the lift, taller than the rest, with the name on it
    { const [a, b, c, d] = SH, H = 15.4; box(a - .12, 0, b - .1, a, H, d + .1, SUN, 1, 1); box(a, 0, b - .12, c, H, b, SUN, 1, 1); box(a, 0, d, c, H, d + .12, SUN, 1, 1); box(a - .12, H, b - .12, c + .02, H + .16, d + .12, WHITE, 1); for (const y of [0, 4, 8, 12]) { box(c - .08, y + 2.4, b, c + .02, y === 12 ? H : y + 3.8, d, SUN, 1, 1); at(c + .03, y + 2.62, LIFT.z, 1, () => sign(`${arrowChar(y === 12 ? 4 : 0)} Lift  ${y / 4}`, 0, 0, 0, .2, { bg: '#c9503c', em: 1.1 })); } }
    // the lowest square: a tree with a seat round it, and coffee under the arches
    tub(-3.9, 0, 2.2, 1.5, TEAL); cyl(-3.9, .34, 2.2, .98, .98, .1, WHITE, 1, 16); solid(-4.6, 0, 1.5, -3.2, .44, 2.9); for (let i = 0; i < 6; i++) if (i !== 3) at(-3.9, 0, 2.2, i * 4 / 6 + 2, () => seat(0, .46, .82, 0, 'bench')); tree(-3.9, .8, 2.2, 3.4, [0xf0a8b8, 0xf4c0c8, 0xe890a4], 5);
    counter(-7.6, 0, -4.3, 1, 1.7, 'Coffee', TEAL); table(-3.9, 0, -2.2, SUN); table(4.6, 0, 3.5, CORAL); table(7, 0, 3.5, SUN, 2); bench(4.4, 0, -4.9, 0, 2.2, CORAL); bench(7.6, 0, -4.9, 0, 1.4, SUN); bench(-3.2, 0, -4.95, 0, 1.6, SUN);
    // the second: tables, and games in the arcade
    table(5.3, 4, 2.6, TEAL, 4); tub(3.6, 4, 3.6, .8, CORAL); tree(3.6, 4.4, 3.6, 1.7, LEAF, 8); bench(5, 4, .35, 2, 2.2, CORAL); counter(-7.6, 4, -4.3, 1, 1.7, 'Juice', CORAL); table(-3.9, 4, -2.2, BLUE); bench(-3.6, 4, -4.95, 0, 2.2, BLUE); bench(6.6, 4, -4.9, 0, 2.2, TEAL);
    // the third: a long seat against the parapet, noodles behind
    bench(4.6, 8, -.85, 2, 2.2, SUN); tub(3.6, 8, -3.2, .7, SUN); tree(3.6, 8.4, -3.2, 1.5, LEAF, 9); counter(-7.6, 8, -4.3, 1, 1.7, 'Noodles', BLUE); table(-3.9, 8, -2.2, CORAL); bench(-3.6, 8, -4.95, 0, 2.2, TEAL);
    // the fourth: nothing over it but the stars
    tub(-7.9, 12, -4.4, 1, TEAL); tree(-7.9, 12.6, -4.4, 2.6, [0xf0c84a, 0xe8b03a, 0xf4d878], 11); bench(-6.6, 12, -.95, 2, 2.2, TEAL); bench(-3.2, 12, -.95, 2, 2.2, CORAL); bench(-5.4, 12, -4.95, 0, 2.2, BLUE);
    for (const [x, z] of [[-6, -2.4], [-1.8, -3.2], [2.2, -3.2], [6, -2.6]]) for (const y of [0, 4, 8]) if (y < 8 || x < 0) lamp(x, y + 3.75, z); for (const [x, z] of [[2.8, 1.8], [7, 2.4]]) lamp(x, 3.75, z);
    for (const [x, y, z] of [[-8.4, 0, 5], [8.4, 4, .5], [1.6, 4, .4], [6.9, 8, -.9], [-8.6, 12, -.9], [.3, 12, -.9]]) { if (y || z > 4) { cyl(x, y, z, .05, .035, 2.5, 0x3a4048, 11, 7); blob(x, y + 2.6, z, .17, 0xffe0b0, 6); glow(x, z, 6, '255,205,140', y + 2.4); } }
    // names where one comes in
    siteBoard(SITE, -X + .12, 2.95, 1.9 - 5.2, -1, .34); siteBoard(SITE, -6, 2.95, -Z - .06, 2, .34); siteBoard(SITE, X + .03, 3.42, 2.2, 1, .3); siteBoard(SITE, 5, 4.45, Z + .05, 0, .5); box(-3.2, 14.6, -8.7, -.8, 14.72, -8.5, SUN, 1); for (const x of [-3.12, -.88]) box(x - .07, 12, -8.68, x + .07, 14.6, -8.52, SUN, 1, 1); siteBoard(SITE, -2, 15, -8.72, 2, .36);
  };
});
