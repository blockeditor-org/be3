// Putting things away: coat and shoes off by the door and on again before going out, a locker and a cabin before a swim, the plates
// before a meal, a book into the drawer before sleep. Each is a stop on a way that is in the plan anyway.
Object.assign(VISIT, {
  coat: [6, 'seeing to my coat and shoes'], peg: [4, 'hanging up my coat'], locker: [6, 'putting my things in a locker'], change: [9, 'getting changed'], plates: [6, 'getting things from the cupboard'], drawer: [4, 'putting my book away'], browse: [11, 'looking through the clothes'], crates: [8, 'looking over what is in the crates'],
});
const STOPS = { in: {}, out: {}, none: {} }, stopped = (way, k) => { STOPS[way][k] = (STOPS[way][k] || 0) + 1; return true; }, noStop = k => { STOPS.none[k] = (STOPS.none[k] || 0) + 1; return false; };
/** A bag is set down for a moment; both hands full is another matter. */
const light = q => !q.hold || q.hold === 'bag' || q.hold === 'thing';
const tied = q => q.lead || q.with || q.mates || q.joint || q.wq || q.load;
const stopAt = (s, t0, k, dir) => { const D = VISIT[k][0]; book(s, t0 - 1, t0 + D + 1); VISITS.n++; VISITS.by[k] = (VISITS.by[k] || 0) + 1; return { s, t0, t1: t0 + D, act: VISIT[k][1], dir }; };
/** On the way that ends at stay i + 1, stop at a place of kind k close to it. */
function stopIn(c, i, k) {
  const S = c.segs, q = S[i], n = S[i + 1]; if (!q?.a || !n || n.a || tied(q) || tied(n) || !light(q) || n.ev && n.ev.k !== 'fee') return noStop(k); const D = VISIT[k][0], t = q.t1; for (const s of usesNear(c, n.s, k)) {
    if (!free(s, t - 1, t + D + 1)) continue; const w = travel(c, s, n.s, t + D); if (n.t1 - w.t1 < 6 || n.act === 'asleep' && n.t1 - w.t1 < 5.3 * HOUR || w.t1 - w.t0 > 30) return noStop(k); w.act = n.act; if (q.hold) w.hold = q.hold; q.b = s; q.L = null; n.t0 = w.t1; S.splice(i + 1, 0, stopAt(s, t, k, 1), w); return stopped('in', k);
  } return noStop(k);
}
/** Everything somebody does at home before the way i, back to the last long rest, x seconds sooner: up a little earlier for it. */
function sooner(c, i, x) {
  const S = c.segs, home = c.bed.pl; let j = i - 1; for (; j >= 0; j--) { const q = S[j]; if (tied(q) || (q.a ? q.a.pl !== home || q.b.pl !== home : q.s.pl !== home)) return false; if (!q.a && !q.ev && !USES.has(q.s.k) && j < i - 1 && q.t1 - q.t0 > x + 7) break; } if (j < 0) return false;
  const M = S.slice(j + 1, i).filter(q => !q.a && USES.has(q.s.k)).map(q => [q.s, q.s.busy.find(b => Math.abs(b[0] - mod(Math.floor(q.t0 - 1))) < 2)]); if (M.some(([s, b]) => !b || s.busy.some(e => e !== b && e[0] < b[1] - x && e[1] > b[0] - x - 1))) return false;
  for (const [, b] of M) { b[0] -= Math.ceil(x); b[1] -= Math.floor(x); } S[j].t1 -= x; for (let k = j + 1; k < i; k++) { S[k].t0 -= x; if (k < i - 1) S[k].t1 -= x; S[k].L = null; } return true;
}
/** Before the way i sets off, stop at a place of kind k close to where it starts. */
function stopOut(c, i, k) {
  const S = c.segs, q = S[i], p = S[i - 1]; if (!q?.a || !p || p.a || tied(q) || tied(p) || !light(q)) return noStop(k); const D = VISIT[k][0]; for (const s of usesNear(c, p.s, k)) {
    // from there it is less far to the lift, so there is no need to leave that much sooner
    const w = travel(c, p.s, s, 0), r = q.R?.[0]?.find(e => !e.b.cage), core = o => { const [x, z] = toL(o.pl.b.F, o.x, o.z); return Math.abs(x - LX) + Math.abs(z - LZ); }, late = r && s.pl.b ? clamp((core(p.s) - core(s)) / (WALK * c.sp) * .7, 0, Math.max(0, r.t - q.t0) * .4) : 0, t0 = q.t0 + late - D, start = t0 - w.t1, least = p.ev ? 14 : 6; if (w.t1 > 30) return noStop(k); if (!free(s, t0 - 1, t0 + D + 1)) continue; if (start - p.t0 < least && !(k === 'coat' && sooner(c, i, least - (start - p.t0)))) return noStop(k);
    w.t0 = start; w.t1 = t0; w.act = q.act; if (q.hold) w.hold = q.hold; p.t1 = start; q.a = s; q.t0 = t0 + D; q.L = null; S.splice(i, 0, w, stopAt(s, t0, k, -1)); return stopped('out', k);
  } return noStop(k);
}
/** Where somebody goes without coat and shoes: 1 at home, 2 in class, 0 elsewhere. */
const indoorsAt = (c, s) => isHome(c, s) ? 1 : c.role === 'kid' && s.pl.type === 'p:school' && (s.pl.uses || []).some(o => o.k === 'peg' && o.u === s.u) ? 2 : 0;
const wayIn = (c, q) => { const a = indoorsAt(c, q.a); return a && q.a.pl === q.b.pl && a === indoorsAt(c, q.b) ? a : 0; };
/** What stands out before a shop is looked through by whoever is taking the air nearby. */
function browsers() {
  for (const pl of PLACES) { const L = pl.out && (pl.uses || []).filter(s => s.k === 'browse'); if (!L || !L.length) continue; for (const c of PEOPLE) for (let i = 1; i < c.segs.length; i++) { const q = c.segs[i]; if (q.a || q.s.pl !== pl || q.ev || tied(q) || q.t1 - q.t0 < 34 || c.age < 12 || c.job?.s === q.s) continue; const s = L.find(o => o.busy.length < 9 && Math.abs(o.y - q.s.y) < 3 && Math.hypot(o.x - q.s.x, o.z - q.s.z) < 60); if (!s) continue;
    const t = q.t0 + 8 + (q.t1 - q.t0 - 34) * rng(c.id * 7 + 3)(), w = travel(c, q.s, s, t), t1 = w.t1 + VISIT.browse[0]; if (!free(s, w.t1 - 1, t1 + 1)) continue; const back = travel(c, s, q.s, t1); if (back.t1 > q.t1 - 6) continue; w.act = back.act = VISIT.browse[1]; const rest = { ...q, t0: back.t1 }; c.segs.splice(i + 1, 0, w, stopAt(s, w.t1, 'browse', 0), back, rest); q.t1 = t; i += 4; } }
}
function putAway() {
  browsers();
  for (const c of PEOPLE) {
    const S = c.segs, able = !c.baby && c.age > 4; if (able) for (let i = 1; i < S.length - 1; i++) {
      const q = S[i], p = S[i - 1], n = S[i + 1]; if (!q.a || p.a || n.a || p.dir || n.dir) continue; const a = indoorsAt(c, p.s), z = indoorsAt(c, n.s), same = a === z && p.s.pl === n.s.pl;
      if (a && !same && stopOut(c, i, a === 1 ? 'coat' : 'peg')) i += 2; if (z && !same && stopIn(c, i, z === 1 ? 'coat' : 'peg')) i += 2; if (same && a === 1) { if (n.act === 'asleep') { if (stopIn(c, i, 'drawer')) i += 2; } else if (/breakfast|supper/.test(n.act) && c.age > 8 && stopIn(c, i, 'plates')) i += 2; }
      const wet = s => s.k === 'swim' || s.pl.type === 'gym' && ['run', 'lift', 'play', 'climb', 'punch'].includes(s.k); if (wet(n.s) && !(wet(p.s) && p.s.pl === n.s.pl)) { if (n.s.k === 'swim' && stopIn(c, i, 'change')) i += 2; if (stopIn(c, i, 'locker')) i += 2; } else if (wet(p.s) && p.s.pl !== n.s.pl) { if (stopOut(c, i, 'locker')) { i += 2; } if (p.s.k === 'swim' && stopOut(c, i, 'change')) i += 2; }
    }
    // when they go about without their coat: from, to, where, and the stops at which it comes off and goes on again
    const L = c.off = []; let run = null; const end = (t, stop) => { if (run) { run[1] = t; run[4] = stop; L.push(run); run = null; } };
    S.forEach((q, i) => { const k = q.a ? wayIn(c, q) : indoorsAt(c, q.s); if (run && k !== run[2]) { const p = S[i - 1]; p.dir < 0 && !p.a ? end(p.t1, p) : end(q.a ? q.t0 + Math.min(2, (q.t1 - q.t0) / 3) : q.t0, null); } if (k && !run) { const p = S[i - 1]; run = [q.dir > 0 && !q.a ? q.t0 : p && p.a ? p.t1 - Math.min(2, (p.t1 - p.t0) / 3) : q.t0, 0, k, q.dir > 0 && !q.a ? q : null, null]; } }); if (run) end(S[S.length - 1].t1 + 1, null);
    // and when in what one swims in
    S.forEach((q, i) => { if (q.a || q.s.k !== 'swim') return; const mid = j => (S[j].t0 + S[j].t1) / 2, at9 = way => { let t = null; for (let j = i + way; S[j] && (S[j].a ? S[j].a.pl === S[j].b.pl : S[j].s.pl === q.s.pl); j += way) if (!S[j].a && S[j].dir === -way) { if (S[j].s.k === 'change') return mid(j); t = mid(j); } return t; }; L.unshift([at9(-1) ?? q.t0, at9(1) ?? q.t1, 3, null, null]); });
  }
}
/** What somebody goes without just now: see c.off. */
function offNow(c, T = c.T) { const L = c.off; if (L) for (const r of L) if (T >= r[0] && T < r[1]) return r; return null; }
