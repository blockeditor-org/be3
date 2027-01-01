// Who works below the streets, how they get there, and the air that goes round between them and everybody else.
/** The ways of the service level, joined to the streets at the stairs. */
function underNet(p, N) {
  const d = underOf(p); if (!d) return; const W = (u, z, y = FLOOR9) => { const [x, w] = underW(d, u, z); return [x, y, w]; }, M = d.net = {}; for (const [k, [u, z, y]] of Object.entries(d.nodes)) M[k] = mkNode(N, ...W(u, z, y), 'under');
  for (const s of d.ways) {
    const [a, b, how = ''] = s.split(' '), A = M[a], Z = M[b], P = [[A.x, A.y, A.z]], flight = /^\*stairs(\d)/.exec(how); if (flight) { const q = d.stairs[+flight[1]], down = [W(q.u + RUN9 * STEPS9, q.z, 0), W(q.u, q.z)]; P.push(...(A.y > Z.y ? down : down.reverse())); }
    if (how === '*hall') { let u = 9, y = FLOOR9; for (let f = 0; f < 3; f++) { P.push(W(u, -8.2, y)); u -= 18 * RUN9; y -= 3.6; P.push(W(u, -8.2, y)); u -= 1.56; } }
    if (how === '*spiral') { const on = (w, y) => W(Math.cos(w) * 12, Math.sin(w) * 12, y); P.push(on(SPIRAL.a0 / 2, FLOOR9)); for (let i = 0; i < SPIRAL.n; i += 3) P.push(on(spiralAt(i), FLOOR9 - i * .2)); P.push(on(spiralAt(SPIRAL.n - 1) - SPIRAL.step, FLOOR9 - SPIRAL.n * .2)); }
    P.push([Z.x, Z.y, Z.z]); link(A, Z, { pts: P, ...(how ? { w: DETOUR * 3, pen: DETOUR * 3 } : {}) }); // nobody goes down here only to get across
  }
  for (const k of ['gate', 'gate2']) if (!join(p, M[k], 3)) console.warn('stairs below', PLAT[p].name, 'do not meet the street at', k);
}
/** Does something stand between these two points of a floor below? */
const clearBelow = (d, a, b, y, home = false) => {
  const L = Math.hypot(b[0] - a[0], b[1] - a[1]), n = Math.ceil(L / .15), C9 = d.low9 ??= d.cols.filter(c => c[1] < 0), put = (c, x, z) => c[6] && c[6] !== F_WORLD ? toL(c[6], x, z) : [x, z], own = (c, [u, v]) => u > c[0] - .3 && u < c[3] + .3 && v > c[2] - .3 && v < c[5] + .3, sill = c => c[4] > y + .85 && Math.min(c[3] - c[0], c[5] - c[2]) < .16 && Math.max(c[3] - c[0], c[5] - c[2]) > .7;
  for (const c of C9) {
    if (c[4] < y + .15 || c[1] > y + 1.8) continue; const low = c[4] < y + 1.7, mine = low && !sill(c) && own(c, put(c, ...a)); /* what one sits at or leans on is no wall */ if (low && home && (!sill(c) || own(c, put(c, ...a)))) continue;
    for (let i = 1; i <= n; i++) { const near = home || i < 6; if (near && mine && !home) continue; const m9 = near ? .07 : .2, [u, v] = put(c, lerp(a[0], b[0], i / n), lerp(a[1], b[1], i / n)); if (u > c[0] - m9 && u < c[3] + m9 && v > c[2] - m9 && v < c[5] + m9) return false; }
  } return true;
};
/** Tie the places down here to their ways. */
function tieBelow(pl) { const d = pl.under, N = NET[pl.p]; for (const s of pl.slots) { s.n = -1; const L = Object.values(d.net).filter(n => Math.abs(n.y - s.y) < .3).map(n => [Math.hypot(n.x - s.x, n.z - s.z), n]).sort((a, b) => a[0] - b[0]); for (const [l, n] of L) if (l < 14 && N.on[n.i] && clearBelow(d, [s.x, s.z], [n.x, n.z], s.y)) { s.n = n.i; s.ac = l; break; } } }
const roomBelow = (x, y, z) => { const a = y < -.05 && underAir(x, y + .1, z); return a ? a.room || 0 : siteRoom(x, y, z); };
// Hours of the oxygen keepers. They overlap by more than people come late or leave early, so somebody is there day and night.
const WATCH = [[5.2, 15.4], [13, 23], [21, 31.8]];
/** The few trades below. */
function jobBelow(s) {
  if (s.k === 'oxy') return WATCH.map((h, i) => [i < 2 ? 'oxygen keeper' : 'night oxygen keeper', h]); if (s.k !== 'tend') return []; const a = underAir(s.x, s.y + .5, s.z), t = { water: 'water keeper', workshop: 'pipe fitter', filters: 'air technician' }[a && a[0]] || 'air technician'; return [[t, DAYJ], [t, LATE]];
}
const nameBelow = s => underAir(s.x, s.y + .5, s.z)?.[0] === 'hall' ? `the oxygen plant on ${PLAT[s.pl.p].name}` : `the service level under ${PLAT[s.pl.p].name}`;
/** A shift below: a while at one's own post, then off to read a gauge, and back. */
function roundsBelow(c, until, now, go, stay) {
  const s = c.job.s, own = s.k === 'oxy', L = s.pl.slots.filter(q => q.k === 'gauge' && q.n >= 0 && (Math.abs(q.y - s.y) < 1 || own)).sort((a, b) => between(s, a) - between(s, b)).slice(0, own ? 9 : 6); let k = c.id; if (!L.length) return stay(until - now(), 'at work');
  while (until - now() > 160) { stay(30 + c.r() * 40, 'at work'); for (let i = 0; i < 2; i++) { const g = L[k++ % L.length]; if (between(s, g) < 70 && go(g, 9 + c.r() * 9, 'at work')) c.gauges = (c.gauges || 0) + 1; } if (!go(s, 6, 'at work')) break; } if (until > now()) stay(until - now(), 'at work');
}
/** Where a room behind the lanes of Warren is, in words. */
const nameOfBack = n => `${/^(Switch|Pump|Fan|Clean|Quiet|Tool|Reading)/.test(n.name) || n.trade ? 'the ' : ''}${n.trade ? n.trade.toLowerCase() + ' shop' : n.name.toLowerCase()} on ${n.street}`;
/** A shift that goes round the rooms of one chain (city/backs.js): a while in the first, then out to one or two of the others and back, as often as there is time for. */
function roundsOf(c, until, now, go, stay) {
  if (c.job.s.back?.K.act) return millShift(c, until, now, go, stay);
  const s = c.job.s, v = WALK * c.sp, L = s.pl.slots.filter(q => q.k === 'gauge' && q.round === s.round && q.n >= 0), left = () => until - now(), far = (a, b) => between(a, b) / v * 1.15 + 6; let k = c.id + (c.gauges || 0), at2 = c.segs[c.segs.length - 1].s || s;
  while (L.length && left() > 60) {
    if (at2 !== s) { if (far(at2, s) + 40 > left() || !go(s, 5, 'at work')) break; at2 = s; } stay(20 + c.r() * 30, 'at work');
    for (let i = 0, n = 0; i < L.length && n < 2; i++) { const g = L[k++ % L.length], there = far(at2, g), last = there + far(g, s) + 60 > left(); if (g === at2 || there + 20 > left()) continue; /* too late to come back from it: the shift ends there */ if (!go(g, last ? left() - there : 12 + c.r() * 14, 'at work')) continue; at2 = g; n++; c.gauges = (c.gauges || 0) + 1; if (last) break; }
    if (at2 === s && left() < 160) break;
  } if (left() > 0) stay(left(), 'at work');
}
/** The air of a platform is a loop of its own. Everybody breathes in oxygen and breathes out the same oxygen with carbon tied to it; the
 *  plant takes the carbon off again, most of it by machine and some by leaves while the lamps are on. All in grams of oxygen. */
