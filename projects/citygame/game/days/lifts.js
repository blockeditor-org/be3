// Lifts. One car in every tower. Its day is worked out beforehand from everybody's walks: people press, wait in front of the
// doors, get in, and the car stops for all of them in turn. The player rides the same car: a stop for the player is put
// between the others, which then run a few seconds late until the car has a quiet moment again.
const LSPD = 10, LA = 4, ESPD = 28, EA = 16, CAR_CAP = 12, STAIR_L = 10.8;
/** Seconds for a run of so many floors, and how far the car has come after some of them. With nobody in it the car goes several times as fast. */
const runTime = (n, bare) => { const d = Math.abs(n) * 4, V = bare ? ESPD : LSPD, A = bare ? EA : LA; return d <= V * V / A ? 2 * Math.sqrt(d / A) : d / V + V / A; };
const runAt = (d, t, bare) => { const V = bare ? ESPD : LSPD, A = bare ? EA : LA, T2 = runTime(d / 4, bare); if (t <= 0) return 0; if (t >= T2) return d; const ta = Math.min(V / A, T2 / 2), v = A * ta; if (t < ta) return A * t * t / 2; if (t < T2 - ta) return A * ta * ta / 2 + v * (t - ta); return d - A * (T2 - t) ** 2 / 2; };
/** Does the car leave this stop with nobody in it? The player counts, in the tower the player is in. */
const bareFrom = (S, me = false) => !me && !((S.s || S).lit || []).length;
const runOn = (A, Z, me = false) => runTime(Z.f - A.f, bareFrom(A, me));
const byStairs = (f0, f1) => Math.abs(f1 - f0) <= 4;
/** How long people have to reckon with at the lift of a tower, minute by minute of real time: learned from earlier runs. */
const busyAt = (b, t) => { const s = typeof BUSY !== 'undefined' && BUSY[b.id]; return s ? (s.charCodeAt(Math.floor(mod(t) / 60)) - 35) * 1.5 : 12; };
const hopTime = (b, f0, f1, t) => f0 === f1 ? 0 : byStairs(f0, f1) ? Math.abs(f1 - f0) * STAIR_L / WALK : 5 + runTime(f1 - f0) + busyAt(b, t);
// ---------- which towers a walk leads through
const WAYS = new Map();
/** Way between two nodes, always the same one, with the towers on it and the metres walked between them. */
function wayOf(p, a, b) {
  const key = (p * 8192 + a) * 8192 + b; let w = WAYS.get(key); if (w !== undefined) return w; const N = NET[p], o = wayNodes(p, a, b)?.filter((n, i, L) => !i || N[n].k !== 'core' || N[L[i - 1]].k !== 'core'); if (!o) { WAYS.set(key, null); return null; } w = { o, T: [], d: [0] };
  for (let i = 0; i < o.length; i++) { const n = N[o[i]]; let inn = null, out = null; if (i) { const e = linkOf(N, N[o[i - 1]], n); w.d[w.d.length - 1] += e.l - e.pen; if (n.k === 'core') inn = e.d.f; } if (n.k !== 'core') continue; if (i < o.length - 1) out = linkOf(N, n, N[o[i + 1]]).d.f; w.T.push({ b: n.b, inn, out }); w.d.push(0); }
  WAYS.set(key, w); return w;
}
/** Metres on foot, lifts and stairs in towers not counted. */
const metres = (p, a, b) => { const w = wayOf(p, a.n, b.n); return w ? w.d.reduce((s, d) => s + d, 0) : 60; };
const CORE_F = s => s.pl && s.pl.b ? s.pl.f : null;
/** Extra seconds for all the floors climbed on a way. Ends are slots, or bare nodes. */
function hops(p, a, b, t = 0) { const w = wayOf(p, a.n, b.n); if (!w) return 0; let s = 0; for (const q of w.T) s += hopTime(q.b, q.inn ?? CORE_F(a), q.out ?? CORE_F(b), t + s + 8); return s; }
/** A way as metres and rides: [metres, ride, metres, ...]. */
function parts(p, a, b, end) { const w = wayOf(p, a.n, b.n), D = [a.ac || 0], R2 = []; if (!w) return { D: [30], R: [] }; w.d.forEach((d, i) => { D[D.length - 1] += d; const q = w.T[i]; if (!q) return; const f0 = q.inn ?? CORE_F(a), f1 = q.out ?? CORE_F(b); if (f0 === f1) return; R2.push({ b: q.b, f0, f1, near: byStairs(f0, f1) }); D.push(0); }); D[D.length - 1] += end; return { D, R: R2 }; }
// ---------- a day of all the lifts
const T0 = 3.4 * HOUR;
/** The least time somebody stays at the end of a walk: short errands take what they take, long stays can be cut. */
const needs = (c, i) => { let d = 0; for (let k = i + 1; k < c.segs.length && !(c.segs[k].a && (c.segs[k].a.pl !== c.segs[k].b.pl || c.segs[k].a.pl.out)); k++) { const l = c.segs[k].t1 - c.segs[k].t0; d += l < 30 || c.segs[k].a ? l : Math.max(30, l * .5); } return d; };
function liftDay() {
  const trips = []; for (const c of PEOPLE) c.segs.forEach((q, i) => { if (q.a && (q.a.pl !== q.b.pl || q.a.pl.out)) trips.push({ c, q, i, m: 1, sh: 0, need: needs(c, i) }); });
  const prep = x => { const { q } = x, a = q.a, b = q.b, p = a.pl.p; x.P = q.tr ? [parts(p, a, { n: q.tr.n0.i }, 0), parts(b.pl.p, { n: q.tr.n1.i }, b, b.ac)] : [parts(p, a, b, b.ac)]; x.rides = x.P.reduce((s, k) => s + k.R.length, 0); x.t0 = q.t0; x.t1 = q.t1; }; trips.forEach(prep); let st = {};
  for (let it = 0; it < 10; it++) { const lastRun = it === 9; st = simLifts(trips); st.moved = 0; if (lastRun) break; for (const x of trips) x.start0 = x.done ? Math.max(x.q.t0, x.start) : x.q.t0; for (const x of trips) { if (!x.done) continue; const { q, c, i } = x, dep = q.tr && q.tr.dep, late1 = q.tr ? x.at1 - (dep - 2.8) : -9, late = Math.max(late1, x.done - q.t1), prev = c.segs[i - 1], room = prev ? Math.min(60, (prev.t1 - prev.t0) * .6) : 0;
      if (late1 > 0 && (-x.sh + late1 + .5 > room || it > 3) && it > 0) { const q2 = travel(c, q.a, q.b, x.start0 + 6 + 14 * (it > 3), true); if (q2) { leaveTrain(q.tr); q.tr = q2.tr; q.t1 = Math.max(q.t1, q2.t1); x.m = 1; prep(x); st.moved++; continue; } }
      if (late > .4) { if (x.m > 1) x.m = Math.max(1, x.m - late / 40); else x.sh = Math.max(-room, x.sh - late - .4); st.moved++; } else if (!q.tr && x.done < q.t1 - 2) { if (x.sh < 0) x.sh = Math.min(0, x.sh + Math.min(3, q.t1 - x.done - 1.5)); else if (x.m < 1.2) x.m = Math.min(1.2, x.m + (q.t1 - x.done) / 60); else x.sh = Math.min(x.c.job && prev && prev.s === x.c.job.s ? 9 : 2, x.sh + q.t1 - x.done - 2); } } }
  // what really happens is what counts from here on
  game.liftStat = st; st.squeezed = 0; st.late = 0; st.miss = 0; st.max = 0; for (const x of trips) { const { q, c, i } = x; if (!x.done) { st.lost = (st.lost || 0) + 1; continue; } q.R = x.rec; const a = c.segs[i - 1], z = c.segs[i + 1]; if (a) a.t1 = Math.min(a.t1, x.start); q.t0 = x.start; if (a && a.a) a.t1 = q.t0; else if (a) a.t1 = q.t0; if (q.tr) { if (x.at1 > q.tr.dep - 2) st.miss++; q.tr.arr = Math.min(x.at1, q.tr.dep - 2); q.tr.tb = Math.min(Math.max(q.tr.tb, q.tr.arr), q.tr.dep - 1.6); } if (x.done > q.t1) { st.late++; st.max = Math.max(st.max, x.done - q.t1); q.t1 = x.done; } } fitIn(trips); lineUp();
  for (const c of PEOPLE) for (let i = 1; i < c.segs.length; i++) if (c.segs[i].t0 !== c.segs[i - 1].t1) { if (c.segs[i].a && c.segs[i - 1].t1 > c.segs[i].t0) c.segs[i - 1].t1 = Math.max(c.segs[i - 1].t0 + .2, c.segs[i].t0); c.segs[i].t0 = c.segs[i - 1].t1; }
  for (const c of PEOPLE) for (let i = 1; i < c.segs.length; i++) { const q = c.segs[i], n = c.segs[i + 1]; if (q.t1 >= q.t0 + .05 || !n) continue; q.t1 = q.t0 + .05; n.t0 = q.t1; }
  }
