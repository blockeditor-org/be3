// Finding the way: districts, addresses, direction signs worked out from the real walking graph, landmarks and maps.
// An address is platform, district, tower number, floor, door. Every sign narrows it down by one step.
const DIST = perPlat(), GUIDE = [];
const DNAMES = [[['Bell', '#a85f10'], ['Pear', '#4c7d1c'], ['Fish', '#1d6fa5'], ['Moon', '#68489e'], ['Key', '#ad2f63']], [['Sun', '#a86a00'], ['Anchor', '#1c5aa6'], ['Star', '#7c3c9c'], ['Wave', '#0b7c80'], ['Kite', '#b52f58'], ['Ring', '#3f7a2a']], [['Cup', '#a34a1e'], ['Leaf', '#3f7a2a'], ['Comb', '#8a6a00'], ['Boat', '#1c6a80'], ['Drop', '#7c3c9c']]];
const SYMS = ['Bell', 'Pear', 'Fish', 'Moon', 'Key', 'Sun', 'Anchor', 'Star', 'Wave', 'Kite', 'Ring', 'Cup', 'Leaf', 'Comb', 'Boat', 'Drop'], symChar = n => String.fromCharCode(0xe000 + SYMS.indexOf(n)), arrowChar = k => String.fromCharCode(0xe020 + (k + 8) % 8);
/** Symbols in a box from -1 to 1, one colour each. */
const SYM = {
  Bell(x) { x.beginPath(); x.moveTo(-.85, .55); x.quadraticCurveTo(-.5, .3, -.5, -.2); x.quadraticCurveTo(-.45, -.8, 0, -.82); x.quadraticCurveTo(.45, -.8, .5, -.2); x.quadraticCurveTo(.5, .3, .85, .55); x.closePath(); x.fill(); x.beginPath(); x.arc(0, .72, .2, 0, 7); x.fill(); },
  Pear(x) { x.beginPath(); x.arc(0, .35, .55, 0, 7); x.fill(); x.beginPath(); x.arc(0, -.2, .34, 0, 7); x.fill(); x.beginPath(); x.moveTo(-.5, .15); x.lineTo(-.32, -.3); x.lineTo(.32, -.3); x.lineTo(.5, .15); x.fill(); x.lineWidth = .13; x.beginPath(); x.moveTo(0, -.45); x.lineTo(.08, -.9); x.stroke(); x.beginPath(); x.ellipse(.36, -.74, .28, .13, -.4, 0, 7); x.fill(); },
  Fish(x) { x.beginPath(); x.moveTo(.92, 0); x.quadraticCurveTo(.3, -.72, -.45, 0); x.quadraticCurveTo(.3, .72, .92, 0); x.fill(); x.beginPath(); x.moveTo(-.25, 0); x.lineTo(-.92, -.52); x.lineTo(-.72, 0); x.lineTo(-.92, .52); x.closePath(); x.fill(); },
  Moon(x) { x.beginPath(); x.arc(.05, 0, .82, .95, 5.33); x.arc(.42, 0, .67, 4.98, 1.3, true); x.closePath(); x.fill(); },
  Key(x) { x.lineWidth = .24; x.beginPath(); x.arc(-.48, 0, .34, 0, 7); x.stroke(); x.fillRect(-.16, -.12, 1.06, .24); x.fillRect(.36, 0, .17, .44); x.fillRect(.68, 0, .2, .38); },
  Sun(x) { x.beginPath(); x.arc(0, 0, .44, 0, 7); x.fill(); x.lineWidth = .17; for (let i = 0; i < 8; i++) { const a = i * .7854; x.beginPath(); x.moveTo(Math.cos(a) * .6, Math.sin(a) * .6); x.lineTo(Math.cos(a) * .92, Math.sin(a) * .92); x.stroke(); } },
  Anchor(x) { x.lineWidth = .17; x.beginPath(); x.arc(0, -.68, .18, 0, 7); x.stroke(); x.fillRect(-.09, -.5, .18, 1.3); x.fillRect(-.42, -.34, .84, .17); x.beginPath(); x.arc(0, .08, .7, .25, 2.89); x.stroke(); for (const s of [-1, 1]) { x.beginPath(); x.moveTo(s * .9, .42); x.lineTo(s * .78, -.06); x.lineTo(s * .46, .3); x.fill(); } },
  Star(x) { x.beginPath(); for (let i = 0; i < 10; i++) { const r = i & 1 ? .39 : .95, a = i * .62832; x.lineTo(Math.sin(a) * r, .06 - Math.cos(a) * r); } x.fill(); },
  Wave(x) { x.lineWidth = .2; for (const y of [-.45, 0, .45]) { x.beginPath(); for (let i = 0; i <= 24; i++) x.lineTo(-.88 + i / 24 * 1.76, y + Math.sin(i / 24 * 12.566) * .15); x.stroke(); } },
  Kite(x) { x.beginPath(); x.moveTo(.2, -.95); x.lineTo(.78, -.3); x.lineTo(-.1, .5); x.lineTo(-.42, -.5); x.fill(); x.lineWidth = .1; x.beginPath(); x.moveTo(-.1, .5); x.quadraticCurveTo(-.3, .9, -.55, .62); x.quadraticCurveTo(-.7, .45, -.85, .85); x.stroke(); },
  Ring(x) { x.beginPath(); x.arc(0, 0, .5, 0, 7); x.fill(); x.lineWidth = .13; x.beginPath(); x.ellipse(0, 0, .93, .3, -.45, 0, 7); x.stroke(); },
  Cup(x) { x.beginPath(); x.moveTo(-.75, -.3); x.lineTo(.4, -.3); x.quadraticCurveTo(.4, .6, -.05, .6); x.lineTo(-.3, .6); x.quadraticCurveTo(-.75, .6, -.75, -.3); x.fill(); x.lineWidth = .17; x.beginPath(); x.arc(.45, 0, .26, -1.4, 1.7); x.stroke(); x.fillRect(-.85, .7, 1.35, .14); for (const u of [-.45, -.05]) { x.beginPath(); x.moveTo(u, -.48); x.quadraticCurveTo(u + .22, -.68, u, -.88); x.stroke(); } },
  Leaf(x) { x.beginPath(); x.moveTo(-.7, .7); x.quadraticCurveTo(-.85, -.7, .85, -.85); x.quadraticCurveTo(.75, .75, -.7, .7); x.fill(); x.lineWidth = .15; x.beginPath(); x.moveTo(-.92, .92); x.lineTo(-.6, .6); x.stroke(); },
  Comb(x) { for (let i = 0; i < 7; i++) { const a = i * 1.0472, r = i < 6 ? .58 : 0; x.beginPath(); for (let k = 0; k < 6; k++) x.lineTo(Math.sin(a) * r + Math.cos(k * 1.0472 + .5236) * .29, Math.cos(a) * r + Math.sin(k * 1.0472 + .5236) * .29); x.fill(); } },
  Boat(x) { x.beginPath(); x.moveTo(-.9, .3); x.lineTo(.9, .3); x.lineTo(.55, .75); x.lineTo(-.55, .75); x.fill(); x.beginPath(); x.moveTo(-.02, -.9); x.lineTo(-.02, .16); x.lineTo(-.72, .16); x.fill(); x.beginPath(); x.moveTo(.14, -.6); x.lineTo(.14, .16); x.lineTo(.66, .16); x.fill(); },
  Drop(x) { x.beginPath(); x.moveTo(0, -.95); x.bezierCurveTo(.25, -.4, .62, -.05, .62, .32); x.arc(0, .32, .62, 0, Math.PI); x.bezierCurveTo(-.62, -.05, -.25, -.4, 0, -.95); x.fill(); }
};
function symbol(x, n, cx, cy, r, c = '#fff') { x.save(); x.translate(cx, cy); x.scale(r, r); x.fillStyle = x.strokeStyle = c; x.lineCap = x.lineJoin = 'round'; SYM[n](x); x.restore(); }
/** An arrow turned k eighths to the left of straight ahead. */
function arrowSym(x, k, cx, cy, r, c) { x.save(); x.translate(cx, cy); x.scale(r, r); x.rotate(-k * .7854); x.fillStyle = x.strokeStyle = c; x.lineCap = x.lineJoin = 'round'; x.lineWidth = .26; x.beginPath(); x.moveTo(0, .8); x.lineTo(0, -.7); x.moveTo(-.56, -.2); x.lineTo(0, -.78); x.lineTo(.56, -.2); x.stroke(); x.restore(); }
/** Text in which some characters are symbols; used for the sign atlas. */
const isSym = ch => ch >= '\ue000' && ch < '\ue030', textW = (x, t, s = 44) => { let w = 0; for (const q of t.split(/([\ue000-\ue02f])/)) w += isSym(q) ? s : q ? x.measureText(q).width : 0; return w; };
/** The same without a canvas, for the signs that are part of the city. */
const signTextW = t => { let w = 0; for (const c of t) w += isSym(c) ? 44 : letterW(c); return w; };
function textAt(x, t, X, y, c, s = 44) { for (const q of t.split(/([\ue000-\ue02f])/)) { if (!q) continue; if (isSym(q)) { const k = q.charCodeAt(0) - 0xe000; k < 32 ? symbol(x, SYMS[k], X + s / 2, y - 2, s * .44, c) : arrowSym(x, k - 32, X + s / 2, y - 2, s * .42, c); X += s; } else { x.fillText(q, X, y); X += x.measureText(q).width; } } }

