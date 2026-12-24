// Furniture and the furnishing of every kind of room. Pieces face local +z with their back at -z.
let RN = rng(1), SPOTS = null;
/** A place for somebody to be: floor point, heading, posture (0 stand, 1 sit, 2 lie) and what it is for. `top` is the height of a seat. UN says which flat or office of a floor is being furnished. */
let UN = -1;
const slot = (x, y, z, r, pose, k, top = 0) => { if (!SPOTS) return; const [X, Z] = toW(FR, wx(x, z), wz(x, z)), s = { x: X, y: T.y + y, z: Z, yaw: FR.a + (T.r + r) * HPI, pose, k, room: R, u: UN, rm: RM, top: T.y + top, hy: SPOTS.hy }; SPOTS.push(s); if (pose === 1) (SPOTS.seats ??= []).push(s); };
/** A place where one piece of something can lie: on a plant, on a counter or on the packing table. What lies there is worked out from the clock. */
const good = (x, y, z, k, c = 0) => { if (SPOTS) { const [X, Z] = toW(FR, wx(x, z), wz(x, z)); (SPOTS.goods ??= []).push({ x: X, y: T.y + y, z: Z, yaw: FR.a + T.r * HPI, k, c, room: R, n: SPOTS.hy }); } };
/** Seat with its top at y, facing local +z turned by r. */
const seat = (x, y, z, r = 0, k = 'chair') => slot(x, 0, z, r, 1, k, y);
const pick = a => a[RN() * a.length | 0], chance = p => RN() < p;
const spot = (x, y, z, r, k = 'stand') => { RN(); slot(x, y, z, r, 0, k); }, spotIf = (p, x, y, z, r, k) => { if (chance(p)) RN(); slot(x, y, z, r, 0, k); };
const WOOD = [0xa9764a, 0x8a5a38, 0xc79a68, 0x6d4630], CLOTH = [0xd9694c, 0x2f7f7c, 0xe0b04c, 0x4a6fa5, 0xc98a9b, 0x7d8f5a, 0xe8e0d0, 0x7a4b6b], LEAF = [0x4f8f3e, 0x3f7a45, 0x6fa348, 0x86a83f];
const F = {
  chair(x, z, r = 0, c = 0xe07a50, who = .0, k = 'chair') { at(x, 0, z, r, () => { bx(0, .42, 0, .44, .06, .44, c, 4); bx(0, .46, -.2, .44, .46, .05, c, 4); for (const a of [-.18, .18]) for (const b of [-.18, .18]) box(a - .02, 0, b - .02, a + .02, .42, b + .02, 0x444a50, 11, 0, 51); if (chance(who)) RN(); seat(0, .48, 0, 0, k); }); },
  stool(x, z, c = 0xe07a50, h = .7) { cyl(x, 0, z, .16, .04, .05, 0x555b61, 11, 8); cyl(x, .05, z, .03, .03, h - .1, 0x555b61, 11, 6); cyl(x, h - .06, z, .18, .19, .08, c, 4, 10); seat(x, h, z, 0, 'stool'); },
  sofa(x, z, r, w = 2.1, c = 0x2f7f7c) { at(x, 0, z, r, () => { box(-w / 2, .08, -.45, w / 2, .28, .42, c, 4, 1); for (const s of [-1, 1]) for (const q of [-.38, .35]) bx(s * (w / 2 - .06), 0, q, .06, .08, .06, 0x3a2f28, 3); const n = Math.round(w / .75); for (let i = 0; i < n; i++) { const a = -w / 2 + .16 + (w - .32) * i / n, b = a + (w - .32) / n - .02; box(a, .28, -.25, b, .44, .4, c, 4); box(a, .44, -.32, b, .84, -.14, c, 4); } box(-w / 2, .28, -.45, w / 2, .78, -.3, c, 4, 1); for (const s of [-1, 1]) box(s * w / 2 - .08, .08, -.45, s * w / 2 + .08, .6, .42, c, 4); bx(w * .3, .46, -.08, .36, .34, .12, pick(CLOTH), 4); if (chance(.35)) RN(); for (let i = 0; i < n; i++) seat(-(w - .32) * (.5 - (i + .5) / n), .44, .05, 0, 'sofa'); }); },
  bed(x, z, r, w = 1.6, c = pick(CLOTH)) { at(x, 0, z, r, () => { const wd = pick(WOOD); box(-w / 2, .12, -1, w / 2, .3, 1, wd, 3, 1); box(-w / 2 - .06, 0, -1.08, w / 2 + .06, 1, -1, wd, 3, 1); box(-w / 2 + .03, .3, -.98, w / 2 - .03, .5, .97, 0xf2efe8, 4); box(-w / 2 - .02, .4, -.35, w / 2 + .02, .55, 1.02, c, 4); const n = w > 1.2 ? 2 : 1; for (let i = 0; i < n; i++) { bx((i - (n - 1) / 2) * .75, .5, -.72, .62, .13, .38, 0xffffff, 4); slot((i - (n - 1) / 2) * .75, .5, -.72, 0, 2, 'bed'); if (SPOTS) { SPOTS[SPOTS.length - 1].col = c; SPOTS[SPOTS.length - 1].twin = i; } } for (const s of [-1, 1]) for (const q of [-.1, .6]) seat(s * (w / 2 - .22), .55, q, s > 0 ? 1 : 3, 'edge'); seat(0, .55, .8, 0, 'edge'); }); },
  table(x, z, w = 1.6, d = .9, c = pick(WOOD), h = .74) { bx(x, h - .05, z, w, .05, d, c, 3, 1); for (const a of [-1, 1]) for (const b of [-1, 1]) bx(x + a * (w / 2 - .07), 0, z + b * (d / 2 - .07), .06, h - .05, .06, 0x555b61, 11); solid(x - w / 2, 0, z - d / 2, x + w / 2, h, z + d / 2); },
  round(x, z, r = .45, c = 0xf4efe4, h = .74) { cyl(x, 0, z, .26, .2, .046, 0x555b61, 11, 10); cyl(x, .04, z, .04, .04, h - .08, 0x555b61, 11, 6); cyl(x, h - .04, z, r, r, .04, c, 0, 16, 0); solid(x - r * .7, 0, z - r * .7, x + r * .7, h, z + r * .7); },
  cafe(x, z, who = .4) { F.round(x, z); const c = pick(CLOTH); F.chair(x, z - .75, 0, c, who); F.chair(x, z + .75, 2, c, who); if (chance(.4)) F.chair(x + .75, z, 3, c, who); cyl(x + .15, .74, z, .035, .045, .1, 0xffffff, 0, 8); bx(x - .15, .74, z + .1, .12, .1, .12, pick(CLOTH)); },
  desk(x, z, r, who = .4) { at(x, 0, z, r, () => { F.table(0, 0, 1.5, .7, pick([0xe9e4da, 0xc79a68])); bx(0, .74, -.18, .22, .03, .16, 0x333333, 11); bx(0, .77, -.2, .04, .14, .03, 0x333333); bx(0, .88, -.2, .66, .38, .03, 0x20242a); box(-.31, .9, -.19, .31, 1.24, -.172, pick([0x4fc3c9, 0xe9b04c, 0x86c98a, 0xd98ab0]), 9, 0, 16); bx(0, .74, .1, .42, .02, .14, 0xd8d8d4); bx(.55, .74, .05, .2, .05, .28, 0xffffff, 8); F.chair(0, .62, 2, 0x39424c, who, 'desk'); }); },
  books(x, z, r, w = 1.8, h = 2.2) { at(x, 0, z, r, () => { const c = pick(WOOD); box(-w / 2, 0, -.17, w / 2, h, -.13, c, 3); box(-w / 2, 0, -.13, w / 2, h - .05, .12, 0x6b4a34, 8, 1, 49); for (const s of [-1, 1]) bx(s * w / 2, 0, 0, .05, h, .34, c, 3); for (let y = 0; y <= h; y += .4) bx(0, y && Math.min(y, h - .05), .01, w, y ? .035 : .07, .3, c, 3); }); },
  shelf(x, z, r, w = 1.8, h = 2) { at(x, 0, z, r, () => { for (const s of [-1, 1]) bx(s * w / 2, 0, 0, .04, h, .5, 0x8f979d, 11); for (let y = .15; y < h; y += .6) { bx(0, y, 0, w, .03, .5, 0x8f979d, 11); let q = -w / 2 + .1; while (q < w / 2 - .4) { const s = Math.min(.2 + RN() * .3, w / 2 - .06 - q); bx(q + s / 2, y + .03, 0, s, .15 + RN() * .3, .36, pick([0xc79a68, 0xb5854f, 0xe07a50, 0x2f7f7c, 0xe9e4da]), 0); q += s + .06; } } solid(-w / 2, 0, -.25, w / 2, h, .25); }); },
  wardrobe(x, z, r, w = 1.4) { at(x, 0, z, r, () => { const c = pick([0xe9e4da, ...WOOD]); bx(0, 0, 0, w, 2.2, .56, c, 3, 1); bx(0, .05, .285, .015, 2.1, .01, 0x3a2f28); for (const s of [-1, 1]) bx(s * .06, 1, .3, .02, .2, .03, 0xd8c9a0, 11); }); },
  counter(x, z, r, w = 3, c = 0xe07a50, h = 1.05) { at(x, 0, z, r, () => { bx(0, 0, 0, w, h - .06, .55, c, 1, 1); bx(0, h - .06, .03, w + .1, .06, .72, 0xf4efe4, 5); box(-w / 2, .02, .276, w / 2, .06, .285, 0xffd9a0, 6); }); },
  kitchen(x, z, r, w = 3) { at(x, 0, z, r, () => { const c = pick([0xe9e4da, 0x2f7f7c, 0xd9a79a, 0x7d8f5a, 0xe0b04c]); box(-w / 2, .08, -.3, w / 2 - .7, .88, .28, c, 0, 1); box(-w / 2, .88, -.3, w / 2 - .7, .93, .31, 0xf7f5ef, 5); for (let q = -w / 2 + .6; q < w / 2 - .8; q += .6) box(q - .006, .1, .28, q + .006, .86, .29, 0x333333); box(-w / 2, 1.5, -.3, w / 2 - .7, 2.15, .04, c); box(-w / 2, 1.46, -.28, w / 2 - .7, 1.49, .0, 0xffe2b8, 6); bx(w / 2 - .35, 0, 0, .68, 2, .6, 0xdfe3e4, 11, 1); bx(w / 2 - .62, 1, .32, .03, .6, .03, 0x888888, 11); bx(-w / 2 + .4, .93, 0, .5, .012, .42, 0x16181b, 11); for (const a of [-.12, .12]) cyl(-w / 2 + .4 + a, .942, 0, .09, .09, .006, 0xb5432e, 6, 10); if (w > 2.4) { bx(.1, .9, 0, .5, .035, .36, 0x9aa3a8, 11); bx(.1, .93, -.2, .03, .25, .03, 0xcccccc, 11); bx(.1, 1.17, -.12, .03, .03, .18, 0xcccccc, 11); } bx(-w / 2 + .95, .93, -.1, .18, .24, .16, pick(CLOTH)); }); },
  toilet(x, z, r) { at(x, 0, z, r, () => { bx(0, 0, .05, .3, .36, .42, 0xffffff, 0, 1); cyl(0, .36, .1, .2, .22, .05, 0xffffff, 0, 12); bx(0, .36, -.2, .4, .4, .16, 0xffffff); seat(0, .41, .08, 0, 'wc'); }); },
  basin(x, z, r) { at(x, 0, z, r, () => { box(-.3, .5, -.31, .3, .84, .21, 0xc79a68, 3, 1); box(-.32, .84, -.31, .32, .92, .23, 0xffffff); bx(0, .92, -.16, .03, .16, .03, 0xcccccc, 11); box(-.33, 1.17, -.31, .33, 2.1, -.23, 0xf4efe4, 0); box(-.3, 1.2, -.23, .3, 2, -.215, 0xbfd6da, 11); box(-.3, 2.03, -.23, .3, 2.07, -.17, 0xfff0d8, 6); }); },
  shower(x, z) { bx(x, 0, z, .95, .06, .95, 0xffffff, 5); bx(x - .42, 0, z - .42, .03, 2.1, .03, 0xcccccc, 11); bx(x - .3, 2.08, z - .3, .3, .02, .3, 0xcccccc, 11); bx(x + .46, .06, z, .02, 1.9, .95, 0xa9d5d3, 5, 1); },
  plant(x, z, h = 1.2, c = pick(LEAF)) { cyl(x, 0, z, .16, .22, .36, pick([0xd9694c, 0xf4efe4, 0x3a4a52]), 0, 10, 1); cyl(x, .34, z, .02, .02, h * .4, 0x5d4630, 0, 5); blob(x, .34 + h * .55, z, h * .32, c, 7, 1.2); if (h > 1) blob(x + .12, .3 + h * .85, z - .06, h * .2, c); },
  planter(x, z, w, d, c = 0xf4efe4) { bx(x, 0, z, w, .5, d, c, 0, 1); bx(x, .5, z, w - .1, .02, d - .1, 0x4a3524, 13); const n = Math.max(1, Math.round(Math.max(w, d) / .55)); for (let i = 0; i < n; i++) { const t = (i + .5) / n - .5; blob(x + (w > d ? t * w : 0), .62 + RN() * .12, z + (w > d ? 0 : t * d), Math.min(.42, Math.min(w, d) * .55) * (.8 + RN() * .4), pick(LEAF)); if (chance(.4)) blob(x + (w > d ? t * w : 0), .84, z + (w > d ? 0 : t * d), .1, pick([0xe8553a, 0xffc7d1, 0xffe07a]), 0); } },
  tree(x, y, z, h = 5, c = pick(LEAF)) { cyl(x, y, z, .16, .09, h * .6, 0x7a5a42, 3, 7, 1); const r = h * .24; blob(x, y + h * .72, z, r * 1.15, c, 7, .85); blob(x + r * .7, y + h * .6, z + r * .3, r * .8, c, 7, .85); blob(x - r * .6, y + h * .62, z - r * .5, r * .85, c, 7, .85); blob(x - r * .1, y + h * .88, z + r * .2, r * .7, c); },
  lamp(x, z) { cyl(x, 0, z, .15, .15, .036, 0x333333, 11, 10); cyl(x, .03, z, .015, .015, 1.4, 0x333333, 11, 5); cyl(x, 1.4, z, .2, .13, .26, 0xffd9a0, 6, 12); },
  rug(x, z, w, d, c = pick(CLOTH)) { bx(x, .015, z, w, .017, d, c, 4); if (w > .8 && d > .8) bx(x, .02, z, w - .3, .02, d - .3, pick(CLOTH), 4); },
  art(x, z, r, w = 1.2, h = .9, y = 1.25) { at(x, y, z, r, () => { box(-w / 2 - .04, -.04, 0, w / 2 + .04, h + .04, .03, pick([0x222222, 0xf4efe4, 0xa9764a]), 3); box(-w / 2, 0, .02, w / 2, h, .045, RN() * 0xffffff | 0, 10, 0, 16); }); },
  tv(x, z, r, w = 1.5) { at(x, 0, z, r, () => { bx(0, 0, 0, w + .3, .42, .4, pick(WOOD), 3, 1); bx(0, .42, -.12, .3, .1, .12, 0x15171a, 11); bx(0, .5, -.12, w, .82, .04, 0x15171a, 11); box(-w / 2 + .03, .53, -.11, w / 2 - .03, 1.29, -.085, 0x5a9fc0, 9, 0, 16); }); },
  rack(x, z, r) { at(x, 0, z, r, () => { bx(0, 0, 0, .7, 2.2, .9, 0x23282e, 11, 1); box(-.3, .1, .44, .3, 2.1, .465, pick([0x3fc4b0, 0x57a6e0, 0xe8a24c]), 9, 0, 16); box(-.3, .1, -.465, .3, 2.1, -.44, 0x3fc4b0, 9, 0, 32); }); },
  /** Farm rack. With `crop`, the fruit on it is picked and grows back. */
  hydro(x, z, r, w = 3, crop = 0) { if (crop && SPOTS) SPOTS.hy = (SPOTS.hy || 0) + 1; at(x, 0, z, r, () => { for (const s of [-1, 1]) for (const d of [-.3, .3]) bx(s * w / 2, 0, d, .05, 2.55, .05, 0xdfe3e4, 11); bx(0, 2.51, 0, w + .05, .04, .12, 0xdfe3e4, 11); for (const s of [-1, 1]) bx(s * w / 2, 2.51, 0, .05, .04, .65, 0xdfe3e4, 11); const c = pick(LEAF); for (let l = 0; l < 3; l++) { const y = .3 + l * .75; bx(0, y, 0, w, .12, .66, 0xf7f5ef, 0); { const u = l < 2 ? y + .75 : 2.51; bx(0, u - .05, 0, w - .1, .05, .16, 0xdfe3e4, 11); box(-w / 2 + .1, u - .08, -.05, w / 2 - .1, u - .05, .05, 0xffa8dc, 6); } for (let q = -w / 2 + .2; q < w / 2; q += .42) { blob(q, y + .2, 0, .2, chance(.12) && !crop ? 0xb5432e : c, 7, .8); if (crop) good(q, y + .25, .17, 'plant'); } } solid(-w / 2, 0, -.35, w / 2, 2.4, .35); }); },
  bench(x, z, r, w = 2.6, who = .4) { at(x, 0, z, r, () => { bx(0, 0, 0, w, .86, .8, 0xe9edee, 1, 1); bx(0, .86, 0, w + .06, .05, .86, 0x3a4a52, 5); for (let q = -w / 2 + .3; q < w / 2; q += .5) { const k = RN(); if (k < .3) cyl(q, .91, -.1, .07, .03, .22, pick([0x4fc3c9, 0xe9b04c, 0xd98ab0]), 6, 8); else if (k < .55) { bx(q, .91, -.1, .28, .34, .26, 0xf7f7f4); box(q - .1, 1.05, .02, q + .1, 1.2, .045, 0x4fc3c9, 9, 0, 16); } else if (k < .75) { cyl(q, .91, 0, .09, .09, .04, 0x333333, 11, 8); cyl(q, .95, -.05, .025, .025, .28, 0xdddddd, 11, 6); bx(q, 1.15, .02, .06, .16, .1, 0x333333); } } spotIf(who, 0, 0, .75, 2, 'lab'); }); },
  treadmill(x, z, r) { at(x, 0, z, r, () => { bx(0, 0, 0, .8, .18, 1.8, 0x2a2e33, 11, 1); bx(0, .18, .1, .5, .01, 1.5, 0x111111); for (const s of [-1, 1]) bx(s * .36, .18, .75, .05, 1.1, .05, 0xdfe3e4, 11); bx(0, 1.2, .75, .8, .3, .06, 0x2a2e33); box(-.25, 1.24, .705, .25, 1.46, .73, 0x4fc3c9, 9, 0, 32); }); },
  weights(x, z, r) { at(x, 0, z, r, () => { bx(0, 0, 0, 2.2, .9, .4, 0x3a4048, 11, 1); for (let i = 0; i < 6; i++) for (const s of [-1, 1]) bx(-.9 + i * .36 + s * .08, .9, 0, .07, .2, .2, pick([0xe8553a, 0x222222, 0xe0b04c])); }); },
  arcade(x, z, r) { at(x, 0, z, r, () => { const c = pick(CLOTH); bx(0, 0, 0, .75, 1.95, .7, c, 0, 1); bx(0, .9, .42, .73, .1, .3, 0x222222); box(-.3, 1.1, .34, .3, 1.6, .365, pick([0xe85a8a, 0x57a6e0, 0x86c98a, 0xe9b04c]), 9, 0, 16); box(-.34, 1.68, .35, .34, 1.9, .36, pick([0xffd27a, 0xff8f7a, 0x8fe0e8]), 6); spotIf(.35, 0, 0, .85, 2, 'play'); }); },
  stall(x, z, r, w = 2.4) { at(x, 0, z, r, () => { const c = pick(CLOTH); bx(0, 0, 0, w, .85, .9, pick(WOOD), 3, 1); for (let a = -w / 2 + .25; a < w / 2 - .1; a += .42) for (const b of [-.22, .2]) { bx(a, .85, b, .36, .08, .36, 0xc79a68, 3); const f = pick([0xe8553a, 0xffa53d, 0xe0c23c, 0x7ab046, 0x8c4a7a]); for (let i = 0; i < 3; i++) good(a - .08 + i * .08, .965, b + (i % 2 - .5) * .12, 'show', f); } for (const s of [-1, 1]) for (const d of [-1, 1]) bx(s * w / 2, 0, d * .5, .05, 2.5, .05, 0xf4efe4, 11); for (let i = 0; i < 8; i++) box(-w / 2 - .1 + (w + .2) * i / 8, 2.5, -.7, -w / 2 - .1 + (w + .2) * (i + 1) / 8, 2.56, .75, i & 1 ? 0xf7f3ea : c); for (let i = 0; i < 8; i++) box(-w / 2 - .1 + (w + .2) * i / 8, 2.33, .73, -w / 2 - .1 + (w + .2) * (i + 1) / 8, 2.5, .75, i & 1 ? 0xf7f3ea : c); spotIf(.7, 0, 0, -.8, 0, 'staff'); spotIf(.5, .3, 0, .95, 2, 'buy'); }); },
  /** Packing table of a farm: the harvest is brought to one end, the carriers load at the other. */
  pack(x, z) { at(x, 0, z, 0, () => { bx(0, .46, 0, 2.6, .06, .7, 0xc79a68, 3, 1); solid(-1.3, 0, -.35, 1.3, .5, .35); for (const s of [-1, 1]) bx(s * 1.2, 0, 0, .08, .46, .6, 0x3a4a52, 11); for (let l = 0; l < 2; l++) for (let i = 0; i < 4; i++) good(-.96 + i * .64, .52 + l * .32, 0, 'crate'); }); slot(x - .7, 0, z + .8, 2, 0, 'drop'); slot(x + .7, 0, z + .8, 2, 0, 'load'); },
  crate(x, z, s = .7, c = pick([0xc79a68, 0x2f7f7c, 0xe07a50, 0xdfe3e4])) { bx(x, 0, z, s, s * .8, s, c, 1, 1); if (chance(.4)) bx(x + .04, s * .8, z, s * .7, s * .5, s * .7, pick([0xc79a68, 0xe0b04c]), 1, 1); },
  vending(x, z, r) { at(x, 0, z, r, () => { bx(0, 0, 0, 1, 2, .7, pick(CLOTH), 0, 1); box(-.42, .5, .34, .22, 1.85, .365, 0xe9b04c, 9, 0, 16); }); },
  seatBench(x, z, r, w = 1.8, c = 0xa9764a, who = .35) { at(x, 0, z, r, () => { bx(0, .4, 0, w, .06, .45, c, 3, 1); bx(0, .6, -.22, w, .3, .05, c, 3); for (const s of [-1, 1]) { bx(s * w * .4, 0, 0, .06, .4, .4, 0x444a50, 11); bx(s * w * .4, .4, -.23, .06, .44, .04, 0x444a50, 11); } const o = chance(who) ? RN() * 3 | 0 : -1; for (const i of [0, 1, 2]) { const p = (i - 1) * w * .31; if (i === o) RN(); seat(p, .46, 0, 0, 'bench'); } }); },
  model(x, z) { bx(x, 0, z, 1.3, .7, 1.3, 0xf4f1ea, 0, 1); const k = RN() * 4 | 0; T.y += .7; if (k === 0) { cyl(x, 0, z, .1, .12, .15, 0x3a4a52, 11, 10); cyl(x, .15, z, .18, .18, 1, 0xf7f7f4, 11, 12); cyl(x, 1.15, z, .18, .01, .4, 0xe8553a, 0, 12); for (let i = 0; i < 4; i++) at(x, 0, z, i, () => bx(.24, 0, 0, .2, .35, .03, 0xe8553a)); } else if (k === 1) { cyl(x, 0, z, .2, .06, .16, 0x3a4a52, 11, 12); blob(x, .55, z, .42, 0x3d86b5, 0); blob(x + .1, .6, z + .08, .36, 0x5fa35a, 0); } else if (k === 2) ringYZ(x, .6, z, .4, .1, .16, 0xf7f7f4, 11), cyl(x, 0, z, .05, .05, 1.02, 0xe0b04c, 11, 8); else { for (let i = 0; i < 9; i++) bx(x - .35 + (i % 3) * .35, 0, z - .35 + (i / 3 | 0) * .35, .26, .2 + RN() * .9, .26, pick([0xefe3cf, 0xe07a50, 0x9cc4c0])); } T.y -= .7; },
};
{ const NAMES = { cafe: 'café table', round: 'round table', books: 'bookshelf', art: 'picture', tv: 'television', rack: 'server rack', hydro: 'grow rack', bench: 'workbench', stall: 'market stall', pack: 'packing table', vending: 'vending machine', seatBench: 'bench', model: 'display model', weights: 'weight rack', arcade: 'arcade machine', kitchen: 'kitchen units', plant: 'potted plant', lamp: 'floor lamp' }; for (const k in F) { const f = named(NAMES[k] || k, F[k]); F[k] = k in SLIDE || k in LOOSE || k === 'rug' ? softly2(k, f) : f; } }
const grid = (x0, x1, z0, z1, dx, dz, fn) => { const nx = Math.floor((x1 - x0) / dx + .01), nz = Math.floor((z1 - z0) / dz + .01); for (let i = 0; i < nx; i++) for (let j = 0; j < nz; j++) fn(x0 + (x1 - x0) * (i + .5) / nx, z0 + (z1 - z0) * (j + .5) / nz, i, j); };
/** Public floors: [label, floor colour, floor material, light]; public.js says what stands on them. Farms and works are filled zone by zone by the last entry. */
const PUBLIC = {
  lobby: ['Lobby', 0xd8cdb8, 5, 0xffe6c4],
  cafe: ['Café', 0xc79a68, 3, 0xffd9a8],
  market: ['Market hall', 0xb9a58c, 2, 0xffe2b6],
  library: ['Library', 0x8a5a38, 3, 0xffdcae],
  gallery: ['Gallery', 0xe9e4da, 5, 0xfff4e6],
  gym: ['Gym', 0x39424c, 4, 0xf0f6ff],
  arcade: ['Arcade', 0x4a2f4f, 4, 0xffb0d0],
  farm: ['Hydroponic farm', 0xdfe3e4, 5, 0xffe9f6],
  garden: ['Winter garden', 0xb9a58c, 2, 0xfff2d2],
  pool: ['Baths', 0xbfdedb, 5, 0xe8fbff],
  works: ['Air and water', 0x8b959a, 11, 0xffe4bd],
  cinema: ['Picture house', 0x5a2430, 4, 0xff9a80],
};
/** Private floors: [floor label, room word, wall colour choices, floor colour, floor material, light] */
const PRIVATE = {
  flat: ['Homes', 'flat', [0xf3ead9, 0xe8d3c2, 0xd8e2d6, 0xeadfb8, 0xd6e0e4], 0xb5854f, 3, 0xffe0b8],
  shared: ['Shared homes', 'home', [0xf3ead9, 0xd8e2d6, 0xe8d3c2, 0xd6e0e4], 0xb5854f, 3, 0xffe0b8],
  hotel: ['Guest rooms', 'room', [0xe8d3c2, 0xcfdedb], 0x8c4a4a, 4, 0xffd8a8],
  office: ['Offices', 'office', [0xf1eee6, 0xdfe7e6], 0x7f8a8f, 4, 0xfff2de],
  lab: ['Laboratories', 'lab', [0xf1f4f4, 0xdceaea], 0xe6ebec, 5, 0xf0f7ff],
  clinic: ['Clinic', 'ward', [0xe9f1ee], 0xcfe0da, 5, 0xfbfaf2],
  school: ['School', 'class', [0xf3e3b5, 0xd5e4d2], 0xc79a68, 3, 0xfff0d6],
  studio: ['Studios', 'studio', [0xf4efe4, 0xe3c7b8], 0x9a9184, 2, 0xffeccf],
  shops: ['Shops', 'shop', [0xe8d3c2, 0xd8e2d6, 0xeadfb8, 0xd6e0e4, 0xe3c7b8], 0xc79a68, 3, 0xffd9a0],
  store: ['Stores and plant', 'bay', [0xb9bcb8, 0xaeb7b5], 0x6d7478, 11, 0xffe4bd],
};
/** A shop behind the counter and before it. The counter stands far enough back for a few people to wait. */
function shopRoom(u) {
  const { x0, x1, z0, dx, trade } = u, w = x1 - x0, d = u.z1 - z0, stock = d > 6.4 && !u.poly ? u.z1 - 2.4 : 0, z1 = stock ? stock - .05 : u.z1, c = WARES[trade], keep = R, nest = NEST;
  const goods = (o, door) => { shelvesIn(o, 3, { far: door }); many(3, () => o.corner(.75, (x, z) => F.crate(x, z), { far: door })); };
  const o = stock ? new Fit(x0, z0, x1, z1).walls().door(dx, z0, 0, 1.1, 1.85) : mainOf(u);
  if (u.back) backIn(u, goods); if (stock && u.back) o.door(u.back.at - u.back.s * .05, u.back.c, u.back.s > 0 ? 3 : 1, 1, .9);
  o.W = o.W.filter(q => q.r); o.body.push([x0, z0, dx - .7, z0 + .3], [dx + .7, z0, x1, z0 + .3]); // the shop window and its ledge
  // the counter stands across the back with its lower end towards the door, whoever sells behind it
  const W = Math.min(2.2, w - 1), z = Math.min(z1 - 1.75, z0 + 4), x = clamp(dx, x0 + W / 2 + .1, x1 - W / 2 - .85), low = Math.min(.8, W * .4), col = pick(CLOTH);
  F.counter(x - low / 2, z, 0, W - low, col); at(x + W / 2 - low / 2, 0, z, 0, () => { box(-low / 2 + .06, .7, -.3, low / 2, .75, .36, 0xf4efe4, 5, 1); box(-low / 2 + .06, 0, .1, low / 2, .7, .27, col, 1, 1); });
  o.body.push([x - W / 2 - .05, z - .36, x + W / 2, z + .36]); o.free.push([x - W / 2, z - 1.1, x + W / 2, z - .36], [x - W / 2, z + .36, x + W / 2 + .8, z + .95]); o.goals.push([x, z - .75], [x, z + .7]);
  at(x, 0, z, 2, () => { spot(0, 0, .65, 2, 'staff'); }); slot(x, 0, z - .75, 0, 0, 'buy'); const M9 = W - low - .3, m = x - low / 2;
  if (c) for (let i = 0; i < 12; i++) good(m - M9 / 2 + (i % 6) * M9 / 5.5, 1.09, z - .08 + (i / 6 | 0) * .14, 'show', c[1]); else { for (let i = 0; i < 6; i++) good(m + [-.4, -.12, .16][i % 3] * M9, 1.09, z + [-.12, .18][i / 3 | 0], 'thing', i); for (let i = 0; i < 2; i++) good(m + .44 * M9, 1.09, z + [-.12, .18][i], 'worn', i); }
  if (stock) { // what is not on the shelves yet is behind the wall
    const c9 = [x1 - .75, x0 + .75].sort((a, b) => Math.abs(b - x) - Math.abs(a - x))[0]; wallsOf(u, () => partX(x0 - (u.ends[0] ? 0 : .05), x1 + (u.ends[1] ? 0 : .05), stock, [{ c: c9, w: .9 }], u.wall)); o.door(c9, z1, 2, 1, .8); NEST = 1; roomIn(u, x0, stock + .05, x1, u.z1, 0x9a9184, 2, u.li, .7, true); const q = roomsIn(u, x0, stock + .05, x1, u.z1, true, '').door(c9, stock + .05, 0, 1, .9); for (const v of u.outs) q.door(v, u.z1, 2, 2, .8); goods(q, [c9, stock]); q.put(1.84, .66, .7, stood(0, (a, b, r) => F.pantry(a, b, r)), { tall: 1 }); R = keep; NEST = nest;
  }
  o.put(Math.min(2.4, w - .6) + .06, .54, .1, stood(.265, (a, b, r) => F.shelf(a, b, r, Math.min(2.4, w - .6), 2)), { near: [x, z1], r: '2', tall: stock ? 1 : 0 }); shelvesIn(o, w > 6 ? 4 : 3, { near: [dx, z0 + 2] });
  many(w > 9 ? 3 : 2, () => o.island(1.5, 1, .75, (a, b, r) => at(a, 0, b, r, () => { F.table(0, 0, 1.46, .96, pick(WOOD), .8); for (let i = 0; i < 6; i++) bx(-.5 + (i % 3) * .5, .8, i < 3 ? -.22 : .22, .3, .08 + RN() * .2, .28, pick(CLOTH), RN() < .5 ? 4 : 0); }), { near: [x < (x0 + x1) / 2 ? x1 : x0, z0 + 2] }));
  o.corner(.75, (a, b) => F.crate(a, b), { near: [dx, z0] }); o.corner(.5, (a, b) => F.plant(a, b, 1.2), { near: [dx, z0] });
}
/** Furnish a unit: x0..x1 along the corridor, z0 (corridor) .. z1 (window). dx = door x. */
function furnish(type, u) {
  if (type === 'shops') return shopRoom(u);
  if (type === 'shared' && u.share) return sharedHome(u);
  if (['flat', 'shared', 'hotel'].includes(type)) return dwell(u, type === 'hotel');
  workplace(type, u);
}