/** Two people at one counter at the same moment: the second waits behind the first. */
function lineUp() {
  const by = new Map(); for (const c of PEOPLE) for (const q of c.segs) if (!q.a && q.s !== c.bed) { let L = by.get(q.s); if (!L) by.set(q.s, L = []); const a = mod(q.t0); L.push({ q, c, a, z: a + q.t1 - q.t0 }); }
  for (const L of by.values()) { if (L.length < 2) continue; L.sort((a, b) => a.a - b.a); for (let i = 1; i < L.length; i++) { const e = L[i]; let n = 0, z = 0; for (let j = Math.max(0, i - 6); j < i; j++) if (L[j].c !== e.c && L[j].z > e.a + .2) { n++; z = Math.max(z, L[j].z); } if (n) { e.q.wq = e.q.t0 + Math.min(z - e.a, (e.q.t1 - e.q.t0) * .8); e.q.wn = n; } } }
}
/** Between two walks: what was planned there, made to fit the time there really is. Long stays give way first. */
function fitIn(trips) {
  const by = new Map(); for (const x of trips) { let L = by.get(x.c); if (!L) by.set(x.c, L = []); L.push(x.i); }
  for (const [c, L] of by) { const S = c.segs; L.forEach((i, n) => { const j = L[n + 1] ?? S.length, D = []; if (j === i + 1) { if (S[j]) S[j].t0 = Math.max(S[j].t0, S[i].t1); return; } const z = S[j] ? S[j].t0 : c.t0 + DAYS; let t = S[i].t1, long = 0, short = 0; for (let k = i + 1; k < j; k++) { const d = S[k].t1 - S[k].t0; D.push(d); S[k].a || d < 30 ? short += d : long += d; } const left = z - t, u = Math.min(1, left / Math.max(short, .01)), v = long ? Math.max(0, left - short * u) / long : 0, w = long ? 1 : left / Math.max(short, .01); for (let k = i + 1; k < j; k++) { const d = D[k - i - 1] * (S[k].a || D[k - i - 1] < 30 ? long ? u : w : v); S[k].t0 = t; t = S[k].t1 = k === j - 1 ? z : t + d; } if (v < .5 && long || u < .9) game.liftStat.squeezed++; }); }
}
function simLifts(trips) {
  const hk = [], hv = []; let hn = 0; const push = (k, v) => { let c = hn++; while (c) { const q = (c - 1) >> 1; if (hk[q] <= k) break; hk[c] = hk[q]; hv[c] = hv[q]; c = q; } hk[c] = k; hv[c] = v; }, pop = () => { const v = hv[0], K = hk[--hn], V = hv[hn]; let c = 0; for (;;) { let q = c * 2 + 1; if (q >= hn) break; if (q + 1 < hn && hk[q + 1] < hk[q]) q++; if (hk[q] >= K) break; hk[c] = hk[q]; hv[c] = hv[q]; c = q; } hk[c] = K; hv[c] = V; return v; };
  const CARS = new Map(), stat = { rides: 0, wait: 0, wmax: 0, W: [] }, car = b => { let L = CARS.get(b); if (!L) CARS.set(b, L = { b, f: b.g, dir: 1, st: 0, on: [], q: [], stops: [], S: null }); return L; };
  const lo = T0 - .16 * DAYS, hi = T0 + 1.16 * DAYS, AG = new Map(); for (const x of trips) { x.done = 0; x.rec = null; let L = AG.get(x.c); if (!L) AG.set(x.c, L = { L: [], n: 0 }); L.L.push(x); }
  // everybody's walks strictly one after the other, over a bit more than a day, so that the evening before is felt
  const nextTrip = (A, t) => { const n = A.L.length, x = A.L[A.n % n], off = (A.n / n | 0) * DAYS + A.k0, s = x.t0 + x.sh + off; A.n++; if (s < hi) push(Math.max(s, t), { x, A, off, k: 0, i: 0, rec: x.P.map(() => []), main: s >= T0 && s < T0 + DAYS }); };
  for (const A of AG.values()) { A.k0 = -DAYS; while (A.L[A.n % A.L.length].t0 + (A.n / A.L.length | 0) * DAYS + A.k0 < lo) A.n++; nextTrip(A, -1e9); }
  const close = (L, t) => { push(t, { L, S: L.S }); }, board = (L, r, t) => { const S = L.S, used = new Set(L.on.map(o => o.sp)); let sp = 0; while (used.has(sp)) sp++; r.sp = sp; r.bt = t; r.S0 = S; L.on.push(r); L.q.splice(L.q.indexOf(r), 1); S.o = Math.max(S.o, t + 1.15); S.last = t; }, fits = (L, r) => L.on.length < CAR_CAP && (!L.on.length || Math.sign(r.f1 - r.f0) === L.dir);
  const open = (L, t) => { L.st = 1; const S = L.S = { f: L.f, a: t, o: t + 2.2, last: t + .15 }; L.stops.push(S); let k = 0; for (const r of L.on.filter(r => r.f1 === L.f)) { r.S1 = S; r.xt = t + 1.4 + .38 * k++; S.last = r.xt - .75; S.o = Math.max(S.o, r.xt + .45); L.on.splice(L.on.indexOf(r), 1); push(r.xt, { ride: r }); }
    const here = L.q.filter(r => r.f0 === L.f); if (!L.on.length && here.length) { const ahead = L.q.some(r => Math.sign(r.f0 - L.f) === L.dir); if (!ahead && !here.some(r => Math.sign(r.f1 - r.f0) === L.dir)) L.dir = -L.dir; } else if (L.on.length && !L.on.some(r => Math.sign(r.f1 - L.f) === L.dir)) L.dir = -L.dir; for (const r of here) if (Math.sign(r.f1 - r.f0) === L.dir && fits(L, r)) board(L, r, S.last + .38); close(L, S.o); };
  const next = (L, t) => { if (!L.on.length && !L.q.length) { L.st = 0; return; } for (let k = 0; k < 2; k++) { let g = null; const d = L.dir; for (const r of L.on) if (Math.sign(r.f1 - L.f) === d && (g === null || (r.f1 - g) * d < 0)) g = r.f1; if (L.on.length < CAR_CAP) for (const r of L.q) if (Math.sign(r.f0 - L.f) === d && Math.sign(r.f1 - r.f0) === d && (g === null || (r.f0 - g) * d < 0)) g = r.f0; if (g === null) for (const r of L.q) if (Math.sign(r.f0 - L.f) === d && (g === null || (r.f0 - g) * d > 0)) g = r.f0; if (g !== null) { if (L.S) L.S.lit = [...new Set(L.on.map(r => r.f1))]; L.st = 2; L.to = g; L.due = t + runTime(g - L.f, !L.on.length); push(L.due, { L, arrive: 1 }); return; } if (L.q.some(r => r.f0 === L.f)) { if (!L.on.length || !k) L.dir = -L.dir; if (L.q.some(r => r.f0 === L.f && fits(L, r) && Math.sign(r.f1 - r.f0) === L.dir)) return open(L, t + .7); continue; } L.dir = -L.dir; } L.st = 0; };
  const step = (e, t) => { const P2 = e.x.P[e.k], v = WALK * e.x.c.sp / e.x.m; push(t + P2.D[e.i] / v, { walk: e }); };
  // a few floors: take the lift if it is right there and going the same way, or idle and quick to come; otherwise the stairs
  const handy = (L, r, t, n) => { const room = L.on.length < CAR_CAP - 2, same = !L.on.length || Math.sign(r.f1 - r.f0) === L.dir; if (!room || !same) return false; if (L.st === 1) return L.f === r.f0 && t < L.S.o - .5 && (L.on.length > 0 || !L.q.some(o => o.f0 === L.f)); if (L.st === 0) return !L.q.length && (L.f === r.f0 || n > 1 && runTime(L.f - r.f0, true) < n * 1.3); return L.to === r.f0 && L.due - t < n * 1.2 && L.q.length < 3 && L.q.every(o => o.f0 !== r.f0 || Math.sign(o.f1 - o.f0) === Math.sign(r.f1 - r.f0)); };
  while (hn) {
    const t = hk[0], e = pop(); if (t > hi + 200) break;
    if (e.x) { e.start = t; step(e, t); }
    else if (e.walk) { const w = e.walk, P2 = w.x.P[w.k]; if (w.i < P2.R.length) { const d = P2.R[w.i], L = car(d.b), r = { b: d.b, f0: d.f0, f1: d.f1, t, w }, up = d.f1 - d.f0, n = Math.abs(up); if (d.near ? !handy(L, r, t, n) : L.q.length + L.on.length > 3 && up <= 6 && up >= -9 || L.q.length > 6 && up <= 10 && up >= -18) { const e = t + n * STAIR_L / (WALK * w.x.c.sp * (d.near ? 1 / w.x.m : 1.1)); w.rec[w.k].push({ b: d.b, f0: d.f0, f1: d.f1, t: t - w.off, xt: e - w.off, foot: 1 }); if (w.main) stat.foot = (stat.foot || 0) + 1; w.i++; step(w, e); continue; } const used = new Set(L.q.filter(o => o.f0 === r.f0).map(o => o.j)); let j = 0; while (used.has(j)) j++; r.j = j; L.q.push(r); if (L.st === 0) { if (L.f === r.f0) { L.dir = Math.sign(r.f1 - r.f0); open(L, t + .3); } else next(L, t); } else if (L.st === 1 && L.f === r.f0 && t < L.S.o - .5 && (L.on.length || !L.q.some(o => o !== r && o.f0 === L.f)) && fits(L, r)) { if (!L.on.length) L.dir = Math.sign(r.f1 - r.f0); board(L, r, Math.max(t + .1, L.S.last + .38)); close(L, L.S.o); } }
      else if (w.k + 1 < w.x.P.length) { w.at1 = t; w.k++; w.i = 0; const tr = w.x.q.tr, gone = Math.max(tr.out + w.off, t); step(w, gone); } else { if (w.main) { w.x.done = t - w.off; w.x.at1 = w.at1 - w.off; w.x.start = w.start - w.off; w.x.rec = w.rec; w.x.off = w.off; } nextTrip(w.A, t + w.x.need); } }
    else if (e.ride) { const r = e.ride, w = r.w; if (w.main) { stat.rides++; const d = r.bt - r.t; stat.wait += d; stat.W.push(d); } w.rec[w.k].push({ b: r.b, f0: r.f0, f1: r.f1, t: r.t - w.off, bt: r.bt - w.off, xt: r.xt - w.off, j: r.j, sp: r.sp, S0: r.S0, S1: r.S1 }); w.i++; step(w, t); }
    else if (e.arrive) { e.L.f = e.L.to; open(e.L, t); } else if (e.L && e.S === e.L.S && e.L.st === 1 && t >= e.S.o - 1e-6) next(e.L, t);
  }
  // keep one day of stops, the same ones for whoever rides past its end
  for (const [b, L] of CARS) { const day = L.stops.filter(s => s.a >= T0 && s.a < T0 + DAYS), same = s => { let m = null, d = 4; for (const q of day) if (q.f === s.f) { const e = Math.abs(mod(q.a - s.a + DAYS / 2) - DAYS / 2); if (e < d) { d = e; m = q; } } return m; }; b.stops = day; for (const s of L.stops) if (!day.includes(s) && s.a > T0 - 90 && s.a < T0 + DAYS + 90) s.same = same(s); for (let k = 0, A = day[day.length - 1], off = DAYS; k < day.length; k++) { const Z = day[k], a = A.o - off + (A.f === Z.f ? .1 : runOn(A, Z)), lag = a - Z.a; if (lag <= .001) break; Z.lag = lag; Z.a += lag; Z.o += lag; A = Z; off = 0; } }
  stat.W.sort((a, b) => a - b); return stat;
}
// ---------- where the car is
/** Stop number i of a tower's day, counted on over midnight, with its times on the running clock. */
const stopNo = (b, i) => { const S = b.stops, n = S.length, k = Math.floor(i / n), s = S[i - k * n]; return { f: s.f, a: s.a + k * DAYS, o: s.o + k * DAYS, s, i }; };
const lastStop = (b, t) => { const S = b.stops; if (!S || !S.length) return null; const k = Math.floor((t - S[0].a) / DAYS), u = t - k * DAYS; let lo2 = 0, hi2 = S.length - 1; while (lo2 < hi2) { const m = (lo2 + hi2 + 1) >> 1; if (S[m].a <= u) lo2 = m; else hi2 = m - 1; } return lo2 + k * S.length; };
const WAITS = .6; // how much a delay for everybody else weighs against the player's own time
const ride2 = { b: null, L: [], late: new Map(), call: null, want: new Set(), me: false }; // the tower the player is in: the stops as they really come
/** State between two stops: height in floors, floor if it stands, how far the doors are open. */
function between2(A, Z, t, me = false) { const q = bareFrom(A, me), dep = Z ? Z.a - runTime(Z.f - A.f, q) : 1e12; if (t <= dep || !Z || Z.f === A.f) return { y: A.f, f: A.f, open: clamp(Math.min((t - A.a) / .5, (A.o - t) / .45), 0, 1), v: 0, A, Z }; const d = Math.abs(Z.f - A.f) * 4, s = Math.sign(Z.f - A.f), y = runAt(d, t - dep, q), y2 = runAt(d, t - dep + .05, q); return { y: A.f + s * y / 4, f: null, open: 0, v: s * (y2 - y) / .05, A, Z }; }
function carAt(b, t = clk) {
  if (ride2.b === b && ride2.L.length) { const L = ride2.L; let k = 0; while (k < L.length - 1 && L[k + 1].a <= t) k++; return between2(L[k], L[k + 1], t, ride2.me); }
  if (b.carT === t) return b.carS; const i = lastStop(b, t); b.carT = t; return b.carS = i === null ? { y: b.g, f: b.g, open: 0, v: 0, A: { f: b.g, a: 0, o: 0 } } : between2(stopNo(b, i), stopNo(b, i + 1), t);
}
/** By how much a stop is late because of the player. */
const lateBy = s => s ? (ride2.late.get(s.same || s) || 0) + ((s.same || s).lag || 0) : 0;
function takeOver(b) { const i = lastStop(b, clk); ride2.b = b; ride2.me = false; ride2.late.clear(); ride2.want.clear(); ride2.call = null; ride2.L = i === null ? [{ f: b.g, a: clk - 9, o: clk - 8 }] : [stopNo(b, i)]; more(); }
function more() { const { b, L } = ride2; if (!b.stops || !b.stops.length) return; let i = -1e9; for (const e of L) if (e.i !== undefined) i = Math.max(i, e.i); while (L.length < 40) { const e = stopNo(b, ++i), z = L[L.length - 1]; const a = Math.max(e.a, z.o + (z.f === e.f ? .3 : runOn(z, e, ride2.me))), w = e.o - e.a; if (a > e.a) { ride2.late.set(e.s, a - e.a); e.a = a; e.o = a + w; } else ride2.late.delete(e.s); L.push(e); } }
/** Push later stops back as far as needed after something was put in at k. An empty car runs faster than one with the player in
 * it, so when the player gets in or out every later ride has to be timed again (all), not just up to the first one that fits. */