// ---------- districts and numbers
function planDistricts() {
  for (const p of PS) {
    const T = B.filter(b => b.p === p), K = DNAMES[p].length, P = PLAT[p], st = stationXZ(p, 34, 0); let best = null;
    for (let s = 0; s < 60; s++) { const r = rng(s + 1); let C2 = Array.from({ length: K }, () => { const b = T[r() * T.length | 0]; return [b.x, b.z]; }), A = []; for (let i = 0; i < 30; i++) { A = T.map(b => { let k0 = 0, d0 = 1e9; C2.forEach((c, k) => { const d = Math.hypot(c[0] - b.x, c[1] - b.z); if (d < d0) { d0 = d; k0 = k; } }); return [d0, k0]; }); C2 = C2.map((c, k) => { const M2 = T.filter((b, j) => A[j][1] === k); return M2.length ? [M2.reduce((a, b) => a + b.x, 0) / M2.length, M2.reduce((a, b) => a + b.z, 0) / M2.length] : c; }); } const n = C2.map((_, k) => A.filter(a => a[1] === k).length), v = A.reduce((a, q) => a + q[0] ** 2, 0) + (Math.max(...n) - Math.min(...n)) * 300; if (Math.min(...n) > 2 && Math.max(...n) < 10 && (!best || v < best.v)) best = { v, C2, A }; }
    const L = best.C2.map((c, k) => ({ c, T: T.filter((b, j) => best.A[j][1] === k) })).sort((a, b) => Math.atan2(a.c[1], a.c[0] - P.cx) - Math.atan2(b.c[1], b.c[0] - P.cx));
    DIST[p] = L.map((q, i) => { // number the towers along the shortest walk past all of them, starting on the station side
      const Q = q.T, n = Q.length, D = (a, b) => Math.hypot(a.x - b.x, a.z - b.z), M2 = new Map(), go = (m, j) => { const k = m * 16 + j; if (M2.has(k)) return M2.get(k); let r = [m === 1 << j ? Math.hypot(Q[j].x - st[0], Q[j].z - st[1]) : 1e9, -1]; for (let o = 0; o < n; o++) if (o !== j && m >> o & 1) { const e = go(m & ~(1 << j), o)[0] + D(Q[o], Q[j]); if (e < r[0]) r = [e, o]; } M2.set(k, r); return r; };
      let m = (1 << n) - 1, j = 0; for (let k = 1; k < n; k++) if (go(m, k)[0] < go(m, j)[0]) j = k; const O = []; while (j >= 0) { O.unshift(Q[j]); const o = go(m, j)[1]; m &= ~(1 << j); j = o; }
      const [name, c] = DNAMES[p][i], d = { p, i, name, c, ch: symChar(name), T: O, x: q.c[0], z: q.c[1] }; O.forEach((b, k) => { b.dist = d; b.no = k + 1; }); { const ok = O.filter(b => ['none', 'hip', 'gable'].includes(b.hat)), top = (a, b) => topOf(b) - topOf(a), free = ok.filter(b => !HOUSES.some(h => h.host === b)).sort(top); d.mark = free[0] || ok.sort(top)[0] || O[0]; } return d; });
  }
  // a small house is numbered after the tower it stands at, or on
  const n = new Map(); for (const h of HOUSES) { h.near = h.host && !h.up ? h.host : towerAt(h.p, h.x, h.z); h.no = (n.get(h.near) || 0) + 1; n.set(h.near, h.no); }
  numberSites(n);
}
const adr = b => b.dist.name + ' ' + b.no, adrS = b => b.dist.ch + ' ' + adr(b), distBg = d => ({ bg: d.c });
const adrH = h => adr(h.near) + '-' + h.no;
const towerAt = (p, x, z) => { let o = null, m = 1e9; for (const b of B) if (b.p === p) { const d = Math.hypot(b.x - x, b.z - z) - b.rad * .7; if (d < m) { m = d; o = b; } } return o; }, distAt = (p, x, z) => towerAt(p, x, z).dist;
/** 2, 3, 4, 6 becomes 2–4, 6 */
const nums = L => { const a = [...new Set(L)].sort((x, y) => x - y), o = []; for (let i = 0; i < a.length;) { let j = i; while (a[j + 1] === a[j] + 1) j++; o.push(j > i + 1 ? a[i] + '–' + a[j] : j > i ? a[i] + ', ' + a[j] : a[i]); i = j + 1; } return o.join(', '); };
/** Towers as chips: numbers for the district in question, names alone for the others unless all is wanted. */
const chipsOf = (T, own, all = false) => { const M2 = new Map(); for (const b of T) M2.has(b.dist) ? M2.get(b.dist).push(b.no) : M2.set(b.dist, [b.no]); return [...M2].sort((a, b) => (b[0] === own) - (a[0] === own)).map(([d, n]) => [`${d.ch} ${d.name}${all || d === own ? ' ' + nums(n) : ''}`, { bg: d.c }]); };
const signW = (t, h, o) => { const a = TRYING, s = S, q = SP; TRYING = 1; S = signSink(); SP = null; const w = sign(t, 0, -99, 0, h, o)[0]; TRYING = a; S = s; SP = q; return w; };
/** A chip is put together from its district and its numbers, so that the sign texture holds each of them once. */
const partsOf = t => { const m = /^([\ue000-\ue01f] \S+) (.+)$/.exec(t); return m ? [m[1], ...m[2].split(' ')] : [t]; }, chipO = (o, n) => n ? { ...o, pad: .22 } : o, chipW = (t, h, o) => { const P2 = partsOf(t), n = P2.length > 1; return P2.reduce((w, q) => w + signW(q, h, chipO(o, n)), 0); };
function chip(t, x, y, z, h, o) { const P2 = partsOf(t), n = P2.length > 1; let X = x - chipW(t, h, o) / 2; for (const q of P2) { const w = signW(q, h, chipO(o, n)); sign(q, X + w / 2, y, z, h, chipO(o, n)); X += w; } }
/** Chips side by side, centred on x; what does not fit is left out. Returns the width used. */
function chipRow(L, x, y, z, h, max = 99, left = false) { const W = [], g = h * .16; let w = -g; for (const [t, o] of L) { const q = chipW(t, h, o); if (w + g + q > max) break; W.push(q); w += g + q; } let X = left ? x : x - w / 2; W.forEach((q, i) => { chip(L[i][0], X + q / 2, y, z, h, L[i][1]); X += q + g; }); return Math.max(0, w); }
/** The address and the name of a tower on one board. */
function nameBoard(b, y, z, h, W) { const o = { ...INK_SIGN }, a = chipW(adrS(b), h, distBg(b.dist)); let k = h * .8, n = signW(b.name, k, o); if (a + n > W) { k *= (W - a) / n; n = W - a; } const x = -(a + n) / 2; chip(adrS(b), x + a / 2, y, z, h, distBg(b.dist)); sign(b.name, x + a + n / 2, y, z, k, o); }