const GASP = 17; // what somebody needs for half an hour
function airDay() {
  for (const d of UNDER) {
    const n = new Array(48).fill(0), p = d.p, a = d.airbook = { air: acct('o', 'air', 'in the air'), out: acct('o', 'air', 'breathed out'), tank: acct('o', 'air', 'in the tanks'), n }; const add = (t0, t1) => { for (let k = Math.ceil(t0 / 60); k * 60 < t1; k++) n[(k % 48 + 48) % 48]++; };
    for (const c of PEOPLE) { let t = c.segs[0].t0; const end = t + DAYS; for (const q of c.segs) { const t1 = Math.min(end, q === c.segs[c.segs.length - 1] ? end : Math.max(t, q.t1)); if (!q.a) { if (q.s.pl.p === p) add(t, t1); } else if (!q.tr) { if (q.a.pl.p === p) add(t, t1); } else { const m = clamp(q.tr.ot, t, t1); if (q.a.pl.p === p) add(t, m); if (q.b.pl.p === p) add(m, t1); } t = t1; } }
    const all = n.reduce((s, v) => s + v, 0) * GASP, leaves = Math.round(all * .12), day = k => k >= 12 && k < 40; a.all = all; a.leaves = leaves; let l0 = 0, m0 = 0; for (let k = 0; k < 48; k++) { const t = k * 60, l1 = Math.floor(leaves * clamp(k - 11, 0, 28) / 28), m1 = Math.floor((all - leaves) * (k + 1) / 48); handOver(t + 1, a.air, a.out, n[k] * GASP); handOver(t + 2, a.tank, a.air, n[k] * GASP); handOver(t + 30, a.out, a.tank, m1 - m0); if (day(k)) { handOver(t + 31, a.out, a.tank, l1 - l0); l0 = l1; } m0 = m1; }
    settle(a.air, 900000); settle(a.out, 5000); settle(a.tank, 60000);
  }
}
