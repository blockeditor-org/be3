// Where every sign points. An address is read from the left, and a sign needs only the first part of it that differs from where it
// hangs: another platform, a district of this one, a tower of this district. So each sign names all platforms, all districts and
// the towers of its own district, and thereby leads to every address there is. The ways are the shortest ones over streets, decks,
// stairs, lifts and floors one may cross, all in one net for a platform, so that no two signs contradict each other.
const RIDE9 = 40, DOOR9 = 12, SIGNNET = [];
const doorPt = (b, o, k) => toW(b.F, o.x + Math.sin(o.a) * k, o.z + Math.cos(o.a) * k);
/** The doors of a tower that signs may lead through. */
const doorsFor = (b, f) => f < b.hi && f >= b.lo && (f !== b.g || !b.sealed) ? openings(b, f).filter(o => o.to !== 'Terrace') : [];
class SignNet {
  constructor(p, W) {
    this.p = p; this.W = W; this.T = B.filter(b => b.p === p); this.R = []; this.at = []; this.room = new Map(); let n = 0; for (const w of W) { w.net = this; w.from = n; w.N.forEach((q, i) => { this.at[n + i] = { w, i }; }); n += w.N.length; w.doors9 = []; w.ends9 = []; }
    const node = q => { this.at.push(q); return this.at.length - 1; }, tie = (a, z, l, e = {}) => { (this.R[z] ??= []).push({ a, z, l, ...e }); }, decks = new Map(W.filter(w => w.u).map(w => [w.u.name, w])), street = W[0]; this.trains = node({ trains: 1 });
    for (const w of W) { w.N.forEach((q, i) => { for (const e of q.e) { const j = w.id.get(e); if (j !== undefined) tie(w.from + i, w.from + j, Math.hypot(q.x - e.x, q.z - e.z) + (q.y !== e.y ? 6 : 0) + .4, { walk: 1 }); } }); for (const [q, l] of w.halts) { const i = w.near(...q); if (i >= 0) { tie(w.from + i, this.trains, l, { q, aim: q }); w.ends9.push([i, 'Station']); } } }
    for (const s of STEPS) if (s.p === p) { const v = W.find(w => w.u === (s.base || null)), w = W.find(w => w.u === s.u); if (!v || !w) continue; const q = toW(s.F, 0, -3.8), r = toW(s.F, .4, -3.5), i = v.near(...q), j = w.near(...r), l = (s.y1 - s.y0) * 3; if (i < 0 || j < 0) continue; tie(v.from + i, w.from + j, l, { q, aim: [s.x, s.z] }); tie(w.from + j, v.from + i, l, { q: r, aim: [s.x, s.z] }); w.ends9.push([j, 'Street']); }
    const E = this.T.flatMap(b => { const o = []; for (let f = b.lo; f < b.hi; f++) { const D = doorsFor(b, f); if (D.length) o.push([b, f, D]); } return o; }); for (const [b, f] of E) this.room.set(b.id * 128 + f + 32, node({ b, f, open: f === b.g || levelOf(b, f) === 'open' }));
    for (const [b, f, D] of E) {
      const me = this.in(b, f); for (const [c, g] of E) if (c === b && g !== f) tie(me, this.in(b, g), RIDE9 + Math.abs(f - g) * 2, { ride: g });
      for (const o of D) {
        if (o.to === 'Trains') { tie(me, this.trains, 5, { o }); continue; } const c = !decks.has(o.to) && this.T.find(q => q.name === o.to); if (c) { const z = this.in(c, f); if (z !== undefined) tie(me, z, DOOR9 + 2 + Math.hypot(b.x - c.x, b.z - c.z) * .5, { o }); continue; }
        const w = f === b.g && !o.deck ? street : decks.get(o.to); if (!w) continue; const q = doorPt(b, o, 1.3), i = w.near(...q); if (i < 0) continue; tie(me, w.from + i, DOOR9, { o }); tie(w.from + i, me, DOOR9, { q, aim: doorPt(b, o, -.8) }); w.ends9.push([i, b]); w.doors9.push(i);
      }
    }
    // the way to each place: tables, and views of them for each level
    this.tab = new Map(); for (const b of this.T) this.lay(b, E.filter(e => e[0] === b).map(e => this.in(b, e[1]))); for (const d of DIST[p]) this.lay(d, E.filter(e => e[0].dist === d).map(e => this.in(e[0], e[1]))); this.lay('Station', [this.trains]); this.lay('Street', street.N.map((_, i) => i));
    // where the numbers of a district are given: in it, and wherever the way from there to one of its towers leads. Elsewhere its name will do
    this.know = new Map(DIST[p].map(d => { const K = new Uint8Array(this.at.length), Q = []; this.at.forEach((q, i) => { if ((q.w ? q.w.dist[q.i] : q.b?.dist) === d) { K[i] = 1; Q.push(i); } }); while (Q.length) { const i = Q.pop(); for (const b of d.T) { const e = this.tab.get(b).e[i]; if (e && !K[e.z]) { K[e.z] = 1; Q.push(e.z); } } } return [d, K]; }));
    for (const w of W) { const cut = A => A.subarray(w.from, w.from + w.N.length); w.know = new Map([...this.know].map(([d, K]) => [d, cut(K)])); for (const [t, { d, e }] of this.tab) { if (t === 'Street' && !w.u) continue; const nx = new Int32Array(w.N.length).fill(-1), ex = []; w.N.forEach((_, i) => { const k = e[w.from + i]; if (k) k.walk ? nx[i] = k.z - w.from : ex[i] = k; }); w.tab.set(t, { d: cut(d), nx, ex }); } }
  }
  in(b, f) { return this.room.get(b.id * 128 + f + 32); }
  /** The shortest ways to any of some places. Nobody is led across a floor that is not open to all, except to the tower it is in. */
  lay(t, src) {
    const n = this.at.length, d = new Float64Array(n).fill(1e9), e = [], H9 = [], put = (k, i) => { let c = H9.push([k, i]) - 1; while (c) { const q = (c - 1) >> 1; if (H9[q][0] <= H9[c][0]) break; [H9[q], H9[c]] = [H9[c], H9[q]]; c = q; } }, S9 = new Set(src); for (const i of src) { d[i] = 0; put(0, i); }
    while (H9.length) {
      const [k, i] = H9[0], z = H9.pop(); if (H9.length) { H9[0] = z; let c = 0; for (;;) { let q = c * 2 + 1; if (q >= H9.length) break; if (q + 1 < H9.length && H9[q + 1][0] < H9[q][0]) q++; if (H9[q][0] >= H9[c][0]) break; [H9[q], H9[c]] = [H9[c], H9[q]]; c = q; } }
      if (k > d[i] || this.at[i].b && !this.at[i].open && !S9.has(i)) continue; for (const r of this.R[i] || []) { const a = this.at[r.a], l = r.walk && t.dist && a.w.dist[a.i] !== t.dist ? r.l * 3 : r.l /* numbers lead through their own district wherever that is possible */, s = k + l; if (s < d[r.a] - 1e-6) { d[r.a] = s; e[r.a] = r; put(s, r.a); } }
    }
    this.tab.set(t, { d, e });
  }
  /** What to look for on the signs at a node on the way to t. */
  aim(i, t) { return t.dist && !this.know.get(t.dist)[i] ? t.dist : t; }
  /** What the signs at a node have to name: districts, towers where their numbers are given, and the trains. */
  wants(i) { return [...DIST[this.p].flatMap(d => this.know.get(d)[i] ? d.T : [d]), 'Station']; }
  /** The room somebody on a floor starts from. From a floor with no way out that is any other, by the lift. */
  start(b, f, t) { const i = this.in(b, f); if (i !== undefined) return [i, null]; let r = null, m = 1e8; for (let g = b.lo; g < b.hi; g++) { const k = this.in(b, g); if (k === undefined) continue; const c = (t ? this.tab.get(t).d[k] : 0) + Math.abs(f - g) * 2; if (c < m) { m = c; r = [k, g]; } } return r; }
  /** From inside a tower: which floor to ride to, null for none, and the door to take there. */
  out(b, f, t) { const { e } = this.tab.get(t), s = this.start(b, f, t); if (!s) return null; let k = e[s[0]], g = s[1]; while (k && k.ride !== undefined) { g = k.ride; k = e[k.z]; } return k ? { f: g, o: k.o } : null; }
  /** From a node of a level: the lift to take where the level is left, if it is by one. */
  lift(i, t) { const { e } = this.tab.get(t); let k = e[i], l = 0; while (k?.walk) { l += k.l; k = e[k.z]; } const q = k && this.at[k.z]; if (!q?.b) return null; const n = e[k.z]; return n && n.ride !== undefined ? { b: q.b, f: n.ride, l } : null; }
}
/** The other platforms, which all trains go to or by. */
const others = p => [...PS].sort((a, b) => PLAT[a].cx - PLAT[b].cx).filter(q => q !== p).map(q => PLAT[q].name).join(', '), RAIL9 = { bg: '#d2452b' };
/** Places as chips: towers by number under their district, or by its name alone where all of them that are named lie this way. */
function placeChips(p, L, all, own) {
  const T = [], C = []; for (const t of L) t.dist ? T.push(t) : t === 'Station' ? C.push(['Station', { ...RAIL9, pre: 1 }], [others(p), { ...RAIL9, on: 1 }]) : t === 'Street' ? C.push(['Street', { bg: '#3a4a52' }]) : C.unshift([t.ch + ' ' + t.name, { bg: t.c }]);
  for (const d of DIST[p]) if (d !== own) { const Q = T.filter(b => b.dist === d); if (Q.length && Q.length === all.filter(b => b.dist === d).length) { C.unshift([d.ch + ' ' + d.name, { bg: d.c }]); for (const b of Q) T.splice(T.indexOf(b), 1); } }
  return [...chipsOf(T, own, true), ...C];
}
/** All that lies beyond one of the doors `D` on floor g for somebody on floor f of the same tower, but for the tower `T` right behind it. */
function beyondDoor(b, f, g, D, T) { const n = SIGNNET[b.p], s = n?.start(b, f); if (!s) return []; const W9 = n.wants(s[0]).filter(t => t !== b); return placeChips(b.p, W9.filter(t => { const k = n.out(b, f, t); return t !== T && k?.o && (k.f ?? f) === g && D.some(d => k.o.x === d.x && k.o.z === d.z); }), W9, b.dist); }
/** On a floor behind locked doors, over the way out of the lift: which doors are to the left and which to the right. */
function doorLetters(b, f) {
  if (f >= b.hi || floorType(b, f)[0] !== 'priv') return; const x0 = 2.2, side = [[], []]; for (const u of units(b, f)) { const x = (u.r ? -1 : 1) * u.dx; side[x < x0 ? 0 : 1].push(u.letter); }
  const T9 = side.map((L, k) => L.length ? k ? L.sort().join(' ') + ' \ue026' : '\ue022 ' + L.sort().join(' ') : ''), h = .2, o = { bg: '#23282e' }, W = T9.map(t => t ? signW(t, h, o) : 0), w = W[0] + W[1] + .06; if (w < .1) return;
  at(x0, 2.72, 0, 0, () => { box(-w / 2, -.13, -.02, w / 2, .13, .02, 0x23282e, 0); for (const s of [-1, 1]) box(s * (w / 2 - .08) - .012, .13, -.012, s * (w / 2 - .08) + .012, 1, .012, 0x3a4a52, 11); for (const r of [0, 2]) at(0, 0, 0, r, () => { const L = r ? [T9[1].replace(/(.*) .$/, '\ue022 $1'), T9[0].replace(/^. (.*)/, '$1 \ue026')] : T9, V = r ? [W[1], W[0]] : W; if (L[0]) sign(L[0], -w / 2 + .02 + V[0] / 2, 0, .026, h, o); if (L[1]) sign(L[1], w / 2 - .02 - V[1] / 2, 0, .026, h, o); }); });
}