// ---------- the sky levels: which door leads where
const LVL = new Map();
/** Neighbours of every tower on one level: [tower, metres, what you step onto]. */
function levelNet(p, f) { const k = p * 64 + f + 20; if (LVL.has(k)) return LVL.get(k); const N = new Map(), add = (a, b, l, via) => { N.has(a) ? N.get(a).push([b, l, via]) : N.set(a, [[b, l, via]]); }; for (const q of BRIDGES) if (q.p === p && q.A.f === f) { add(q.A.b, q.Z.b, q.L + 14, q.Z.b.name); add(q.Z.b, q.A.b, q.L + 14, q.A.b.name); } for (const j of JOINS) if (j.sky && j.p === p && j.f === f) { add(j.a, j.b, 14, j.b.name); add(j.b, j.a, 14, j.a.name); } for (const c of CLIMBS) if (c.p === p && f === c.f0 + c.n) { add(...c.ends, 6, c.name); add(c.ends[1], c.ends[0], 6, c.name); } for (const u of UPS) if (u.p === p && u.f === f) { const on = B.filter(b => b.p === p && (b.doors[f] || []).some(d => d.to === u.name)); for (const a of on) for (const b of on) if (a !== b) add(a, b, Math.hypot(a.x - b.x, a.z - b.z), u.name); } LVL.set(k, N); return N; }
/** Metres from a tower to every other along its level and what the way begins with, as if `skip` were shut. */
function levelFrom(b, f, skip = null) { const N = levelNet(b.p, f), D = new Map([[b, [0, null]]]), Q = [b]; while (Q.length) { Q.sort((x, y) => D.get(x)[0] - D.get(y)[0]); const c = Q.shift(), [d, v] = D.get(c); for (const [o, l, via] of N.get(c) || []) { if (via === skip) continue; const e = d + l; if (!(D.get(o)?.[0] <= e)) { D.set(o, [e, v || via]); if (!Q.includes(o)) Q.push(o); } } } return D; }
/** Everything best reached through the door of this name, nearest first. */
/** The boards over a door that leads out: where it goes, and everything that is reached best that way. */
function doorBoards(b, f, d) {
  const T = B.find(o => o.p === b.p && o.name === d.to); if (T) chip(adrS(T), 0, 0, 0, .3, distBg(T.dist)); else sign(d.to, 0, 0, 0, .3, { bg: '#e8553a' });
  const L = beyondDoor(b, f, f, [d], T), rows = [[]]; let w = 0; for (const q of L) { const e = chipW(...[q[0], .17, q[1]]) + .03; if (w + e > 2.6) { rows.push([]); w = 0; } rows[rows.length - 1].push(q); w += e; } rows.forEach((r, i) => r.length && chipRow(r, 0, .3 + i * .2, 0, .17, 2.7));
}
/** Which floors of a tower join a level, for the board in the lobby and the buttons in the lift. */
const joinsOf = (b, f) => { const o = [], N = new Set(); for (const d of b.doors[f] || []) { if (d.join && !d.sky) continue; if (d.deck && !['Trains', 'Terrace', 'Street'].includes(d.to)) N.add(d.to); const T = B.find(q => q.p === b.p && q.name === d.to); if (T) o.push(T); } if (UPS.some(u => u.p === b.p && u.f === f && N.has(u.name) && GATES[b.p].some(g => g.used && g.f === f))) N.add('Station'); return { T: o, decks: [...N] }; };
/** The ways out of a tower on one floor, for the board beside the lift: what each leads to, and where its
 * doors are, in eighths of a turn to the left for somebody who stands in front of the lift and looks at the board. */
