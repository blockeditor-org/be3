// Public places with a shape of their own: neither a tower, nor a house, nor a deck, but something people of this city built
// where there was a dull corner. Each has a file for itself, which puts one entry into SITES; this file gives it its ground, an
// address, its name on the signposts around and on the maps.
//
// An entry has p, name, bg (colour of its signs) and F, the frame it is drawn in; `ground`, the outline it takes up at height y
// in the world; `shut`, outlines nobody walks through; `gates`, where people come in and go out, as [x, z, y] in the world;
// `trails`, the middle
// of the ways through it as lists of [x, z, y]; `free`, circles [x, z, r] no street furniture may stand in;
// `plan()`, called once the towers stand and before anything else is planned; and `build()`, called when all walls stand.
const SITES = [];
const sitePoly = (F, x0, z0, x1, z1) => [[x0, z0], [x1, z0], [x1, z1], [x0, z1]].map(q => toW(F, ...q));
/** Free distance to the ground such a place has taken. It counts from the moment the towers stand, which know nothing of it. */
const siteD = (p, x, z) => { let d = 1e9; if (SITES.on) for (const s of SITES) if (s.p === p && s.ground) d = Math.min(d, sdPoly(s.ground, x, z)); return d; };
function planSites() { SITES.on = true; for (const s of SITES) s.plan?.(); }
/** Each stands in the numbers of the nearest tower like a small house, so this comes after the houses. */
function numberSites(n) { for (const s of SITES) { s.near = towerAt(s.p, ...s.gates[0]); s.no = (n.get(s.near) || 0) + 1; n.set(s.near, s.no); } }
const adrP = s => adr(s.near) + '-' + s.no;
function buildSites(p, make) {
  const keep = [G, R, RN, SPOTS, FR]; for (const s of SITES) if (s.p === p) { G = DETAIL.reset(); R = 0; RN = rng(8100 + SITES.indexOf(s) * 13); SPOTS = PLAT[p].spots; at(s.F.x, 0, s.F.z, s.F.a / HPI, () => piece(s.name, () => s.build())); make(s.F.x, s.F.z); } [G, R, RN, SPOTS, FR] = keep;
}
/** On the street plan of a platform: what is walled in, and where feet need room. */
function sitesOn(g) { for (const s of SITES) if (s.p === g.p && !g.u) for (const P of s.shut || []) g.poly(P, k => { g.B[k] |= SOLID | TALL_ | AIR; }); }
const siteGoals = (p, u) => u ? [] : SITES.filter(s => s.p === p).flatMap(s => s.gates.map(g => [...g, 1.3]));
function siteLanes(g) { for (const s of SITES) if (s.p === g.p && !g.u) for (const q of s.free || []) g.disc(...q, LANE); if (!g.u) for (const s of SITES) if (s.p === g.p) for (const T of s.trails || []) g.paths.push(T); }
/** The way there on the signposts nearby, and the name with the address over its entrances. */
function siteSigns(w, i, add) { if (w.u) return; for (const s of SITES) if (s.p === w.p) { const t = s.name; s.tab ??= (w.add(t, s.gates.map(g => [g, 0])), w.tab.get(t) || { d: [] }); if (s.tab.d[i] < (s.far || 45)) { w.tab.set(t, s.tab); add(t, [t, { bg: s.bg }]); } w.tab.delete(t); } }
/** Name and address side by side at (x, y, z) of the current frame. */
function siteBoard(s, x, y, z, r, h = .34) { at(x, y, z, r, () => { const o = { bg: s.bg, em: 1.4 }, a = s.near.dist.ch + ' ' + adrP(s), k = h * .74, w = signW(s.name, h, o), v = chipW(a, k, distBg(s.near.dist)), X = -(w + v + .06) / 2; box(X - .05, -h / 2 - .05, -.05, -X + .05, h / 2 + .05, .012, 0x23282e, 11); sign(s.name, X + w / 2, 0, .02, h, o); chip(a, X + w + .06 + v / 2, 0, .02, k, distBg(s.near.dist)); }); }
/** On the maps: the outline in its colour, and the name where a district is shown large. */
function mapSites(m, o) { const { x, p } = m; for (const s of SITES) if (s.p === p) { const Q = s.ground.map(q => m.at(...q)), [u, v] = m.at(s.F.x, s.F.z); x.fillStyle = s.bg; x.beginPath(); for (const q of Q) x.lineTo(...q); x.closePath(); x.globalAlpha = .75; x.fill(); x.globalAlpha = 1; if (o.wide || !m.inside(s.F.x, s.F.z, 30)) continue; font(x, 700, 21); const w = x.measureText(s.name).width + 18; x.fillStyle = s.bg; x.beginPath(); x.roundRect(u - w / 2, v - 15, w, 30, 7); x.fill(); x.fillStyle = '#fff'; x.textAlign = 'center'; x.fillText(s.name, u, v + 7); x.textAlign = 'left'; } }
/** The place that holds this spot, for what people say about where they are. */
const siteAt = s => SITES.find(q => q.p === s.pl.p && q.ground && Math.abs(s.x - q.F.x) + Math.abs(s.z - q.F.z) < 60 && s.y > q.y0 - .5 && s.y < q.y1 && inPoly(q.ground, s.x, s.z));
