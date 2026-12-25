// The way to a place, for a player who asks for it. It goes over the same network the residents walk on, so it knows every lift,
// stair and train they do. Nothing here is shown: the lights in the floor and the line on the map are in page/guide.js.
const guide = { on: false, pin: null, home: false, R: null, at: [1e9, 0, 0], due: 0 };
/** Where the player wants to go: the tower pinned on the map, their own flat, or else where the parcel is addressed to. */
function goalNow() {
  if (guide.pin) return { k: 'tower', b: guide.pin, p: guide.pin.p, name: adr(guide.pin) }; if (guide.home && HOME) return { k: 'home', b: HOME.b, f: HOME.f, p: HOME.b.p, u: HOME.U, name: 'home' };
  const j = game.job; return j.h ? { k: 'step', p: j.h.p, name: adrH(j.h), n: j.h.pl.n, pt: [j.x, j.h.y, j.z] } : { k: 'parcel', b: j.b, f: j.f, p: j.b.p, pt: [j.x, j.y, j.z], name: adr(j.b) };
}
/** A spot on a floor of a tower, as the timetable knows its places. */
const spotIn = (b, f, x, z) => ({ pl: placeOf.get(b.id * 64 + f + 16) || { b, f, p: b.p }, x, y: f * FH, z, n: (b.halls.get(f) || coreAt(b, f)).i, ac: 0 });
/** Everywhere the way could begin from here. */
function startsAt(x, y, z) {
  const p = platAt(x), N = NET[p]; if (P.in && !P.in.cage) { const b = P.in, f = clamp(Math.round(y / FH), b.lo, b.hi); return [spotIn(b, f, x, z)]; } if (lift.riding && lift.b.cage) return [spotIn(lift.b, Math.round(y / FH) <= lift.b.lo ? lift.b.lo : lift.b.hi, x, z)];
  if (P.house && P.house.pl?.n) return [{ pl: P.house.pl, x, y, z, n: P.house.pl.n.i, ac: 0 }]; let h = null; for (const g of GRIDS) if (g.p === p) { const c = g.at(x, z); if (c >= 0 && Math.abs(g.H[c] - y) < .35) { h = g.H[c]; break; } }
  const o = (h === null ? [] : reach(p, x, h, z, 3)).filter(r => N.on[r.n.i]).map(r => ({ pl: { p, out: 1 }, n: r.n.i, ac: r.l, x, y, z, pts: r.pts ? r.pts.map(q => [...q]) : [[x, h, z], [r.n.x, r.n.y, r.n.z]] })); if (o.length) return o;
  // on a stair, or somewhere the plan of the streets does not cover: the nearest node will do
  let best = null; for (const n of N) if (N.on[n.i] && n.k !== 'core' && !n.dead) { const d = Math.hypot(n.x - x, (n.y - y) * 3, n.z - z); if (d < 26 && (!best || d < best[0])) best = [d, n]; } return best ? [{ loose: 1, pl: { p, out: 1 }, n: best[1].i, ac: best[0], x, y, z, pts: [[x, y, z], [best[1].x, best[1].y, best[1].z]] }] : [];
}
/** Where the way may end on the goal's own platform. */
function endOf(g, from) {
  if (g.n) return { n: g.n.i, pt: g.pt }; if (g.k !== 'tower') { let x, z; if (g.pt) [x, , z] = g.pt; else at(0, 0, 0, g.u.r, () => { [x, z] = toW(g.b.F, wx(g.u.dx, 2.7), wz(g.u.dx, 2.7)); }); return spotIn(g.b, g.f, x, z); }
  const D = table(g.p, from), N = NET[g.p]; let c = null; for (const n of [...g.b.halls.values(), ...g.b.cores]) if (N.on[n.i] && (!c || D.d[n.i] < D.d[c.i] - .01)) c = n; if (!c) return null; const W = wayOf(g.p, from, c.i); if (!W) return null; const T9 = W.T[W.T.length - 1], f = T9?.inn ?? c.f | 0, [x, z] = toW(g.b.F, LX, LZ); return spotIn(g.b, f, x, z);
}
/** Never first back to a node or out to a door and then past here again. */
function ahead9(P9) { let k = 0, s = 0; const p = P9[0]; for (let i = 2; i < P9.length && s < 9; i++) { const a = P9[i - 1], b = P9[i], u = b[0] - a[0], w = b[2] - a[2], t = clamp(((p[0] - a[0]) * u + (p[2] - a[2]) * w) / (u * u + w * w || 1), 0, 1); s += Math.hypot(u, w); if (Math.abs(b[1] - p[1]) < .3 && Math.hypot(a[0] + u * t - p[0], a[2] + w * t - p[2]) < .8) k = i; } return k ? [p, ...P9.slice(k)] : P9; }
/** Straight across the open instead of from node to node, as far as one can see the way. */
function shorten(P9) {
  if (P9.length < 3) return P9; const p = platAt(P9[0][0]), a = P9[0]; for (let j = P9.length - 1; j > 1; j--) { const b = P9[j], d = Math.hypot(b[0] - a[0], b[2] - a[2]); if (d > 22 || Math.abs(b[1] - a[1]) > .4 || P9.slice(1, j).some(q => Math.abs(q[1] - b[1]) > .4)) continue; const g = gridAt(p, b[0], b[1], b[2]); if (!g) continue; let ok = true; for (let t = .5; t < d && ok; t += .3) { const c = g.at(lerp(a[0], b[0], t / d), lerp(a[2], b[2], t / d)); ok = c >= 0 && Math.abs(g.H[c] - b[1]) < .06 && g.D[c] > .32; } if (ok) return [a, ...P9.slice(j)]; } return P9;
}
/** The line on the floor for a stretch indoors: round the furniture once the floor is there, and straight until then. */
function lineIn(l) {
  if (l.P) return l.P; if (l.pl && (l.pl.h || l.pl.ch)) { indoors(l); return l.P; } if (!l.pl?.b) return []; const y = l.f * FH, w = q => { const [x, z] = toW(l.pl.b.F, ...q); return [x, y, z]; }, o = [w(l.A.q), w(l.Z.q)]; if (l.A.port) o.unshift([l.A.port.x, y, l.A.port.z]); if (l.Z.port) o.push([l.Z.port.x, y, l.Z.port.z]); return o;
}
/** What is left of the way that was found before, if the player is still on it: halfway up a stair there is no other. */
function restOf(R, g) {
  const l = R?.L[0]; if (l?.k !== 'walk' || R.goal.b !== g.b || R.goal.f !== g.f || R.goal.n !== g.n) return null; let best = 2.2, i = -1; l.P.forEach((q, k) => { if (!k) return; const a = l.P[k - 1], v = [0, 1, 2].map(j => q[j] - a[j]), w = v[0] ** 2 + v[1] ** 2 + v[2] ** 2 || 1, t = clamp(((P.x - a[0]) * v[0] + (P.y - a[1]) * v[1] + (P.z - a[2]) * v[2]) / w, 0, 1), d = Math.hypot(a[0] + v[0] * t - P.x, a[1] + v[1] * t - P.y, a[2] + v[2] * t - P.z); if (d <= best) { best = d; i = k; } });
  if (i < 0) return null; const Q = [[P.x, P.y, P.z], ...l.P.slice(i)]; return { ...R, L: [{ ...l, P: Q }, ...R.L.slice(1)], len: R.len - cumul(l.P).pop() + cumul(Q).pop() };
}
/** Works the way out anew: { goal, L: its stretches, len: metres on foot }. A stretch is a walk { P }, a lift { b, f0, f1 } or a train { to }. */
function findRoute() {
  const g = goalNow(), L = [], legsOf = (p, a, b) => { for (const l of compose(p, a, b, 0)) { if (l.k === 'lift') l.f0 !== l.f1 && L.push({ k: 'lift', b: l.b, f0: l.f0, f1: l.f1 }); else { const P9 = l.k === 'out' ? (L.length ? l.P : shorten(l.P)) : null, last = L[L.length - 1]; if (last && last.k === 'walk') last.S.push(P9 || l); else L.push({ k: 'walk', S: [P9 || l] }); } } };
  const cheap = (p, S, to) => { const d = table(p, to).d; return S.reduce((m, a) => a.ac + d[a.n] < m[0] ? [a.ac + d[a.n], a] : m, [1e8, null])[1]; };
  const stage = (p, w, a) => { const Q = NET[p].plat[w].filter(n => Math.abs(n.x - stopX(p)) < 21); return Q.reduce((m, n) => Math.abs(n.x - a) < Math.abs(m.x - a) ? n : m); }, stand = (n, w) => { const x0 = stopX(platAt(n.x)); return { n: n.i, pt: [x0 + T_DOORS.reduce((m, d) => Math.abs(x0 + d - n.x) < Math.abs(x0 + m - n.x) ? d : m), 12, 4.7 * w] }; };
  let p = platAt(P.x), S = null, w = 1; if (P.train) { if (g.p !== p || !P.train.s || P.train.s.at !== g.p) { L.push({ k: 'train', to: g.p, on: true }); } w = P.train.w || 1; p = g.p; S = [stand(stage(p, w, stopX(p)), w)].map(s => ({ ...s, ac: 0 })); }
  else { S = startsAt(P.x, P.y, P.z); if (!S.length) return null; if (S[0].loose) { const o = restOf(guide.R, g); if (o) return o; } if (g.p !== p) { w = LINE.indexOf(p) < LINE.indexOf(g.p) ? 1 : -1; const n = stage(p, w, P.y > 11 ? P.x : stopX(p)), a = cheap(p, S, n.i); if (!a) return null; legsOf(p, a, stand(n, w)); L.push({ k: 'train', from: p, to: g.p, w }); const m = stage(g.p, w, stopX(g.p) + n.x - stopX(p)); p = g.p; S = [{ ...stand(m, w), ac: 0 }]; } }
  const e0 = g.k === 'tower' ? endOf(g, S[0].n) : endOf(g), a = e0 && cheap(p, S, e0.n); if (!a) return null; const e = g.k === 'tower' && a !== S[0] ? endOf(g, a.n) : e0; if (!e || !wayOf(p, a.n, e.n)) return null; legsOf(p, a, e);
  for (const l of L) if (l.k === 'walk') l.P = unbroken(l.S.map(s => Array.isArray(s) ? s : lineIn(s)));
  if (L[0]?.k === 'walk' && !P.train) { const Q = L[0].P; if (Math.hypot(Q[0][0] - P.x, Q[0][2] - P.z) > .3) Q.unshift([P.x, Q[0][1], P.z]); L[0].P = ahead9(Q); } if (lift.riding && L[0]?.k === 'walk' && L[1]?.k === 'lift' && L[1].b === lift.b) L.shift(); return { goal: g, L, len: L.reduce((s, l) => s + (l.k === 'walk' ? cumul(l.P).pop() : 0), 0) };
}
const unbroken = S => { const o = []; for (const Q of S) for (const q of Q) { const l = o[o.length - 1]; if (!l || Math.hypot(q[0] - l[0], q[1] - l[1], q[2] - l[2]) > .05) o.push(q); } return o; };
/** Has the player got there? A parcel says so itself. */
const arrived = () => { const g = goalNow(); return g.k === 'tower' ? P.in === g.b : g.k === 'home' ? atHome() : false; };
/** Keeps the way up to date: after every few steps, and now and then in case a lift has moved. Returns true if it is new. */
function stepRoute(dt) {
  if (!guide.on) return false; if (arrived()) { say(`You are at ${goalNow().k === 'home' ? 'your own door' : goalNow().name + ', ' + goalNow().b.name}.`, 5); guide.on = false; guide.pin = null; guide.home = false; guide.R = null; return true; }
  guide.due -= dt; const a = guide.at, d = Math.hypot(P.x - a[0], P.y - a[1], P.z - a[2]), g = goalNow(), same = guide.R && guide.R.goal.b === g.b && guide.R.goal.f === g.f && guide.R.goal.n === g.n; if (same && guide.due > -2 && d < (guide.due > 0 ? 3 : 1.2)) return false; if (!P.ground && !P.train && !lift.riding && guide.R && same) return false;
  guide.due = 1.5; guide.at = [P.x, P.y, P.z]; const R = findRoute(); if (R || !same) guide.R = R; return true;
}
function toggleGuide() { guide.on = !guide.on; guide.R = null; guide.due = 0; guide.at = [1e9, 0, 0]; if (guide.on && arrived()) { guide.on = false; say('You are there already.', 3); } return guide.on; }