function settle2(k, all = false) { const L = ride2.L; for (let m = k + 1; m < L.length; m++) { const z = L[m - 1], e = L[m], w = e.o - e.a, a = Math.max(e.a, z.o + (z.f === e.f ? .3 : runOn(z, e, ride2.me))); if (a <= e.a + 1e-6) { if (all) continue; break; } e.a = a; e.o = a + w; if (e.s) ride2.late.set(e.s, (ride2.late.get(e.s) || 0) + 0); } for (const e of L) if (e.s) { const s0 = stopNo(ride2.b, e.i); const d = e.a - s0.a; d > .02 ? ride2.late.set(e.s, d) : ride2.late.delete(e.s); } }
/** The car shall stop at floor f for the player, as soon as the others allow. Returns the stop. */
function serve(f) {
  const L = ride2.L, t = clk; let k = 0; while (k < L.length - 1 && L[k + 1].a <= t) k++; const st = carAt(ride2.b, t); if (st.f === f) { const e = L[k]; if (t < e.o - .3) { e.o = Math.max(e.o, t + 3); settle2(k); return e; } const n = { f, a: t + .1, o: t + 3.6, me: 1, lit: (L[k].s || L[k]).lit }; L.splice(k + 1, 0, n); settle2(k + 1); return n; }
  let best = null; for (let i = k; i < Math.min(L.length - 1, k + 24); i++) { const A = L[i], Z = L[i + 1]; if (i > k && A.f === f) { A.o = Math.max(A.o, A.a + 3); settle2(i); if (!best || A.a <= best.a) return A; }
    let dep = Math.max(A.o, t); if (i === k && st.f === null) { dep = Z.a - runOn(A, Z, ride2.me); const q = bareFrom(A, ride2.me), d = Math.abs(f - A.f) * 4; if (Math.sign(f - A.f) !== Math.sign(Z.f - A.f) || Math.abs(f - A.f) > Math.abs(Z.f - A.f) || t > dep + runTime(f - A.f, q) - Math.min(q ? ESPD / EA : LSPD / LA, runTime(f - A.f, q) / 2) - .1) continue; if (f === Z.f) continue; }
    if (A.f === f) continue; const F2 = { f }, a = dep + runOn(A, F2, ride2.me), lag = a + 3.4 + (Z.f === f ? .3 : runTime(Z.f - f, bareFrom(A, ride2.me))) - Z.a; const w = a - t + Math.max(0, lag) * WAITS; if (!best || w < best.w) best = { i, a, lag, w }; }
  if (!best) best = { i: L.length - 1, a: Math.max(L[L.length - 1].o, t) + runOn(L[L.length - 1], { f }, ride2.me) }; for (let i = k + 1; i <= best.i; i++) if (L[i].f === f) { L[i].o = Math.max(L[i].o, L[i].a + 3); settle2(i); return L[i]; } const n = { f, a: best.a, o: best.a + 3.4, me: 1, lit: (L[best.i].s || L[best.i]).lit }; L.splice(best.i + 1, 0, n); settle2(best.i + 1); return n;
}
/** The player and the lift: called by standing at the doors, held open by standing in them. */
function stepLift(dt) {
  const b = P.in, R2 = ride2; if (R2.t !== undefined && clk < R2.t - DAYS / 2) for (const e of R2.L) { e.a -= DAYS; e.o -= DAYS; if (e.i !== undefined) e.i -= R2.b.stops.length; } R2.t = clk;
  if (b && R2.b !== b) takeOver(b); if (!R2.b) return; if (Math.abs(clk - R2.L[0].a) > DAYS) takeOver(R2.b); while (R2.L.length > 1 && R2.L[1].a <= clk) R2.L.shift(); if (R2.L.length < 25) more();
  const s = carAt(R2.b), was = lift.moving, f0 = lift.f; lift.b = R2.b; lift.y = s.y * FH; lift.v = s.v; lift.moving = s.f === null; lift.f = s.f === null ? Math.round(s.y) : s.f; lift.open = s.open; lift.to = s.Z ? s.Z.f : s.f; lift.riding = false; lift.lobby = null;
  if (b) { const [lx, lz] = toLocal(b, P.x, P.z), f = Math.round((P.y - .05) / FH), inShaft = lx > 1.5 && lx < 4.05 && lz > 1.3 && lz < 4; lift.riding = inShaft && Math.abs(P.y - lift.y) < 1.4 + Math.abs(s.v) * .1 * lapse; const level2 = Math.abs(P.y - f * FH) < .3;
    if (!inShaft && level2 && Math.abs(lx - 2.8) < 2 && lz < 1.15 && lz > -1.9) { const look = toLocal(b, P.x - Math.sin(P.yaw), P.z - Math.cos(P.yaw)), dx = look[0] - lx, dz = look[1] - lz, u = 2.8 - lx, w = 1.5 - lz, face = (dx * u + dz * w) / Math.hypot(u, w); lift.lobby = f; const e = R2.L.find((q, i) => q.f === f && q.o > clk + .4 && (i || lift.f === f)); if (face > .45 && f >= b.lo && f <= b.hi) { R2.st = (R2.st || 0) + dt; if (R2.st > .25 && (!e || e.a > clk && !e.me && !e.seen)) { if (!R2.call || R2.call.f !== f || Math.abs(clk - R2.call.o) > 30 && R2.call.o < clk) { // one call brings it once, or a busy tower would never catch up
 const n = serve(f); n.seen = 1; R2.call = n; if (lapse < 9) sound.tone(660, .1, .06); } } } else R2.st = 0; } else { R2.st = 0; if (R2.call && R2.call.o < clk) R2.call = null; }
    if (lift.open > .5 && Math.abs(lx - 2.8) < .75 && lz > .75 && lz < 1.6 && Math.abs(P.y - lift.y) < .4) { const e = R2.L[0]; if (e.o < clk + 1.3) { e.o = clk + 1.3; settle2(0); } }
    if (!lift.moving && R2.me !== lift.riding) { R2.me = lift.riding; const e = R2.L[0]; if (e.o < clk) e.o = clk; settle2(0, true); }
    if (lift.riding) { if (lift.moving) { P.y = lift.y + .052; P.vy = 0; P.ground = true; const d = Math.abs(s.Z.f - s.y) * 4; if (d < 7) ensure(b, s.Z.f); } else if (was) { P.y = lift.y + .052; P.vy = 0; } } if (R2.want.size && !lift.moving && lift.open > .4) R2.want.delete(lift.f); if (!lift.riding) R2.want.clear(); }
  if (was && !lift.moving && lapse < 9 && (lift.riding || lift.lobby === lift.f)) sound.ding();
  const p = carPos(); carMesh.visible = true; carMesh.position.set(p.x, lift.y, p.z); carMesh.rotation.y = R2.b.a; drawLanding();
}
/** Panel button: the floor is added to the stops that are already lit. */
function press(f) { if (f === null || f === undefined || !lift.riding) return false; serve(f); if (f !== lift.f || lift.moving) ride2.want.add(f); sound.tone(990, .12, .1); return true; }
/** Floors the car is going to stop at for the people in it. */
const litFloors = () => { const e = ride2.L[0], o = new Set(ride2.want); if (e) for (const q of ride2.L) if (q.s) { if (q.s.lit && q.a <= clk) for (const f of q.s.lit) o.add(f); break; } return o; };
/** The small panel beside the doors: where the car is and when it comes. */
function drawLanding() {
  const D = disp.land ??= new Display(360, 520, 1.1), m = disp.landMesh ??= (() => { const g = new THREE.Group(), q = D.mesh(.46, .665); q.position.z = .012; g.add(q); scene.add(g); return g; })(), b = lift.b, f = P.in === b ? Math.round((P.y - .05) / FH) : null; m.visible = f !== null && !lift.riding && f >= b.lo && f <= b.hi; if (!m.visible) return; const [x0, z0] = toW(b.F, 3.78, 1.02); m.position.set(x0, f * FH + 1.42, z0); m.rotation.y = b.a + Math.PI;
  const e = ride2.L.find((q, i) => q.f === f && (q.a > clk || i === 0 && lift.f === f && lift.open > .2)), called = e && (e.me || e.seen || e.a - clk < 60), here = e && lift.f === f && !lift.moving && lift.open > .2, sec = e ? Math.max(0, Math.ceil(e.a - clk)) : 0, dir = lift.moving ? lift.v > 0 ? '▲' : '▼' : '', now = flo(clamp(Math.round(lift.y / FH), b.lo, b.hi), b), way = here ? Math.sign((ride2.L.find(q => q.a > clk && q.f !== f) || e).f - f) : 0, txt = here ? way > 0 ? 'Going up' : way < 0 ? 'Going down' : 'Step in' : called ? sec > 99 ? 'Coming' : `Here in ${sec} s` : 'Stand here to call';
  D.draw([now, dir, txt].join(), (x, w, h) => { x.fillStyle = '#0b0e10'; x.fillRect(0, 0, w, h); x.textAlign = 'center'; x.fillStyle = PAPER; font(x, 500, 34); x.fillText('Lift is at', w / 2, 60); x.fillStyle = '#ffb35a'; font(x, 700, 150); x.fillText(now, w / 2, 205); font(x, 700, 60); x.fillText(dir, w / 2, 285); x.beginPath(); x.arc(w / 2, 375, 40, 0, 7); x.fillStyle = called || here ? '#ffb35a' : '#39424c'; x.fill(); x.fillStyle = PAPER; fit(x, txt, 600, 44, w - 30); x.fillText(txt, w / 2, 480); x.textAlign = 'left'; });
}
// ---------- people at the lift: where they wait, where they stand in the car
const QUEUE = [[2.25, .1], [3.35, .1], [1.75, -.3], [3.85, -.35], [2.45, -.62], [3.2, -.68], [1.2, .15], [4.45, .1], [1.55, -.95], [4.1, -1], [2.2, -1.3], [3.4, -1.35], [.7, -.35], [4.95, -.45], [.15, .2], [5.5, .2], [2.8, -1.7], [1, -1.4], [4.7, -1.5], [-.4, -.3]], CARSPOT = [[3.5, 3.5], [2.1, 3.5], [2.8, 3.52], [3.5, 2.88], [3.5, 2.28], [2.85, 2.93], [2.2, 2.92], [2.87, 2.33], [3.5, 1.72], [2.88, 1.76], [2.22, 2.34], [2.24, 1.78]];
const queueAt = j => QUEUE[j] || [QUEUE[j % 20][0] + .2, QUEUE[j % 20][1] - .3];
/** Position of somebody riding, in the tower's own frame: walks in, turns round, walks out. */
function rideAt(l, t, o) { const q = queueAt(l.r.j), s = CARSPOT[l.r.sp] || CARSPOT[8], u = clamp((t - l.u0) / 1, 0, 1), v = clamp((l.u1 - t) / .95, 0, 1), way = (A, M2, Z, k) => k < .5 ? [lerp(A[0], M2[0], k * 2), lerp(A[1], M2[1], k * 2)] : [lerp(M2[0], Z[0], k * 2 - 1), lerp(M2[1], Z[1], k * 2 - 1)]; const M2 = [2.8 + (s[0] - 2.8) * .3, 1.05]; if (v < 1) { const a = way(s, M2, [2.8, .4], 1 - v); o[0] = a[0]; o[1] = a[1]; o[2] = Math.PI; o[3] = 1; } else { const a = way(q, M2, s, u); o[0] = a[0]; o[1] = a[1]; o[2] = u < .85 ? Math.atan2(s[0] - q[0], s[1] - q[1]) * (1 - u) : Math.PI * clamp((t - l.u0 - .85) / .6, 0, 1); o[3] = u < 1 ? 1 : 0; } return o; }
/** The way up or down the stairs of a tower. */
function stairWay(b, f0, f1) { const P2 = [], up = f1 > f0, add = (x, y, z) => { const [X, Z] = toW(b.F, x, z); P2.push([X, y * FH, Z]); }; add(-3.4, f0, .55); if (up) for (let f = f0; f < f1; f++) { add(-3.45, f, f === f0 ? 1.7 : 2.2); add(-3.4, f, 3.1); add(-2.75, f, 3.4); add(.05, f + .5, 3.4); add(.72, f + .5, 3.1); add(.72, f + .5, 2.1); add(.05, f + .5, 1.85); add(-2.75, f + 1, 1.85); } else for (let f = f0; f > f1; f--) { add(-3.3, f, f === f0 ? 1.5 : 2.2); add(-2.75, f, 1.85); add(.05, f - .5, 1.85); add(.72, f - .5, 2.1); add(.72, f - .5, 3.1); add(.05, f - .5, 3.35); add(-2.75, f - 1, 3.35); add(-3.4, f - 1, 3.1); } add(-3.4, f1, .55); return P2; }
