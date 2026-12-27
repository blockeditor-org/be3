// The plan of one floor, as an architect draws it: everything one can walk on is one white shape, whether it is a lane, a deck or a
// room open to everybody; what is private is solid. All walls have one weight, and they are made of the stretches between the real
// doors, so nothing is ever painted over something else to make an opening. Everything here is in metres and kept as paths.
const PLANC = { page: '#e6ebe9', floor: '#ffffff', mass: '#d3d9d7', wall: '#3a464d', faint: '#a9b3b5', ghost: '#dde3e1', hall: '#faf0d8', garden: '#e3f0d6', open: '#dbe8ec', shop: '#f7e8d2', here: '#ffd05a' };
const WALLW = .38, tint = (c, k) => mixHex(c, '#ffffff', k);
/** The floor a tower shows on the picture of floor f: its door may lie on a terrace, some floors above the ground elsewhere. */
const shown = (b, f) => f || b.g;
const openAt = (b, f) => f < b.hi && f >= b.lo && levelOf(b, f) === 'open';
/** An outline goes into a path in one turning sense only: then outlines that touch or overlap make one shape without a seam. */
function addPoly(path, Q) { let a = 0; Q.forEach((q, i) => { const r = Q[(i + 1) % Q.length]; a += q[0] * r[1] - r[0] * q[1]; }); (a < 0 ? [...Q].reverse() : Q).forEach((q, i) => i ? path.lineTo(...q) : path.moveTo(...q)); path.closePath(); }
const boxPoly = ([x0, z0, x1, z1]) => [[x0, z0], [x1, z0], [x1, z1], [x0, z1]], inFrame = (F9, Q) => Q.map(q => toW(F9, ...q));
/** Walls along an outline, from the jamb of one door to that of the next. doors: [x, z, width] */
function addWalls(path, Q, doors) {
  const n = Q.length, L = [0]; for (let i = 0; i < n; i++) L.push(L[i] + Math.hypot(Q[(i + 1) % n][0] - Q[i][0], Q[(i + 1) % n][1] - Q[i][1])); const all = L[n], on = s => { s = ((s % all) + all) % all; let i = 0; while (i < n - 1 && L[i + 1] < s) i++; const t = (s - L[i]) / (L[i + 1] - L[i] || 1), a = Q[i], b = Q[(i + 1) % n]; return [lerp(a[0], b[0], t), lerp(a[1], b[1], t)]; };
  const H = doors.map(([x, z, w]) => { let best = 1e9, s = 0; for (let i = 0; i < n; i++) { const a = Q[i], b = Q[(i + 1) % n], l = L[i + 1] - L[i]; if (l < .01) continue; const u = clamp(((x - a[0]) * (b[0] - a[0]) + (z - a[1]) * (b[1] - a[1])) / l, 0, l), d = Math.hypot(lerp(a[0], b[0], u / l) - x, lerp(a[1], b[1], u / l) - z); if (d < best) { best = d; s = L[i] + (l > w ? clamp(u, w / 2, l - w / 2) : l / 2); } } return [s - w / 2, s + w / 2]; }).sort((a, b) => a[0] - b[0]);
  if (!H.length) { Q.forEach((q, i) => i ? path.lineTo(...q) : path.moveTo(...q)); path.closePath(); return; }
  const J = [[...H[0]]]; for (const h of H.slice(1)) { const l = J[J.length - 1]; h[0] <= l[1] ? l[1] = Math.max(l[1], h[1]) : J.push([...h]); }
  J.forEach((h, i) => { const from = h[1], to = i + 1 < J.length ? J[i + 1][0] : J[0][0] + all; if (to - from < .02) return; path.moveTo(...on(from)); for (let r = 0; r < 2; r++) for (let k = 0; k < n; k++) { const s = L[k] + r * all; if (s > from + 1e-6 && s < to - 1e-6) path.lineTo(...Q[k]); } path.lineTo(...on(to)); });
}
/** The doors of a tower that everybody may use: [x, z, width, the way out] */
const freeDoors = (b, f) => openings(b, f).filter(d => { if (d.to === 'Terrace') return false; const o = d.join && b.grp?.find(q => q.name === d.to); return !(o && !openAt(o, f)); }).map(d => [...toW(b.F, d.x, d.z), 1.9, d.a + b.a]);
/** The edge of a deck for the map: it runs into the towers it touches instead of just past them, and its small waves are gone. */
function deckEdge(u) {
  const T = B.filter(b => b.p === u.p && u.f < b.hi && u.f >= b.lo).map(b => [b, footAt(b, u.f)]), Q = []; u.loop.forEach((a, i) => { const b = u.loop[(i + 1) % u.loop.length], n = Math.max(1, Math.round(Math.hypot(b[0] - a[0], b[1] - a[1]) / .6)); for (let k = 0; k < n; k++) Q.push([lerp(a[0], b[0], k / n), lerp(a[1], b[1], k / n), 0]); });
  for (const q of Q) for (const [b, F9] of T) { let d = 1.9, w = null; if (Math.hypot(q[0] - b.x, q[1] - b.z) > b.rad + 3) continue; F9.forEach((a, i) => { const c = F9[(i + 1) % F9.length], l = (c[0] - a[0]) ** 2 + (c[1] - a[1]) ** 2 || 1, t = clamp(((q[0] - a[0]) * (c[0] - a[0]) + (q[1] - a[1]) * (c[1] - a[1])) / l, 0, 1), X = lerp(a[0], c[0], t), Z = lerp(a[1], c[1], t), e = Math.hypot(X - q[0], Z - q[1]); if (e < d) { d = e; w = [X, Z]; } }); if (w) { const l = Math.hypot(b.x - w[0], b.z - w[1]); q[0] = w[0] + (b.x - w[0]) / l * .9; q[1] = w[1] + (b.z - w[1]) / l * .9; q[2] = 1; } }
  const slim = (L, e) => { if (L.length < 3) return L; const [a, b] = [L[0], L[L.length - 1]], l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1e-6; let m = 0, at9 = 0; L.forEach((q, i) => { const d = l < .01 ? Math.hypot(q[0] - a[0], q[1] - a[1]) : Math.abs((q[0] - a[0]) * (b[1] - a[1]) - (q[1] - a[1]) * (b[0] - a[0])) / l; if (d > m) { m = d; at9 = i; } }); return m < e ? [a, b] : [...slim(L.slice(0, at9 + 1), e).slice(0, -1), ...slim(L.slice(at9), e)]; };
  let far = 0; Q.forEach((q, i) => { if (Math.hypot(q[0] - Q[0][0], q[1] - Q[0][1]) > Math.hypot(Q[far][0] - Q[0][0], Q[far][1] - Q[0][1])) far = i; }); const R9 = [...slim(Q.slice(0, far + 1), .95).slice(0, -1), ...slim([...Q.slice(far), Q[0]], .95).slice(0, -1)], out = [];
  R9.forEach((q, i) => { const n = R9.length, a = R9[(i + n - 1) % n], b = R9[(i + 1) % n]; if (q[2]) { out.push(q); return; } const la = Math.hypot(a[0] - q[0], a[1] - q[1]), lb = Math.hypot(b[0] - q[0], b[1] - q[1]), r = Math.min(1.6, la * .45, lb * .45), A = [q[0] + (a[0] - q[0]) / la * r, q[1] + (a[1] - q[1]) / la * r], C = [q[0] + (b[0] - q[0]) / lb * r, q[1] + (b[1] - q[1]) / lb * r]; for (let k = 0; k <= 5; k++) { const t = k / 5; out.push([0, 1].map(j => (1 - t) ** 2 * A[j] + 2 * t * (1 - t) * q[j] + t * t * C[j])); } }); return out;
}
/** What stands on floor f of a platform, by what it is. `walk` is all of it that has no roof of its own. */
const PLANS9 = new Map();
function planPaths(p, f) {
  const key = p * 100 + f, old = PLANS9.get(key); if (old) return old; const own = p === GIANT.p, N = () => new Path2D(), o = { rim: N(), mass: N(), walk: N(), walls: N(), floors: new Map(), locked: new Map(), cores: N(), ghost: N(), treads: N(), strips: [], halls: [], up: !!f && !own };
  const into = (m, k) => m.get(k) || m.set(k, N()).get(k), sill = ([x, z, w, a]) => addPoly(o.walk, inFrame(mkFrame(x, z, a), boxPoly([-w / 2, -.8, w / 2, own ? .8 : 1.3])));
  if (own) {
    const C = crag(), F = C.floors[f], put = (path, is) => { for (const q of bayRects(is)) addPoly(path, rectP(q)); }, held = (u, v, i) => F.way[i] || F.rock[i] || F.own[i] >= 0 || inBooks(f, u, v) || oldBore(f, u, v); put(o.rim, held); put(o.mass, (u, v, i) => F.rock[i]); put(o.walk, (u, v, i) => F.way[i] > 0);
    for (const c of CAVES) if (HALLS[c[0]] && f >= c[1] && f < c[2]) { const g = N(); put(g, (u, v, i) => C.cave(u, v, f) === c && (f > c[1] ? !F.way[i] : F.way[i] > 0)); o.halls.push([f > c[1] ? PLANC.open : c[0] === 'garden' ? PLANC.garden : PLANC.hall, g, f > c[1]]); }
    for (const n of backsOn(f)) { const Q = inFrame(n.F, boxPoly([n.in[0], n.in[1], n.in[2], 0])); addPoly(into(o.floors, PLANC.shop), Q); addWalls(o.walls, Q, n.doors.map(d => [d.x, d.z, n.e * 2])); for (const d of n.doors) sill([d.x, d.z, n.e * 2, d.a]); }
    if (f < BOOKROOM[2]) { const Q = rectP(BOOKROOM.slice(3)); addPoly(into(o.floors, '#cfe3d8'), Q); addWalls(o.walls, Q, bookDoors(f).map(([u, v]) => [u * M, v * M, 1.8])); }
    for (const w of C.wells) if (w[1] === f || w[2] === f) treadsIn(o.treads, mkFrame((w[3] + w[5]) / 2 * M, (w[4] + w[6]) / 2 * M, [0, 1, 2, 3][w.k] * HPI), 2 * M - .3, 4 * M);
  } else if (f < 0) rigPlan(o, f, hungOf(p)); else {
    addPoly(o.rim, RIM[p]); if (!f) { addPoly(o.walk, RIM[p]); for (const w of WALLS[p]) w.pts.forEach((q, i) => i ? o.walls.lineTo(...q) : o.walls.moveTo(...q)); }
    for (const u of UPS) if (u.p === p) { if (u.f === f) addPoly(o.walk, deckEdge(u)); } if (f) for (const q of BRIDGES) if (q.p === p && (q.A.f === f || q.Z.f === f)) o.strips.push([[q.A.x, q.A.z], q.a, q.b, [q.Z.x, q.Z.z]]);
    if (!f) { for (const q of STAIRS[p]) o.stairs = [...o.stairs || [], [mkFrame(...toW(q.F, 0, 3.4), q.F.a), 3, 7]]; for (const c of CLIMBS) if (c.p === p) o.stairs.push([mkFrame(...toW(c.F, 0, c.n * STEPM / 2), c.F.a), c.w * 2, c.n * STEPM]); for (const q of o.stairs || []) treadsIn(o.treads, ...q);
      for (const s of SITES) if (s.p === p && !s.back && !s.dug && s.ground) { addPoly(into(o.floors, tint(s.bg, .82)), s.ground); addWalls(o.walls, s.ground, s.gates.filter(g => Math.abs(g[2] - (deckH(g[0], g[1]) ?? 0)) < 1).map(g => [g[0], g[1], 2.4])); } }
  }
  for (const h of HOUSES) { if (h.p !== p) continue; const here = own || f ? Math.round(h.y / FH) === f && (own || h.host) : !h.host; if (!here) { if (o.up && !h.host) addPoly(o.ghost, h.fp); continue; } if (h.shop) { addPoly(into(o.floors, PLANC.shop), h.fp); addWalls(o.walls, h.fp, [[...h.door, 1.1]]); } else { addPoly(o.mass, h.fp); addWalls(o.walls, h.fp, []); } }
  for (const b of B) {
    if (b.p !== p) continue; const g = shown(b, f); if (g >= b.hi) { if (!own) addPoly(o.ghost, footAt(b, b.hi - 1)); continue; } if (g < b.lo) continue; const Q = footAt(b, g), open = openAt(b, g), k = b.dist;
    if (!open) { addPoly(into(o.locked, k), Q); addWalls(o.walls, Q, []); continue; }
    addPoly(into(o.floors, k), Q); const D = freeDoors(b, g); addWalls(o.walls, Q, D); if (f || own) D.forEach(sill); addPoly(o.cores, inFrame(b.F, boxPoly([-CW, 1.1, coreEnd(b), 4.1])));
    const t = floorType(b, g); if (t[0] === 'priv' && LEVEL[t[1]] !== 'open') for (const u of units(b, g)) { const s = u.r ? -1 : 1, W = pts(b, g).map(q => [s * q[0], s * q[1]]), add = (a, c, z) => { const R9 = clipTo(W, a, c, z); if (R9.length > 2) addPoly(into(o.locked, k), inFrame(b.F, R9.map(q => [s * q[0], s * q[1]]))); }; add(u.ends[0] ? -99 : u.xa, u.ends[1] ? 99 : u.xb, u.z0); if (u.back) add(u.back.xa, u.back.xb, u.back.z0); }
  }
  PLANS9.set(key, o); return o;
}
/** The decks of a hanging quarter that belong to floor f, with their huts and stairs. */
function rigPlan(o, f, Q9) {
  const s = Q9.site, F = s.F, poly = q => sitePoly(F, ...q), at9 = y => Math.round(y / FH) === f; addPoly(o.rim, RIM[s.p]); for (const a of s.air) if (at9(a[5]) && a[0] === 'deck') addPoly(o.walk, poly(a.slice(1, 5))); if (Q9.bridge) { const b = RIG.bridge, q = RIG.cafe; if (f === rigFloors()[1]) addPoly(o.walk, poly([b.x - .9, b.z0, b.x + .9, b.z1])); if (at9(RIG.Y[3])) addPoly(o.walk, Array.from({ length: 24 }, (_, i) => toW(F, q.x + Math.sin(i / 12 * Math.PI) * q.r, q.z + Math.cos(i / 12 * Math.PI) * q.r))); }
  for (const [n, a, b, c, d, k, , side, w] of Q9.huts) if (at9(Q9.Y[k])) { const Q = poly([a, b, c, d]), door = toW(F, ...{ n: [w, b], s: [w, d], w: [a, w], e: [c, w] }[side]); addPoly(n.startsWith('home') ? o.mass : into9(o.floors, tint(s.bg, .8)), Q); addWalls(o.walls, Q, [[...door, 1.2]]); }
  for (const [x, z, y, r, n = 16] of Q9.flights) if (at9(y) || at9(y - n * .2)) { const l = n * .28, [u, v] = toW(F, x + COS[r] * l / 2, z - SIN[r] * l / 2); treadsIn(o.treads, mkFrame(u, v, F.a + (r + 1) * HPI), 1.6, l); }
}
const into9 = (m, k) => m.get(k) || m.set(k, new Path2D()).get(k);
/** Steps, seen from above: w metres wide and l long, in a frame whose z runs along them. */
function treadsIn(path, F9, w, l) { for (const s of [-1, 1]) { path.moveTo(...toW(F9, s * w / 2, -l / 2)); path.lineTo(...toW(F9, s * w / 2, l / 2)); } const n = Math.round(l / .9); for (let i = 0; i <= n; i++) { const z = -l / 2 + l * i / n; path.moveTo(...toW(F9, -w / 2, z)); path.lineTo(...toW(F9, w / 2, z)); } }
/** Draw it. t is the weight of a wall in metres; `focus` the district the picture is about. */
function paintPlan(x, p, f, t = WALLW, focus = null, wide = false) {
  const o = planPaths(p, f), own = p === GIANT.p, far = k => focus && k.c && k !== focus, wall = PLANC.wall, line = (path, c, w) => { x.strokeStyle = c; x.lineWidth = w; x.stroke(path); }, strip = (c, w) => { x.strokeStyle = c; x.lineWidth = w; for (const Q of o.strips) { x.beginPath(); for (const q of Q) x.lineTo(...q); x.stroke(); } };
  x.save(); x.lineJoin = 'miter'; x.lineCap = 'butt'; x.miterLimit = 3;
  if (o.up) { x.fillStyle = '#f1f4f2'; x.fill(o.rim); line(o.rim, PLANC.faint, t); x.fillStyle = PLANC.ghost; x.fill(o.ghost); } else { line(o.rim, wall, t * 2); x.fillStyle = own ? PLANC.mass : PLANC.floor; x.fill(o.rim); }
  if (own || f) { line(o.walk, wall, t * 2); strip(wall, 2.4 + t * 2); x.fillStyle = PLANC.floor; x.fill(o.walk); strip(PLANC.floor, 2.4); }
  if (!own) { const e = PLAT[p].s, X = stopX(p); x.strokeStyle = MAPC.station; x.lineWidth = 2.2; if (f >= 0 && f <= 3) { x.beginPath(); x.moveTo(X - (f ? 0 : e * 24), 0); x.lineTo(X + e * 110, 0); x.stroke(); } }
  for (const [c, g] of o.halls) { x.fillStyle = c; x.fill(g); }
  if (!own) { x.fillStyle = PLANC.mass; x.fill(o.mass); } else { x.save(); x.clip(o.walk); x.fillStyle = PLANC.mass; x.fill(housesIn(o, p, f)); x.restore(); }
  for (const [k, g] of o.floors) { x.fillStyle = k.c ? tint(k.c, far(k) ? .93 : .86) : k; x.fill(g); }
  for (const [k, g] of o.locked) { line(g, wall, t); x.fillStyle = tint(k.c, far(k) ? .72 : .45); x.fill(g); }
  hallPlan(x, p, f, t); x.fillStyle = wall; if (!wide) x.fill(o.cores); line(o.treads, wall, t * .42); line(o.walls, wall, t);
  x.restore();
}
const housesIn = (o, p, f) => o.homes ??= (() => { const g = new Path2D(); for (const h of HOUSES) if (h.p === p && !h.shop && Math.round(h.y / FH) === f) addPoly(g, h.fp); return g; })();
/** The station: its two platforms, and the line between them. */
function hallPlan(x, p, f, t) {
  const Q = hallP(p), thru = through(p), c = MAPC.station, s = PLAT[p].s, open = f === 3 || !f && !thru; if (thru && f !== 3) return; if (f > 3 || f < 0) return; const g = new Path2D(), w = new Path2D(); addPoly(g, Q); x.fillStyle = open ? tint(c, .86) : tint(c, .5); x.fill(g); const rail = (a, b) => { x.strokeStyle = c; x.lineWidth = 2.2; x.beginPath(); x.moveTo(a, 0); x.lineTo(b, 0); x.stroke(); };
  if (thru) rail(-CU * M - 60, CU * M + 60); else if (open) rail(stopX(p) - s * 24, stopX(p) + s * 29.5); if (!f) { x.save(); x.setLineDash([1.1, .9]); x.strokeStyle = PLANC.wall; x.lineWidth = t * .7; x.stroke(g); x.restore(); return; }
  addWalls(w, Q, open ? [...GATES[p].filter(g => g.used).map(g => [g.x, g.z, 2.4]), ...(thru ? [[Q[0][0], 0, 5], [Q[1][0], 0, 5]] : [[s > 0 ? Math.max(Q[0][0], Q[1][0]) : Math.min(Q[0][0], Q[1][0]), 0, 5]])] : []); x.strokeStyle = PLANC.wall; x.lineWidth = t; x.stroke(w);
}
// ---------- words and signs on a plan: three sizes, no more
const TAGH = 27;
/** Where w × h pixels lie best in an outline on the paper: clear of its walls and of what is there already. Null if they do not fit. */
function placeIn(S2, Q, w, h) {
  const u = Q.map(q => q[0]), v = Q.map(q => q[1]), [a, c, b, d] = [Math.min(...u), Math.min(...v), Math.max(...u), Math.max(...v)], cx = u.reduce((s, q) => s + q, 0) / u.length, cy = v.reduce((s, q) => s + q, 0) / v.length; let best = null;
  for (let i = 0; i <= 14; i++) for (let k = 0; k <= 14; k++) { const X = lerp(a + w / 2, b - w / 2, i / 14), Y = lerp(c + h / 2, d - h / 2, k / 14), lost = S2.hits(X - w / 2 - 7, Y - h / 2 - 7, w + 14, h + 14) * 30 + Math.hypot(X - cx, Y - cy) * .06; if (best && 16 - lost <= best[0]) continue; /* could not be better, however far the walls are */ const P9 = [-.5, 0, .5].flatMap(e => [-.5, 0, .5].map(g => [X + e * w, Y + g * h])); if (!P9.every(q => inPoly(Q, ...q))) continue; let m = 40; for (const q of P9) Q.forEach((e, n) => { const g = Q[(n + 1) % Q.length], l = (g[0] - e[0]) ** 2 + (g[1] - e[1]) ** 2 || 1, t = clamp(((q[0] - e[0]) * (g[0] - e[0]) + (q[1] - e[1]) * (g[1] - e[1])) / l, 0, 1); m = Math.min(m, Math.hypot(lerp(e[0], g[0], t) - q[0], lerp(e[1], g[1], t) - q[1])); }); if (m < 3) continue; const s = Math.min(m, 16) - lost; if (!best || s > best[0]) best = [s, X, Y]; }
  return best;
}
const liftBox = (S2, b, f) => { const Q = inFrame(b.F, boxPoly([-CW, 1.1, coreEnd(b), 4.1])).map(q => S2.at(...q)), u = Q.map(q => q[0]), v = Q.map(q => q[1]); return [Math.min(...u), Math.min(...v), Math.max(...u) - Math.min(...u), Math.max(...v) - Math.min(...v)]; };
/** The address of a tower: always the same size, wherever its floor has room for it, with what the floor is for below it. */
function towerTag(S2, b, f0, far, wide) {
  const { x, s } = S2, f = shown(b, f0); if (f >= b.hi || f < b.lo) return; const Q = footAt(b, f).map(q => S2.at(...q)), [r0, r1, r2, r3] = S2.rect; if (!Q.some(q => q[0] > r0 && q[0] < r0 + r2 && q[1] > r1 && q[1] < r1 + r3)) return; const open = openAt(b, f), t = floorType(b, f), h = wide ? 19 : TAGH, w = wide ? h : h * 1.85, c = far ? tint(b.dist.c, .45) : b.dist.c;
  if (open && !wide) { S2.mark(...liftBox(S2, b, f), 1.5); const [u, v] = S2.at(...toW(b.F, (coreEnd(b) - CW) / 2, 2.6)), k = s * .62; x.fillStyle = '#fff'; for (const q of [-1, 1]) { x.beginPath(); x.moveTo(u + q * k * 1.1 - k * .75, v + q * k * .55); x.lineTo(u + q * k * 1.1 + k * .75, v + q * k * .55); x.lineTo(u + q * k * 1.1, v - q * k * .75); x.fill(); } }
  x.save(); x.textAlign = 'center'; x.textBaseline = 'middle'; let L = [], at9 = null; if (!wide && !far && open && t[0] === 'pub' && t[1] !== 'lobby') { const n = typeName(t); font(x, 500, 19); for (const T of [[n], n.split(' ')]) { const q = placeIn(S2, Q, Math.max(w, ...T.map(q => x.measureText(q).width)), h + 6 + T.length * 21); if (q && q[0] > -8) { L = T; at9 = q; break; } } }
  at9 ??= placeIn(S2, Q, w, h) || [0, Q.reduce((a, q) => a + q[0], 0) / Q.length, Q.reduce((a, q) => a + q[1], 0) / Q.length]; const X = at9[1], top = at9[2] - (h + (L.length ? 6 + L.length * 21 : 0)) / 2, Y = top + h / 2; if (far && S2.hits(X - w / 2, top, w, h) > 1.2) { x.restore(); return; }
  x.fillStyle = c; x.beginPath(); x.roundRect(X - w / 2, top, w, h, h * .22); x.fill(); if (!wide) symbol(x, b.dist.name, X - h * .44, Y, h * .32); x.fillStyle = '#fff'; font(x, 700, h * .78); x.fillText(b.no, X + (wide ? 0 : h * .45), Y + h * .06); S2.mark(X - w / 2, top, w, h, 3);
  x.fillStyle = INK; font(x, 500, 19); L.forEach((q, i) => { const n = x.measureText(q).width; S2.mark(X - n / 2, top + h + 6 + i * 21, n, 21, 2); x.fillText(q, X, top + h + 16 + i * 21); }); x.restore();
}
/** A way to another floor: up or down, and which floor it leads to. */
function floorBadge(S2, X, Y, up, f, lift) { const { x } = S2, h = 24, t = floorTag(f); x.save(); x.textAlign = 'left'; x.textBaseline = 'middle'; font(x, 700, 19); const tw = x.measureText(t).width, n = 9 + 13 + 4 + tw + 10; S2.mark(X - n / 2, Y - h / 2, n, h, 3); x.fillStyle = PLANC.wall; x.strokeStyle = '#fff'; x.lineWidth = 3; x.beginPath(); x.roundRect(X - n / 2, Y - h / 2, n, h, lift ? 5 : h / 2); x.stroke(); x.fill(); arrowSym(x, up ? 0 : 4, X - n / 2 + 15.5, Y, 6.5, '#fff'); x.fillStyle = '#fff'; x.fillText(t, X - n / 2 + 26, Y + 1.5); x.restore(); }
/** Stairs and glass lifts between the decks, on both of the floors they join. */
function stepBadges(S2, f) { for (const s of STEPS) { if (s.p !== S2.p) continue; const g = s.base ? s.base.f : 0; if (g !== f && s.u.f !== f || !S2.inside(s.x, s.z, 20)) continue; floorBadge(S2, ...S2.at(s.x, s.z), g === f, g === f ? s.u.f : g, !!cageOf(s)); } }
function siteTags(S2, f = 0) { for (const s of f ? S2.p === 0 ? [{ ...WEIR.site, mid: toW(WEIR.site.F, ...weirPt(deckFloors(WEIR).indexOf(f), 11, 0)) }] : [{ ...RIG.site, ...f === rigFloors()[3] ? { name: 'The Low Point', bg: '#2f8f88', mid: toW(RIG.site.F, 35, 8.6) } : { mid: toW(RIG.site.F, 33.5, f === rigFloors()[1] ? 16 : 3) } }] : SITES) if (s.p === S2.p && !s.back && S2.inside(...s.mid, 30)) { font(S2.x, 700, 19); const [X, Y] = S2.at(...s.mid), w = S2.x.measureText(s.name).width + 19, [u, v] = S2.room(X, Y, w, 27, [[0, 0], [0, 26], [0, -26], [0, 48], [0, -48], [w * .5, 0], [-w * .5, 0], [w * .5, 30], [-w * .5, 30], [w * .5, -30], [-w * .5, -30], [0, 74], [0, -74]]); S2.mark(u - w / 2, v - 13, w, 27, 4); nameTag(S2.x, s.name, u, v, s.bg); } }
function nameTag(x, t, X, Y, c, size = 19) { x.save(); x.textAlign = 'center'; x.textBaseline = 'middle'; font(x, 700, size); const w = x.measureText(t).width + size, h = size * 1.42; x.fillStyle = c; x.beginPath(); x.roundRect(X - w / 2, Y - h / 2, w, h, h * .22); x.fill(); x.fillStyle = '#fff'; x.fillText(t, X, Y + size * .08); x.restore(); }
const stationTag = (S2, X, Y, wide) => { S2.mark(X - 58, Y - 20, 116, 40, 5); nameTag(S2.x, 'Station', X, Y, MAPC.station, wide ? 22 : 27); };
/** What light, solid and dark mean, in one line. */
function openKey(x, X, y) { x.save(); font(x, 500, 23); x.textAlign = 'left'; [['Open to all', '#fff'], ['Private', '#b9c1c0'], ['Lift', PLANC.wall]].reduce((a, [t, c]) => { x.fillStyle = c; x.strokeStyle = PLANC.wall; x.lineWidth = 2.5; x.beginPath(); x.rect(a + 2, y - 19, 28, 22); x.fill(); x.stroke(); x.fillStyle = MAPC.soft; x.fillText(t, a + 40, y); return a + 66 + x.measureText(t).width; }, X); x.restore(); }
