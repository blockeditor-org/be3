// Basket Lane: a market of Lantern between Marmalade Court and the Long House. A crooked lane two metres wide with stalls on
// both sides, their stores in lofts above them, and between the lofts, under a roof with an open ridge, whatever hangs well.
// x runs along the lane, stalls reach from its edge back to the walls.
SITE_PLANS.push(() => {
  const F = mkFrame(PLAT[0].cx + 5.5, 33.65, .05), HALF = 1.02, BACK = 3.5, END = 12.2, LOFT = 2.44;
  // [from, to, trade]; a trade of nothing is a way through. North is Marmalade Court.
  const ROWS = [
    [[-12, -9.7, 'Tea'], [-9.7, -7.3, ''], [-7.3, -4.9, 'Hats'], [-4.9, -2.5, 'Cheese'], [-2.5, -.15, 'nook'], [-.15, 1.65, null], [1.65, 4.2, 'Honey'], [4.2, 6.8, 'Clocks'], [6.8, 9.4, 'Noodles'], [9.4, 12, 'stools']],
    [[-10.9, -8.8, 'Candles'], [-8.8, -6.7, 'Bakery'], [-6.7, -4.6, 'nook'], [-4.6, -2.6, null], [-2.6, -.5, 'Seeds'], [-.5, 1.6, 'Juice'], [1.6, 3.65, 'Books'], [3.65, 5.35, null], [5.35, 7.6, 'Coffee'], [7.6, 9.8, 'Kites'], [9.8, 12, '']],
  ];
  const CL = { '': 0x4f7a3a, Tea: 0x2f6f63, Hats: 0xb8452f, Cheese: 0xe0a030, Honey: 0xd9862a, Clocks: 0x3f5f8a, Noodles: 0xa8382c, Candles: 0x6b4a7a, Bakery: 0xc98a45, Seeds: 0x5f8a3a, Juice: 0xe8703a, Books: 0x2f4f6f, Coffee: 0x6d4630, Kites: 0xd9486a, stools: 0xa8382c, nook: 0x7a5a3a };
  /** How far the middle of the lane lies off the straight line at x. */
  const bend = x => .62 * Math.sin(x * .36 + .5) + .2 * Math.sin(x * .9);
  const SITE = { p: 0, name: 'Basket Lane', bg: '#9c4a1f', F, y0: 0, y1: 8, ground: sitePoly(F, -END, -BACK, END, BACK), gates: [[...toW(F, -END - .9, bend(-END)), 0], [...toW(F, END + .9, bend(END)), 0]], free: [] };
  SITES.push(SITE); for (let x = -END; x <= END; x += .5) SITE.free.push([...toW(F, x, bend(x)), 1.1]);
  SITE.shut = ROWS.flatMap((L, s) => L.filter(b => b[2] !== null).map(([a, b]) => { const m = bend((a + b) / 2), e = s ? m + HALF : m - HALF; return s ? sitePoly(F, a, e, b, 4.4) : sitePoly(F, a, -4.4, b, e); }));
  for (const [s, L] of ROWS.entries()) for (const [a, b, t] of L) if (t === null) for (const z of [1.5, 2.5, 3.5]) SITE.free.push([...toW(F, (a + b) / 2, s ? z : -z), .85]);
  const Y0 = (x, z) => [...toW(F, x, z), 0]; SITE.trails = [Array.from({ length: 12 }, (_, i) => { const x = lerp(-END - 1, END + 1, i / 11); return Y0(x, bend(x)); }), [Y0(.75, bend(.75)), Y0(.75, -3.2)], [Y0(-3.6, bend(-3.6)), Y0(-3.6, 3.2)], [Y0(4.5, bend(4.5)), Y0(4.5, 3.2)]];
  for (const [s, L] of ROWS.entries()) for (const [a, b, t] of L) if (t !== null) COVER.push(coverBox(F, a - .1, b + .1, 0, 6.4, s ? .9 : -BACK, s ? BACK : -.9));
  const pot = (x, y, z, c, s = 1) => { cyl(x, y, z, .13 * s, .2 * s, .16 * s, c, 11, 9); cyl(x, y + .16 * s, z, .2 * s, .17 * s, .03, c, 11, 9); };
  const basket = (x, y, z, s, c = 0xc79a58) => { cyl(x, y, z, .17 * s, .24 * s, .22 * s, c, 13, 9); cyl(x, y + .22 * s, z, .255 * s, .255 * s, .035, 0x8a6236, 3, 9); };
  /** What hangs from a pole over the lane, by trade; y is the pole, nothing comes below head height. */
  const HANG = {
    '': (x, y, r) => { for (let k = 0; k < 6; k++) blob(x, y - .16 - k * .13, 0, .12 - k * .008, r() < .5 ? 0xe8553a : 0xc23a2a, 0); },
    Tea: (x, y) => { cyl(x, y - .62, 0, .12, .12, .3, 0xb87333, 11, 10); cyl(x, y - .32, 0, .12, .02, .1, 0xb87333, 11, 10); beam([x + .1, y - .5, 0], [x + .27, y - .36, 0], .035, .035, 0xb87333, 11); },
    Hats: (x, y, r) => { const c = pickR(r, CLOTH); cyl(x, y - .5, 0, .22, .22, .025, c, 4, 12); cyl(x, y - .48, 0, .125, .1, .16, c, 4, 12); },
    Cheese: (x, y) => { blob(x, y - .5, 0, .17, 0xf0d890, 0, 1.25); cyl(x, y - .3, 0, .05, .05, .05, 0x8a5a38, 4, 6); },
    Honey: (x, y) => { for (const k of [0, 1, 2]) cyl(x, y - .55 + k * .11, 0, .1 + (k === 1 ? .05 : 0), .1 + (k === 1 ? .05 : k ? -.04 : .05), .11, 0xe0b04c, 13, 10); },
    Clocks: (x, y) => { cyl(x, y - .62, 0, .2, .2, .07, 0xc9a04a, 11, 14); at(x, y - .42, 0, 0, () => cyl9(0, 0, -.05, .19, .1, 0xf4efe0, 0)); box(x - .01, y - .43, .052, x + .01, y - .27, .056, 0x23282e, 0); box(x - .01, y - .43, .052, x + .1, y - .41, .056, 0x23282e, 0); },
    Noodles: (x, y) => { box(x - .16, y - .75, -.012, x + .16, y - .1, .012, 0xf4ead0, 4); for (let k = -3; k < 4; k++) box(x + k * .045 - .008, y - .9, -.02, x + k * .045 + .008, y - .1, .02, 0xf0d9a0, 0); },
    Candles: (x, y) => { for (let k = -2; k < 3; k++) cyl(x + k * .07, y - .55, 0, .022, .022, .38, k & 1 ? 0xf7efd8 : 0xe0a05a, 0, 6); box(x - .18, y - .18, -.012, x + .18, y - .15, .012, 0x8a5a38, 3); },
    Bakery: (x, y) => { at(x, y - .42, 0, 0, () => ringXY(0, 0, 0, .15, .07, .07, 0xb9743a)); }, Seeds: (x, y, r) => { for (let k = 0; k < 5; k++) blob(x + (r() - .5) * .16, y - .28 - r() * .3, (r() - .5) * .16, .11, pickR(r, [0x7f9a4a, 0x9a7ab0, 0x8a9a5a, 0xc98aa0]), 7, 1.3); },
    Juice: (x, y, r) => { for (let k = 0; k < 5; k++) blob(x + Math.sin(k * 2.4) * .1, y - .35 - k * .08, Math.cos(k * 2.4) * .1, .085, pickR(r, [0xff8a3d, 0xf0c040]), 0); },
    Books: (x, y, r) => { const c = pickR(r, CLOTH); for (const s of [-1, 1]) beam([x, y - .28, 0], [x + s * .17, y - .55, 0], .22, .02, c, 0); }, Coffee: (x, y) => { box(x - .17, y - .7, -.1, x + .17, y - .2, .1, 0xb99a6a, 4); box(x - .1, y - .55, .101, x + .1, y - .4, .104, 0x5b3f2c, 0); },
    Kites: (x, y, r) => { const c = pickR(r, [0xff6a4d, 0x3fa39a, 0xf0c84a, 0x6f5fb0]); hex([0, .012].flatMap(z => [[x, y - .88, z], [x + .26, y - .4, z], [x - .26, y - .4, z], [x, y - .12, z]]), c, 4); }, stools: (x, y) => { cyl(x, y - .6, 0, .13, .13, .36, 0xff7a4a, 14, 10); cyl(x, y - .62, 0, .09, .09, .03, 0x23282e, 0, 10); cyl(x, y - .24, 0, .09, .09, .03, 0x23282e, 0, 10); }, nook: (x, y) => basket(x, y - .55, 0, 1),
  };
  const ringXY = (x, y, z, r, th, w, c) => at(x, y, z, 1, () => ringYZ(0, 0, 0, r, th, w, c, 0, 0, 6.28319, 12));
  /** Wares on the shelves at the back of a stall. */
  const stock = (t, x, y, w, r) => { for (let q = -w / 2 + .1; q < w / 2 - .06;) { const s = .1 + r() * .13; if (q + s > w / 2) break; const c = t === 'Books' ? pickR(r, CLOTH) : t === 'Candles' ? 0xf4e6c4 : t === 'Honey' ? 0xe8a030 : t === 'Coffee' ? 0x6d4630 : t === 'Tea' ? pickR(r, [0x2f6f63, 0xb8452f, 0xc9a04a]) : pickR(r, [0xc79a68, 0xb5854f, 0xe0d0b0, 0x9c4a35, 0x5f7a5a]); r() < .5 ? cyl(x + q + s / 2, y, 0, s * .45, s * .4, .16 + r() * .12, c, 0, 8) : bx(x + q + s / 2, y, 0, s, .14 + r() * .16, .2, c, 0); q += s + .025; } };
  /** One stall in its own space: the counter ends at z = 0, +z is the lane, `d` deep, `w` wide. */
  const stall = (t, w, d, r) => {
    const c = CL[t], X = w / 2, wd = pickR(r, [0x8a5a38, 0x7a4d30, 0x9c6b45]), wall = pickR(r, [0x8a5a38, 0x55796f, 0xc9b189, 0xa9764a, 0x4f6a7a, 0xb0704a]), roomy = t === 'nook' || t === 'stools';
    for (const s of [-1, 1]) { bx(s * (X - .05), 0, -.06, .1, LOFT, .1, wd, 3, 1); const e = s * (X - .008); box(e - (s > 0 ? .06 : 0), 0, -d, e + (s > 0 ? 0 : .06), LOFT, -.78, wall, 3); box(e - (s > 0 ? .06 : 0), 0, -.78, e + (s > 0 ? 0 : .06), .84, -.1, wall, 3); for (const [a, b, h] of [[-d, -.78, LOFT], [-.78, -.1, .84]]) solid(s * X - (s > 0 ? .06 : 0), 0, a, s * X + (s > 0 ? 0 : .06), h, b); beam([s * (X - .04), LOFT - .5, -.1], [s * (X - .45), LOFT - .02, -.1], .06, .08, wd, 3); } box(-X, 0, -d - .05, X, LOFT, -d, wall, 3, 1);
    // the loft, a hand's breadth out over the lane
    box(-X, LOFT, -d - .05, X, LOFT + .1, .3, 0x7a4d30, 3, 1); for (let q = -X + .3; q < X; q += .6) box(q - .04, LOFT - .09, -d, q + .04, LOFT, .27, 0x5b3f2c, 3);
    for (const s of [-1, 1]) bx(s * (X - .05), LOFT + .1, .24, .08, 1.75, .08, wd, 3); box(-X, LOFT + .52, .22, X, LOFT + .58, .28, wd, 3); solid(-X, LOFT, .2, X, LOFT + .8, .3);
    const n = Math.max(3, Math.round(w / .4)); for (let i = 0; i < n; i++) { const a = -X + i * w / n, b = a + w / n, y = LOFT - .02 - (i & 1 ? .05 : .09); box(a, Math.max(2.33, y), .3, b, LOFT + .1, .32, i & 1 ? 0xf4ead2 : c, 4); }
    { let q = -X + .1; while (q < X - .35) { const s = .3 + r() * .32, k = r(), z = -.12 - r() * .2; if (q + s > X - .08) break; const m = q + s / 2; k < .3 ? bx(m, LOFT + .1, z, s, .3 + r() * .5, .45, pickR(r, WOOD), 3) : k < .55 ? (blob(m, LOFT + .32, z, s * .52, pickR(r, [0xc9b083, 0xb99a6a, 0xd8c8a0]), 4, .85), r() < .5 && blob(m + .04, LOFT + .66, z, s * .42, 0xc9b083, 4, .8)) : k < .8 ? (basket(m, LOFT + .1, z, s * 1.9), r() < .6 && basket(m + .02, LOFT + .36, z, s * 1.7)) : [0, 1, 2].forEach(j => at(m, LOFT + .2 + j * .17, z, 0, () => cyl9(0, 0, -.3, .085, .62, pickR(r, CLOTH), 4))); q += s + .06; } }
    if (roomy) {
      at(0, 0, -d + .38, 0, () => F9bench(w - .3, c)); if (t === 'stools') { const e = X - .82; /* past its end to the bench */ box(-X + .1, .98, -.42, e, 1.04, -.04, 0xc79a68, 3, 1); for (const q of [-X + .2, e - .1]) bx(q, 0, -.22, .08, .98, .08, 0x5b3f2c, 3); for (const q of [-X + .45, (e - X) / 2 + .1, e - .3]) pot(q, 1.04, -.24, 0xf4efe4, .5); } else { box(-X + .12, 1.05, -d + .02, X - .12, 1.12, -d + .2, wd, 3); for (let q = -X + .3; q < X - .2; q += .33) blob(q, 1.26, -d + .12, .13, pickR(r, LEAF)); }
      blob(0, 2.12, -d / 2, .09, 0xffc070, 14); glow(0, -d / 2, 3.4, '255,190,115', 2); cyl(0, 2.2, -d / 2, .01, .01, .2, 0x333333, 0, 4); return;
    }
    // counter with a gap to slip in by, shelves behind, somebody between them
    const x0 = -X + .06, x1 = X - .74; box(x0, 0, -.56, x1, .82, -.02, wd, 3, 1); box(x0 - .02, .82, -.6, x1 + .03, .87, .02, 0xc79a68, 3); box(x0 + .06, .12, -.02, x1 - .06, .7, -.008, c, 4); const m = (x0 + x1) / 2, wc = x1 - x0;
    for (const y of [.5, .95, 1.4, 1.85]) { box(-X + .06, y, -d, X - .06, y + .03, -d + .3, 0x6d4630, 3); at(0, 0, -d + .15, 0, () => stock(t, 0, y + .03, w - .14, r)); }
    const food = !t || WARES[t]; if (!t) for (let i = 0; i < 18; i++) { const a = x0 + .14 + (i % 6) * (wc - .28) / 5, f = [0xe8553a, 0xffa53d, 0xe0c23c, 0x7ab046, 0x8c4a7a, 0xe8553a][i % 6]; if (i < 6) bx(a, .87, -.29, (wc - .28) / 5 - .03, .05, .5, 0xc79a68, 3); good(a, .985, -.46 + (i / 6 | 0) * .17, 'show', f); }
    else if (food) for (let i = 0; i < 14; i++) good(x0 + .16 + (i % 7) * Math.min(.17, (wc - .3) / 6), .93, -.4 + (i / 7 | 0) * .17, 'show', WARES[t][1]);
    else { for (let i = 0; i < 6; i++) good(x0 + .2 + (i % 3) * Math.min(.36, (wc - .7) / 2), .88, i < 3 ? -.42 : -.16, 'thing', i); for (let i = 0; i < 2; i++) good(x1 - .16, .88, i ? -.42 : -.16, 'worn', i); }
    if (food && t) { bx(x1 - .16, .87, -.3, .2, .16, .2, 0x3a4048, 11); cyl(x1 - .16, 1.03, -.3, .14, .14, .02, 0xc9a04a, 11, 10); }
    spot(m, 0, -.95, 0, 'staff'); if (t) SPOTS[SPOTS.length - 1].trade = t; slot(m, 0, .42, 2, 0, 'buy'); blob(m, 2.08, -.75, .085, 0xffc070, 14); glow(m, -.75, 3.4, '255,190,115', 1.95); cyl(m, 2.15, -.75, .01, .01, .28, 0x333333, 0, 4);
    sign(t || 'Fruit', 0, LOFT + .32, .345, .27, { bg: '#' + c.toString(16).padStart(6, '0'), fg: '#fff3d8', em: 1.2 });
  };
  /** A bench along the back wall. */
  const F9bench = (w, c) => { box(-w / 2, .4, -.3, w / 2, .47, .2, 0x9c6b45, 3, 1); for (let q = -w / 2 + .2; q <= w / 2 - .1; q += (w - .4) / 2) bx(q, 0, -.05, .08, .4, .4, 0x5b3f2c, 3); box(-w / 2 + .03, .47, -.27, w / 2 - .03, .53, .17, c, 4); for (let i = 0, n = Math.floor(w / .72); i < n; i++) seat((i - (n - 1) / 2) * .72, .53, 0, 0, 'bench'); };
  SITE.build = () => {
    const r = rng(4711), hung = [], roofs = [[], []];
    for (const [s, L] of ROWS.entries()) for (const [a, b, t] of L) {
      const m = (a + b) / 2, e = bend(m) + (s ? HALF : -HALF), d = Math.min(2.45, BACK - Math.abs(e)); if (t !== null) at(m, 0, e, s ? 2 : 0, () => piece('market stall', () => stall(t, b - a, d, r)));
      else { for (const x of [a + .06, b - .06]) bx(x, LOFT + .5, s ? 2 : -2, .1, .1, 2.6, 0x5b3f2c, 3); } // a way out between two stalls: beams overhead
      // boards close what is left between the stall and the house
      if (t !== null) { const k = L.indexOf(L.find(q => q[0] === a)), z0 = e + (s ? d : -d), z1 = s ? BACK + .3 : -BACK - .3; for (const [x, o] of [[a + .02, L[k - 1]], [b - .02, L[k + 1]]]) if (!o || o[2] === null) for (const len of [0, .15, .3, .45, .6]) { const fn = () => box(x - .02, 0, Math.min(z0, z1 + (s ? -len : len)), x + .02, LOFT, Math.max(z0, z1 + (s ? -len : len)), 0x6d4630, 3, 1); if (!clash(tryOn(fn), .03)) { fn(); break; } } }
    }
    // the roof: two slopes that leave the ridge open, each as deep as the houses allow
    const N = 10, W = 2 * END / N, y1 = 6.15, y0 = 4.35, zr = .5; for (let i = 0; i < N; i++) for (const s of [-1, 1]) {
      const a = -END + i * W, b = a + W; for (let e = BACK + .2; e > 1.8; e -= .15) { const ye = lerp(y1, y0, (e - zr) / (BACK - zr)), fn = (o = 0) => { plank([[a, y1, s * zr], [b, y1, s * zr], [b, ye, s * e], [a, ye, s * e]], .07, [0xa8573a, 0x9c4a35, 0xb5653f][(i * 3 + (s > 0 ? 1 : 0)) % 3], 16, 0x6d4630, 3); beam([a + .1, y1 - .1, s * zr], [a + .1, ye - .1, s * (e - o)], .1, .16, 0x5b3f2c, 3); }; if (clash(tryOn(fn), .05)) continue; fn(.006); solid(a, ye - .1, s > 0 ? 1.8 : -e, b, ye + .25, s > 0 ? e : -1.8); roofs[s > 0 ? 1 : 0][i] = e; break; }
    }
    for (const s of [-1, 1]) box(-END, y1 - .12, s * zr - .06, END, y1 + .06, s * zr + .06, 0x5b3f2c, 3); for (let i = 0; i <= N; i++) { const x = clamp(-END + i * W, -END + .06, END - .06); box(x - .05, y1 - .14, -zr, x + .05, y1 - .02, zr, 0x5b3f2c, 3); box(x - .06, LOFT + 1.74, -1.4 + bend(x), x + .06, LOFT + 1.88, 1.4 + bend(x), 0x5b3f2c, 3); for (const s of [-1, 1]) beam([x, LOFT + 1.85, bend(x) + s * .9], [x, y1 - .1, s * zr], .08, .1, 0x5b3f2c, 3); }
    // a little roof of glass over the slit, on stilts
    for (const s of [-1, 1]) for (let i = 0; i < N; i++) { const a = -END + i * W; beam([a + .05, y1, s * zr], [a + .05, y1 + .34, s * zr], .05, .05, 0x5b3f2c, 3); } box(-END, y1 + .34, -zr - .16, END, y1 + .38, zr + .16, 0xcfe0d8, 11);
    // poles across the lane and what hangs from them, by the trades below
    for (let x = -END + .7; x < END - .4; x += .82) { const t = ROWS[r() * 2 | 0].find(q => q[0] <= x && q[1] > x)?.[2] ?? 'nook', z = bend(x), y = LOFT + .9 + r() * .7; box(x - .02, y, z - 1.28, x + .02, y + .04, z + 1.28, 0x7a5a3a, 3); at(x, 0, z, 1, () => { for (const q of [-.8, -.27, .27, .8]) { if (r() < .22) continue; const X = q + (r() - .5) * .12, g = r() * .22; beam([X, y, 0], [X, y - g - .16, 0], .008, .008, 0x4a3a2a, 0); HANG[t](X, Math.max(y - g, 3.3), r); } }); hung.push(x); }
    for (const x of [-9.6, -5.2, -.9, 3.2, 7, 10.6]) { const z = bend(x); beam([x, LOFT + 1.74, z], [x, 2.98, z], .012, .012, 0x333333, 0); cyl(x, 2.62, z, .15, .12, .32, 0xffa850, 14, 10); cyl(x, 2.94, z, .2, .05, .08, 0x3a2a20, 11, 10); cyl(x, 2.58, z, .1, .1, .04, 0x3a2a20, 11, 10); glow(x, z, 5.5, '255,180,95', 2.7); }
    // gables of cloth and boards at the two ends, with the name
    for (const s of [-1, 1]) { const x = s * (END + .04), z = bend(s * END); for (let q = -2.6; q < 2.6; q += .4) { const h = y1 - .2 - Math.abs(q + .2) * .62; if (h > 3.55) box(x - .03, 3.42, z + q, x + .03, Math.max(3.5, h), z + q + .39, (q * 10 | 0) & 1 ? 0x7a4d30 : 0x8a5a38, 3); } box(x - .05, 3.32, z - 2.6, x + .05, 3.44, z + 2.6, 0x5b3f2c, 3); siteBoard(SITE, x + s * .1, 3.02, z, s, .36); siteBoard(SITE, x - s * .1, 3.02, z, -s, .3); }
  };
});
