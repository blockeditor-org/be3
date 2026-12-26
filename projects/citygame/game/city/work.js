// Rooms people work in: offices, laboratories, studios, clinics, classes and stores. Each has its small rooms along one side, the
// toilet at the corridor and a room with a purpose at the windows, and the rest is laid out for the work itself.
Object.assign(F, {
  /** Desks face to face with a screen of felt between them, n on each side. */
  pod(x, z, r, n = 2) { at(x, 0, z, r, () => { for (let i = 0; i < n; i++) { const q = (i - (n - 1) / 2) * 1.52; F.desk(q, .38, 0); F.desk(q, -.38, 2); } box(-n * .76, .5, -.02, n * .76, 1.3, .02, pick(CLOTH), 4); }); },
  /** A counter with a low part for whoever sits, and somebody behind it. */
  reception(x, z, r, w = 2.2, k = 'staff') { at(x, 0, z, r, () => { const c = pick(CLOTH), m = w / 2 - .85; box(-w / 2, 0, -.3, m, 1.02, .25, c, 1, 1); box(-w / 2 - .04, 1.02, -.34, m, 1.07, .32, 0xf4efe4, 5); box(m, .7, -.3, w / 2, .75, .32, 0xf4efe4, 5); box(m, 0, -.3, w / 2, .7, -.1, c, 1, 1); box(-w / 2, .02, .251, m, .06, .26, 0xffd9a0, 6); bx(-w / 4, 1.07, -.1, .34, .24, .03, 0x20242a); if (k) spot(-.1, 0, -.75, 0, k); }); },
  /** Chairs in a row against a wall, for waiting. */
  waiting(x, z, r, n = 3) { at(x, 0, z, r, () => { const c = pick(CLOTH); for (let i = 0; i < n; i++) F.chair((i - (n - 1) / 2) * .56, .28, 0, c); }); },
  /** A table for a meeting, chairs all round. */
  meeting(x, z, r, n = 6) { at(x, 0, z, r, () => { const k = n >> 1, w = k * .7 + .2, c = pick(CLOTH); F.table(0, 0, w, 1); for (let i = 0; i < k; i++) for (const s of [-1, 1]) F.chair((i - (k - 1) / 2) * .7, s * .72, s > 0 ? 2 : 0, c, .3); }); },
  /** Coffee, cups and a fridge for the people who work here. */
  pantry(x, z, r, w = 1.8) { at(x, 0, z, r, () => { const c = pick(FRONT9); box(-w / 2, 0, .02, w / 2, .88, .58, c, 0, 1, 19); box(-w / 2, .88, 0, w / 2, .93, .61, 0xf7f5ef, 5, 0, 31); box(-w / 2, 1.45, 0, w / 2, 2.05, .32, c); bx(-w / 2 + .3, .93, .28, .3, .36, .34, 0x2a2e33, 11); bx(w / 2 - .45, .925, .3, .44, .012, .34, 0x9aa3a8, 11); bx(w / 2 - .45, .93, .1, .03, .24, .03, 0xcccccc, 11); for (let i = 0; i < 3; i++) cyl(-w / 2 + .62 + i * .12, .93, .3, .035, .045, .09, pick(CLOTH), 0, 7);  usedAt(0, .98, 'brew'); }); },
  copier(x, z, r) { at(x, 0, z, r, () => { box(-.35, 0, .02, .35, .95, .62, 0xdfe3e4, 0, 1); box(-.37, .97, .04, .37, 1.1, .6, 0x3a4048, 0); box(-.33, .95, .06, .33, .97, .58, 0x15171a, 0); box(-.3, .2, .62, .3, .22, .626, 0x333333, 0); box(-.3, .5, .62, .3, .52, .626, 0x333333, 0); box(.1, 1.1, .4, .32, 1.12, .56, 0x4fc3c9, 9, 0, 4);  usedAt(0, 1, 'copy'); }); },
  /** Written on this morning. */
  whiteboard(x, z, r, w = 1.8, dark = 0) { at(x, .95, z, r, () => { box(-w / 2 - .03, -.03, 0, w / 2 + .03, 1.13, .025, dark ? 0x8a5a38 : 0xb9c0c4, dark ? 3 : 11); box(-w / 2, 0, .02, w / 2, 1.1, .032, dark ? 0x2d4f42 : 0xf7f9f9, 0); for (let i = 0; i < 4; i++) { const y = .92 - i * .2, l = .3 + RN() * (w * .5 - .3); box(-w / 2 + .12, y, .03, -w / 2 + .12 + l, y + .03, .036, dark ? 0xe8e6da : pick([0x2b5a7c, 0xb5432e, 0x3a4a52]), 0); } box(w / 2 - .7, .3, .03, w / 2 - .2, .33, .036, dark ? 0xe8e6da : 0xb5432e, 0); box(w / 2 - .7, .3, .03, w / 2 - .67, .8, .036, dark ? 0xe8e6da : 0xb5432e, 0); box(-w / 2, -.06, .02, w / 2, -.03, .1, 0xb9c0c4, 11);  T.y -= .95; usedAt(w * .2, .52, 'board'); T.y += .95; }); },
  /** Glass front, an extractor above: what smells or smokes is done in here. */
  fumes(x, z, r, w = 1.5) { at(x, 0, z, r, () => { box(-w / 2, 0, 0, w / 2, .9, .75, 0xe9edee, 1, 1); box(-w / 2, .9, 0, w / 2, .95, .8, 0x3a4a52, 5); for (const s of [-1, 1]) box(s * w / 2 - (s > 0 ? .05 : 0), .95, 0, s * w / 2 + (s > 0 ? 0 : .05), 2.2, .75, 0xe9edee, 1); box(-w / 2 + .05, .95, 0, w / 2 - .05, 2.2, .03, 0xc4d2d4, 5); box(-w / 2, 2.2, 0, w / 2, 2.4, .75, 0xe9edee, 1); bx(0, 2.4, .35, .4, 1.15 - NEST * .1, .4, 0xb9c0c4, 11); box(-w / 2 + .05, 1.6, .7, w / 2 - .05, 2.2, .72, 0xa9d5d3, 5); box(-w / 2 + .1, 2.17, .1, w / 2 - .1, 2.2, .3, 0xffffff, 6); cyl(-.3, .95, .35, .1, .04, .22, 0xe9b04c, 6, 8); cyl(.15, .95, .35, .09, .09, .04, 0x333333, 11, 8); cyl(.15, .99, .35, .06, .05, .2, 0x4fc3c9, 6, 8); spot(0, 0, 1.1, 2, 'lab'); }); },
  easel(x, z, r) { at(x, 0, z, r, () => { for (const s of [-1, 1]) beam([s * .35, 0, .1], [s * .12, 1.9, -.05], .04, .04, 0xa9764a, 3); beam([0, 0, -.45], [0, 1.7, -.08], .04, .04, 0xa9764a, 3); box(-.45, .78, .06, .45, .82, .16, 0xa9764a, 3); box(-.5, .82, .07, .5, 1.6, .1, 0xf4efe4, 0); box(-.46, .86, .1, .46, 1.56, .106, RN() * 0xffffff | 0, 10, 0, 16); solid(-.5, 0, -.4, .5, 1.8, .15); spot(0, 0, .85, 2, 'make'); }); },
  /** A big table to work at from both sides, with what is being made on it. */
  worktable(x, z, r, w = 2.4) { at(x, 0, z, r, () => { F.table(0, 0, w, 1.1, pick(WOOD), .86); box(-w / 2 + .1, .2, -.45, w / 2 - .1, .24, .45, 0xa9764a, 3); for (let i = 0; i < 4; i++) { const q = -w / 2 + .35 + i * (w - .7) / 3; RN() < .5 ? bx(q, .86, (i & 1 ? .2 : -.2), .34, .08 + RN() * .3, .28, pick(CLOTH), 0) : cyl(q, .86, i & 1 ? -.2 : .2, .07, .06, .16, pick(CLOTH), 0, 8); } for (let n = w < 2 ? 1 : 2, i = 0; i <= n; i++) bx(-w / 2 + .5 + i * (w - 1) / n, .24, 0, .45, .3, .5, 0xc79a68, 1); spot(-w / 4, 0, .95, 2, 'make'); spot(w / 4, 0, -.95, 0, 'make'); }); },
  /** Bed with a monitor, a trolley and a curtain, its head to the wall. */
  sickbed(x, z, r) { at(x, 0, z, r, () => { F.bed(-.3, 1.1, 0, 1, 0x9cc4c0); bx(.62, 0, .3, .46, .7, .42, 0xffffff, 0, 1); bx(.62, 1.2, .2, .4, .3, .06, 0x222222); box(.44, 1.23, .23, .8, 1.47, .245, 0x4fc3c9, 9, 0, 16); cyl(.62, .7, .2, .02, .02, .5, 0xcccccc, 11, 5); box(1, .3, .05, 1.03, 2.1, 1.9, 0xbfe0da, 4, 1); for (const q of [.1, 1.86]) bx(1.015, 0, q, .04, 2.14, .04, 0xdfe3e4, 11); slot(.5, 0, 1.1, 3, 0, 'nurse'); }); },
  /** Low table for two pupils. */
  pupils(x, z, r) { at(x, 0, z, r, () => { F.table(0, 0, 1.2, .5, 0xc79a68, .66); const c = pick(CLOTH); for (const s of [-1, 1]) { F.chair(s * .3, .48, 2, c, .55); bx(s * .3, .66, 0, .22, .02, .3, 0xf7f5ef, 0); } }); },
  /** Coats and bags at the height of a child. */
  pegs(x, z, r, w = 1.8) { at(x, 0, z, r, () => { box(-w / 2, 1.15, 0, w / 2, 1.25, .03, 0xa9764a, 3); box(-w / 2, .3, .02, w / 2, .35, .34, 0xa9764a, 3, 1); for (const s of [-1, 0, 1]) box(s * (w / 2 - .03) - .02, 0, .04, s * (w / 2 - .03) + .02, .3, .32, 0xa9764a, 3); for (let q = -w / 2 + .15; q < w / 2 - .1; q += .3) box(q - .008, 1.17, .02, q + .008, 1.21, .1, 0x3a4a52, 11); usedAt(0, .72, 'peg'); moving(0, 0, 0, 'pegs', w); }); },
  tank(x, z) { cyl(x, 0, z, .62, .62, 2.1, 0xdfe3e4, 11, 14, 1); cyl(x, 2.1, z, .62, .2, .3, 0xe0b04c, 11, 14); cyl(x, 2.4, z, .07, .07, 1.15 - NEST * .1, 0xe07a50, 11, 7); },
});
for (const [k, n] of Object.entries({ pod: 'desks', reception: 'reception desk', waiting: 'waiting chairs', meeting: 'meeting table', pantry: 'coffee corner', copier: 'copier', whiteboard: 'board', fumes: 'fume cupboard', easel: 'easel', worktable: 'worktable', sickbed: 'sickbed', pupils: 'school desk', pegs: 'coat pegs', tank: 'tank' })) F[k] = named(n, F[k]);
/** A room walled off along side s (-1 or 1) of another, w wide, from za to zb, or to the windows without zb. Its door is at c in the
 * wall towards the rest. make(o, door) furnishes it. Returns the child, or nothing when there is no room for it. */
