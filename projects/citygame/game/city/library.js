// The Book Well: the public library of Warren, a shaft in the rock four metres wide and twenty-six deep, every wall of it books, with
// seven galleries round it. crag.js keeps its room free (BOOKROOM) and leads the lanes of three streets to its doors (BOOKDOORS), so
// that one walks through it from street to street. On the floors between, a niche with a bench for reading is cut into the thick
// wall on the side of +z, with a porthole where that looks out of the rock. Stairs and a lift take up the other end. x runs along the line, z across it.
SITE_PLANS.push(() => {
  const [, , , U9, V9] = BOOKROOM, OUTER = .5, SOUTH = 1.9, NORTH = .45, X = 3.6, Z = 4.3, AT = mkFrame(PLAT[2].cx + (U9 + 1) * M, (V9 + 1.5) * M - (SOUTH - NORTH) / 2, 0), W0 = -2.1, E0 = 2.05, N0 = -1.2, S0 = 2.75, LV = 7, TOPY = 26.6;
  /** What is in the walls: which sides have a door or a bay on each floor. */
  const DOORS = BOOKDOORS, BAYS = DOORS.map(d => d ? '' : 's'), CZ = M / 2 + (SOUTH - NORTH) / 2, CT = .8, NICHE = 1.5;
  const WOOD9 = [0x6d4630, 0x5f3b28, 0x7a4d30], BRASS = 0xc9a04a, FLOOR = 0xa9764a, WALL = 0x2f4f45;
  const gate = (s, l) => s === 'w' ? [-X - OUTER - .9, CZ, l * 4] : s === 'e' ? [X + OUTER + .9, CZ, l * 4] : [0, Z + SOUTH + .9, l * 4], nodes = {}, ways = [];
  for (let l = 0; l < LV; l++) {
    const y = l * 4; Object.assign(nodes, { ['l' + l]: [-2.85, -2.3, y], ['w' + l]: [-2.85, CZ, y], ['sw' + l]: [-2.85, 3.5, y], ['s' + l]: [0, 3.5, y], ['se' + l]: [2.8, 3.5, y], ['e' + l]: [2.8, CZ, y], ['n' + l]: [2.8, -1.9, y] }); ways.push(...['l w', 'w sw', 'sw s', 's se', 'se e', 'e n'].map(q => q.split(' ').map(k => k + l).join(' ')));
    if (l) ways.push(['l' + (l - 1), 'l' + l, [[-2.85, -3.55, y - 4], [-2.1, -3.55, y - 4], [.5, -3.55, y - 2], [1.2, -3.55, y - 2], [1.2, -2, y - 2], [.5, -2, y - 2], [-2.1, -2, y]]]);
    for (const s of DOORS[l]) { nodes['gate' + s + l] = gate(s, l); ways.push(`gate${s}${l} ${s}${l}`); }
  }
  const SITE = {
    p: 2, name: 'The Book Well', bg: '#2f4f45', type: 'library', F: AT, y0: 0, y1: 27.7, ground: sitePoly(AT, -X - OUTER, -Z - NORTH, X + OUTER, Z + SOUTH), nodes, ways, hoists: [{ u: 2.8, z: -3.5, side: 0, y: Array.from({ length: LV }, (_, l) => l * 4), name: 'Books' }],
    air: [['well', -X, -Z, X, Z, -.1, TOPY, 'own'], ...BAYS.flatMap((q, l) => [...q].map(() => ['bay', -1.1, Z, 1.1, Z + NICHE, l * 4 - .1, l * 4 + 2.4, 'own']))],
    look: n => n === 'bay' ? { room: 0xffd9a0, light: 1.1 } : { room: 0xffcf90, light: 3 }, gates: DOORS.flatMap((q, l) => [...q].map(s => { const [x, z, y] = gate(s, l); return [...toW(AT, x, z), y]; })),
  };
  SITE.shut = [SITE.ground]; SITES.push(SITE);
  /** One wall, seen from inside: x along it from 0 to L, its face at z = 0; `mid` is where doors and bays are. */
  const side = (key, L, mid, OUT, e0, e1) => {
    const r = rng(300 + key.charCodeAt(0)), H = []; DOORS.forEach((q, l) => q.includes(key) && H.push([mid - .85, l * 4, mid + .85, l * 4 + 2.4])); BAYS.forEach((q, l) => q.includes(key) && H.push([mid - 1.1, l * 4, mid + 1.1, l * 4 + 2.4]));
    for (const q of lessRects([-e0, 0, L + e1, 27.7], H)) { const R0 = R; R = 0; box(q[0], q[1], -OUT, q[2], q[3], -OUT + .08, WALL, 15); R = R0; solid(q[0], q[1], -OUT, q[2], q[3], 0); }
    for (const y of [3.72, 7.72, 11.45, 15.72, 19.45, 23.72]) { const R0 = R; R = 0; box(-e0, y, -OUT - .04, L + e1, y + .22, -OUT, 0xc9b189, 19); R = R0; }
    for (let l = 0; l < LV; l++) {
      const y = l * 4, top = l === LV - 1 ? 2.45 : 3.7, wood = WOOD9[(l + key.charCodeAt(0)) % 3], holes = H.map(q => [q[0] - .1, q[1], q[2] + .1, q[3] + .12]);
      for (const q of lessRects([0, y, L, y + top + .1], holes)) { box(q[0], q[1], -.27, q[2], q[3], -.25, wood, 3); if (q[3] - q[1] < .3) continue; box(q[0] + .02, q[1] + (q[1] === y ? .12 : 0), -.25, q[2] - .02, q[3] - .04, -.06, 0x6b4a34, 8, 0, 16); const n = Math.max(1, Math.round((q[2] - q[0]) / 1.05)); for (let i = 0; i <= n; i++) { const x = clamp(lerp(q[0], q[2], i / n), q[0] + .03, q[2] - .03); box(x - .03, q[1], -.27, x + .03, q[3], 0, wood, 3); } for (let k = Math.ceil((q[1] - y) / .4); k * .4 + y < q[3] - .05; k++) box(q[0], y + k * .4 - .015, -.26, q[2], y + k * .4 + .02, -.01, wood, 3); if (q[1] === y) box(q[0], y, -.02, q[2], y + .1, .005, 0x3a2a20, 3); }
      box(0, y + 2.5, .05, L, y + 2.53, .08, BRASS, 11); // the rail the ladders run on
    }
    for (const q of H) { const door = q[2] - q[0] < 2, y = q[1], c = 0x4a3222; for (const s of [q[0] - .054, q[2] + .054]) box(s - .066, y, -OUT - .03, s + .066, y + 2.5, .02, c, 3); box(q[0] - .12, q[3] - .012, -OUT - .03, q[2] + .12, q[3] + .12, .02, c, 3); if (door) { box(q[0], y - .06, -OUT - .05, q[2], y + .004, 0, BRASS, 11, y ? 1 : 0); at(mid, y + 2.78, -OUT - .1, 2, () => siteBoard(SITE, 0, 0, 0, 0, .27)); at(mid, y + 2.52 + .16, .03, 0, () => sign(y ? 'To the street' : 'To the ground street', 0, 0, 0, .15, { bg: '#2f4f45', em: 1.1 })); { const R0 = R; R = 0; for (const s of [-1, 1]) { box(mid + s * 1.12 - .05, y + 2.3, -OUT - .16, mid + s * 1.12 + .05, y + 2.6, -OUT, 0xffc070, 14); } R = R0; } glow(mid, -OUT - .9, 6, '255,190,110', y + 2.4); } else niche(mid, y, r); }
    const lad = L * .22; for (const l of key === 'w' ? [1, 4] : key === 's' ? [2, 6] : [3]) { const y = l * 4; for (const s of [-.2, .2]) beam([lad + s, y, .34], [lad + s, y + 2.56, .07], .035, .05, 0x7a4d30, 3); for (let k = 1; k < 8; k++) box(lad - .2, y + k * .31, .32 - k * .031, lad + .2, y + k * .31 + .03, .37 - k * .031, 0x9c6b45, 3); }
  };
  /** A niche to read in, as deep as the wall allows: a bench with a lamp, books on both sides, and a porthole if there is anything to see. */
  const niche = (m, y, r) => {
    const a = m - 1.1, b = m + 1.1, z0 = -NICHE, room = R, wood = 0x5f3b28, sky = voidAt(y / 4, U9 + 1, V9 + 4), [X9, Z9] = toW(FR, wx(m, -.7), wz(m, -.7)); R = siteRoom(X9, y + 1, Z9) || room;
    box(a, y - .12, z0, b, y, 0, FLOOR, 3, 1); box(a, y + 2.36, z0, b, y + 2.4, 0, 0xc9a878, 3, 1); at(m, y, 0, 2, () => hullWall(-1.1, 1.1, 0, 2.4, NICHE, SOUTH, WALL, 15, [0x7a4d30, 3, R], sky ? [[0, 1.5, .62, 20]] : [], .5)); solid(a, y, -SOUTH, b, y + 2.4, z0);
    if (!sky) { box(m - .8, y + 1.05, z0, m + .8, y + 1.9, z0 + .03, 0xc9a04a, 11); box(m - .74, y + 1.11, z0 + .03, m + .74, y + 1.84, z0 + .04, 0x7fa8b8, 0); box(m - .74, y + 1.11, z0 + .04, m + .74, y + 1.38, z0 + .045, 0x5f8a6a, 0); blob(m + .4, y + 1.62, z0 + .05, .09, 0xf4e0b0, 0, .3); } // a picture instead
    for (const s of [-1, 1]) at(m + s * 1.1, y, 0, s > 0 ? 3 : 1, () => { const [q0, q1] = s > 0 ? [-NICHE, 0] : [0, NICHE]; box(q0, 0, 0, q1, .5, .04, wood, 3); for (let k = 2; k < 6; k++) box(q0, k * .4 + .02, 0, q1, k * .4 + .05, .1, wood, 3); box(q0, .82, 0, q1, 2.02, .07, 0x6b4a34, 8, 0, 16); });
    box(a + .05, y, z0 + .02, b - .05, y + .42, z0 + .5, 0x7a4d30, 3, 1); box(a + .07, y + .42, z0 + .04, b - .07, y + .49, z0 + .49, pickR(r, CLOTH), 4); for (const s of [-1, 1]) { blob(m + s * .86, y + .62, z0 + .18, .14, pickR(r, CLOTH), 4, .9); at(m + s * .42, y, z0 + .28, 0, () => seat(0, .49, 0, 0, 'chair')); } for (let k = 0; k < 3; k++) box(m - .1, y + .49 + k * .045, z0 + .12, m + .1, y + .53 + k * .045, z0 + .28, pickR(r, CLOTH), 0); blob(m, y + 2.14, z0 + .7, .1, 0xffd9a0, 6); cyl(m, y + 2.2, z0 + .7, .01, .01, .17, 0x3a2a20, 11, 4); R = room;
  };
  SITE.build = () => {
    carveSite(SITE); const r = rng(911), room = siteAirOf(SITE, 'well'); R = room; box(-X, -.2, -Z, X, .012, Z, 0x6d4630, 3, 1, 4);
    at(-X, 0, Z, 1, () => side('w', Z * 2, Z - CZ, OUTER, SOUTH, NORTH)); at(X, 0, -Z, 3, () => side('e', Z * 2, Z + CZ, OUTER, NORTH, SOUTH)); at(-X, 0, -Z, 0, () => side('n', X * 2, X, NORTH, 0, 0)); at(X, 0, Z, 2, () => side('s', X * 2, X, SOUTH, 0, 0));
    // the roof: beams, and a lid of steel on it that keeps the air in
    box(-X, TOPY, -Z, X, TOPY + .12, Z, 0xc9a878, 3, 1); for (let x = -3; x <= 3; x += 1.2) box(x - .07, TOPY - .22, -Z, x + .07, TOPY, Z, WOOD9[0], 3); { R = 0; box(-X - OUTER, TOPY + .12, -Z - NORTH, X + OUTER, 27.7, Z + SOUTH, 0x4d6b67, 11, 1); R = room; }
    for (let l = 1; l < LV; l++) {
      const y = l * 4, slab = (a, b, c, d) => { box(a, y - .16, b, c, y, d, FLOOR, 3, 1); }; slab(-X, -Z, W0, Z); slab(W0, S0, X, Z); slab(E0, -2.7, X, S0); for (const [a, b, c, d] of [[-3.25, -2.6, -2.45, 3.9], [-2.45, 3.1, 2.4, 3.9], [2.4, -1.5, 3.2, 3.9]]) box(a, y, b, c, y + .008, d, l & 1 ? 0x2f5f52 : 0x7a2f2a, 4, 0, 4);
      for (const [a, b, c, d] of [[W0 - .02, N0, W0 + .05, S0], [E0 - .05, N0, E0 + .02, S0], [W0, S0 - .05, E0, S0 + .02]]) box(a, y - .2, b, c, y + .03, d, BRASS, 11); at(0, y, 0, 0, () => { railTo([W0, N0], [W0, S0], 0x3a2a20); railTo([W0, S0], [E0, S0], 0x3a2a20); railTo([E0, S0], [E0, -2.7], 0x3a2a20); if (l === LV - 1) railTo([W0, -Z], [W0, -2.78], 0x3a2a20); });
      for (const [x, z] of [[-2.8, CZ], [2.8, CZ], [0, 3.5], [-2.8, -3], [2.8, -1.9]]) { box(x - .16, y - .2, z - .16, x + .16, y - .16, z + .16, 0xffdca8, 6); } if (l < LV) sign(String(l), -2.35, y - .5 + 4.1 - 1.2, -Z + .03, .34, { bg: '#2f4f45', em: .9 });
    }
    // stairs, two flights a storey, and their rails
    for (let l = 0; l < LV - 1; l++) { const y = l * 4; for (let i = 0; i < 10; i++) { const a = y + (i + 1) * .2, x = W0 + i * .26, x2 = .5 - i * .26; box(x, a - .16, -Z, x + (i < 9 ? .27 : .26), a, -2.8, i & 1 ? 0x9c6b45 : FLOOR, 3, 1); box(x2 - (i < 9 ? .27 : .26), a + 1.84, -2.72, x2, a + 2, N0, i & 1 ? 0x9c6b45 : FLOOR, 3, 1); } box(.5, y + 1.84, -Z, 1.96, y + 2, N0, FLOOR, 3, 1); for (const [a, b, c, d, z] of [[W0, y, .5, y + 2, -2.8], [.5, y + 2, W0, y + 4, -2.72], [.5, y + 2, W0, y + 4, N0]]) { beam([a, b - .12, z], [c, d - .12, z], .06, .26, WOOD9[0], 3); beam([a, b + .95, z], [c, d + .95, z], .05, .06, BRASS, 11); for (let k = 0; k <= 4; k++) { const t = k / 4, u = lerp(a, c, t), v = lerp(b, d, t); beam([u, v, z], [u, v + .95, z], .035, .035, 0x3a2a20, 11); } } for (let k = 0; k < 5; k++) solid(.5 - (k + 1) * .52, y + 2 + k * .4, N0 - .03, .5 - k * .52, y + 3.35 + k * .4, N0 + .03); at(0, y + 2, 0, 0, () => { railTo([.5, N0], [1.98, N0], 0x3a2a20); }); box(1.0, y + 3.72, -2.8, 1.3, y + 3.76, -2.5, 0xffdca8, 6); }
    // the cage of the lift
    for (const x of [2, X - .02]) for (const z of [-Z + .02, -2.7]) bx(x, 0, z, .07, TOPY, .07, 0x3a2a20, 11, 1); solid(1.97, 0, -Z, 2.02, TOPY, -2.7); for (let y = .2; y < TOPY; y += .5) box(1.985, y, -Z, 2.015, y + .04, -2.7, BRASS, 11, 0, 51); for (const z of [-3.9, -3.5, -3.1]) box(1.99, 0, z - .012, 2.01, TOPY, z + .012, BRASS, 11, 0, 51);
    for (let l = 0; l < LV; l++) { const y = l * 4; box(2, y + 2.25, -2.75, X, y + 2.5, -2.66, 0x3a2a20, 3); sign(`${arrowChar(l === LV - 1 ? 4 : 0)} Lift  ${l}`, 2.8, y + 2.37, -2.64, .14, { bg: '#2f4f45', em: 1.1 }); if (l < LV - 1) { solid(2, y + 2.25, -2.75, X, y + 3.8, -2.66); for (const x of [2.4, 2.8, 3.2]) box(x - .012, y + 2.5, -2.71, x + .012, y + 3.84, -2.69, BRASS, 11); } }
    // a string of lamps down the whole shaft, and at the bottom of it the round table
    beam([0, 3.1, CT], [0, TOPY, CT], .02, .02, 0x3a2a20, 11); for (let k = 0; k < 12; k++) { const y = 3.2 + k * 1.95, w = k * 2.4, q = k % 3 ? .55 : 0; if (q) beam([0, y + .3, CT], [Math.cos(w) * q, y, CT + Math.sin(w) * q], .015, .015, 0x3a2a20, 11); blob(Math.cos(w) * q, y, CT + Math.sin(w) * q, k % 3 ? .15 : .24, 0xffdca8, 6); }
    cyl(0, 0, CT, .3, .1, .1, 0x3a2a20, 3, 12); cyl(0, .1, CT, .06, .06, .62, 0x3a2a20, 3, 8); cyl(0, .72, CT, .72, .72, .05, 0x8a5a38, 3, 18); solid(-.6, 0, CT - .6, .6, .77, CT + .6); cyl(0, .77, CT, .09, .05, .28, BRASS, 11, 8); cyl(0, 1.02, CT, .2, .12, .14, 0x3f8a5a, 6, 12); for (const [x, z, k] of [[0, CT - 1.05, 0], [0, CT + 1.05, 2], [-1.05, CT, 1], [1.05, CT, 3]]) F.chair(x, z, k, 0x9c4a35); for (let i = 0; i < 4; i++) { const w = i * 1.7 + .5; box(Math.cos(w) * .42 - .11, .77, CT + Math.sin(w) * .42 - .08, Math.cos(w) * .42 + .11, .8 + r() * .05, CT + Math.sin(w) * .42 + .08, pickR(r, CLOTH), 0); }
    at(-.9, 0, -1.55, 0, () => { box(-1.1, 0, -.02, 1.1, 1, .3, 0x5f3b28, 3, 1); box(-1.16, 1, -.06, 1.16, 1.05, .36, 0xc79a68, 3); for (let i = 0; i < 5; i++) box(-.9 + i * .1, 1.05, .02, -.82 + i * .1, 1.26 + r() * .05, .2, pickR(r, CLOTH), 0); cyl(.8, 1.05, .15, .1, .06, .3, 0xffd9a0, 6, 8); sign('Borrow and return', 0, .62, .305, .16, { bg: '#c9a04a', fg: '#2a2016', em: .3 }); }); spot(-.9, 0, -1.95, 0, 'staff'); siteJob('librarian');
    // people stand at the shelves and look for something
    for (let l = 0; l < LV; l++) for (const [x, z, k] of [[-X + .42, .2, 3], [X - .42, .2, 1], [-1.7, Z - .42, 0], [1.7, Z - .42, 0]]) if ((l * 3 + (x > 0) + (z > 3)) % 3 !== 1) spot(x, l * 4, z, k, 'look');
    for (const [y, n] of [[0, 'Ground street'], [12, 'Third Street South'], [20, 'Fifth Street']]) at(-X + .06, y + 2.72, -.2, 1, () => sign(n, 0, 0, 0, .16, { bg: '#c9a04a', fg: '#2a2016', em: .5 }));
  };
});
