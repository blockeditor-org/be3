// The traces of game/life/traces.js that are never twice the same: whose shoes are on the step, where the game of chess has got to,
// and how much of a drawing is done or washed away again.
const MEN9 = { P: .032, R: .038, N: .044, B: .05, Q: .058, K: .064 };
/** One chessman standing at x, y, z of a frame, as two or three boxes. */
function manAt(H, x, y, z, k, r, fine) { const K = k.toUpperCase(), h = MEN9[K], c = k === K ? 0xf0e2c0 : 0x3a2418; if (!fine) return pbox(H, x, y, z, .024, h, .024, c, 3, r); pbox(H, x, y, z, .03, .008, .03, c, 3, r); pbox(H, x, y + .008, z, .017, h * .62, .017, c, 3, r); if (K === 'R') pbox(H, x, y + h * .7, z, .026, .012, .026, c, 3, r); else if (K === 'N') pbox(H, x + (c === 0x3a2418 ? -.006 : .006), y + h * .66, z, .028, .016, .014, c, 3, r); else pball(H, x, y + h * .8, z, K === 'P' ? .0105 : .012, c, r); if (K === 'K') pbox(H, x, y + h, z, .005, .014, .005, c, 3, r); }
const square9 = i => [-.175 + (i >> 3) * .05, -.175 + (i & 7) * .05];
/** The hand over the board: 0 at rest, picks the man up at .35, sets it down at .75. */
const reach9k = g => g.on && g.left < 2.6 ? 1 - g.left / 2.6 : 0;
function drawChess(q, near) {
  const g = chessNow(q), k = reach9k(g), H = flat(q.x, q.y, q.z, q.a).slice(), m = GAME9[g.n], b = boardAt(k > .75 && m ? g.n + 1 : g.n), lift9 = k > .35 && k <= .75 && m ? sq9(m) : -1, fine = near < 9; for (let i = 0; i < 64; i++) if (b[i] !== '.' && i !== lift9) { const [x, z] = square9(i); manAt(H, x, 0, z, b[i], 0, fine); }
  const left = [...START9]; for (const v of b) { const i = left.indexOf(v); if (i >= 0) left[i] = '.'; } let u = 0, v = 0; for (const e of left) if (e !== '.') { const w = e === e.toUpperCase(), i = w ? u++ : v++; manAt(H, (w ? 1 : -1) * (.16 - (i & 7) * .036), -.007, (w ? 1 : -1) * (.248 + (i >> 3) * .034), e, 0, fine); }
}
const OUTSIDE = {}; // what is done in the open to one thing: the stretch of the day says which (q.deed)
/** Sitting over a game: the one whose turn it is thinks and then moves, the other waits and looks from the board to the face. */
OUTSIDE.chess = (c, t, q, x, y, z, yaw) => {
  const o = q.game, g = chessNow(o), me = o.c.indexOf(c.id), mine = (g.n & 1) === me && GAME9[g.n], k = mine ? reach9k(g) : 0, h = tall(c), cs = Math.cos(yaw), sn = Math.sin(yaw), near = i => { const [a, b] = square9(i), X = o.x + a * Math.cos(o.a) + b * Math.sin(o.a) - x, Z = o.z - a * Math.sin(o.a) + b * Math.cos(o.a) - z; return [X * cs - Z * sn, X * sn + Z * cs, o.y - y + .075]; };
  TARGET[12] = .2 + .05 * Math.sin(t * .3 + c.id); if (k > 0) { const A = near(sq9(GAME9[g.n])), Z9 = near(sq9(GAME9[g.n].slice(2))), a = between01(k, 0, .33), b = between01(k, .42, .7), e = between01(k, .8, 1), at9 = i => lerp(lerp(lerp([-.17, .42, .82][i], A[i], a), Z9[i], b), [-.17, .42, .82][i], e); armTo(1, h, .16, .42, .79, .8); hold9(c, 0, at9(0), at9(1), at9(2) + .06 * Math.sin(b * Math.PI) + (k > .33 && k < .42 ? 0 : .02), k > .35 && k <= .75 ? 'man' + (GAME9[g.n] && boardAt(g.n)[sq9(GAME9[g.n])]) : null, { sits: 1 }); watch(c, at9(0), at9(1), .75); return; }
  const chin = hash1(Math.floor(t / 11) + c.id) < (mine ? .75 : .4); if (chin) { handTo(c, 0, -.03, .22, 1.02 * h * .82 + .1, { sits: 1, still: 1, twist: .9 }); armTo(1, h, .1, .4, .79, .9); } else { handTo(c, 0, -.15, .42, .79, { sits: 1, still: 1, twist: .8 }); armTo(1, h, .15, .42, .79, .8); } if (!mine && hash1(Math.floor(t / 5) + c.id) < .35) watch(c, 0, 1.4, 1.15); else watch(c, 0, .6, .75);
};
for (const k of 'PRNBQKprnbqk') HOLD['man' + k] = (H, r) => manAt(H, 0, -.085, .075, k, r, 1);
/** On the haunches before a drawing, chalk in hand. */
OUTSIDE.draw = (c, t, q, x, y, z, yaw) => { const o = q.chalk, L = o.L ??= drawingOf(o), e = L[Math.min(L.length - 1, Math.floor(chalkDone(o) * L.length))], u = beat(t, 1.1), f = between01(u, 0, .8), X = lerp(e[0], e[2], f) - x, Z = lerp(e[1], e[3], f) - z, cs = Math.cos(yaw), sn = Math.sin(yaw), U = clamp(X * cs - Z * sn, -.4, .4), V = clamp(X * sn + Z * cs, .3, .62); hold9(c, 0, U, V, .07, 'chalk'); armTo(1, tall(c), .2, .28, .35 * tall(c), .4); watch(c, U, V, 0); };
const chalkDone = o => { const [a, b] = o.t[0], n = mod(clk - a), l = b - a; return n < l ? n / l : 1; };
/** Which strokes of it are to be seen: from, to. */
const chalkSeen = (o, n) => { const [a, b] = o.t[0], on = mod(clk - a) < b - a; return [on ? 0 : Math.floor(washedOff(o.p, b) * n), Math.floor(chalkDone(o) * n)]; };
const NEAR9 = { t: 0, L: [], chalk: null, key: '' };
function chalkMesh(N) {
  const g0 = G, T0 = T, u = new Mesher(8); G = u; R = 0; T = { r: 0, c: 1, s: 0, x: 0, y: 0, z: 0 }; box(-.5, -1, -.5, .5, 0, .5, 0xffffff, 0, 0, 4); const ug = u.geo(), g = new THREE.BufferGeometry(); G = g0; T = T0; g.index = ug.index; g.setAttribute('position', ug.attributes.position); g.setAttribute('anrm', ug.attributes.anrm); g.setAttribute('acol', new THREE.InstancedBufferAttribute(new Uint8Array(N * 4), 4, true)); g.setAttribute('room', new THREE.InstancedBufferAttribute(new Float32Array(N), 1)); const m = new THREE.InstancedMesh(g, MAT.inst, N); m.frustumCulled = false; m.count = 0; m.cap = N; scene.add(m); return m;
}
/** Five times a second, with whatever else lies about (goodsStep in game/days/economy.js). */
function tracesNear(cx, cy, cz) {
  const N = NEAR9; if (--N.t <= 0) { N.t = 4; N.L = TRACES.filter(o => (o.k === 'chess' || o.k === 'shoes' || o.k === 'chalk') && Math.abs(o.y - cy) < 9 && Math.hypot(o.x - cx, o.z - cz) < 36); } let key = '', n = 0; const C9 = [];
  for (const o of N.L) { const d = Math.hypot(o.x - cx, o.z - cz); if (o.k === 'chess') { if (d < 22) drawChess(o, d); } else if (o.k === 'shoes') { if (d > 20) continue; o.c.forEach((id, i) => { const c = PEOPLE[id]; segNow(c); if (c.shod.some(([a, b]) => c.T >= a && c.T < b)) { const u = (i - (o.c.length - 1) / 2) * .17, O = flat(o.x + Math.cos(o.a) * u, o.y + o.up, o.z - Math.sin(o.a) * u, o.a + Math.PI + (hash1(id) - .5) * .5).slice(); shoePair(O, 0, 0, 0, garb(c), 0); } }); } else { const L = o.L ??= drawingOf(o), [a, b] = chalkSeen(o, L.length); if (b > a) { key += o.seed + ':' + a + ':' + b + ' '; C9.push([o, L, a, b]); n += b - a; } } }
  if (key === N.key) return; N.key = key; const m = N.chalk ??= chalkMesh(1400); m.count = 0; for (const [o, L, a, b] of C9) for (let i = a; i < b; i++) { const [x0, z0, x1, z1, w, c] = L[i], l = Math.hypot(x1 - x0, z1 - z0); putGood(m, (x0 + x1) / 2, o.y + (i % 4) * .0006, (z0 + z1) / 2, Math.atan2(-(z1 - z0), x1 - x0), l + w * .5, 1, w, c, 0, 0); } m.instanceMatrix.needsUpdate = m.geometry.attributes.acol.needsUpdate = m.geometry.attributes.room.needsUpdate = true;
}