function exitsOf(b, f) {
  if (f === b.hi) return b.roofDeck ? [{ to: b.roofDeck.name, T: null, doors: [] }] : [];
  const o = new Map(); for (const d of openings(b, f)) { if (d.join && !d.sky) continue; const T = B.find(q => q.p === b.p && q.name === d.to) || null; if (!o.has(d.to)) o.set(d.to, { to: d.to, T, doors: [] }); o.get(d.to).doors.push({ x: d.x, z: d.z, k: (Math.round(Math.atan2(d.x - LIFTX, d.z) / .7854) + 8) % 8 }); }
  return [...o.values()].sort((u, v) => (u.to === 'Terrace') - (v.to === 'Terrace'));
}
const LIFTX = .3;
/** All floors of a tower from the top down: one row for every floor that leads outside, the others run together by what they are. */
function floorRows(b) { const o = []; for (let f = b.hi; f >= b.lo; f--) { const out = exitsOf(b, f), name = typeName(floorType(b, f)), l = o[o.length - 1]; if (out.some(e => e.to !== 'Terrace')) o.push({ f, to: f, name, out }); else if (l && !l.out && l.name === name) l.f = f; else o.push({ f, to: f, name, open: levelOf(b, f) === 'open' }); } return o; }

// ---------- direction signs on streets and decks
const angD = (a, b) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b)));
const DARK = { bg: '#1c2328', fg: '#ffffff' };
/** Where a post may hang, seen from the middle of a crossing: as near to it as there is room. */
const HANGS = [[0, 0]]; for (const r of [.4, .8, 1.3, 1.9]) for (let k = 0; k < 8; k++) HANGS.push([Math.sin(k * .7854) * r, Math.cos(k * .7854) * r]);
class Way {
  constructor(p, u, g) {
    this.p = p; this.u = u; this.g = g; const P = PLAT[p], N = this.N = u ? u.nav : NAV[p].filter(n => !n.up); this.id = new Map(N.map((n, i) => [n, i])); this.dist = N.map(n => distAt(p, n.x, n.z)); this.posts = []; this.slabs = []; this.tab = new Map(); const T = this.T = B.filter(b => b.p === p);
    // where one walks straight into the station: through its hall on the ground, or through the gates of a walkway
    this.halts = u ? GATES[p].filter(q => q.used && q.f === u.f).map(q => [[q.x + Math.sin(q.a) * 1.2, q.z + Math.cos(q.a) * 1.2], 0]) : through(p) ? [] : [-15, 15, 0].map(z => [[P.cx + P.s * (z ? 46 : 18.6), z], 0]);
  }
  near(x, z, r = 5) { const N = this.N; let o = -1, m = r * r; for (let i = 0; i < N.length; i++) { const a = N[i].x - x, b = N[i].z - z, d = a * a + b * b; if (d < m) { m = d; o = i; } } return o; }
  add(t, S2) { const d = new Float64Array(this.N.length).fill(1e9), nx = new Int32Array(this.N.length).fill(-1), Q = [], src = S2; for (const [q, c] of S2) { const i = this.near(...q); if (i >= 0 && c < d[i]) { d[i] = c; Q.push([c, i]); } } if (!Q.length) return; while (Q.length) { let m = 0; for (let k = 1; k < Q.length; k++) if (Q[k][0] < Q[m][0]) m = k; const [c, i] = Q[m]; Q[m] = Q[Q.length - 1]; Q.pop(); if (c > d[i]) continue; const a = this.N[i]; for (const e of a.e) { const j = this.id.get(e); if (j === undefined) continue; const w = c + Math.hypot(a.x - e.x, a.z - e.z) * (t.dist && this.dist[j] !== t.dist ? 3 : 1) + (a.y !== e.y ? 6 : 0) + .4; /* numbers lead through their own district wherever that is possible */ if (w < d[j] - 1e-6) { d[j] = w; nx[j] = i; Q.push([w, j]); } } } this.tab.set(t, { d, nx, src }); }
  /** What a sign says at a node for somebody going to t: the tower itself where its number is given, else the district. */
  aim(i, t) { return t.dist ? this.net.aim(this.from + i, t) : t; }
  /** How the way to t leaves this level: the last node on it, and the step from there, if there is one. */
  exit(i, t) { const tb = this.tab.get(t); if (!tb || tb.d[i] > 1e8) return null; while (tb.nx[i] >= 0) i = tb.nx[i]; return [i, tb.ex[i] || null]; }
  ahead(i, tb, l = 7) { let j = i, s = 0; while (s < l && tb.nx[j] >= 0) { const k = tb.nx[j]; s += Math.hypot(this.N[j].x - this.N[k].x, this.N[j].z - this.N[k].z); j = k; } return j; }
  /** Which way to go: towards the point some metres on, or into the door or up the stairs if that is nearer. */
  dir(i, t) {
    const tb = this.tab.get(t); if (!tb || tb.d[i] > 1e8) return null; const n = this.N[i], j = this.ahead(i, tb), m = this.N[j]; let q = [m.x, m.z]; if (tb.nx[j] < 0) { if (tb.ex) { const k = tb.ex[j]; if (k && Math.hypot(m.x - n.x, m.z - n.z) < 5) q = k.aim; } else if (Math.hypot(q[0] - n.x, q[1] - n.z) < 1.5) { let bd = 9; for (const [c] of tb.src) { const d = Math.hypot(c[0] - n.x, c[1] - n.z); if (d < bd) { bd = d; q = c; } } } }
    return Math.hypot(q[0] - n.x, q[1] - n.z) < .5 ? null : Math.atan2(q[0] - n.x, q[1] - n.z);
  }
  sees(a, b) { const g = this.g, L = Math.hypot(a.x - b.x, a.z - b.z); if (Math.abs(a.y - b.y) > 4.1) return false; for (let t = .5; t < L; t += .5) { const c = g.at(lerp(a.x, b.x, t / L), lerp(a.z, b.z, t / L)); if (c < 0 || g.B[c] & TALL_) return false; } return true; }
  /** Walk by the signs alone. Calls turn(node) wherever the way leaves the straight line; returns the metres, or -1 when going in circles. */
  walk(i, t, turn) { let s = 0, back = []; const seen = new Map(); turn && turn(i, 1); for (let k = 0; k < 400; k++) { const a = this.aim(i, t), tb = this.tab.get(a); if (!tb || tb.d[i] > 1e8) return -1; if (tb.nx[i] < 0) return s; const key = i; if (seen.has(key) && seen.get(key) === a) return -1; seen.set(key, a); const j = tb.nx[i], n = this.N[i], m = this.N[j], l = Math.hypot(n.x - m.x, n.z - m.z); back.push([i, s]); s += l; let b = null; for (let q = back.length - 1; q >= 0; q--) if (s - l - back[q][1] >= 4.5) { b = this.N[back[q][0]]; break; } if (b && turn) { const e = this.N[this.ahead(i, tb, 5)]; if (Math.hypot(e.x - n.x, e.z - n.z) > 2 && angD(Math.atan2(n.x - b.x, n.z - b.z), Math.atan2(e.x - n.x, e.z - n.z)) > .85) turn(i, 0); } i = j; } return -1; }
  starts() { return this.ends9; }
  needs() { const q = this.need ??= this.count(); return { W: q.W.slice(), all: q.all }; }
  count() { const W = new Float64Array(this.N.length); let all = 0; const S2 = this.starts(); for (const [i, from] of S2) for (const t of [...this.T, 'Station']) if (t !== from && this.tab.has(t)) this.walk(i, t, (n, first) => { const w = first ? .5 : from === 'Station' || t === 'Station' ? 3 : 1; W[n] += w; all += w; }); return { W, all }; }
  /** Set up posts where they help most people first. */
  put(max, sep = 8, first = []) {
    for (const i of first) { const q = this.post(i); if (q) this.posts.push({ i, x: q[0], z: q[1], y: this.N[i].y }); } const { W, all } = this.needs(), N = this.N, dead = new Set(), hit = 7.5; for (const q of this.posts) for (let j = 0; j < N.length; j++) if (W[j] && Math.hypot(N[j].x - q.x, N[j].z - q.z) < hit + 1.5 && this.sees(N[j], q)) W[j] = 0; for (let k = 0; k < 160 && this.posts.length < max; k++) {
      let b = -1, bg2 = all * .004; for (let i = 0; i < N.length; i++) { if (dead.has(i) || this.posts.some(q => { const d = Math.hypot(q.x - N[i].x, q.z - N[i].z); return d < sep && (d < 2.5 || this.sees(N[i], q)); })) continue; let v = 0; for (let j = 0; j < N.length; j++) if (W[j] && Math.abs(N[i].x - N[j].x) < hit) { const d = Math.hypot(N[i].x - N[j].x, N[i].z - N[j].z); if (d < hit) v += W[j] * (1.15 - d / hit * .5); } if (v > bg2) { bg2 = v; b = i; } }
      if (b < 0) break; const at2 = this.post(b); if (!at2) { dead.add(b); continue; } const q = { i: b, x: at2[0], z: at2[1], y: N[b].y }; this.posts.push(q); for (let j = 0; j < N.length; j++) if (W[j] && Math.hypot(N[j].x - q.x, N[j].z - q.z) < hit + 1.5 && this.sees(N[j], q)) W[j] = 0;
    } }
  /** Every way that leads off from here, with what lies along it. */
  ways(i) {
    const own = this.dist[i], o = [], at9 = (a, l) => { let q = o.find(q => angD(q.a, a) < .6); if (!q) o.push(q = { a, L: new Map(), c: [] }); if (l !== undefined && !q.L.has(l)) q.L.set(l, []); return q; }, W9 = this.net.wants(this.from + i); if (this.u) W9.push('Street');
    // a lift within sight is named with the floor to press: what comes after it on the blade is up or down there
    for (const t of W9) { const a = this.dir(i, t); if (a === null) continue; const k = this.net.lift(this.from + i, t), l = k && k.l < 30 ? flo(k.f, k.b) : ''; at9(a, l).L.get(l).push(t); }
    const add = (t, chip) => { const a = this.dir(i, t); if (a !== null) at9(a).c.push(chip); }; lowSign(this, i, add); siteSigns(this, i, add);
    for (const q of o) { q.chips = [...placeChips(this.p, q.L.get('') || [], W9, own), ...q.c]; for (const [l, L] of q.L) if (l) q.chips.push(['Lift to ' + l, { bg: '#23282e', pre: 1, own: 1 }], ...placeChips(this.p, L, W9, own).map(([t, c]) => [t, { ...c, pre: 0, on: 1 }])); }
    return o.sort((a, b) => a.a - b.a);
  }
  post(i) {
    const { p, g } = this, n = this.N[i], L = this.ways(i); if (!L.length) return null; const room = (p === GIANT.p ? rockTop(n.x, n.z, n.y) - n.y : headroom(p, n.x, n.z, n.y)) - BLADE.low - .1, H = bladesHigh(bladesOf(L, n, n.x, n.z, room)), top = BLADE.low + H, keep = (x, y, z) => { (game.posts ??= []).push([x, y, z]); return [x, z]; };
    // a lane is no wider than it has to be: there it hangs from the ceiling
    if (p === GIANT.p) { const up = rockTop(n.x, n.z, n.y) - n.y; if (up < 5 && top < up) for (const [a, b] of HANGS) { const x = n.x + a, z = n.z + b, fn = () => piece('finger post', () => fingerPost(bladesOf(L, n, x, z, room), up)); let bad = !this.sees(n, { x, z, y: n.y }); if (!bad) at(x, n.y, z, 0, () => { bad = clash(tryOn(fn), .012) || !holds9(-.02, up - .02, -.02, .02, up + .08, .02); if (!bad) fn(); }); if (!bad) return keep(x, n.y, z); } }
    const C2 = [], i0 = Math.round((n.x - g.x0) / CS), k0 = Math.round((n.z - g.z0) / CS); for (let b = -22; b <= 22; b++) for (let a = -22; a <= 22; a++) { const c = (k0 + b) * g.nx + i0 + a, d = Math.hypot(a, b) * CS; if (i0 + a < 0 || i0 + a >= g.nx || c < 0 || c >= g.B.length || d > 5.4 || g.B[c] & 7 || g.H[c] !== n.y) continue; C2.push([d, c]); } C2.sort((a, b) => a[0] - b[0]); let tries = 0; const crowded = (x, y, z) => SITES.some(s => s.p === p && (s.free || []).some(q => Math.hypot(q[0] - x, q[1] - z) < q[2] + .5 && Math.abs((s.gates.find(g => Math.hypot(g[0] - q[0], g[1] - q[1]) < 3)?.[2] ?? 0) - y) < 1)) || PLAT[p].spots.some(s => Math.abs(s.y - y) < .5 && Math.hypot(s.x - x, s.z - z) < .6);
    for (const [, c] of C2) { const x = g.x0 + c % g.nx * CS, z = g.z0 + Math.floor(c / g.nx) * CS, y = g.H[c]; if (crowded(x, y, z) || !g.fits(x, z, 0, .24, .24, 0, 0, 0) || inWall(p, x, z, y + 3, .3) || headroom(p, x, z, y) < top + .5 || !this.sees(n, { x, z, y })) continue; if (++tries > 90) break; if (g.put(x, z, 0, .24, .24, () => piece('finger post', () => fingerPost(bladesOf(L, n, x, z, room))))) return keep(x, y, z); }
    // no room to stand: on an arm from a wall instead
    const Q = g.cand.filter(q => ['tower', 'house', 'bank'].includes(q.s.kind) && Math.hypot(q.x - n.x, q.z - n.z) < 5.5).sort((a, b) => Math.hypot(a.x - n.x, a.z - n.z) - Math.hypot(b.x - n.x, b.z - n.z)); tries = 0;
    for (const q of Q) for (const arm of [.5, .9, 1.4]) { const a = q.s.n, x = q.x + Math.sin(a) * arm, z = q.z + Math.cos(a) * arm; if (!this.sees(n, { x, z, y: n.y }) || headroom(p, x, z, n.y) < top + .3 || ++tries > 60) continue; const B2 = bladesOf(L, n, x, z, room).map(b => [b[0] - a, ...b.slice(1)]), fn = () => piece('finger post', () => fingerPost(B2, 0, arm)); let bad = true; at(x, n.y, z, a / HPI, () => { bad = clash(tryOn(fn), .035) || ![BLADE.low - .03, BLADE.low + H + .04].every(y => holds9(-.02, y, -arm - .1, .02, y + .04, -arm - .02)); if (!bad) fn(); }); if (!bad) return keep(x, n.y, z); }
    return null;
  }
}
/** A board with a map on a wall for every district where no slab found room. */
/** The city's books, up on a wall where people pass: two boards a platform. */
function bookBoards(p, g) {
  const board = () => { box(-1.62, .62, -.05, 1.62, 2.46, .05, 0x23282e, 11, 1); for (const s of [-1.45, 1.45]) box(s - .05, 0, -.04, s + .05, .63, .04, 0x3a4a52, 11); putScreen('books', 0, 1.54, .056, 3.1, 1.666); }, up = []; for (const d of DIST[p]) for (const near of [[d.x, d.z], ...d.T.map(b => b.dp[0]).filter(Boolean)]) if (up.length < 2 && up.every(q => Math.hypot(q[0] - near[0], q[1] - near[1]) > 40)) g.wall(['tower', 'bank', 'house'], 3.3, .5, 1, (h, x, z) => { up.push([x, z]); at(0, 0, -.2, 0, () => piece("the city's books", board)); }, { near, r: 24, front: 1.2 }); return up.length;
}
function moreMaps(p, g) { bookBoards(p, g); for (const d of DIST[p]) { const have = SCREENS.filter(s => ['map', 'slab'].includes(s.k) && platAt(s.x) === p && s.y < 11 && distAt(p, s.x, s.z) === d); if (have.length) continue; for (const near of [[d.x, d.z], ...d.T.map(b => b.dp[0]).filter(Boolean), [d.x, d.z]]) if (g.wall(['tower', 'bank', 'house'], 3.6, .5, 1, () => at(0, 0, -.08, 0, () => mapBoard(0, 0, 0)), { near, r: near[0] === d.x ? 40 : 16, ok: q => distAt(p, q.x, q.z) === d })) break; } }
function signposts(p, g) {
  R = 0; G = DETAIL; for (const h of GRIDS) if (h.p === p) for (const n of h.u ? h.u.nav || [] : NAV[p].filter(n => !n.up)) for (const e of n.e) if (e.y === n.y) { const L = Math.hypot(e.x - n.x, e.z - n.z); for (let t = 0; t <= L; t += .4) h.disc(lerp(n.x, e.x, t / L || 0), lerp(n.z, e.z, t / L || 0), .4, LANE); }
  const w = new Way(p, null, g), decks = GRIDS.filter(h => h.p === p && h.u && !h.u.under && h.u.nav.length > 5).map(h => new Way(p, h.u, h)); SIGNNET[p] = new SignNet(p, [w, ...decks]); const own = p === GIANT.p; slabs(w, 2, DIST[p]); moreMaps(p, g); w.put(own ? 70 : 46, own ? 5 : 8, [10, -10].map(z => w.near(...stationXZ(p, 32, z), 6)).filter(i => i >= 0)); GUIDE[p] = [w]; for (const v of decks) { slabs(v, Math.ceil(v.u.area / 700), [null]); v.put(v.posts.length + Math.ceil(v.u.area / (own ? 40 : 190)), own ? 5 : 7); GUIDE[p].push(v); }
}
// ---------- numbers high on the towers, to be read from the end of the street
/** A fin that stands out from a wall at the current frame: the district above, the number below. */
function numberFin(b, y, sz) { const at9 = toW(FR, wx(0, 0), wz(0, 0)), Y = T.y + y, tall = sz * 1.03; if (inWall(b.p, ...at9, Y, .2) || UPS.some(u => u.p === b.p && u.h > Y - tall - 2.4 && u.h < Y + tall && field(u, ...at9) > -.6)) return; // nobody walks into it
  piece('tower number', () => { const o = distBg(b.dist), w = sz * 1.08, h = sz * 2.06, reach = [-1, 1].map(k => reach9(b.p, [.32, .4, .24, .46, .16, .08].map(q => y + k * q * h), w / 2 + .05, w / 2 + 1.6)); if (reach.includes(null)) return; box(-w / 2, y - h / 2, -.09, w / 2, y + h / 2, .09, parseInt(b.dist.c.slice(1), 16), 0); for (const r of [0, 2]) at(0, 0, 0, r, () => { sign(b.dist.ch, 0, y + sz * .5, .1, sz * .94, { ...o, pad: .1 }); sign(String(b.no), 0, y - sz * .5, .1, sz * .98, { ...o, pad: .1 }); }); for (const [q, t] of reach) box(w / 2, q - .04, -.04, t + .03, q + .04, .04, 0x3a4a52, 11); }); }
