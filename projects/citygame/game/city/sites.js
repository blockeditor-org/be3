// Public places with a shape of their own: neither a tower, nor a house, nor a deck, but something people of this city built
// where there was a dull corner. Each has a file for itself with a function in SITE_PLANS, which puts one entry into SITES once
// the towers and terraces stand; this file gives it its ground, an address, its name on the signposts around and on the maps.
//
// An entry has p, name, bg (colour of its signs) and F, the frame it is drawn in; `ground`, the outline it takes up on the
// street (and `keep`, more outlines to be left free); `shut`, outlines nobody walks through; `gates`, where people come in and
// go out, as [x, z, y] in the world; `trails`, the middle of the ways through it on street level as lists of [x, z, y];
// `free`, circles [x, z, r] no street furniture may stand in; and `build()`, called when all walls stand.
//
// A place that has rooms of its own, below the street or above one another, also has: `air`, all there is to stand in, as boxes
// [name, x0, z0, x1, z1, y0, y1, flags] in its frame, open to each other where they touch (`carveSite` puts walls round them
// in the colours of `look(name)`, except round those flagged 'own' and in front of a door flagged 'out' (towards +z) or 'away'; 'up' has no ceiling); `cut`, outlines [y, points] cut out of the street;
// `mouths`, doors {x, z, half, y0, y1} through a terrace wall; `open`, rectangles [x0, z0, x1, z1] left out of its ceilings; `nodes` {name: [x, z, y]} and `ways` ['a b', or [a, b, points
// between them]] for people, where a node whose name begins with gate is tied to the street; and `type`, the kind of place.
//
// A place that spreads out under the ground (`dug`) takes only what stands of it above as its `ground`; the maps show its rooms.
// It names its middle, `mid`, and is built in `parts` {at: [x, z], build(), deep}, each with the rooms nearest to it; a deep one is drawn only from near by.
const SITES = [], SITE_PLANS = [], LATE_PLANS = []; // the late ones look for room once decks and bridges stand
const sitePoly = (F, x0, z0, x1, z1) => [[x0, z0], [x1, z0], [x1, z1], [x0, z1]].map(q => toW(F, ...q));
/** Free distance to the ground such a place has taken. */
const siteD = (p, x, z) => { let d = 1e9; for (const s of SITES) if (s.p === p) for (const g of [s.ground, ...s.keep || []]) d = Math.min(d, sdPoly(g, x, z)); return d; };
/** Does such a place stand within e metres at this height? */
const siteOver = (p, x, z, y, e = 0) => SITES.some(s => s.p === p && y > s.y0 && y < s.y1 && sdPoly(s.ground, x, z) < e);
function planSites(plans = SITE_PLANS) { for (const plan of plans) plan(); for (const s of SITES) { s.mid ??= [s.F.x, s.F.z]; s.reach = Math.max(60, ...(s.air || []).flatMap(a => [[a[1], a[2]], [a[3], a[4]]].map(q => { const [x, z] = toW(s.F, ...q); return Math.abs(x - s.mid[0]) + Math.abs(z - s.mid[1]); }))); } }
/** Is this place, or one of its lifts, within r metres? */
const siteNear = (s, x, z, r) => Math.hypot(x - s.mid[0], z - s.mid[1]) < r || (s.hoists || []).some(h => { const [u, v] = toW(s.F, h.u, h.z); return Math.hypot(x - u, z - v) < r; });
/** Each stands in the numbers of the nearest tower like a small house, so this comes after the houses. */
function numberSites(n) { for (const s of SITES) if (!s.back) { s.near = towerAt(s.p, ...s.gates[0]); s.no = (n.get(s.near) || 0) + 1; n.set(s.near, s.no); } }
const adrP = s => adr(s.near) + '-' + s.no;
function buildSites(p, make) {
  const keep = [G, R, RN, SPOTS, FR]; for (const s of SITES) if (s.p === p) {
    const c0 = C.length; SPOTS = s.nodes ? s.spots = [] : PLAT[p].spots; RN = rng(8100 + SITES.indexOf(s) * 13); const parts = s.parts || [{ at: toL(s.F, ...s.mid), build: s.build }], nearest = a => { const d = q => Math.hypot((a[1] + a[3]) / 2 - q.at[0], (a[2] + a[4]) / 2 - q.at[1]); return parts.reduce((o, q) => d(q) < d(o) ? q : o); };
    if (s.air) roomsOf(s); for (const q of parts) { G = DETAIL.reset(); R = 0; at(s.F.x, 0, s.F.z, s.F.a / HPI, () => piece(s.name, () => { if (s.parts) carveSite(s, q.has || (a => nearest(a) === q)); q.build(); })); make(...toW(s.F, ...q.at), q.deep && 60); } s.cols = s.low9 = C.slice(c0); if (s.nodes) { (PLAT[p].spots.seats ??= []).push(...(s.spots.seats || [])); (PLAT[p].spots.goods ??= []).push(...(s.spots.goods || [])); }
  } [G, R, RN, SPOTS, FR] = keep;
}
/** On the street plan of a platform: what is walled in, and where feet need room. */
function sitesOn(g) { for (const s of SITES) if (s.p === g.p && !g.u) for (const P of s.shut || []) g.poly(P, k => { g.B[k] |= SOLID | TALL_ | AIR; }); }
/** The gates of a place on one street: a deck, or whatever level the ground has there. */
const gatesOn = (s, u) => s.gates.filter(g => u ? Math.abs(g[2] - u.h) < .1 : Math.abs(g[2] - deckH(g[0], g[1])) < .1);
const siteGoals = (p, u) => SITES.filter(s => s.p === p).flatMap(s => [...gatesOn(s, u), ...(s.fronts || []).filter(g => Math.abs(g[2] - (u ? u.h : 0)) < .1)].map(g => [...g, 1.3]));
/** Is there a gate here, so that the railing of the deck has to leave a gap? */
const siteGate = (u, x, z) => SITES.some(s => s.p === u.p && gatesOn(s, u).some(g => sdSeg(g, [s.F.x, s.F.z], x, z) < 1.05 && Math.hypot(g[0] - x, g[1] - z) < 2));
function siteLanes(g) { for (const s of SITES) if (s.p === g.p) { if (!g.u) for (const q of s.free || []) g.disc(...q, LANE); for (const q of gatesOn(s, g.u)) g.disc(q[0], q[1], 1.2, LANE); } if (!g.u) for (const s of SITES) if (s.p === g.p) for (const T of s.trails || []) g.paths.push(T); }
/** The way there on the signposts nearby, and the name with the address over its entrances. */
function siteSigns(w, i, add) { for (const s of SITES) { const G9 = s.p === w.p ? gatesOn(s, w.u) : []; if (!G9.length) continue; const t = s.name, T9 = s.tabs ??= new Map(); if (!T9.has(w)) { w.add(t, G9.map(g => [g, 0])); T9.set(w, w.tab.get(t) || { d: [] }); } s.tab = T9.get(w); if (s.tab.d[i] < (s.far || 45)) { w.tab.set(t, s.tab); add(t, [t, { bg: s.bg }]); } w.tab.delete(t); } }
/** Name and address side by side at (x, y, z) of the current frame. */
function siteBoard(s, x, y, z, r, h = .34) { at(x, y, z, r, () => { const o = { bg: s.bg, em: 1.4 }, a = s.near.dist.ch + ' ' + adrP(s), k = h * .74, w = signW(s.name, h, o), v = chipW(a, k, distBg(s.near.dist)), X = -(w + v + .06) / 2; box(X - .05, -h / 2 - .05, -.05, -X + .05, h / 2 + .05, .012, 0x23282e, 11); sign(s.name, X + w / 2, 0, .02, h, o); chip(a, X + w + .06 + v / 2, 0, .02, k, distBg(s.near.dist)); }); }
/** On the maps: the outline in its colour, and the name where a district is shown large. */
function mapSites(m, o) { const { x, p } = m; for (const s of SITES) if (s.p === p && !s.back) { const [u, v] = m.at(...s.mid); x.fillStyle = s.bg; x.globalAlpha = .75; for (const P of [s.ground, ...(s.dug ? s.air.map(a => sitePoly(s.F, ...a.slice(1, 5))) : [])]) { x.beginPath(); for (const q of P) x.lineTo(...m.at(...q)); x.closePath(); x.fill(); } x.globalAlpha = 1; if (o.wide || !m.inside(...s.mid, 30)) continue; font(x, 700, 21); const w = x.measureText(s.name).width + 18; x.fillStyle = s.bg; x.beginPath(); x.roundRect(u - w / 2, v - 15, w, 30, 7); x.fill(); x.fillStyle = '#fff'; x.textAlign = 'center'; x.fillText(s.name, u, v + 7); x.textAlign = 'left'; } }
/** The place that holds this spot, for what people say about where they are. */
const siteAt = s => s.pl.site || SITES.find(q => q.p === s.pl.p && q.ground && Math.abs(s.x - q.mid[0]) + Math.abs(s.z - q.mid[1]) <= q.reach && s.y > q.y0 - .5 && s.y < q.y1 && inPoly(q.ground, s.x, s.z));
// ---------- rooms of their own
/** The box of air round this point of the world, or null; `e` lets the floor lie a little higher. */
function siteAir(x, y, z, e = 0) { for (const s of SITES) if (s.air && Math.abs(x - s.mid[0]) + Math.abs(z - s.mid[1]) <= s.reach) { const [u, v] = toL(s.F, x, z); for (const a of s.air) if (u >= a[1] && u <= a[3] && v >= a[2] && v <= a[4] && y >= a[5] - e && y <= a[6]) return a; } return null; }
const siteRoom = (x, y, z) => siteAir(x, y + .1, z)?.room || 0;
/** What is cut out of the street at height h, wider by e for paving that has to end before the walls round it. */
const siteCuts = (p, h, e = 0) => SITES.filter(s => s.p === p).flatMap(s => (s.cut || []).filter(c => c[0] === h).map(([, P]) => { const n = P.length, x = P.reduce((q, v) => q + v[0], 0) / n, z = P.reduce((q, v) => q + v[1], 0) / n; return e ? P.map(v => { const k = 1 + e / Math.hypot(v[0] - x, v[1] - z); return [x + (v[0] - x) * k, z + (v[1] - z) * k]; }) : P; }));
/** Doors in the stretch of terrace wall from a to b, as [from, to, y0, y1] in metres from a. */
const mouthsIn = (p, a, b, l) => SITES.filter(s => s.p === p).flatMap(s => s.mouths || []).filter(m => sdSeg(a, b, m.x, m.z) < .1).map(m => { const t = Math.hypot(m.x - a[0], m.z - a[1]); return [t - m.half, t + m.half, m.y0, m.y1]; });
/** The sides of a terrace, open where a place has its door. */
function slabSides(p, g, c, m) {
  let ar = 0; const P = g.pts; P.forEach((a, i) => { const b = P[(i + 1) % P.length]; ar += a[0] * b[1] - b[0] * a[1]; });
  P.forEach((a, i) => { const b = P[(i + 1) % P.length], l = Math.hypot(b[0] - a[0], b[1] - a[1]), on = t => [lerp(a[0], b[0], t / l), lerp(a[1], b[1], t / l)], put = (t0, t1, y0, y1) => ar > 0 ? wallQuad(on(t1), on(t0), y0, y1, c, m) : wallQuad(on(t0), on(t1), y0, y1, c, m); for (const [t0, y0, t1, y1] of lessRects([0, -4, l, g.h], mouthsIn(p, a, b, l).map(q => [q[0], q[2], q[1], q[3]]))) put(t0, t1, y0, y1); });
}
const roomsOf = s => { at(s.F.x, 0, s.F.z, s.F.a / HPI, () => { for (const a of s.air) { const [name, u0, z0, u1, z1, y0, y1, fl = ''] = a, L = s.look(name); a.room = fl.includes('sky') ? 0 : newRoom(u0, y0, z0, u1, y1, z1, L.room, L.light ?? 1, 1); } }); };
function carveSite(s, which = () => true) {
  const W = .25, A = s.air; for (const a of A) if (which(a)) {
    const [name, u0, z0, u1, z1, y0, y1, fl = ''] = a, L = s.look(name); R = a.room; if (fl.includes('own')) continue;
    const side = (at9, ax, fn) => { const lo = ax ? u0 : z0, hi = ax ? u1 : z1, i = ax ? 1 : 2, H = A.filter(b => b !== a && (Math.abs(b[1 + (ax ? 1 : 0)] - at9) < 1e-6 || Math.abs(b[ax ? 4 : 3] - at9) < 1e-6)).map(b => [b[i], b[5], b[i + 2], b[6]]).filter(h => h[0] < hi - 1e-6 && h[2] > lo + 1e-6 && h[1] < y1 && h[3] > y0); for (const q of lessRects([lo, y0, hi, y1], H)) { fn(q, L.wall, 0); if (L.low && q[1] === y0 && q[3] - q[1] > 1.4) fn([q[0], y0, q[2], y0 + 1.15], L.low, .02); } };
    side(u0, 0, (q, c, o) => box(u0 - W, q[1], q[0], u0 + o, q[3], q[2], c[0], c[1], o ? 0 : 1, o ? 5 : 1)); side(u1, 0, (q, c, o) => box(u1 - o, q[1], q[0], u1 + W, q[3], q[2], c[0], c[1], o ? 0 : 1, o ? 6 : 2));
    if (!fl.includes('away')) side(z0, 1, (q, c, o) => box(q[0], q[1], z0 - W, q[2], q[3], z0 + o, c[0], c[1], o ? 0 : 1, o ? 20 : 16)); if (!fl.includes('out')) side(z1, 1, (q, c, o) => box(q[0], q[1], z1 - o, q[2], q[3], z1 + W, c[0], c[1], o ? 0 : 1, o ? 36 : 32));
    box(u0, y0 - .25, z0, u1, y0, z1, ...L.floor, 1, 4); if (!fl.includes('up')) for (const q of lessRects([u0, z0, u1, z1], s.open || [])) box(q[0], y1, q[1], q[2], y1 + .15, q[3], ...(L.ceil || L.wall), 1, 8);
  }
}
const siteAirOf = (s, name) => s.air.find(a => a[0] === name).room;
// ---------- people in them
function siteNet(p, N) {
  for (const s of SITES) if (s.p === p && s.nodes) { const M9 = s.net = {}, W = (x, z, y) => { const [X, Z] = toW(s.F, x, z); return [X, y, Z]; }; for (const k in s.nodes) { M9[k] = mkNode(N, ...W(...s.nodes[k]), 'site'); if (k.startsWith('gate') && !join(p, M9[k], 3)) console.warn('gate', k, 'of', s.name, 'does not meet the street'); }
    for (const w of s.ways) { const [a, b, mid] = typeof w === 'string' ? w.split(' ') : w, A = M9[a], Z = M9[b]; link(A, Z, { pts: [[A.x, A.y, A.z], ...(mid || []).map(q => W(...q)), [Z.x, Z.y, Z.z]] }); } }
}
const sitePlaces = () => SITES.filter(s => s.nodes).map(s => ({ p: s.p, out: 1, type: s.type, site: s, slots: s.spots }));
/** Tie the places in there to its ways: to the nearest node in sight on the same floor. Swimmers step in from a node at the edge of their pool, whose name begins with rim. */
function tieSite(pl) { const s = pl.site, N = NET[pl.p]; for (const q of pl.slots) { q.n = -1; const L = Object.entries(s.net).filter(([k, n]) => k.startsWith('rim') === (q.k === 'swim') && Math.abs(n.y - q.y) < (q.k === 'swim' ? 1.5 : .35)).map(([, n]) => [Math.hypot(n.x - q.x, n.z - q.z), n]).sort((a, b) => a[0] - b[0]); for (const [l, n] of L) if (l < 9 && N.on[n.i] && (q.k === 'swim' || clearBelow(s, [q.x, q.z], [n.x, n.z], n.y))) { q.n = n.i; q.ac = l; break; } } }
/** Who works at the spot put down last, one early and one late. */
const siteJob = title => { SPOTS[SPOTS.length - 1].job = title; };