function chamber(u, o, { s, w, za = u.z0, zb = 0, c, fc = u.fc, fm = u.fm, li = u.li, wide = .9 }, make) {
  const poly = u.poly && u.ends[s < 0 ? 0 : 1], edge = s < 0 ? u.x0 : u.x1, wx9 = edge - s * w, a = s < 0 ? poly && !zb ? -99 : u.x0 : wx9 + .05, b = s < 0 ? wx9 - .05 : poly && !zb ? 99 : u.x1, end = zb || u.deep(wx9), z0 = za > u.z0 ? za + .05 : za, keep = R, nest = NEST;
  o.block(...(s < 0 ? [edge - .3, za > u.z0 ? za : za - .3, wx9, zb || 99] : [wx9, za > u.z0 ? za : za - .3, edge + .3, zb || 99])); if (poly) o.body.push(s < 0 ? [-99, za, wx9, zb || 99] : [wx9, za, 99, zb || 99]);
  const far = poly && s < 0 ? (() => { let x = u.x0; while (sdPoly(u.A, x - .05, za) < .08 && x > -40) x -= .05; return x; })() : poly ? (() => { let x = u.x1; while (sdPoly(u.A, x + .05, za) < .08 && x < 40) x += .05; return x; })() : edge;
  wallsOf(u, () => { partZ(za, zb || end + (u.poly ? .08 : 0), wx9, [{ c, w: wide }], u.wall); if (za > u.z0) partX(Math.min(far, wx9 + s * .05), Math.max(far, wx9 + s * .05), za, [], u.wall); if (zb && zb < u.z1 - .1) { let e = edge; if (poly) while (sdPoly(u.A, e + s * .05, zb) < .08 && Math.abs(e) < 40) e += s * .05; partX(Math.min(e, wx9 + s * .05), Math.max(e, wx9 + s * .05), zb, [], u.wall); } if (poly && zb) partZ(za, zb, edge, [], u.wall); });
  const e = poly && zb ? .05 : 0, x0 = s < 0 ? a + e : a, x1 = s > 0 ? b - e : b, z1 = zb ? zb - .05 : u.z1; roomIn(u, x0, z0, x1, z1, fc, fm, li, .95, !zb); const q = roomsIn(u, x0, z0, x1, z1, !zb, u.poly || u.giant ? '' : (u.ends[0] && s < 0 ? '1' : '') + (u.ends[1] && s > 0 ? '3' : '')), door = [wx9 + s * .05, c, s < 0 ? 3 : 1]; q.door(...door, wide + .1, .9); for (const x of u.outs) if (!zb && x > x0 && x < x1) q.door(x, u.deep(x), 2, 2, .8);
  make(q, door); R = keep; NEST = nest; o.door(wx9 - s * .05, c, s < 0 ? 1 : 3, wide + .1, .9); return q;
}
/** A toilet anybody can turn a wheelchair in, or a smaller one. */
const looIn = (q, door) => { q.gap = .15; q.put(.62, .72, .7, BATH9[0][3], { far: door, side: q.x1 - q.x0 > 1.9 ? .6 : 0 }) || q.put(.62, .72, .45, BATH9[0][3], { far: door }); q.put(.68, .54, .45, BATH9[1][3], { far: door }) || q.put(.44, .32, .4, stood(0, (x, z, r) => F.handBasin(x, z, r)), {}); };
/** Put as many as fit, up to n: fn() puts one and tells whether it did. */
const many = (n, fn) => { let k = 0; while (k < n && fn(k)) k++; return k; };
/** The same with a pause after each, for whoever furnishes a storey a bit at a time. */
function* manyBits(n, fn) { let k = 0; while (k < n && fn(k)) { k++; yield; } return k; }
const runOf = (o, kind, d, opt = {}) => [2.6, 2, 1.4, 1].some(w => o.put(w + .06, d, .7, kind(w), { tall: 1, ...opt }));
const shelvesIn = (o, n, opt) => many(n, () => runOf(o, w => stood(.265, (x, z, r) => F.shelf(x, z, r, w, 2)), .54, opt)), booksIn = (o, n, opt) => many(n, () => runOf(o, w => stood(.175, (x, z, r) => F.books(x, z, r, w, 2)), .36, opt));
const boardIn = (o, w, opt, dark = 0) => o.put(w + .1, .08, .4, stood(-.02, (x, z, r) => F.whiteboard(x, z, r, w, dark)), { tall: 1, ...opt });
/** Which side the small rooms lie on, and how wide they are: up to a pier between the windows. */
function sideRooms(u, want, main) {
  const w = u.x1 - u.x0, s = !u.r && u.xb === -CW ? (u.back ? -1 : 1) : !u.r && u.xa === CR ? (u.back ? 1 : -1) : u.k < .5 ? -1 : 1, edge = s < 0 ? u.x0 : u.x1, C = u.cuts.filter(c => Math.abs(c - edge) > 2.1 && Math.abs(c - edge) < want + 1.3 && w - Math.abs(c - edge) > main && !u.outs.some(x => Math.abs(x - c) < 1.1) && !(u.balcony !== undefined && Math.abs(u.balcony - c) < .8)), c = nearCut(C, edge - s * want); return c > 1e8 ? null : { s, w: Math.abs(c - edge) };
}
/** How wide the small rooms are, and how much the main room keeps. */
const SIDE9 = { office: [3.4, 3.6], lab: [3, 3.6], clinic: [3.2, 3.4], school: [2.6, 5], studio: [2.6, 3.6], store: [2.8, 3.6] };
/** Everywhere somebody works. */
function workplace(type, u) {
  const { z0, z1 } = u, w = u.x1 - u.x0, d = z1 - z0, main = R, col = u.bare ? null : u.side, low = z0 + 1.95;
  const o = mainOf(u), door = [u.dx, z0], sun = [u.dx, z1], TILE = [TILE9[u.k * 40 & 3], 5];
  if (u.back) backIn(u, (q, dr) => WORK9[type].back(u, q, dr));
  if (u.bare) { bareIn(u, o); return; }
  if (col) { const top = d > 4.7 ? low : z0; if (top > z0) { chamber(u, o, { ...col, zb: low, c: low - .68, fc: TILE[0], fm: 5, li: 0xf2fbff, w: col.w }, looIn); } chamber(u, o, { ...col, za: top, c: top + .75 }, (q, dr) => WORK9[type].room(u, q, dr)); }
  R = main; o.doors = o.free.length; WORK9[type].main(u, o, door, sun, col); R = main;
}
const deskAt = (o, opt) => o.put(1.52, 1.24, .25, stood(.36, (x, z, r) => F.desk(x, z, r, .2)), opt), plantIn = (o, near) => o.corner(.5, (x, z) => F.plant(x, z, 1.2), { near });
const podsIn = (o, n) => many(n, () => [3, 2, 1].some(k => o.island(k * 1.52 + .04, 2.7, .45, (x, z, r) => F.pod(x, z, r, k), { r: '01' })));
const WORK9 = {
  office: {
    room: (u, q, dr) => { const n = Math.max(...[q.x1 - q.x0, q.z1 - q.z0]) > 3.6 ? 6 : 4; q.island((n >> 1) * .7 + .2, 2, .35, (x, z, r) => F.meeting(x, z, r, n)) || deskAt(q, {}); boardIn(q, 1.6, { near: dr }) || boardIn(q, 1.1, {}); plantIn(q, [q.x0, q.z1]); },
    back: (u, q, dr) => { deskAt(q, { far: dr }); booksIn(q, 1, { far: dr }); q.put(.6, .6, .1, stood(0, (x, z, r) => F.armchair(x, z, r)), {}); plantIn(q, [q.x0, q.z1]); },
    main: (u, o, door, sun, col) => { if (o.x1 - o.x0 > 6) o.put(2.2, .7, 1, (x, z, r) => F.reception(...turnedAt(x, z, r, 0, .38), r, 2.1), { near: door, tall: 1 }); podsIn(o, 4); if (!o.body.some(b => b[2] - b[0] > 2.4 && b[3] - b[1] > 1.4) || o.x1 - o.x0 < 6) many(4, () => deskAt(o, { far: door })); o.put(1.84, .66, .7, stood(0, (x, z, r) => F.pantry(x, z, r)), { tall: 1, near: door }); o.put(.76, .66, .6, stood(0, (x, z, r) => F.copier(x, z, r)), { near: door }); booksIn(o, 2, { mid: .3 }); o.put(1.9, .9, .6, stood(.46, (x, z, r) => F.sofa(x, z, r, 1.8, pick(CLOTH))), { near: door }); plantIn(o, sun); plantIn(o, door); },
  },
  lab: {
    room: (u, q, dr) => { many(3, () => q.put(.76, .96, .7, stood(.47, (x, z, r) => F.rack(x, z, r)), { tall: 1, far: dr })); deskAt(q, {}); },
    back: (u, q, dr) => { shelvesIn(q, 3, {}); q.corner(.75, (x, z) => F.crate(x, z), { far: dr }); },
    main: (u, o, door, sun) => { o.put(1.56, .82, .9, stood(0, (x, z, r) => F.fumes(x, z, r)), { tall: 1, far: door }); many(8, () => o.island(2.9, 1.75, .85, (x, z, r) => at(x, 0, z, r, () => { F.bench(0, .44, 0, 2.8); F.bench(0, -.44, 2, 2.8); }), { r: '01' }) || o.island(2.1, .9, .8, (x, z, r) => F.bench(x, z, r, 2))); if (o.body.length < 5) o.put(2, .9, .9, stood(.42, (x, z, r) => F.bench(x, z, r, 1.9)), {}); deskAt(o, { near: door }); shelvesIn(o, 2, { near: door }); o.put(.68, .54, .5, BATH9[1][3], { near: door, tall: 1 }); boardIn(o, 1.8, {}); plantIn(o, sun); },
  },
  studio: {
    room: (u, q, dr) => { shelvesIn(q, 3, { far: dr }); many(2, () => q.corner(.75, (x, z) => F.crate(x, z), { far: dr })); },
    back: (u, q, dr) => { q.put(1.9, .9, .6, stood(.46, (x, z, r) => F.sofa(x, z, r, 1.8, pick(CLOTH))), {}); q.put(1.84, .66, .7, stood(0, (x, z, r) => F.pantry(x, z, r)), { tall: 1 }); },
    main: (u, o, door, sun) => { const paint = u.k * 7 % 1 < .5; many(paint ? 1 : 3, () => o.island(2.5, 1.2, .95, (x, z, r) => F.worktable(x, z, r, 2.4)) || o.island(1.7, 1.2, .8, (x, z, r) => F.worktable(x, z, r, 1.6))); if (paint) many(4, () => o.put(1.1, 1, .8, stood(.5, (x, z, r) => F.easel(x, z, r)), { near: sun })); shelvesIn(o, 2, { mid: .4 }); o.put(1.84, .66, .7, stood(0, (x, z, r) => F.pantry(x, z, r)), { tall: 1, near: door }); deskAt(o, { near: door }); o.put(1.36, 1.36, .3, (x, z, r) => F.model(...turnedAt(x, z, r, 0, .68)), { far: door }); many(2, () => o.put(1.3, .06, .2, stood(-.02, (x, z, r) => F.art(x, z, r, 1.2, .9)), { tall: 1 })); plantIn(o, sun); },
  },
  clinic: {
    room: (u, q, dr) => { q.put(2.1, 2.2, .1, (x, z, r) => F.sickbed(x, z, r), { far: dr }) || q.put(1.14, 2.14, .5, (x, z, r) => F.bed(...turnedAt(x, z, r, 0, 1.1), r, 1, 0x9cc4c0), { far: dr }); deskAt(q, { near: dr }); q.put(.68, .54, .5, BATH9[1][3], { tall: 1 }); q.put(1.04, .54, .4, stood(.265, (x, z, r) => F.shelf(x, z, r, 1, 2)), { tall: 1 }); },
    back: (u, q, dr) => WORK9.clinic.room(u, q, dr),
    main: (u, o, door, sun) => { o.put(2.2, 1.45, .9, (x, z, r) => F.reception(...turnedAt(x, z, r, 0, 1.1), r, 2.1), { near: door, tall: 1 }) || o.island(2.2, 1.7, .7, (x, z, r) => F.reception(...turnedAt(x, z, r, 0, .4), r, 2.1), { near: door }); many(4, () => o.put(2.1, 2.2, .3, (x, z, r) => F.sickbed(x, z, r), { near: sun, far: door })); many(2, () => o.put(1.72, .54, .7, stood(0, (x, z, r) => F.waiting(x, z, r, 3)), { near: door })); o.put(.68, .54, .5, BATH9[1][3], { tall: 1 }); shelvesIn(o, 1, {}); plantIn(o, door); },
  },
  school: {
    room: (u, q, dr) => { booksIn(q, 2, { far: dr }); q.put(1.9, .9, .6, stood(.46, (x, z, r) => F.sofa(x, z, r, 1.8, pick(CLOTH))), {}); q.island(1.2, 1.2, .3, (x, z) => { F.rug(x, z, 1.6, 1.6); F.round(x, z, .35, 0xe0b04c, .4); }); },
    back: (u, q, dr) => { deskAt(q, { far: dr }); booksIn(q, 1, {}); shelvesIn(q, 1, {}); },
    main: (u, o, door, sun, col) => { // the board on the wall away from the door, the teacher before it, and rows of desks
      const s = col ? -col.s : u.dx > (o.x0 + o.x1) / 2 ? -1 : 1, wide = o.x1 - o.x0 > 4.4, W = o.W.filter(w => !w.win && w.r === (s < 0 ? 1 : 3) && w.b - w.a > 2.4).sort((a, b) => b.b - b.a - a.b + a.a)[0], got = (W && o.put(2.5, .08, 1.9, stood(-.02, (x, z, r) => F.whiteboard(x, z, r, 2.4, 1)), { r: String(W.r), tall: 1 })) || boardIn(o, 2, { far: door }, 1) || boardIn(o, 1.2, {}, 1); if (!got) return; const [bx9, bz, r] = got, q = (a, b) => turnedAt(bx9, bz, r, a, b);
      { const [x, z] = q(0, 0), a = turned(bx9, bz, r, -.8, .95, .8, 1.5); o.free = o.free.filter((_, i) => i < o.doors); if (o.ok(a) && !meets9(a, o.free) && !meets9(a, o.body)) { o.body.push(a); at(x, 0, z, r, () => { F.table(0, 1.22, 1.4, .5); spot(0, 0, .6, 0, 'teach'); }); } o.free.push(turned(bx9, bz, r, -1, .05, 1, .95)); }
      for (let v = 2.4; v < 14; v += 1.3) for (const n of [0, 1, -1, 2, -2, 3, -3]) { const a = turned(bx9, bz, r, n * 1.75 - .62, v - .28, n * 1.75 + .62, v + .75); if (o.ok(a) && !meets9(a, o.free) && !meets9(a, o.body) && o.open(a, [])) { o.body.push(a); const [x, z] = q(n * 1.75, v); o.make((X, Z) => F.pupils(X, Z, r), x, z, r); } }
      many(2, () => o.put(1.84, .4, .5, stood(0, (x, z, r2) => F.pegs(x, z, r2, 1.8)), { near: door, tall: 1 })); booksIn(o, 2, {}); o.put(1.34, .44, .5, stood(0, (x, z, r2) => F.sideboard(x, z, r2, 1.3)), {}); many(2, () => o.put(1.3, .06, .2, stood(-.02, (x, z, r2) => F.art(x, z, r2, 1.2, .9)), { tall: 1 })); plantIn(o, sun); },
  },
  store: {
    room: (u, q, dr) => { many(2, () => q.put(.76, .96, .7, stood(.47, (x, z, r) => F.rack(x, z, r)), { tall: 1, far: dr })); deskAt(q, {}); },
    back: (u, q, dr) => { shelvesIn(q, 3, {}); },
    main: (u, o, door, sun) => { const plant = u.k * 13 % 1 < .35; if (plant) many(3, () => o.corner(1.5, (x, z) => F.tank(x, z), { far: door })); many(8, () => o.island(2.06, 1.1, .9, (x, z, r) => at(x, 0, z, r, () => { F.shelf(0, .27, 0, 2, 2); F.shelf(0, -.27, 2, 2, 2); slot(.1, 0, .95, 2, 0, 'stock'); }), { r: '10' })); shelvesIn(o, 8, {}); many(4, () => o.corner(.95, (x, z) => F.crate(x, z, .9), {})); many(3, () => o.corner(.72, (x, z) => F.crate(x, z, .68), {})); o.put(2, .9, .9, stood(.42, (x, z, r) => F.bench(x, z, r, 1.9)), { near: door }); if (o.x1 - o.x0 < 3.4) slot(u.dx, 0, u.z0 + 1.7, 2, 0, 'stock'); },
  },
};
