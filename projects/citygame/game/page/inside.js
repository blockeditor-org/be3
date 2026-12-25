// What a map shows of the inside of a building. A floor that is open to everybody is street with a roof over it: it is drawn as light
// as the lane before the door, with its walls, a gap at every door and the lifts. Only what one cannot walk into is solid.
/** The floor a tower shows on the picture of floor f: its door may lie on a terrace, some floors above the ground elsewhere. */
const shown = (b, f) => f || b.g;
const openAt = (b, f) => f < b.hi && levelOf(b, f) === 'open';
/** The rooms on a floor that have a lock, or a counter, of their own: [outline in the city, may one walk in?] */
function roomsOn(b, f) {
  const key = b.id * 64 + f + 16, old = ROOMS9.get(key); if (old) return old; const o = [], t = floorType(b, f); if (t[0] === 'priv') { const free = LEVEL[t[1]] === 'open'; for (const u of units(b, f)) { const s = u.r ? -1 : 1, add = (a, c, z) => { const Q = clipTo(u.A, a, c, z); if (Q.length > 2) o.push([Q.map(q => toW(b.F, s * q[0], s * q[1])), free]); }; add(u.xa, u.xb, u.z0); if (u.back) add(u.back.xa, u.back.xb, u.back.z0); } } ROOMS9.set(key, o); return o;
}
const ROOMS9 = new Map(), tint = (c, k) => mixHex(c, '#ffffff', k);
/** A tower cut open at floor f, in metres. `far` is for one that the picture is not about. */
function paintTower(x, b, f0, far, wide) {
  const f = shown(b, f0), c = far ? mixHex(b.dist.c, MAPC.land, .4) : b.dist.c, open = openAt(b, f), P = footAt(b, Math.min(f, b.hi - 1)), path = Q => { x.beginPath(); for (const q of Q) x.lineTo(...q); x.closePath(); }; x.save(); x.lineJoin = 'miter';
  path(P); if (f >= b.hi) { x.fillStyle = mixHex(b.dist.c, MAPC.land, .8); x.fill(); x.restore(); return; } x.fillStyle = open ? tint(b.dist.c, far ? .9 : .84) : c; x.fill(); x.save(); x.clip();
  if (open) { for (const [Q, free] of roomsOn(b, f)) { path(Q); x.fillStyle = free ? tint(b.dist.c, .7) : c; x.fill(); x.strokeStyle = free ? c : tint(b.dist.c, .5); x.lineWidth = .25; x.stroke(); } if (!wide) { path([[-CW, 1.1], [coreEnd(b), 1.1], [coreEnd(b), 4.1], [-CW, 4.1]].map(q => toW(b.F, ...q))); x.fillStyle = far ? '#8d9b9f' : PLANC.stair; x.fill(); } }
  path(P); x.strokeStyle = c; x.lineWidth = 1.5; x.stroke(); if (!open) { x.strokeStyle = '#ffffffb0'; x.lineWidth = .5; x.stroke(); } x.restore(); // only the inner half of it shows
  if (open) for (const d of openings(b, f)) { if (d.to === 'Terrace') continue; if (d.join) { const o = b.grp?.find(q => q.name === d.to); if (o && !openAt(o, f)) continue; } gap(x, b.F, d.x, d.z, d.a); } x.restore();
}
/** A door: the wall is left out for as wide as it is. */
function gap(x, F9, X, Z, a, w = 1, deep = 1) { x.fillStyle = '#fff'; x.beginPath(); for (const [u, v] of [[-w, .35], [w, .35], [w, -deep], [-w, -deep]]) x.lineTo(...toW(F9, X + Math.cos(a) * u + Math.sin(a) * v, Z - Math.sin(a) * u + Math.cos(a) * v)); x.closePath(); x.fill(); }
/** Houses: solid, but for the shops that have moved into some. */
function paintHouses(x, p, f, all) { for (const h of HOUSES) if (h.p === p && (f || all ? Math.round(h.y / FH) === f && (p === GIANT.p || h.host) : !h.host)) { x.beginPath(); for (const q of h.fp) x.lineTo(...q); x.closePath(); x.fillStyle = h.shop ? '#fff3d6' : MAPC.house; x.fill(); if (h.shop) { x.strokeStyle = '#7a4a1c'; x.lineWidth = .5; x.stroke(); } } }
/** The station. One walks through that, too: its wall is drawn only where there is one. */
function paintHall(x, p, f) {
  const P = hallP(p), open = through(p) ? f === 3 : f === 0 || f === 3, c = MAPC.station; x.save(); x.lineCap = 'butt'; x.beginPath(); for (const q of P) x.lineTo(...q); x.closePath(); x.fillStyle = open ? tint(c, .8) : mixHex(c, MAPC.land, .5); x.fill(); x.strokeStyle = c;
  const g = !f && GRIDS.find(g => g.p === p && !g.u), wall = (X, Z) => !g || (g.B[g.at(X, Z)] & SOLID) > 0; x.lineWidth = 1.1; P.forEach((a, i) => { const b = P[(i + 1) % 4], L = Math.hypot(b[0] - a[0], b[1] - a[1]), n = Math.round(L); x.beginPath(); for (let k = 0; k < n; k++) { const A = [0, 1].map(j => lerp(a[j], b[j], k / n)), Z = [0, 1].map(j => lerp(a[j], b[j], (k + 1) / n)); if (wall((A[0] + Z[0]) / 2, (A[1] + Z[1]) / 2)) { x.moveTo(...A); x.lineTo(...Z); } } x.stroke(); });
  if (open) { x.lineWidth = 3.4; x.beginPath(); const s = PLAT[p].s; x.moveTo(through(p) ? P[0][0] : stopX(p) - s * 24, 0); x.lineTo(through(p) ? P[1][0] : stopX(p) + s * 29, 0); x.stroke(); } if (f === 3) for (const g of GATES[p]) if (g.used) gap(x, mkFrame(g.x, g.z, g.a), 0, .2, 0, 1.3, 1.6); x.restore();
}
/** The address of a tower on its floor, in the room before the lift, and what the floor is for. */
function towerTag(S2, b, f0, h, far, name) {
  if (name === null) { const { x } = S2, [X, Y] = S2.at(b.x, b.z); x.save(); x.fillStyle = b.dist.c; x.beginPath(); x.roundRect(X - h * .45, Y - h * .45, h * .9, h * .9, h * .2); x.fill(); x.textAlign = 'center'; x.textBaseline = 'middle'; x.fillStyle = '#fff'; font(x, 700, h * .8); x.fillText(b.no, X, Y + h * .05); x.restore(); return; }
  const f = shown(b, f0);   const { x, s } = S2, g = clamp(f, b.lo, b.hi - 1), r = b.poly ? b.poly.R(g) : 0, E = b.poly ? [-r * .8, -r * .85, r * .8, r * .85] : ext(b, g), side9 = Math.abs(Math.sin(b.a + S2.yaw)) > .7;
  // beside the lift there is room on four sides, but not on every side of every tower
  const [x0, z0, x1, z1] = [[E[0], E[1], E[2], 1.1], [E[0], 4.1, E[2], E[3]], [E[0], E[1], -CW, E[3]], [coreEnd(b), E[1], E[2], E[3]]].map(q => { const u = q[2] - q[0], v = q[3] - q[1]; return [...q, u > 0 && v > 0 ? Math.min(side9 ? v / 1.6 : u / 1.6, side9 ? u : v) : 0]; }).reduce((m, q) => q[4] > m[4] + .4 ? q : m), W = (side9 ? z1 - z0 : x1 - x0) * s - 6, H = (side9 ? x1 - x0 : z1 - z0) * s, [X, Y0] = S2.at(...toW(b.F, (x0 + x1) / 2, (z0 + z1) / 2)); if (W < 12 || H < 12) return;
  h = Math.min(h, H * .8, W * .5); const sym = W > h * 1.9, w = sym ? h * 1.8 : h * 1.05, t = floorType(b, f), use = name && !far && f < b.hi && openAt(b, f) && t[0] === 'pub' && t[1] !== 'lobby' && H > h * 1.6 ? typeName(t) : '', Y = Y0 - (use ? h * .32 : 0); x.save(); x.textAlign = 'center'; x.textBaseline = 'middle';
  x.fillStyle = far ? mixHex(b.dist.c, MAPC.land, .3) : b.dist.c; x.strokeStyle = '#fff'; x.lineWidth = h * .07; x.beginPath(); x.roundRect(X - w / 2, Y - h / 2, w, h, h * .2); x.fill(); x.stroke(); if (sym) symbol(x, b.dist.name, X - h * .42, Y, h * .32); x.fillStyle = '#fff'; font(x, 700, h * .8); x.fillText(b.no, X + (sym ? h * .42 : 0), Y + h * .05);
  if (use) { fit(x, use, 700, Math.round(Math.min(26, h * .58)), W); x.lineJoin = 'round'; x.lineWidth = 5; x.strokeStyle = '#ffffffd0'; x.strokeText(use, X, Y + h * .86); x.fillStyle = INK; x.fillText(use, X, Y + h * .86); } x.restore();
}
/** What light and solid mean, in one line. */
function openKey(x, X, y) { x.save(); font(x, 500, 24); x.textAlign = 'left'; const c = '#5d6a6e'; [['open to all', 0], ['private', 1], ['lift', 2]].reduce((a, [t, k]) => { x.fillStyle = k > 1 ? PLANC.stair : k ? '#a99c8d' : '#fff'; x.strokeStyle = k ? x.fillStyle : c; x.lineWidth = 4; x.beginPath(); x.rect(a + 2, y - 19, 30, 22); x.fill(); x.stroke(); x.fillStyle = MAPC.soft; x.fillText(t, a + 42, y); return a + 62 + x.measureText(t).width; }, X); x.restore(); }
/** Places with a shape of their own: rooms one walks into like any other, or, where they are dug out below the street, a broken line. */
function paintSites(x, p) { for (const s of SITES) if (s.p === p && !s.back) for (const [P, dug] of [[s.ground, 0], ...(s.dug ? s.air.map(a => [sitePoly(s.F, ...a.slice(1, 5)), 1]) : [])]) { if (!P) continue; x.beginPath(); for (const q of P) x.lineTo(...q); x.closePath(); x.strokeStyle = s.bg; if (dug) { x.save(); x.setLineDash([.9, .7]); x.lineWidth = .5; x.stroke(); x.restore(); } else { x.fillStyle = tint(s.bg, .78); x.fill(); x.lineWidth = .8; x.stroke(); } } }
function siteTags(S2) { const { x, p } = S2; for (const s of SITES) { if (s.p !== p || s.back || !S2.inside(...s.mid, 30)) continue; const [u, v] = S2.at(...s.mid); font(x, 700, 21); const w = x.measureText(s.name).width + 18; x.fillStyle = s.bg; x.beginPath(); x.roundRect(u - w / 2, v - 15, w, 30, 7); x.fill(); x.fillStyle = '#fff'; x.textAlign = 'center'; x.fillText(s.name, u, v + 7); x.textAlign = 'left'; } }
function stationTag(x, X, Y, h) { const t = 'Station'; x.save(); x.textAlign = 'center'; x.textBaseline = 'alphabetic'; font(x, 700, h); const w = x.measureText(t).width + h * .7; x.fillStyle = MAPC.station; x.beginPath(); x.roundRect(X - w / 2, Y - h * .7, w, h * 1.4, h * .25); x.fill(); x.fillStyle = '#fff'; x.fillText(t, X, Y + h * .36); x.restore(); }
