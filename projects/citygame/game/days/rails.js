// Where people lean on a railing and look out: found on the finished city, wherever a rail stands between a floor and a drop
// and there is room to pass behind. And the ones who see their train standing there and run the last stretch.
const LEANS = 1.07; // how high a railing is, in metres
/** Places along the railings of a platform, in twos and threes an arm's length apart; in Warren also at the portholes of the lanes. */
function railSlots(p) {
  const out = [], r = rng(640 + p); for (const g of GRIDS) if (g.p === p && g.cand && g.D) {
    const by = new Map(); for (const q of g.cand) if (q.s.kind === 'rail') by.has(q.s) ? by.get(q.s).push(q) : by.set(q.s, [q]);
    for (const [s, L] of by) { L.sort((a, b) => a.t - b.t); let next = 1 + r() * 5, n = 0; for (const q of L) { if (q.t < next) continue; const v = leanAt(g, q.x, q.z, s.n); if (!v || out.some(o => Math.abs(o.y - v.y) < 1 && Math.hypot(o.x - v.x, o.z - v.z) < .85)) continue; if (!n) n = 1 + r() * 3 | 0; out.push(v); next = q.t + (--n ? .95 : 6 + r() * 14); } } }
  if (p === GIANT.p) for (const g of GRIDS) if (g.p === p && g.D) { const f = g.u ? g.u.f : 0; for (let i = 0; i < CN; i++) { const u = bayU(i), v = bayV(i); if (!crag().floors[f].way[i] || g.u && !inUp(g.u, u * M, v * M)) continue; BESIDE.forEach(([a, b], k) => { if (!voidAt(f, u + a, v + b) || hsh(u, v, f, k) > .5) return; const d = M / 2 - .5, x = u * M + a * d, z = v * M + b * d, c = g.at(x - a * .1, z - b * .1); if (c >= 0 && !(g.B[c] & 3) && Math.abs(g.H[c] - f * FH) < .05 && g.D[c] > .2) out.push({ x, y: f * FH, z, yaw: Math.atan2(a, b), pose: 0, k: 'port', room: 0 }); }); } }
  return out;
}
/** Somebody leaning on the rail near here, looking the other way than `n`; null if there is none, or no view, or no room. */
function leanAt(g, x, z, n) {
  const nx = Math.sin(n), nz = Math.cos(n), c0 = g.at(x + nx * .3, z + nz * .3), y = c0 < 0 ? NaN : g.H[c0]; if (!(y === y)) return null; const top = (u, w) => { let t = 0; for (const b of HASH.get(hk(Math.floor(u) >> 3, Math.floor(y + .6) >> 3, Math.floor(w) >> 3)) || []) if (b[1] < y + .9 && b[4] > y + .5) { const [a, d] = b[6] ? toL(b[6], u, w) : [u, w]; if (a > b[0] && a < b[3] && d > b[2] && d < b[5]) t = Math.max(t, b[4] - y); } return t; };
  let d = .35, h = 0; for (; d > -.9; d -= .02) if ((h = top(x + nx * d, z + nz * d))) break; if (Math.abs(h - 1.1) > .02) return null; const X = x + nx * (d + .3), Z = z + nz * (d + .3);
  for (const k of [-.3, .3]) if (Math.abs(top(X + nz * k - nx * .33, Z - nx * k - nz * .33) - 1.1) > .02 || top(X + nz * k, Z - nx * k)) return null; for (const k of [.7, 1.1, 1.5]) { const c = g.at(X + nx * k, Z + nz * k); if (c < 0 || Math.abs(g.H[c] - y) > .02 || g.B[c] & 3) return null; } for (let k = .7; k < 2.6; k += .3) { const u = X - nx * k, w = Z - nz * k; if (top(u, w) > 1.2) return null; const c = g.at(u, w); if (c >= 0 && Math.abs(g.H[c] - y) < .5) return null; }
  return { x: X, y, z: Z, yaw: n + Math.PI, pose: 0, k: 'rail', room: 0 };
}
/** The walk to a train that is already standing there: whoever can, runs the last stretch. */
function hurry(c, l, spare) { if (l && l.k === 'out' && spare < TRAIN.dwell - 1 && c.role !== 'old' && l.w > 22 && c.id * 7 % 10 < 7) l.run = Math.min(26, l.w * .25); }
/** How far along such a walk somebody is after u seconds of T; also leaves the speed in l.now. */
function dash(l, L, u, T) { const v = 3.1, D = Math.min(l.run, L * .3), e = Math.min(1.1, D / v), t1 = D / v + e / 2, t0 = T - t1; if (t0 < 1 || L / T > 2.6) { l.now = L / T; return u / T * L; } const v0 = (L - D) / t0; if (u < t0) { l.now = v0; return v0 * u; } const w = u - t0, x = Math.max(0, w - (t1 - e)); l.now = v * (1 - x / e); return L - D + v * w - v * x * x / (2 * e); }
