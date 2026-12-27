// What moves in the Long Vine (city/greenhouse.js): the crate on its rope. It is where somebody needs it: up at the board on the
// railing when a grower comes with a full basket, with peel for the beds in it, then down with the harvest to the packer at the
// bottom. All of it follows from the plans of those who work there. And what each plant of the farms bears, by its kind.
const ROPE9 = { keys: null, up: 1.12, low: .54, v: .95 };
/** Where the crate is over a day: times, heights above the ground, and what it carries (0 nothing, 1 the harvest, 2 peel). */
function ropeKeys() {
  if (ROPE9.keys) return ROPE9.keys; const f = FARMS.find(f => f.pl.site === VINE9.site), K = [], L = [], low = ROPE9.low, g = ST9 => ST9.s.y + ROPE9.up; if (!f) return ROPE9.keys = [];
  for (const c of f.crew) for (const [i, q] of (c.picks?.calls || []).entries()) if (q.s.y > 1) L.push({ t: q.t0 + 1.4, z: q.t1 - .5, y: g(q), n: i ? 1 : 0 }); if (!L.length) return ROPE9.keys = [];
  // a day is a circle: it begins after the longest pause, and its last trip is over before the first of the next
  for (const e of L) { const d = mod(e.t) - e.t; e.t += d; e.z += d; } L.sort((a, b) => a.t - b.t); let at = 0, most = -1; L.forEach((e, i) => { const w = e.t - (i ? L[i - 1].t : L[L.length - 1].t - DAYS); if (w > most) { most = w; at = i; } }); for (const e of L.splice(0, at)) { e.t += DAYS; e.z += DAYS; L.push(e); }
  const way = y => (y - low) / ROPE9.v, end = L[0].t + DAYS - way(L[0].y) - 2; let last = null; const stops = L.filter(e => { const t = last ? Math.max(e.t, last.t + 4.8 + Math.abs(e.y - last.y) / 1.7) : e.t; if (t > e.z || last && t + 9.1 + way(e.y) > end) return false; e.t = t; last = e; return true; }); /* it may come while they stand there */ ROPE9.missed = L.length - stops.length; ROPE9.n = L.length;
  stops.forEach((e, i) => { const n = stops[i + 1], a = stops[i - 1], up = (e.y - low) / ROPE9.v, room = a ? e.t - a.t - 5 - (a.y - low) / ROPE9.v : 1e9; if (room > up + 9) K.push([e.t - 1.6 - up, low, 2]); K.push([e.t - 1.6, e.y, 2], [e.t + 3, e.y, e.n ? 1 : 0]); const left = n ? n.t - e.t - 5 - (n.y - low) / ROPE9.v : 1e9; if (left > up + 9) K.push([e.t + 3 + up, low, e.n ? 1 : 0], [e.t + 3 + up + 6, low, 0]); });
  return ROPE9.keys = K;
}
/** Height of the crate above its floor, and its load, at an hour. */
function ropeAt(t = clk) { const K = ropeKeys(); if (!K.length) return [ROPE9.low, 0]; const T9 = mod(t); let i = -1; const at9 = [T9, T9 + DAYS, T9 - DAYS].find(u => u >= K[0][0] && u <= K[K.length - 1][0]); if (at9 === undefined) return [ROPE9.low, 0]; while (i + 1 < K.length && K[i + 1][0] <= at9) i++; const a = K[i], b = K[i + 1] || a, k = b === a ? 0 : (at9 - a[0]) / (b[0] - a[0]), e = k * k * (3 - 2 * k); return [lerp(a[1], b[1], b[0] - a[0] > 2 ? lerp(k, e, .3) : k), k < .5 && a[1] === b[1] && a[1] > 1 ? a[2] : a[1] === b[1] && a[1] > 1 ? b[2] : a[2] || b[2] * (b[1] > a[1])]; }
/** Every picture, when somebody is near enough to see it. */
function vineStep(cx, cz) {
  const s = VINE9.site; if (!s) return; const [x, z] = toW(s.F, 0, VINE9.rope), d = Math.hypot(x - cx, z - cz); if (d > 90) return; const [y, load] = ropeAt(), a = s.F.a, H = () => flat(x, y, z, a), top = 18.86; crateAt(x, y, z, a, load === 1 ? .8 : load === 2 ? .5 : 0, load === 2, 0, 1.05);
  const T9 = H(); for (const u of [-.23, .23]) pbox(T9, u, 0, 0, .014, .52, .014, 0x4a565c, 11, 0); pbox(T9, 0, .5, 0, .5, .03, .04, 0x4a565c, 11, 0); pbox(T9, 0, .53, 0, .06, .1, .05, 0xd9692c, 11, 0); pbox(T9, 0, .62, 0, .014, top - y - .62, .014, 0x2a3035, 0, 0); if (Math.abs(y - (ROPE9.was ?? y)) > 1e-4) for (let i = 0; i < 4; i++) { const w = game.time * 6 * Math.sign(y - ROPE9.was) + i * HPI, h = flat(x, top + .0, z, a); pbox(h, Math.cos(w) * .09, Math.sin(w) * .09 - .02, .0, .03, .04, .15, 0xe0b04c, 11, 0); } ROPE9.was = y;
  if (d < 26 && s.tank.v) { const [u, y9, v] = VINE9.scale, [X, Z] = toW(s.F, u - .1, v); brick(X, y9 - .02 + tankNow(s) / s.tank.cap * .98, Z, a, .16, .05, .03, 0xd9472f, 0, 0); }
  // water that runs down the panes and falls from the gutters
  if (d < 26) for (let i = 0; i < 7; i++) { const k = beat(game.time + i * 1.7, 2.6 + i * .31), l = i % 4, v = 3.7 - Math.max(0, k * 2.6 - .4) ** 2 * 4.4; if (v < .1) continue; const [u, w] = toW(s.F, [-3.2, 3.3, -2.9, 1.5, 3.5, -1.5, 2.7][i], [5.6, 6.3, 8.1, 5.3, 8.6, 7.8, 9.5][i]); ball(u, l * 4 + v, w, .011, 0x9fc4cc, 0); }
}
/** What hangs on a plant, by kind (`CROP9`), u is how ripe; n of them. */
function cropAt(g, u, n, room) {
  const r = Math.min(1, .25 + u), c = Math.cos(g.yaw), q = Math.sin(g.yaw), green = 0x8fb04a; for (let i = 0; i < n; i++) { const o = (i - (n - 1) / 2) * .075, x = g.x + o * c, z = g.z - o * q, y = g.y - (i & 1) * .03; switch (g.c) {
    case 1: brick(x, y - .17 * r, z, g.yaw + i, .02, .2 * r, .014, mixCol(0x9cc95a, 0x5f9a3a, u), 0, room); break; case 2: brick(x, y - .05, z, g.yaw, .022, .06 * r, .022, 0xf2eadb, 0, room); putGood(goodBalls, x, y + .06 * r - .05, z, g.yaw, .1 * r, .055 * r, .1 * r, i & 1 ? 0xd9b48c : 0xefe2cc, 0, room); break;
    case 3: ball(x, y, z, .025 + .03 * r, mixCol(green, 0xe0402c, clamp((u - .4) * 2.4, 0, 1)), room); break; case 4: brick(x, y - .2 * r, z, g.yaw + i, .042, .23 * r, .042, 0x3f7a35, 0, room); break; case 5: ball(x, y, z, .05 + .05 * r, (g.n + Math.round(g.y * 9)) % 3 ? 0xa4d058 : 0x8a4a5a, room); break;
    case 6: for (let j = 0; j < 6; j++) ball(x + ((j * 7 % 3) - 1) * .022, y - .025 * j, z + ((j * 5 % 3) - 1) * .022, (.018 + .012 * r) * (1 - j * .06), mixCol(0xa4c45a, 0x5a2f6a, clamp((u - .4) * 2.2, 0, 1)), room); break; default: ball(x, y, z, .025 + .026 * r, mixCol(green, 0xf2d23c, clamp((u - .4) * 2.4, 0, 1)), room); } }
}
