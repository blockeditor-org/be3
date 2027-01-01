// What stands in the street to show the way: finger posts, whose blades point where they lead, and slabs as tall as a person with
// a map of the surroundings. game/city/ways.js decides where they are needed and what is to be said there.
const BLADE = { h: .2, step: .235, low: 2.32 };
/** The blades for the ways that lead off from node n, for a post at x, z: [heading, chips, width, level]. Two may share a level if they point apart, and under a low ceiling names for the same way share a blade. */
function bladesOf(ways, n, x, z, room = 9) {
  // a chip marked `on` belongs to the one marked `pre` before it, and never stands on a blade without that
  const lay = wide => { const o = []; for (const q of ways) { const a = Math.atan2(n.x + Math.sin(q.a) * 9 - x, n.z + Math.cos(q.a) * 9 - z), fresh = () => { let k = 0; while (o.some(b => b[3] === k && angD(b[0], a) < 1.3)) k++; o.push(b = [a, [], .01, k]); }, put = (t, c, w) => { b[1].push([t, c, w]); b[2] += w + .05; }; let b = null, pre = null; for (const [t, c] of q.chips) { const w = chipW(t, BLADE.h * .84, c); if (c.pre) pre = [t, c, w]; if (!b || c.own || b[2] + w + .05 > (c.on ? Math.max(wide, 2) : wide)) { fresh(); if (c.on) put(...pre); } put(t, c, w); } } return o; };
  for (const wide of [0, 1.3, 1.9]) { const L = lay(wide); if (bladesHigh(L) <= room || wide === 1.9) return L; }
}
const bladesHigh = L => (Math.max(...L.map(b => b[3])) + 1) * BLADE.step;
/** One blade round the origin: a plank with a pointed end, written on from both sides. */
function blade([a, N, w], y) {
  const { h } = BLADE, k = N.length > 1 ? 0x23282e : parseInt(N[0][1].bg.slice(1), 16), x0 = .05, x1 = x0 + w, e = h * .55, d = .018; at(0, y, 0, (a - HPI) / HPI, () => {
    box(x0, -h / 2, -d, x1, h / 2, d, k, 0, 0, 61); hex([[x1, -h / 2, -d], [x1 + e, -.004, -d], [x1, h / 2, -d], [x1 + e, .004, -d], [x1, -h / 2, d], [x1 + e, -.004, d], [x1, h / 2, d], [x1 + e, .004, d]], k, 0); box(-.05, -.05, -d - .006, x0 + .012, .05, d + .006, 0x3a4a52, 11);
    for (const s of [0, 2]) at(0, 0, 0, s, () => { let X = x0 + .03; for (const [t, c, e] of N) { chip(t, (s ? -1 : 1) * (X + e / 2), 0, d + .006, h * .84, c); X += e + .05; } }); });
}
/** A post with its blades, standing, or hung from a ceiling `up` metres above, or `arm` metres out from the wall behind it. */
function fingerPost(L, up = 0, arm = 0) {
  const y0 = BLADE.low, H = bladesHigh(L), st = 0x3a4a52; if (up) { cyl(0, y0 - .06, 0, .035, .035, up - y0 + .06, st, 11, 8); box(-.12, up - .03, -.12, .12, up + .01, .12, st, 11); }
  else if (arm) { cyl(0, y0 - .06, 0, .035, .035, H + .16, st, 11, 8); for (const y of [y0 - .03, y0 + H + .04]) box(-.02, y, -arm - .03, .02, y + .04, .02, st, 11); }
  else { cyl(0, 0, 0, .09, .07, .1, st, 11, 8); cyl(0, .1, 0, .045, .045, y0 + H + .02, st, 11, 8, 1); blob(0, y0 + H + .16, 0, .07, 0xe0b04c, 11); }
  for (const b of L) blade(b, y0 + (b[3] + .5) * BLADE.step);
}
/** The slab: what the place is called, a map with what is straight ahead at the top, and where the ways lead. From behind the same, turned round; `flat` against a wall it has one side. */
const SLAB = { w: .86, h: 2.25, d: .14 };
function slab(d, w, i, flat) {
  const { w: W, h: H, d: D } = SLAB, k = parseInt(d.c.slice(1), 16); box(-W / 2, 0, -D / 2, W / 2, .1, D / 2, 0x3a4a52, 11, 1); box(-W / 2, .1, -D / 2, W / 2, H, D / 2, 0x23282e, 11, 1); box(-W / 2 - .012, H, -D / 2 - .012, W / 2 + .012, H + .05, D / 2 + .012, k, 0);
  for (const r of flat ? [0] : [0, 2]) at(0, 0, 0, r, () => putScreen('slab', 0, 1.18, D / 2 + .006, W - .08, H - .2, { way: w, node: i }));
}
/** Slabs for one level: one in every district on the street, where many ways meet on a deck. Returns how many stand. */
function slabs(w, want, where) {
  const { p, g } = w, N = w.N, { W } = w.needs(); let n = 0; for (const d of where) { const V = N.map((q, i) => i).filter(i => w.dist[i] === d || !d).sort((a, b) => W[b] - W[a]); let done = 0; for (const i of V.slice(0, 26)) { if (done >= want) break; if (w.slabs.some(q => Math.hypot(q[0] - N[i].x, q[1] - N[i].z) < 22)) continue; if (slabAt(w, i, w.dist[i])) done++; } n += done; } return n;
}
function slabAt(w, i, d) {
  const { p, g } = w, n = w.N[i], L = w.ways(i), up = (x, z) => headroom(p, x, z, n.y) > SLAB.h + .3; if (L.length < 2) return false; const hold = (x, z) => { w.slabs.push([x, z]); w.posts.push({ i, x, z, y: n.y }); return true; };
  if (p !== GIANT.p) for (const r of [1.6, 2.2, 2.9, 3.6]) for (let k = 0; k < 10; k++) { const e = k * .6283, x = n.x + Math.sin(e) * r, z = n.z + Math.cos(e) * r, a = Math.round((L[0].a + HPI) / HPI * 2) / 2 * HPI; if (g.H[g.at(x, z)] !== n.y || !up(x, z) || !w.sees(n, { x, z, y: n.y }) || PLAT[p].spots.some(s => Math.abs(s.y - n.y) < .5 && Math.hypot(s.x - x, s.z - z) < .9)) continue; if (g.fits(x, z, a, SLAB.w, .3, 1.1, .3, 1.1) && g.put(x, z, a, SLAB.w, .3, () => piece('map slab', () => slab(d, w, i, false)))) return hold(x, z); }
  let q0 = null; g.wall(['tower', 'house', 'bank'], SLAB.w, SLAB.d, 1, (h, x, z) => { q0 = [x, z]; piece('map slab', () => slab(d, w, i, true)); }, { near: [n.x, n.z], r: 6.5, front: .9, ok: q => g.H[g.at(q.x + Math.sin(q.s.n) * .3, q.z + Math.cos(q.s.n) * .3)] === n.y && w.sees(n, { x: q.x + Math.sin(q.s.n) * .6, z: q.z + Math.cos(q.s.n) * .6, y: n.y }) && up(q.x + Math.sin(q.s.n) * .2, q.z + Math.cos(q.s.n) * .2) }); return !!q0 && hold(...q0);
}
