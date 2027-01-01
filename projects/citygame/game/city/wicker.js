// Wicker Passage: the passages under the terrace in the south of Lantern, below Wicker Row. Two mouths in the wall along the
// street lead in. Between them lie a workshop where baskets are made and a cellar where mushrooms grow, and at the eastern end a
// lift goes up into a little house on the terrace, which has only stairs otherwise.
SITE_PLANS.push(() => {
  const AT = mkFrame(PLAT[0].cx, 0, 0), M9 = { west: mouthAt(AT, 2, -33, 1.3, 0, 2.7), east: mouthAt(AT, 2, 1, 1.3, 0, 2.7) }, front = m => m.z - .2, HOUSE = [-.6, 63.8, 2.6, 69.3], GRATE = [-33, 58.9, .7, .7, 3.2], near = (x, z, r) => sitePoly(AT, x - r, z - r, x + r, z + r);
  const nodes = {
    gatew: [...mouthOut(M9.west, 1.7), 0], gatee: [...mouthOut(M9.east, 1.7), 0], gatet: [1, 62.4, 4],
    a0: [-33, 56, 0], a1: [-33, 65.3, 0], b0: [-28.9, 65.3, 0], b1: [-21.8, 65.3, 0], bt: [-21.8, 68.4, 0], bs: [-16.4, 63, 0], b2: [-17.5, 65.3, 0], r0: [-7.8, 65.3, 0], m0: [-7.8, 69.3, 0], mk: [-4.35, 69.3, 0], h0: [1, 65.3, 0], h1: [1, 62.5, 0], t0: [1, 65.3, 4],
  };
  const SITE = {
    p: 0, name: 'Wicker Passage', bg: '#4d6b3c', type: 'out', F: AT, mid: [AT.x - 15, 65], dug: 1, y0: 3.9, y1: 7.6, ground: sitePoly(AT, HOUSE[0] - .35, HOUSE[1] - .35, HOUSE[2] + .35, HOUSE[3] + .35),
    keep: [near(...mouthOut(M9.west, 1.7), 1.9), near(...mouthOut(M9.east, 1.7), 1.9), near(GRATE[0], GRATE[1], 1.2), sitePoly(AT, -2.6, 61.2, 4.4, 63.6)],
    open: [[GRATE[0] - .7, GRATE[1] - .7, GRATE[0] + .7, GRATE[1] + .7]], cut: [[4, near(GRATE[0], GRATE[1], .7)], [4, sitePoly(AT, HOUSE[0] - .3, HOUSE[1] - .3, HOUSE[2] + .3, HOUSE[3] + .3)]], mouths: Object.values(M9), free: [[...mouthOut(M9.west, 1.7), 1.9], [...mouthOut(M9.east, 1.7), 1.9]].map(([x, z, r]) => [...toW(AT, x, z), r]), hoists: [{ u: 1, z: 68.45, side: 2, y: [0, 4], name: 'Wicker' }],
    air: [
      ['mouth', -34.3, front(M9.west), -31.7, 56.6, 0, 2.7, 'away'], ['arm', -34.3, 56.6, -31.7, 66.6, 0, 3.1], ['link', -31.7, 64.1, -27, 66.5, 0, 2.7], ['baskets', -27, 62.2, -15, 69, 0, 3.2], ['row', -15, 64.2, HOUSE[0], 66.4, 0, 2.9],
      ['door', -8.65, 66.4, -6.95, 66.7, 0, 2.4], ['mushrooms', -13, 66.7, -3, 73.4, 0, 2.7], ['house', ...HOUSE, 0, 7.2, 'own'], ['mouth', -.3, front(M9.east), 2.3, HOUSE[1], 0, 2.7, 'away'],
    ],
    look: n => ({ baskets: { wall: [0xd8c49a, 17], low: [0x5f7a4c, 3], floor: [OAK, 3], ceil: [0x8a5a38, 3], room: 0xffdca4, light: 1.35 }, mushrooms: { wall: [STONE, 19], floor: [0x7d6a54, 19], ceil: [0x8d8068, 19], room: 0xffc48c, light: .85 }, row: { wall: [SAND, 17], low: [0x5f7a4c, 5], floor: [0xb5a58c, 19], ceil: [SAND, 17], room: 0xffd29a, light: 1.05 } })[n] || { wall: [STONE, 19], floor: [0xb5a58c, 19], ceil: [STONE, 19], room: 0xffcc94, light: 1 },
    nodes, ways: ['gatew a0', 'a0 a1', 'a1 b0', 'b0 b1', 'b1 b2', 'b1 bt', ['b2', 'bs', [[-16.4, 65.3, 0]]], 'b2 r0', 'r0 m0', 'm0 mk', 'r0 h0', 'h0 h1', 'h1 gatee', 't0 gatet'],
  };
  SITE.gates = ['gatew', 'gatee', 'gatet'].map(k => { const [x, z, y] = nodes[k]; return [...toW(AT, x, z), y]; }); SITE.shut = [SITE.ground]; SITES.push(SITE);
  const { lamp, hung, bulkhead, barrel, beams, boxOf, enter, shaft, grate, way9, portal, bench, stall, wall9, roof9 } = vaultKit(SITE, AT);
  const STRAW = [0xd9b877, 0xc79a58, 0xb98548, 0xe3cfa0, 0x8a5a38];
  /** A basket, woven in rings, r wide and h high. */
  const basket = (x, y, z, r, h, c) => { for (let i = 0; i < 4; i++) cyl(x, y + h * i / 4, z, r * (.8 + i * .06), r * (.84 + i * .06), h / 4 - .006, i & 1 ? 0xa87a44 : c, 3, 10); cyl(x, y + h - .01, z, r * 1.06, r * 1.06, .03, 0x8a5a38, 3, 10); };
  SITE.parts = [
    { at: [-15, 65], build() { grate(GRATE); } },
    { at: [-33, 60], deep: 1, build() {
      const m = enter('arm'); barrel(1, m, 2.3, 3.02, 3.1, STONE, 19, BRICK, 15, 2.5); shaft(GRATE); enter('arm'); for (const z of [59.9, 64.9]) bulkhead(-34.28, 2, z, 1); bench(-34, 61.6, 1, 1.8, 0x5f7a4c); enter('link'); bulkhead(-29.4, 2, 64.1, 0);
      way9(-32.9, 63.7, 2.6, 0, [['e', 'Lift', '#3a4a52'], ['n', 'Street', '#3a4a52']]); portal(M9.west, 2.7, .3); } },
    { at: [-21, 66], deep: 1, build() {
      const q = rng(331), [a, b, c, d] = enter('baskets'); beams(0, [a, b, c, d], 3.2, 1.5, WOOD9);
      for (const [x, z] of [[-24, 65.4], [-18, 65.4], [-21, 67.4]]) hung(x, 2.35, z, 3.2, 0x5f7a4c);
      stall(-18.7, 63.8, 0, 2.2, 'Baskets', 0x5f7a4c, 72); q(); // sold in front, made at the back
      const heap = (x, z) => { let y = 0; for (let i = 0; i < 3; i++) { const h = .26 + q() * .12; basket(x, y, z, .3 - i * .04, h, pickR(q, STRAW)); y += h * .8; } solid(x - .28, 0, z - .28, x + .28, y, z + .28); };
      for (const [x, z] of [[-26.6, 62.6], [-25.9, 62.55], [-25.2, 62.6], [-24.5, 62.55], [-23.8, 62.6], [-15.4, 68.6], [-16.1, 68.65], [-26.6, 68.6]]) heap(x, z); for (let i = 0; i < 9; i++) at(-26.2 + i * .8, 2.05 + (i % 3) * .22, 62.2, 0, () => at(0, 0, 0, 0, () => basket(0, 0, .2, .17, .2, STRAW[i % 5])));
      box(-26.5, 1.98, 62.2, -19.5, 2.02, 62.5, WOOD9, 3); for (const x of [-26, -23, -20]) box(x - .03, 1.75, 62.2, x + .03, 1.98, 62.45, WOOD9, 3);
      for (const x of [-23.6, -20]) { box(x - .8, .7, 67.3, x + .8, .76, 68, 0xc79a68, 3, 1); for (const s of [-1, 1]) box(x + s * .7 - .04, 0, 67.36, x + s * .7 + .04, .7, 67.94, WOOD9, 3); basket(x - .2, .76, 67.6, .22, .24, STRAW[0]); for (let i = 0; i < 12; i++) { const t = i / 12 * 6.283; beam([x - .2 + Math.cos(t) * .2, .98, 67.6 + Math.sin(t) * .2], [x - .2 + Math.cos(t) * .27, 1.3 + (i % 3) * .06, 67.6 + Math.sin(t) * .27], .012, .012, STRAW[3], 3); } spot(x, 0, 68.4, 2, 'staff'); siteJob('basket maker'); }
      for (const x of [-25.2, -18.2]) { cyl(x, 0, 68.6, .2, .24, .5, 0x6f777c, 11, 12, 1); for (let i = 0; i < 14; i++) { const t = i * 2.4, r = .03 + i * .011; beam([x + Math.cos(t) * r, .3, 68.6 + Math.sin(t) * r], [x + Math.cos(t) * r * 1.8, 1.5 + (i % 4) * .12, 68.6 + Math.sin(t) * r * 1.4], .014, .014, STRAW[i % 3], 3); } }
      bulkhead(-15.001, 2.2, 63.2, 3); bulkhead(-26.999, 2.2, 67.4, 1);
    } },
    { at: [-6, 67], deep: 1, build() {
      const q = rng(332); barrel(0, enter('row'), 2.2, 2.8, 2.9, SAND, 17, 0x8a4a34, 15, 2.06); for (const x of [-12.6, -5.4]) bulkhead(x, 2, 64.22, 0); bench(-10.2, 64.5, 0, 1.6, 0x5f7a4c); sign('Mushroom cellar', -7.8, 2.58, 66.38, .17, { bg: '#7a5a3c', em: 1.1 }, 2);
      const [a, b, c, d] = enter('mushrooms');
      // beds one above the other, with what grows in them
      const bed = (x, z, r, w) => at(x, 0, z, r, () => { for (const s of [-1, 1]) for (const v of [.04, .66]) box(s * w / 2 - .03, 0, v - .03, s * w / 2 + .03, 2.06, v + .03, WOOD9, 3); for (const y of [.3, .9, 1.5]) { box(-w / 2, y, 0, w / 2, y + .14, .7, OAK, 3, 1); box(-w / 2 + .03, y + .14, .03, w / 2 - .03, y + .155, .67, 0x4a3528, 7, 0, 4); for (let i = 0; i < w * 9; i++) { const u = lerp(-w / 2 + .12, w / 2 - .12, q()), v = lerp(.1, .6, q()), h = .03 + q() * .06, k = .035 + q() * .04; cyl(u, y + .15, v, .014, .012, h + .02, 0xf0e8d6, 0, 5); cyl(u, y + .15 + h, v, k, k * .35, k * .8, pickR(q, [0xf4ecdc, 0xe6d2b0, 0xb98a5c, 0xf0dcc0]), 0, 7); } } solid(-w / 2, 0, 0, w / 2, 2.06, .7); });
      bed(a, 69.6, 1, 4.6); bed(-10.2, d, 2, 3.6); bed(-6, d, 2, 3.6); bed(c, 71.4, 3, 3); for (const [x, z] of [[-8, 69.4], [-11, 71.4], [-5, 71.4]]) hung(x, 2, z, 2.7, BRASS); stall(-5.2, 67.75, 3, 1.8, 'Mushrooms', 0x8a5a38, 71); spot(-11.4, 0, 70.6, 1, 'idle'); siteJob('mushroom grower'); } },
    { at: [1, 66], build() {
      const [a, b, c, d] = HOUSE; enter('house'); box(a, -.25, b, c, 0, d, 0xb5a58c, 19, 1, 4);
      at(a, 0, d, 1, () => wall9(d - b, 4, 7.2, [[d - 66.4, 0, d - 64.2, 2.6]], [[2.4, 5, 4.4, 6.7]])); at(c, 0, b, 3, () => wall9(d - b, 4, 7.2, [], [[1.1, 5, 3.1, 6.7]])); at(c, 0, d, 2, () => wall9(c - a, 4, 7.2, [])); at(a, 0, b, 0, () => wall9(c - a, 4, 7.2, [[.3, 0, 2.9, 2.7], [.7, 4, 2.5, 6.4]]));
      box(a, 3.78, b, c, 4, 67.63, 0xd9ccb0, 19, 1);
      // the lift
      for (const [x0, x1] of [[a, .2], [1.8, c]]) box(x0, 0, 67.65, x1, 7.2, d, PETROL, 11, 1); for (const y of [0, 4]) { box(.2, y + 2.45, 67.62, 1.8, y ? 7.2 : 3.78, 67.7, PETROL, 11, 1); at(1, y + 2.66, 67.61, 2, () => sign(y ? 'Wicker terrace' : 'Street', 0, 0, 0, .2, { bg: '#2c6e70', em: 1.2 })); }
      for (const [y, z] of [[2, 66.9], [6.4, 67.1]]) { bulkhead(a + .001, y, z, 1); bulkhead(c - .001, y, 64.8, 3); } way9(1, 64.6, 3.7, 0, [['w', 'Baskets'], ['n', 'Street', '#3a4a52'], ['s', 'Lift', '#3a4a52']]);
      roof9(HOUSE, 7.2); at(1, 6.86, b - .36, 2, () => siteBoard(SITE, 0, 0, .02, 0, .26)); lamp(2.35, 6, b - .46, .12, 0xffb868); glow(1, b - 1.4, 5, '255,185,105', 6);
      const L = SITE.air[SITE.air.length - 1]; R = L.room; barrel(1, L.slice(1, 5), 2.1, 2.62, 2.7, STONE, 19, BRICK, 15, 2.2); portal(M9.east, 2.7, .3); } },
  ];
});
