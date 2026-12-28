// The small things of a day: washing hands, cooking, a load of washing, the copier, a book from the shelf. They are fitted into the
// long stays of the finished plan, in the same rooms and within the same time, so nothing anybody else goes by moves: whoever is at
// a desk from nine to twelve still is, but gets up twice.
/** By the kind of place: seconds, and what somebody says they are doing. */
const VISIT = {
  wc: [11, 'in the washroom'], wash: [7, 'washing my hands'], cook: [17, 'cooking'], laundry: [9, 'doing the washing'], hang: [13, 'hanging up the washing'], shelf: [7, 'looking for a book'], dress: [8, 'choosing what to wear'], shower: [17, 'taking a shower'],
  copy: [9, 'copying something'], brew: [11, 'making coffee'], board: [15, 'working something out on the board'], mail: [14, 'sorting the post'], vend: [7, 'getting something to drink'], lift: [24, 'lifting weights'], post: [5, 'posting a letter'], bin: [4, 'throwing something away'], water: [13, 'watering the plants'], drink: [6, 'having a drink of water'],
  tune: [32, 'playing a tune'], climb: [26, 'climbing'], punch: [18, 'training'], call: [14, 'on the telephone'],
};
/** During what, in which places, and which errands with how likely each is. Several joined by + are done one after another. */
const HABITS = [
  [/breakfast|supper|at home|resting/, null, { 'wc+wash': .3, wash: .15, 'laundry+hang': .1, laundry: .07, hang: .3, shower: .1, dress: .2, shelf: .06, water: .1 }], [/at work/, /office|lab|works|clinic|studio/, { brew: .55, copy: .55, plates: .15, board: .4, 'wc+wash': .5, shelf: .25, vend: .3, wash: .2, call: .3 }],
  [/at work/, /lobby/, { mail: 1, bin: .3 }], [/at school/, null, { plates: .12, 'wc+wash': .25, wash: .1, shelf: .12 }], [/training/, null, { lift: .6, climb: .85, punch: .5, vend: .3, shower: .3, 'wc+wash': .2 }], [/reading|gallery|pictures|arcade/, null, { shelf: .8, vend: .4, 'wc+wash': .1 }], [/baths/, null, { shower: .6, 'wc+wash': .2 }], [/meeting somebody|having a drink|lunch|supper/, /lobby|cafe/, { tune: .7, bin: .3, water: .2, drink: .3, post: .3, vend: .3 }],
  [/air|chatting|lunch|drink|shopping/, null, { crates: .4, browse: .6, bin: .35, water: .45, drink: .5, tune: .3, post: .6, vend: .5, 'wc+wash': .15 }],
];
const VISITS = { n: 0, by: {}, runs: new Map() };
/** The places of one kind that are nearest to a seat and that this person may use: of the same flat or firm, or everybody's. */
function usesNear(c, s, k) {
  const L = s.pl.uses; if (!L) return []; const out = s.pl.out, bed = c.bed, own = s.pl === bed.pl; return L.filter(o => o.k === k && (out ? o.n >= 0 && s.n >= 0 && Math.abs(o.y - s.y) < (s.k === 'swim' ? 2 : .3) && Math.hypot(o.x - s.x, o.z - s.z) < 26 : (o.u === s.u || o.u < 0) && (!own || o.rm === undefined || o.rm < 0 || o.rm === bed.rm))).sort((a, b) => near2(a, s) - near2(b, s)).slice(0, 4);
}
/** Books somebody at one free place after another. Gives the new stretch of the day, or null if it does not fit before `until`. */
function errand(c, from, kinds, t, until, back) {
  const P = []; let cur = from; for (const k of kinds) { const [d, act] = VISIT[k]; let done = false; for (const s of usesNear(c, from, k)) { const w = travel(c, cur, s, t), t1 = w.t1 + d; if (t1 > until || !free(s, w.t1 - 1, t1 + 2)) continue; w.act = act; P.push(w, { s, t0: w.t1, t1, act }); cur = s; t = t1; done = true; break; } if (!done) return null; }
  const w = travel(c, cur, back, t); if (w.t1 > until || w.t1 - w.t0 > 45) return null; w.act = P[P.length - 1].act; P.push(w); for (const q of P) if (!q.a) { book(q.s, q.t0 - 1, q.t1 + 2); VISITS.n++; VISITS.by[q.s.k] = (VISITS.by[q.s.k] || 0) + 1; if (q.s.k === 'laundry') { let L = VISITS.runs.get(q.s); if (!L) VISITS.runs.set(q.s, L = []); L.push([mod(q.t0 + 6), 75]); } } return P;
}
function visits() {
  for (const c of PEOPLE) {
    if (c.baby || c.age < 5) continue; const S = c.segs, r = rng(c.id * 17 + 5); let cooked = 0; for (let i = 1; i < S.length - 1; i++) {
      const q = S[i], w = S[i - 1]; if (q.a || q.ev || q.with || q.load || q.wq || q.s.pose === 2 || q.s.o && q.s.o.staff === q.s || !q.s.pl.uses) continue;
      // a meal at home is cooked first
      if (/breakfast|supper/.test(q.act) && w.a && w.a.pl === q.s.pl && !w.tr && !w.hold && !w.with && isHome(c, q.s) && c.age > 11 && !(cooked & (q.act[7] === 'b' ? 1 : 2)) && r() < .8) { const P = errand(c, w.a, ['cook'], w.t0, q.t1 - 12, q.s); if (P) { cooked |= q.act[7] === 'b' ? 1 : 2; S.splice(i - 1, 1, ...P); q.t0 = P[P.length - 1].t1; i += P.length - 1; } }
      const H9 = HABITS.find(h => h[0].test(q.act) && (!h[1] || h[1].test(q.s.pl.type || ''))); if (!H9 || ['farm', 'load', 'drop', 'stock', 'nurse', 'teach'].includes(q.s.k)) continue;
      // one after another, never two in a row without a while in between
      let cur = q, at = i; const L = Object.entries(H9[2]).sort(() => r() - .5); for (const [k, p] of L) { if (r() > p) continue; const len = cur.t1 - cur.t0; if (len < 34) break; const t = cur.t0 + Math.min(len * (.2 + r() * .3), 90 + r() * 120), P = errand(c, cur.s, k.split('+'), t, cur.t1 - 8, cur.s); if (!P) continue; const rest = { ...cur, t0: P[P.length - 1].t1 }; cur.t1 = t; S.splice(at + 1, 0, ...P, rest); at += P.length + 1; cur = rest; } i = at;
    }
  }
}
