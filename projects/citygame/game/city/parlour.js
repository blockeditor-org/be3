// How a home is arranged. Furniture stands in groups that people use: a sofa with a rug, a low table and a lamp, all turned towards
// something; a table with a lamp over it; a chair to read in by the shelf; a desk at the window. livingIn() below does the largest room of
// a home. Which of several ways it goes about it depends on the seed of the home, and whatever stays empty after that gets a use of its
// own (`FILL9`), or something that parts it in two. A group is laid out from its first piece: `Fit.there` puts the others where they
// belong, seen from that one, or leaves them out.
// For others to use: u.lampAt, where a lamp should hang ({ x, z, k: 'table' }, in the space of the unit); u.nooks, room kept for what
// somebody does at home (life/keepsakes.js puts it there); u.tops, surfaces to put small things on, in the space of the building.
let TOPS9 = null;
/** A surface to put things on, w by d around x, z at height y; k says what it is part of. */
const topAt = (x, y, z, w, d, k) => { if (TOPS9 && !G.dry) TOPS9.push({ x: wx(x, z), y: T.y + y, z: wz(x, z), r: T.r, w, d, k, rm: RM, R }); };
Object.assign(F, {
  /** A sofa, by how it is built: 0 upholstered, 1 a wooden frame with cushions, 2 low with round arms, 3 a day bed. */
  couch(x, z, r, w = 1.9, c = pick(CLOTH), how = 0) {
    if (!how) return F.sofa(x, z, r, w, c); at(x, 0, z, r, () => { const n = Math.round(w / .75), wd = pick(WOOD), h = w / 2, c2 = pick(CLOTH);
      if (how === 1) { for (const s of [-1, 1]) { for (const q of [-.4, .36]) box(s * (h - .03) - .03, 0, q - .03, s * (h - .03) + .03, q < 0 ? .78 : .58, q + .03, wd, 3); box(s * (h - .03) - .04, .58, -.43, s * (h - .03) + .04, .62, .4, wd, 3); } box(-h, .2, -.4, h, .27, .38, wd, 3, 1); for (const y of [.42, .56, .7]) box(-h + .06, y, -.43, h - .06, y + .05, -.4, wd, 3); for (let i = 0; i < n; i++) { const a = -h + .08 + (w - .16) * i / n, b = a + (w - .16) / n - .02; box(a, .27, -.3, b, .43, .4, c, 4); box(a, .43, -.38, b, .82, -.2, c, 4); } }
      else if (how === 2) { box(-h + .1, .06, -.42, h - .1, .3, .42, c, 4, 1); for (const s of [-1, 1]) { box(s * (h - .1) - .1, .06, -.42, s * (h - .1) + .1, .5, .42, c, 4); box(s * (h - .1) - .13, .5, -.42, s * (h - .1) + .13, .58, .42, c, 4); } box(-h + .06, .3, -.44, h - .06, .7, -.22, c, 4, 1); for (let i = 0; i < n; i++) { const a = -h + .22 + (w - .44) * i / n, b = a + (w - .44) / n - .02; box(a, .3, -.22, b, .44, .42, c, 4); } }
      else { box(-h, .12, -.42, h, .3, .42, wd, 3, 1); for (const s of [-1, 1]) box(s * h - .03, 0, -.44, s * h + .03, .66, .44, wd, 3, 1); box(-h + .03, .3, -.4, h - .03, .44, .4, c, 4); for (let i = 0; i < n; i++) bx(-h + (i + .5) * w / n, .44, -.32, w / n - .08, .36, .15, i & 1 ? c2 : c, 4); }
      bx(h * .55, .44, -.12, .34, .32, .12, c2, 4); for (let i = 0; i < n; i++) seat(-(w - .32) * (.5 - (i + .5) / n), .44, .05, 0, 'sofa'); }); },
  /** A low table before a sofa, no larger than .9 by .56: round, a slab on blocks, a pair of small ones, a chest. */
  lowTable(x, z, r, how = 0, c = pick(WOOD)) { at(x, 0, z, r, () => {
    if (how === 0) { cyl(0, 0, 0, .2, .16, .08, 0x3a3f46, 11, 10); cyl(0, .08, 0, .035, .035, .28, 0x3a3f46, 11, 6); cyl(0, .36, 0, .34, .34, .035, c, 3, 16, 0); solid(-.26, 0, -.26, .26, .39, .26); topAt(0, .395, 0, .46, .46, 'low'); }
    else if (how === 1) { box(-.45, .3, -.27, .45, .36, .27, c, 3, 1); for (const s of [-1, 1]) box(s * .3 - .05, 0, -.2, s * .3 + .05, .3, .2, 0x3a2f28, 3); box(-.3, .1, -.18, .3, .13, .18, c, 3); topAt(0, .36, 0, .84, .48, 'low'); solid(-.45, 0, -.27, .45, .36, .27); }
    else if (how === 2) { for (const [u, v, q, h] of [[-.16, 0, .26, .4], [.24, .06, .19, .31]]) { cyl(u, h - .03, v, q, q, .03, u < 0 ? c : 0xf4efe4, 3, 14, 0); for (let i = 0; i < 3; i++) { const a = i * 2.094; box(u + Math.cos(a) * q * .7 - .012, 0, v + Math.sin(a) * q * .7 - .012, u + Math.cos(a) * q * .7 + .012, h - .03, v + Math.sin(a) * q * .7 + .012, 0x23282e, 11); } } solid(-.4, 0, -.24, .42, .4, .25); topAt(-.16, .4, 0, .34, .34, 'low'); }
    else { box(-.42, .03, -.24, .42, .36, .24, c, 3, 1); box(-.44, .36, -.26, .44, .4, .26, c, 3, 1); for (const s of [-1, 1]) { box(s * .28 - .02, .03, .24, s * .28 + .02, .41, .25, 0x4a4038, 11); box(s * .28 - .02, .4, -.262, s * .28 + .02, .407, .262, 0x4a4038, 11); } topAt(0, .407, 0, .8, .46, 'low'); }
  }); },
  /** A round table with chairs about it. */
  ring(x, z, r, n = 4) { at(x, 0, z, r, () => { const q = n > 4 ? .62 : n > 2 ? .54 : .42, c = pick(CLOTH), w = pick([0xa9764a, 0x8a5a38, 0xf4efe4, 0xc79a68]); F.round(0, 0, q, w); topAt(0, .745, 0, q * 1.3, q * 1.3, 'table'); for (let i = 0; i < n; i++) { const a = n === 3 ? [0, 1, 3][i] : i * 4 / n; at(0, 0, 0, a, () => F.chair(0, -q - .2, 0, c)); } }); },
  /** A table with one end at the wall and chairs along both sides. */
  headland(x, z, r, n = 4) { at(x, 0, z, r, () => { const l = Math.max(.75, Math.ceil(n / 2) * .62 + .06), c = pick(CLOTH), w = pick(WOOD); box(-.4, .69, 0, .4, .74, l, w, 3, 1); box(-.05, 0, l - .16, .05, .69, l - .08, w, 3); box(-.26, 0, l - .15, .26, .05, l - .09, w, 3); solid(-.4, 0, 0, .4, .74, l); topAt(0, .74, l / 2, .7, l - .1, 'table'); for (let i = 0; i < n; i++) { const s = i & 1 ? 1 : -1; F.chair(s * .62, .36 + (i >> 1) * .62, s > 0 ? 3 : 1, c); } }); },
  /** A bench along the wall with a cushion on it, a table before it and chairs on the other side. */
  settle(x, z, r, n = 4) { at(x, 0, z, r, () => { const m = Math.max(2, Math.ceil(n / 2)), l = m * .62 + .1, c = pick(CLOTH), w = pick(WOOD); box(-l / 2, 0, 0, l / 2, .4, .42, w, 3, 1); box(-l / 2 + .02, .4, .02, l / 2 - .02, .47, .42, c, 4); box(-l / 2, .47, 0, l / 2, .98, .05, w, 3, 1); for (let i = 1; i < m; i++) box(-l / 2 + l * i / m - .006, .03, .42, -l / 2 + l * i / m + .006, .38, .427, 0x2a2018); for (let i = 0; i < m; i++) seat((i - (m - 1) / 2) * .62, .47, .22, 0, 'bench'); box(-l / 2, .69, .5, l / 2, .74, 1.2, w, 3, 1); for (const s of [-1, 1]) { box(s * (l / 2 - .12) - .03, 0, .56, s * (l / 2 - .12) + .03, .69, .62, w, 3); box(s * (l / 2 - .12) - .03, 0, 1.08, s * (l / 2 - .12) + .03, .69, 1.14, w, 3); } solid(-l / 2, 0, .5, l / 2, .74, 1.2); topAt(0, .74, .85, l - .1, .6, 'table'); for (let i = 0; i < n - m; i++) F.chair((i - (n - m - 1) / 2) * .62, 1.42, 2, c); }); },
  /** Open boards between posts, seen through from both sides: it parts a room without darkening it. */
  rackOver(x, z, r, w = 1.6, h = 1.9) { at(x, 0, z, r, () => { const c = pick(WOOD), n = h > 1.5 ? 5 : 3; for (const s of [-1, 1]) box(s * (w / 2 - .02) - .02, 0, -.16, s * (w / 2 - .02) + .02, h, .16, c, 3); solid(-w / 2, 0, -.16, w / 2, h, .16); for (let i = 0; i < n; i++) { const y = .08 + i * (h - .1) / (n - 1); box(-w / 2 + .04, y, -.16, w / 2 - .04, y + .03, .16, c, 3); if (i === n - 1) { topAt(0, y + .03, 0, w - .2, .26, 'rack'); break; } const m = RN() * 4 | 0, t = y + .03; let a = -w / 2 + .1; if (m < 2) { const e = lerp(a, w / 2 - .1, .4 + RN() * .45); while (a < e) { const d = .03 + RN() * .04; box(a, t, -.1, a + d, t + .18 + RN() * .1, .1, pick(CLOTH), 0); a += d + .004; } } else if (m === 2) for (let k = 0; k < 2; k++) { const u = a + .2 + k * (w - .7), b = .3; box(u - .17, t, -.12, u + .17, t + .2, .12, pick([0xd9b877, 0xc79a68, 0x7d8f5a]), 4); if (k > w - 1) break; } else cyl(a + .15, t, 0, .06, .09, .2, pick(CLOTH), 0, 9); if (m !== 2) { const u = w / 2 - .22; cyl(u, t, 0, .07, .09, .1, pick([0xb4583c, 0xf4efe4]), 0, 9); blob(u, t + .19, 0, .12, pick(LEAF)); } } }); },
  /** A folding screen of three leaves. */
  screen(x, z, r) { at(x, 0, z, r, () => { const c = pick(CLOTH), w = pick(WOOD); for (const [u, a] of [[-.52, .22], [0, -.22], [.52, .22]]) at(u, 0, 0, a, () => { box(-.27, .06, -.015, .27, 1.7, .015, w, 3); for (const s of [-1, 1]) box(-.23, .3, s * .016 - .002, .23, 1.62, s * .016 + .002, c, 4, 0, s > 0 ? 31 : 47); }); solid(-.78, 0, -.12, .78, 1.7, .12); }); },
  /** A curtain on a rail under the ceiling, pushed to one side: half a wall. */
  drape(x, z, r, w = 1.4) { at(x, 0, z, r, () => { const c = pick(CLOTH), n = Math.round(w / .14); box(-w / 2, 2.62, -.015, w / 2 + .5, 2.65, .015, 0x3a3f46, 11); for (const u of [-w / 2 + .05, w / 2 + .45]) box(u - .01, 2.65, -.01, u + .01, 3.55, .01, 0x3a3f46, 11); for (let i = 0; i < n; i++) { const a = -w / 2 + w * i / n, b = -w / 2 + w * (i + 1) / n, s = i & 1 ? .035 : -.035; plank([[a, .03, s], [b, .03, -s], [b, 2.62, -s * .5], [a, 2.62, s * .5]], .012, c, 4, c, 4); } solid(-w / 2, 0, -.05, w / 2, 2.62, .05); }); },
  /** Three plants of different height on stools and on the floor. */
  greenery(x, z, r) { at(x, 0, z, r, () => { const c = pick(LEAF), w = pick(WOOD); box(-.42, .42, -.18, -.06, .46, .18, w, 3); for (const s of [-1, 1]) for (const q of [-1, 1]) box(-.24 + s * .15 - .015, 0, q * .15 - .015, -.24 + s * .15 + .015, .42, q * .15 + .015, w, 3); const pot = (u, y, v, q, h, k) => { cyl(u, y, v, q * .75, q, q * 1.5, pick([0xb4583c, 0xf4efe4, 0x3a4a52, 0x3f7f8a]), 0, 10); cyl(u, y + q * 1.5, v, .015, .015, h * .4, 0x5d4630, 0, 5); blob(u, y + q * 1.5 + h * .5, v, h * .4, k, 7, 1.25); if (h > .8) blob(u + .1, y + q * 1.5 + h * .85, v - .05, h * .24, k, 7); }; pot(-.24, .46, 0, .11, .5, pick(LEAF)); pot(.22, 0, -.1, .17, 1.25, c); pot(.2, 0, .28, .12, .45, pick(LEAF)); solid(-.42, 0, -.22, .4, .8, .4); }); },
  /** Two cushions on the floor by a tray on legs. */
  floorSeat(x, z, r) { at(x, 0, z, r, () => { const c = pick(CLOTH), d = pick(CLOTH); F.lowTable(0, 0, 0, 2); for (const s of [-1, 1]) { cyl(s * .78, 0, 0, .27, .25, .36, s < 0 ? c : d, 4, 12, 0); cyl(s * .78, .36, 0, .25, .2, .06, s < 0 ? c : d, 4, 12, 0); seat(s * .78, .42, 0, s > 0 ? 3 : 1, 'stool'); } }); },
  /** A bed, by how it is built: 0 plain, 1 under a frame with cloth over its head, 2 with drawers below and a shelf at its head, 3 with a bench at its foot. `two` takes a seat's width more or less from it. */
  cot(x, z, r, w = 1.6, how = 0) { at(x, 0, z, r, () => { const c = pick(CLOTH), wd = pick(WOOD); F.bed(0, 0, 0, w, c); if (how === 1) { for (const s of [-1, 1]) { box(s * (w / 2 + .03) - .025, 0, -1.07, s * (w / 2 + .03) + .025, 2.05, -1.02, wd, 3); box(s * (w / 2 + .03) - .025, .56, .98, s * (w / 2 + .03) + .025, 2.05, 1.03, wd, 3); box(s * (w / 2 + .03) - .025, 2.05, -1.07, s * (w / 2 + .03) + .025, 2.1, 1.03, wd, 3); } for (const q of [-1.07, .98]) box(-w / 2, 2.05, q, w / 2, 2.1, q + .05, wd, 3); for (let i = 0; i < 6; i++) box(-w / 2 + w * i / 6, 2.1 + (i & 1) * .012, -1.04, -w / 2 + w * (i + 1) / 6, 2.115 + (i & 1) * .012, -.1, c, 4); box(-w / 2, 1.05, -1.06, w / 2, 2.05, -1.045, c, 4); }
    else if (how === 2) { for (const s of [-1, 1]) for (const q of [-.42, .42]) { box(s * w / 2 - .012, .13, q - .38, s * w / 2 + .012, .29, q + .38, wd, 3); box(s * (w / 2 + .012) - .01, .2, q - .1, s * (w / 2 + .012) + .01, .22, q + .1, 0x3a2f28, 11); } box(-w / 2 - .04, 1, -1.07, w / 2 + .04, 1.03, -.88, wd, 3); topAt(w * .2, 1.03, -.98, w * .4, .16, 'head'); } else if (how === 3) { box(-w / 2 + .1, .3, 1.05, w / 2 - .1, .36, 1.09, wd, 3); } bx(w * .1, .55, .55, w * .8, .035, .5, pick(CLOTH), 4); }); },
  /** A long table on trestles for whatever is being made, with a cutting mat, tins and paper on it, and two stools. */
  trestle(x, z, r) { at(x, 0, z, r, () => { const w = pick(WOOD); box(-.95, .74, -.4, .95, .78, .4, w, 3, 1); for (const s of [-1, 1]) { for (const q of [-1, 1]) for (const e of [-1, 1]) beam([s * .68 + e * .14, 0, q * .3], [s * .68, .74, q * .22], .035, .035, 0xc79a68, 3); box(s * .68 - .02, .3, -.27, s * .68 + .02, .34, .27, 0xc79a68, 3); } solid(-.95, 0, -.4, .95, .78, .4); box(-.3, .78, -.2, .22, .784, .16, 0x2f6f63, 4); for (let i = 0; i < 4; i++) cyl(-.8 + i * .13, .78, -.25 + (i & 1) * .12, .045, .045, .1 + (i & 1) * .03, pick(CLOTH), 11, 8); box(.42, .78, -.24, .8, .8, .02, 0xf4f1ea, 0); box(.46, .8, -.2, .84, .812, .05, pick(CLOTH), 0); topAt(.5, .78, .22, .7, .26, 'work'); topAt(-.6, .78, .2, .4, .26, 'work'); for (const [u, v] of [[-.35, .68], [.4, -.68]]) { cyl(u, .5, v, .17, .18, .05, 0xa9764a, 3, 11, 0); for (const s of [-1, 1]) for (const q of [-1, 1]) box(u + s * .11 - .015, 0, v + q * .11 - .015, u + s * .11 + .015, .5, v + q * .11 + .015, 0x3a2f28, 3); seat(u, .55, v, v > 0 ? 2 : 0, 'stool'); } }); },
  footrest(x, z, r, c = pick(CLOTH)) { at(x, 0, z, r, () => { box(-.24, .14, -.19, .24, .38, .19, c, 4, 1); for (const s of [-1, 1]) for (const q of [-1, 1]) box(s * .2 - .02, 0, q * .15 - .02, s * .2 + .02, .14, q * .15 + .02, 0x3a2f28, 3); }); },
  /** A lamp on a tall bow that reaches over whoever sits before it. */
  bowLamp(x, z, r) { at(x, 0, z, r, () => { cyl(0, 0, 0, .15, .15, .05, 0x3a3f46, 11, 10); const P9 = [[0, .05], [-.02, 1.1], [.12, 1.62], [.42, 1.86], [.72, 1.8]]; for (let i = 1; i < P9.length; i++) beam([0, P9[i - 1][1], P9[i - 1][0]], [0, P9[i][1], P9[i][0]], .02, .02, 0x3a3f46, 11); cyl(0, 1.62, .74, .17, .07, .16, 0xffd9a0, 6, 12); solid(-.12, 0, -.12, .12, 1.4, .12); }); },
  /** A paper lantern on three legs. */
  lantern(x, z) { for (let i = 0; i < 3; i++) { const a = i * 2.094; beam([x + Math.cos(a) * .17, 0, z + Math.sin(a) * .17], [x + Math.cos(a) * .05, 1.05, z + Math.sin(a) * .05], .02, .02, 0x8a5a38, 3); } blob(x, 1.25, z, .2, 0xffe2b4, 6); solid(x - .1, 0, z - .1, x + .1, 1.3, z + .1); },
  /** A mat to stretch on, rolled up at one end, and a pair of weights. */
  mat(x, z, r) { at(x, 0, z, r, () => { const c = pick(CLOTH); box(-.3, .01, -.75, .3, .046, .75, c, 4, 0, 55); beam([-.3, .075, .8], [.3, .075, .8], .13, .13, c, 4); for (const s of [-1, 1]) { beam([.44, .07, s * .16 - .1], [.44, .07, s * .16 + .1], .03, .03, 0x8f979d, 11); for (const q of [-1, 1]) box(.38, .012, s * .16 + q * .08 - .025, .5, .13, s * .16 + q * .08 + .025, 0x2a2e33, 11); } }); },
});
for (const [k, n] of Object.entries({ trestle: 'craft table', couch: 'sofa', cot: 'bed', lowTable: 'low table', ring: 'round table', headland: 'dining table', settle: 'dining bench', rackOver: 'open shelves', screen: 'folding screen', drape: 'curtain on a rail', greenery: 'potted plant', floorSeat: 'floor cushions', footrest: 'footstool', bowLamp: 'floor lamp', lantern: 'floor lamp', mat: 'exercise mat' })) F[k] = named(n, F[k]);
F.rugAt = named('rug', (x, z, r, w, d, c = pick(CLOTH)) => { if (r & 1) [w, d] = [d, w]; bx(x, .01, z, w, .036, d, c, 4); if (w > .8 && d > .8) bx(x, .03, z, w - .3, .024, d - .3, pick(CLOTH), 4); }); /* thick enough for the floor of a bedroom, which lies higher */
/** A rug where none lies yet: two would lie in each other. It is moved, or made smaller, until all of it is in the room. */
const rugIn = (o, x, z, r, w, d) => {
  for (const q of [1, .82, .66]) {
    const W = w * q, D = d * q, k = turned(x, z, r, -W / 2, -D / 2, W / 2, D / 2), e = .06, u = Math.max(0, o.x0 + e - k[0]) - Math.max(0, k[2] - o.x1 + e), v = Math.max(0, o.z0 + e - k[1]) - Math.max(0, k[3] - o.z1 + e), K = [k[0] + u, k[1] + v, k[2] + u, k[3] + v];
    if (Math.abs(u) + Math.abs(v) > .4 || !o.ok(K) || o.shut && meets9(K, o.shut)) continue; if (meets9(K, o.rugs ??= [])) return; o.rugs.push(K); o.make((a, b) => F.rugAt(a, b, r, W, D), x + u, z + v, r); return;
  }
};
// ---------- groups; each says whether it found room
/** A lamp, of whatever kind this home has. */
const lampIn = u => [F.lamp, F.lantern, F.lamp][u.k * 53 % 3 | 0];
/** What stands before a sofa may not cut off those who sit on it: they get in from its ends. */
function lowTableAt(o, x, z, r, how) {
  const k = turned(x, z, r, how ? -.45 : -.32, how ? -.27 : -.32, how ? .45 : .32, how ? .27 : .32); if (!o.ok(k) || meets9(k, o.body) || meets9(k, o.free.slice(0, o.doors || 1))) return false;
  const g = o.goals; o.goals = g.filter((p, i) => i < o.starts || !(p[0] > k[0] - .3 && p[0] < k[2] + .3 && p[1] > k[1] - .3 && p[1] < k[3] + .3)); if (!o.open(k, [])) { o.goals = g; return false; } o.body.push(k); o.make((a, b) => F.lowTable(a, b, r, how), x, z, r); return true;
}
/** Sofa, rug, low table and lamp, turned towards something. `way`: 0 at a wall inside, 1 in the open, looking at the window, 2 under the window, 3 wherever there is room. */
function loungeIn(u, o, { n = 2, way = 3, sun, area }) {
  const L = n > 3 ? [2.2, 1.9, 1.5] : [1.9, 1.5], c = pick(CLOTH), how = [0, 1, 2, 3, 0, 1][u.k * 91 % 6 | 0], sofa = w => stood(.46, (x, z, r) => F.couch(x, z, r, w - .06, c, how)); let s = null, W = 0;
  const open = (r, room) => { for (const w of L.slice(0, 2)) { const p = o.seek(w + .1, 2.3, room, { near: [sun[0], u.z1 - 1.7], r }); if (p) { const q = turnedAt(...p, 0, -1.15); if ((s = o.there(...q, p[2], w, .9, .5, sofa(w)))) { W = w; break; } } } }; if (way === 1) open('0', .4);
  if (!s) for (const w of L) if ((s = o.put(w, .9, .8, sofa(w), { near: way === 2 ? sun : [sun[0], lerp(u.z0, u.z1, .72)], mid: way === 2 ? 1.5 : 0, r: way === 2 ? '2' : way === 0 ? '13' : '0123' }) || way !== 3 && o.put(w, .9, .8, sofa(w), { near: sun }))) { W = w; break; }
  if (!s && u.poly) open('0132', .25); if (!s) return null; const [x, z, r] = s, to = (a, b) => turnedAt(x, z, r, a, b), t9 = u.k * 37 % 4 | 0; o.sofa = s; const low = area > 13 && lowTableAt(o, ...to(0, 1.55), r, t9);
  // something to look at: the television or books at the wall across, or, if that is far off, a low shelf in the open that ends the group
  const D = o.ahead(x, z, r), far = D > 2.6 && D < 4.5; let seen = way === 1 && !far; if (far) for (const a of [0, .3, -.3, .6, -.6, .95, -.95]) if ((seen = u.k * 7 % 1 < .62 ? o.there(...to(a, D - .02), r + 2 & 3, 1.62, .44, .5, stood(.22, (a, b, q) => F.tv(a, b, q, 1.3))) : o.there(...to(a, D - .02), r + 2 & 3, 1.64, .36, .5, stood(.175, (a, b, q) => F.books(a, b, q, 1.6, 1.2))))) break;
  if (!seen && D >= 4.5 && area > 24) seen = o.there(...to(0, 3.2), r + 2 & 3, 1.64, .34, .45, stood(.145, (a, b, q) => F.rackOver(a, b, q, 1.6, 1.1)));
  if (!seen && area > 14) o.put(1.62, .44, .5, stood(.22, (a, b, q) => F.tv(a, b, q, 1.3)), { near: to(0, 2.6) });
  // a chair at one side or at both, looking across the table; a lamp at the end of the sofa
  const e = u.k * 23 % 1 < .5 ? 1 : -1, chair = q => o.there(...to(q * (W / 2 + 1.0), 1.5), q > 0 ? r + 3 & 3 : r + 1 & 3, .84, .84, .1, stood(0, (a, b, f) => F.armchair(a, b, f))); let m = 0; if (area > 19 && chair(e)) m++; if (area > 34 && (way === 1 || n > 2) && chair(-e)) m++;
  if (low || m) rugIn(o, ...to(m === 1 ? e * .25 : 0, 1.45), r, W + (m ? .9 : .2), 1.7);
  if (area > 15) for (const q of [-e, e]) if (area > 26 && u.k * 13 % 1 < .4 ? o.there(...to(q * (W / 2 + .24), .06), r, .36, .36, 0, stood(.16, (a, b, f) => F.bowLamp(a, b, f))) : o.there(...to(q * (W / 2 + .24), .06), r, .4, .4, 0, stood(.18, (a, b) => lampIn(u)(a, b)))) { o.lit = 1; break; } if (way === 1 && area > 22) o.there(...to(0, -.02), r + 2 & 3, 1.34, .42, .45, stood(0, (a, b, q) => F.sideboard(a, b, q, 1.3))); return s;
}
/** Where they eat: `way` is a table in the open, a round one, one with its end at the wall, or a bench along it. The place of the lamp over it goes to u.lampAt. */
function diningIn(u, o, n, way, near) {
  const lit = (x, z) => u.lampAt?.push({ x, z, k: 'table' }), half = Math.ceil(n / 2), long = Math.max(.9, half * .62 + .1), WAYS = [
    () => o.island(long, 1.75, .35, (x, z, r) => { F.dining(x, z, r, n); at(x, 0, z, r, () => topAt(.2, .745, 0, long - .5, .6, 'table')); lit(x, z); }, { near }),
    () => { const q = (n > 4 ? .62 : n > 2 ? .54 : .42) * 2 + .95; return o.island(q, n < 3 ? .9 : q, .32, (x, z, r) => { F.ring(x, z, r + 1 & 3, n); lit(x, z); }, { near }); },
    () => { const l = Math.max(.75, half * .62 + .06); return o.put(1.76, l, .35, stood(0, (x, z, r) => { F.headland(x, z, r, n); lit(...turnedAt(x, z, r, 0, l / 2)); }), { near }); },
    () => { const m = Math.max(2, half), l = m * .62 + .1; return o.put(l, n > m ? 1.68 : 1.25, .3, stood(0, (x, z, r) => { F.settle(x, z, r, n); lit(...turnedAt(x, z, r, 0, .85)); }), { near, r: '013' }); }];
  return WAYS[way]() || way && WAYS[0]() || WAYS[2]() || n > 2 && diningIn(u, o, 2, 0, near) || o.island(.9, 1.75, .24, (x, z, r) => { F.ring(x, z, r, 2); lit(x, z); }, { near }) || o.put(1.66, .64, .35, stood(0, (x, z, r) => { F.nook(x, z, r); at(x, 0, z, r, () => topAt(0, .74, .3, .6, .5, 'table')); lit(...turnedAt(x, z, r, 0, .3)); }), { near: [u.dx, u.z1] });
}
/** Room at a wall for what somebody does at home, with a stool before it. What it is comes with who lives here. */
function nookIn(u, o, { near, far, rm = -1 } = {}) {
  for (const [w, low] of [[1.34, 0], [1.34, 1], [.94, 0], [.94, 1]]) { const q = o.put(w, 1.06, .2, stood(0, (x, z, r) => { u.nooks?.push({ x: wx(x, z), y: T.y, z: wz(x, z), r: T.r + r, w: w - .04, rm, low, R }); at(x, 0, z, r, () => noteBox(-w / 2 + .03, .75, 0, w / 2 - .03, low ? 1.1 : 2.1, .45)); at(x, 0, z, r, () => { solid(-w / 2 + .03, 0, 0, w / 2 - .03, .74, .58); F.perch(0, .84); }); }), { near, far, tall: low ? 0 : 1 }); if (q) { return q; } } return null;
}
F.perch = named('stool', (x, z) => { const c = pick(CLOTH), w = pick(WOOD); cyl(x, .4, z, .17, .18, .06, c, 4, 11, 0); for (const s of [-1, 1]) for (const q of [-1, 1]) box(x + s * .11 - .015, 0, z + q * .11 - .015, x + s * .11 + .015, .4, z + q * .11 + .015, w, 3); seat(x, .46, z, 2, 'pastime'); });
/** An armchair in a corner with a lamp, a footstool and books within reach. */
function readingIn(u, o, near) {
  const s = o.put(.84, .84, .5, stood(0, (x, z, r) => F.armchair(x, z, r)), { near }); if (!s) return null; const [x, z, r] = s, to = (a, b) => turnedAt(x, z, r, a, b); for (const q of [-1, 1]) if (o.there(...to(q * .66, .04), r, .4, .4, 0, stood(.18, (a, b) => lampIn(u)(a, b)))) { o.lit = 1; break; }
  for (const q of [1, -1]) if (o.there(...to(q * 1.08, 0), r, 1.24, .36, .5, stood(.175, (a, b, f) => F.books(a, b, f, 1.2, 1.9))) || o.there(...to(q * .94, 0), r, .98, .36, .5, stood(.175, (a, b, f) => F.books(a, b, f, .94, 1.2)))) break; rugIn(o, ...to(0, .95), r, 1.5, 1.2); return s;
}
/** A desk that has the window at its side. */
const studyAt = (o, sun, near = sun) => o.put(1.52, 1.24, .15, stood(.36, (x, z, r) => { F.desk(x, z, r, .2); at(x, 0, z, r, () => topAt(-.45, .74, .1, .4, .4, 'desk')); }), { near, r: '13' }) || o.put(1.52, 1.24, .15, stood(.36, (x, z, r) => { F.desk(x, z, r, .2); at(x, 0, z, r, () => topAt(-.45, .74, .1, .4, .4, 'desk')); }), { near }) || writeAt(o, near);
/** What goes where a room would otherwise be bare: how much clear floor it takes to each side, and how it is put there. */
const FILL9 = {
  shelves: [1.2, (u, o, near) => { const q = o.island(1.64, .36, .62, (x, z, r) => F.rackOver(x, z, r, 1.6, u.k * 41 % 1 < .5 ? 1.9 : 1.1), { near, r: '10' }); return q; }],
  plants: [1.05, (u, o, near) => o.island(.9, .8, .42, (x, z, r) => F.greenery(x, z, r), { near })],
  cushions: [1.3, (u, o, near) => o.island(2.1, 1, .5, (x, z, r) => { rugIn(o, x, z, r, 2.2, 1.5); F.floorSeat(x, z, r); }, { near })],
  mat: [1.35, (u, o, near) => o.island(1.1, 1.9, .5, (x, z, r) => F.mat(x, z, r), { near })],
  screen: [1.15, (u, o, near) => o.island(1.6, .3, .6, (x, z, r) => F.screen(x, z, r), { near, r: '10' })],
  drape: [1.35, (u, o, near) => o.island(1.96, .12, .5, (x, z, r) => at(x, 0, z, r, () => F.drape(-.27, 0, 0, 1.36)), { near, r: '10' })],
  bench: [1.6, (u, o, near) => o.island(2, 1.75, .5, (x, z, r) => { F.trestle(x, z, r); u.lampAt?.push({ x, z, k: 'table' }); }, { near })],
  chair: [1.05, (u, o, near) => o.island(1.3, 1, .5, (x, z, r) => at(x, 0, z, r, () => { F.armchair(-.2, -.45, 0); lampIn(u)(.48, -.25); }), { near, r: '0123' })],
  circle: [1.75, (u, o, near) => o.island(2.2, 2.6, .45, (x, z, r) => { rugIn(o, x, z, r, 2.2, 2); at(x, 0, z, r, () => { const c = pick(CLOTH); F.couch(0, -.84, 0, 1.8, c, u.k * 91 % 4 | 0); for (const s of [-1, 1]) F.armchair(s * .55, 1.29, 2, c); F.lowTable(0, .1, 0, u.k * 61 % 4 | 0); }); }, { near })],
};
/** Give the barest spots of a room something, until none is further than `most` metres from everything. */
function fillIn(u, o, most = 1.3, kinds = ['circle', 'bench', 'shelves', 'cushions', 'plants', 'drape', 'mat', 'chair', 'screen']) {
  const k0 = u.k * 97 | 0, L = kinds.map((k, i) => [kinds.length > 5 && i < 2 ? i - 9 : (i * 5 + k0) % 11, k]).sort((a, b) => a[0] - b[0]).map(q => q[1]); if (L[1] === 'bench' && k0 & 1) [L[0], L[1]] = [L[1], L[0]];
  for (let n = 0; n < 7 && L.length; n++) { const e = o.bare(); if (e[0] < most) break; const i = L.findIndex(k => FILL9[k][0] <= e[0] + .1 && !(['mat', 'screen', 'cushions', 'chair', 'drape', 'plants'].includes(k) && long9(e[1] - u.dx, e[2] - u.z0) < 2.7) && FILL9[k][1](u, o, [e[1], e[2]])); if (i < 0) break; const [k] = L.splice(i, 1); if (['circle', 'plants', 'shelves'].includes(k) && e[0] > 2) L.push(k); }
}
/** Bed, wardrobe, desk and what goes with them. `two`: a double bed. The bed goes wherever it leaves room for the rest. */
function bedroomIn(u, o, { two = 0, desk = 1, door, main = 0, guest = 0 }) {
  const k = (u.k * 71 + (RM + 1) * .37 + (main ? 0 : .5)) % 1, sun = [(o.x0 + o.x1) / 2, u.z1], how = [0, 2, 1, 0, 3, 2][k * 6 | 0], tag = (x, z, r) => at(x, 0, z, r, () => topAt(.12, .5, .18, .16, .28, 'night')); let S = null;
  const bed = (w, r, side) => o.put(w + .04, 2.14, .1, (x, z, q) => F.cot(...turnedAt(x, z, q, 0, 1.105), q, w, how), { far: door, side, r }), robe = w => o.put(w + .02, .64, .5, stood(.29, (x, z, r) => F.wardrobe(x, z, r, w)), { tall: 1, near: door });
  const way = (w, r) => () => { const s = bed(w, r, .42); if (!s) return 0; let n = 4 + w; const [x, z, q] = s, to = (a, b) => turnedAt(x, z, q, a, b); S = [s, w];
    for (const e of [1, -1]) if (o.there(...to(e * (w / 2 + .29), 0), q, .42, .38, .3, stood(.01, (a, b, f) => { F.nightstand(a, b, f); tag(a, b, f); }))) { n += .3; if (w < 1.3) break; }
    if (robe(1.1)) n += 2; else if (robe(.78)) n += 1.6; if (desk && o.put(1.52, 1.24, .1, stood(.36, (x, z, r2) => { F.desk(x, z, r2, .2); at(x, 0, z, r2, () => topAt(-.45, .74, .1, .4, .4, 'desk')); }), { near: sun, r: '13' }) || desk && o.put(1.52, 1.24, .1, stood(.36, (x, z, r2) => { F.desk(x, z, r2, .2); at(x, 0, z, r2, () => topAt(-.45, .74, .1, .4, .4, 'desk')); }), { near: sun })) n += 1.5; else if (desk && o.put(.98, .72, .1, stood(0, (x, z, r2) => { F.writing(x, z, r2); at(x, 0, z, r2, () => topAt(.05, .74, .25, .3, .3, 'desk')); }), { near: sun })) n += 1.2; return n; };
  const R9 = [['2', '1', '3', '0'], ['1', '3', '2', '0'], ['3', '1', '0', '2'], ['0', '2', '1', '3']][k * 23 % 4 | 0], got = o.best((two ? 7.8 : 7.3) + (desk ? 1.5 : 0), (two ? [1.5, 1] : [1]).flatMap(w => R9.map(r => way(w, r)))); if (!(got > 0) || main) return got;
  { const [[x, z, r], w] = S, e = k * 7 % 1 < .5 ? 1 : -1; rugIn(o, ...turnedAt(x, z, r, e * (w / 2 + .3), 1.25), r, 1.1, 1.7); }
  if (RM >= 0 || !guest && (u.x1 - u.x0) * (u.z1 - u.z0) < 32) nookIn(u, o, { near: sun, rm: RM }); if (o.bare()[0] > 1.1) (k * 3 % 1 < .5 ? readingIn(u, o, sun) : o.put(1.34, .44, .5, stood(0, (x, z, r) => { F.sideboard(x, z, r, 1.3); at(x, 0, z, r, () => topAt(.05, .78, .2, .55, .3, 'side')); }), {})); fillIn(u, o, 1.35, ['cushions', 'plants', 'mat', 'screen', 'shelves']);
  if (k > .3) o.corner(.44, (x, z) => F.plant(x, z, .9), { near: sun }); return got;
}
/** A room for what somebody does at home: a desk, books, a chair to read in. */
function studyIn(u, o, door) { const sun = [(o.x0 + o.x1) / 2, u.z1]; studyAt(o, sun); nookIn(u, o, { near: sun }); for (const w of [1.8, 1.2]) if (o.put(w + .04, .36, .5, stood(.175, (x, z, r) => F.books(x, z, r, w, 2)), { tall: 1 })) break; readingIn(u, o, sun); o.put(1.34, .44, .5, stood(0, (x, z, r) => { F.sideboard(x, z, r, 1.3); at(x, 0, z, r, () => topAt(.05, .78, .2, .55, .3, 'side')); }), {}); fillIn(u, o, 1.3, ['plants', 'cushions', 'mat', 'screen']); o.corner(.5, (x, z) => F.plant(x, z, 1.1), { far: door }); }
/** A guest room round its bed: a place to sit at the window, one to write, one to put a suitcase down. */
function guestIn(u, o) {
  const sun = [u.dx, u.z1]; o.put(.94, .36, .55, stood(0, (x, z, r) => F.shoeRack(x, z, r, .9)), { near: [u.dx, u.z0], tall: 1 }); if (u.k * 19 % 1 < .5) { studyAt(o, sun); readingIn(u, o, sun); } else { readingIn(u, o, sun); studyAt(o, sun); }
  o.put(1.62, .44, .5, stood(.22, (x, z, r) => F.tv(x, z, r, 1.3)), { mid: .5 }); if (u.n > 2) diningIn(u, o, 2, u.k * 31 % 2 | 0, [u.dx, (u.z0 + u.z1) / 2]); fillIn(u, o, 1.3, ['cushions', 'plants', 'screen', 'shelves', 'drape', 'circle']); if (!o.lit) o.corner(.4, (x, z) => lampIn(u)(x, z)); o.corner(.5, (x, z) => F.plant(x, z, 1.2), { near: sun });
}
/** Kitchen, table, sofa: what a home has in its largest room. n: how many live here. */
function livingIn(u, o, { n = 2, dx, kitchen = 1, w = 9 }) {
  o.sane(); const by = [dx, u.z0 + .3], far = Math.abs(u.x1 - dx) > Math.abs(dx - u.x0) ? u.x1 : u.x0, sun = [lerp(dx, far, .5), u.z1], area = (o.x1 - o.x0) * (o.z1 - o.z0) - o.body.reduce((s, b) => s + Math.max(0, Math.min(b[2], o.x1) - Math.max(b[0], o.x0)) * Math.max(0, Math.min(b[3], o.z1) - Math.max(b[1], o.z0)), 0), big = area > 20, k = u.k * 113 % 1;
  const shoes = () => (o.put(.94, .36, .55, stood(0, (x, z, r) => F.shoeRack(x, z, r, .9)), { near: by, tall: 1 }) || o.put(.94, .36, .5, stood(0, (x, z, r) => F.shoeRack(x, z, r, .9, 1)), { near: by })); if (big) shoes(); if (kitchen) kitchenIn(u, o, u.x1 - u.x0 < 3.2 ? [] : [n > 3 ? 3.8 : 3.2, 2.6, 2.1, 1.7]);
  const D = o.z1 - o.z0, way = !big ? 3 : area > 26 && D > 4 && k < .34 ? 1 : k < .62 ? 0 : k < .8 ? 2 : 3; loungeIn(u, o, { n, way, sun: big ? sun : [dx, u.z1], area });
  const seats = n > 2 ? n : area > 45 ? 6 : 2, eat = big ? [dx, lerp(u.z0, u.z1, .42)] : [dx, (u.z0 + u.z1) / 2]; diningIn(u, o, seats, big ? k * 17 % 4 | 0 : [0, 1, 2, 2][k * 17 % 4 | 0], eat) || writeAt(o, [dx, u.z1]); if (!big) shoes();
  // then what they do here besides, in an order of their own
  const more = [() => nookIn(u, o, { near: sun }), () => area > 17 && readingIn(u, o, sun), () => area > 28 && studyAt(o, sun)], q = k * 29 % 1 < .5 ? [0, 1, 2] : [0, 2, 1]; for (const i of q) more[i]();
  o.put(1.34, .44, .5, stood(0, (x, z, r) => { F.sideboard(x, z, r, 1.3); at(x, 0, z, r, () => topAt(.05, .78, .2, .55, .3, 'side')); }), { near: eat }); if (area > 16 && k > .4) o.put(1.24, .36, .5, stood(.175, (x, z, r) => F.books(x, z, r, 1.2, 1.9)), { tall: 1, near: sun });
  fillIn(u, o, big ? 1.25 : 1.1, big ? undefined : ['plants', 'cushions', 'chair', 'screen']); o.corner(.5, (x, z) => F.plant(x, z, 1.1), { near: sun }); if (!o.lit) o.corner(.4, (x, z) => lampIn(u)(x, z), { near: sun }); if (area > 40) { o.corner(.5, (x, z) => F.plant(x, z, 1.3), { far: sun }); o.corner(.4, (x, z) => lampIn(u)(x, z), { far: sun }); }
}