function towerNumbers(b) { if (b.p === GIANT.p) return; // its towers have no outside to hang them on
  const top = b.hi - b.g, seen = new Set(); for (const [k, up] of [[0, 3], [2, 3], [1, Math.min(8, top - 2)], [3, Math.min(8, top - 2)], [0, top - 1], [2, top - 1]]) { if (up < 2 || k % 2 && up < 6 || up === top - 1 && top < 14 || seen.has(k + ',' + up)) continue; seen.add(k + ',' + up); const W = walls(b, b.g + up), w = W[Math.round(k * W.length / 4) % W.length], sz = up < 5 ? 1 : up < 10 ? 1.35 : 1.9, go = (x, dy) => () => at(x, 0, w.h + .4 + sz * .54, 1, () => numberFin(b, up * FH + 2 + dy, sz)); at(0, 0, 0, w.a / HPI, () => later(...[.12, .4, .8, 1.1, 1.5, 2, 2.6, 3.2].flatMap(e => [0, 2.2, 1.6, 2.8].flatMap(dy => [go(w.x0 + e, dy), go(w.x1 - e, dy)])))); } }
// ---------- landmarks: the sign of each district, five metres tall, on a roof in the middle of it
const mixHex = (a, b, t) => '#' + [1, 3, 5].map(i => Math.round(lerp(parseInt(a.slice(i, i + 2), 16), parseInt(b.slice(i, i + 2), 16), t)).toString(16).padStart(2, '0')).join('');
const col3 = (c, k = 0) => { const h = mixHex(c, '#ffffff', k); return parseInt(h.slice(1), 16); };
/** Round things standing on edge, seen from both sides: a row of blocks along a bent line in the plane of the current frame. */
const wire = (Q, t, d, c, m = 11, shut = false) => { for (let i = 1; i < Q.length + (shut ? 1 : 0); i++) { const a = Q[i - 1], b = Q[i % Q.length], l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1, n = [-(b[1] - a[1]) / l * t / 2, (b[0] - a[0]) / l * t / 2], e = [(b[0] - a[0]) / l * t * .2, (b[1] - a[1]) / l * t * .2], P2 = []; for (let k = 0; k < 8; k++) { const p = k & 1 ? [b[0] + e[0], b[1] + e[1]] : [a[0] - e[0], a[1] - e[1]], s = k & 2 ? 1 : -1; P2.push([p[0] + n[0] * s, p[1] + n[1] * s, k & 4 ? d / 2 : -d / 2]); } hex(P2, c, m); } };
const arcQ = (x, y, r, a0, a1, n = 18, ry = r) => Array.from({ length: n + 1 }, (_, i) => { const a = lerp(a0, a1, i / n); return [x + Math.cos(a) * r, y + Math.sin(a) * ry]; });
const MARKS = {
  Bell(c) { const m = 11; cyl(0, 4.3, 0, .3, .22, .5, 0x3a4a52, 11, 12); blob(0, 3.75, 0, 1.05, c, m); cyl(0, 2.2, 0, 1.35, 1.02, 1.6, c, m, 24); cyl(0, 1.35, 0, 2, 1.35, .85, c, m, 24); cyl(0, 1.2, 0, 2.05, 2.05, .16, col3('#ffd05a'), 14, 24); blob(0, .95, 0, .42, 0x3a4a52, 11); for (const s of [-1, 1]) box(s * 2.5 - .13, -.4, -.13, s * 2.5 + .13, 5.1, .13, 0x5b3f2c, 3); box(-2.7, 4.8, -.17, 2.7, 5.1, .17, 0x5b3f2c, 3); box(-2.8, -.6, -.6, 2.8, -.3, .6, 0x5b3f2c, 3); },
  Pear(c) { blob(0, 1.5, 0, 1.75, c, 7); blob(0, 2.55, 0, 1.4, c, 7); blob(0, 3.45, 0, 1.02, c, 7); beam([0, 4.2, 0], [.35, 5.4, 0], .2, .2, 0x5b3f2c, 3); for (let i = 0; i < 5; i++) blob(.7 + i * .3, 4.9 + Math.sin(i * .8) * .25, 0, .42 - Math.abs(i - 2) * .1, 0x4f8f3e, 7, .5); },
  Fish(c) { for (let i = 0; i < 9; i++) { const t = i / 8, r = 1.35 * Math.pow(Math.sin(Math.PI * (.12 + t * .8)), .8); blob(-1.7 + t * 3.8, 2.4, 0, r, i % 2 ? col3('#5fb3e0') : c, 11, .95); } wire([[-1.9, 2.4], [-3.4, 3.7]], .9, .3, c); wire([[-1.9, 2.4], [-3.4, 1.1]], .9, .3, c); wire([[-.3, 3.6], [.7, 4.3], [1.2, 3.5]], .4, .2, c); for (const s of [-1, 1]) blob(1.75, 2.7, s * .62, .2, 0xffe2b8, 14); },
  Moon() { const n = 48; for (let i = 0; i < n; i++) { const t = (i + .5) / n, a = .85 + t * 4.58, w = Math.sin(t * Math.PI) * 1.5 + .15, r = 2.5 - w / 2; wire(arcQ(0, 2.6, r, a - .055, a + .055, 1), w, .5 + w * .25, 0xffe2b8, 14); } },
  Key(c) { wire(arcQ(0, 4.2, 1.05, 0, 6.283, 20), .5, .5, c); box(-.26, -.4, -.25, .26, 3.2, .25, c, 11); box(.2, .1, -.22, 1.25, .55, .22, c, 11); box(.2, .95, -.22, .95, 1.4, .22, c, 11); cyl(0, 2.95, 0, .42, .42, .22, col3('#ffd05a'), 14, 12); },
  Sun() { blob(0, 2.7, 0, 1.3, 0xffd9a0, 14); for (let i = 0; i < 12; i++) { const a = i * .5236, r = i & 1 ? 2.2 : 2.7; wire([[Math.cos(a) * 1.65, 2.7 + Math.sin(a) * 1.65], [Math.cos(a) * r, 2.7 + Math.sin(a) * r]], .28, .28, 0xffb35a, 14); } },
  Anchor(c) { wire(arcQ(0, 4.8, .5, 0, 6.283, 14), .24, .24, c); box(-.24, .2, -.24, .24, 4.4, .24, c, 11); box(-1.25, 3.5, -.2, 1.25, 3.86, .2, c, 11); wire(arcQ(0, 2.35, 2.15, 3.45, 5.97, 14), .46, .4, c); for (const s of [-1, 1]) wire([[s * 1.45, 1.75], [s * 2.15, 2.6], [s * 2.55, 1.55]], .3, .34, 0xffe2b8, 14); },
  Star() { const Q = Array.from({ length: 10 }, (_, i) => { const r = i & 1 ? 1.05 : 2.6, a = i * .62832 + Math.PI / 2; return [Math.cos(a) * r, 2.7 + Math.sin(a) * r]; }); wire(Q, .34, .5, 0xffe2b8, 14, true); },
  Wave(c) { for (const [y, k] of [[1, 0], [2.3, 1], [3.6, 2]]) wire(Array.from({ length: 25 }, (_, i) => [-2.7 + i * .225, y + Math.sin(i * .52 + k) * .42]), .5, .5, k === 1 ? 0xeaf4ff : c, k === 1 ? 14 : 11); for (const s of [-1.6, 1.6]) box(s - .08, -.4, -.4, s + .08, 4, -.26, 0x3a4a52, 11); box(-1.7, -.5, -.42, 1.7, -.34, .2, 0x3a4a52, 11); },
  Kite(c) { const Q = [[0, 5.2], [1.7, 3.5], [0, .6], [-1.7, 3.5]]; wire(Q, .26, .3, 0xffe2b8, 14, true); hex([[0, 5, -.05], [1.5, 3.5, -.05], [-1.5, 3.5, -.05], [0, .8, -.05], [0, 5, .05], [1.5, 3.5, .05], [-1.5, 3.5, .05], [0, .8, .05]], c, 4); },
  Ring(c) { blob(0, 2.6, 0, 1.5, c, 11); for (let i = 0; i < 40; i++) { const a = i / 40 * 6.283, b = (i + 1) / 40 * 6.283, q = t => [Math.cos(t) * 2.8, 2.6 + Math.cos(t) * .8, Math.sin(t) * 2.8]; beam(q(a), q(b), .5, .12, 0xffe2b8, 14); } }
};
/** Sets the sign of every district of this platform on its highest suitable roof, turned to the station. */
function landmarks(p) { if (p === GIANT.p) return; for (const d of DIST[p]) piece('landmark, ' + d.name, () => { const b = d.mark, on = HOUSES.filter(h => h.host === b && sdPoly(h.fp, b.x, b.z) < 5).sort((h, k) => k.y + k.n * k.fh - h.y - h.n * h.fh)[0], y = on ? on.y + on.n * on.fh + 3 : b.hat === 'none' ? Math.max(b.hi * FH + 3.2, ...B.filter(o => o !== b && o.p === p && o.hi > b.hi && Math.hypot(o.x - b.x, o.z - b.z) < 30 && sdPoly(footAt(o, b.hi), b.x, b.z) < 4.8).map(o => o.hi * FH + .6)) : b.hi * FH + atticTop(b) + .3, a = Math.atan2(stationXZ(p, 34, 0)[0] - b.x, -b.z), base = on && sdPoly(on.fp, b.x, b.z) < -.3 ? y - 1.6 : b.hat === 'none' ? b.hi * FH + .3 : y - 3.6; at(b.x, 0, b.z, a / HPI, () => { cyl(0, base - .6, 0, .3, .2, y + 2.4 - base, 0x3a4a52, 11, 12); solid(-.28, base - .6, -.28, .28, y + 1.8, .28); cyl(0, y + 1.7, 0, .14, .1, Math.max(.2, ({ Pear: 1.4, Fish: 1.7, Moon: .35, Sun: 1.9, Anchor: .5, Star: 1.85, Kite: .8, Ring: 1.4 }[d.name] ?? -.2) * 1.6 + .34), 0x3a4a52, 11, 8); const n0 = G.nv, k = 1.6; at(0, y + 1.4, 0, 0, () => MARKS[d.name](col3(d.c, .12))); for (let i = n0; i < G.nv; i++) { G.p[i * 3] = b.x + (G.p[i * 3] - b.x) * k; G.p[i * 3 + 1] = y + 1.4 + (G.p[i * 3 + 1] - y - 1.4 + .4) * k; G.p[i * 3 + 2] = b.z + (G.p[i * 3 + 2] - b.z) * k; } }); }); }
