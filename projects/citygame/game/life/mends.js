// What is broken, and those who mend it, as one sees them (days/mends.js knows when). The mate pushes the cart; between them they put
// up a barrier and, where the thing hangs high, a ladder. The worn part comes out, goes from hand to hand down into the cart, and the
// new one the same way up. All of it follows from the clock, so that one may come by at any moment.
const MEND9 = { t: 0, on: [], jam: [], out: [], lamp: new Map(), sign: new Map(), tags: [], post: { id: -9 } };
const PARTS9 = { lamp: [.13, .3, .13, 0xffe2b0, 0x4a4238], sign: [.5, .09, .06, 0xff9a6a, 0x4a3d3a], belt: [.44, .07, .3, 0xb9c2c6, 0x5d5348], pipe: [.19, .05, .19, 0xc8432f, 0x5a4a34], door: [.16, .2, .11, 0x4fa3b8, 0x4f4a44], lift: [.2, .27, .1, 0xd9dcdc, 0x57504a] };
let room9 = 0; // the room that what is drawn stands in
const highUp9 = f => STANDS9[f.st].up;
/** Something straight from one place to another, w wide and d thick. */
const rail9 = (a, b, w, d, c, m, room = room9) => { const x = b[0] - a[0], y = b[1] - a[1], z = b[2] - a[2], l = Math.hypot(x, y, z) || 1, h = Math.hypot(x, z), H = FLAT; H[0] = a[0]; H[1] = a[1]; H[2] = a[2]; H[6] = x / l; H[7] = y / l; H[8] = z / l; if (h < .001) { H[3] = 1; H[4] = H[5] = 0; H[9] = H[10] = 0; H[11] = 1; } else { H[3] = z / h; H[4] = 0; H[5] = -x / h; H[9] = -x * y / l / h; H[10] = h / l; H[11] = -z * y / l / h; } pbox(H, 0, 0, 0, w, l, d, c, m, room); };
/** The same in the frame of a fault, y above the floor there. */
const inF = (f, u, y, v) => { const [x, z] = nearF(f, u, v); return [x, f.y + y, z]; }, slat9 = (f, a, b, w, d, c, m = 11) => rail9(inF(f, ...a), inF(f, ...b), w, d, c, m), slab9 = (f, u, y, v, w, h, d, c, m = 11, turn = 0) => { const [x, z] = nearF(f, u, v); brick(x, f.y + y, z, f.a + turn, w, h, d, c, m, room9); };
// ---------- the cart
/** What lies on it: which part (kind), and whether the new or the worn one, or none. */
function cartAt9(x, y, z, a, f, part, packed, room) {
  const H = FLAT, on = () => flat(x, y, z, a); on(); pbox(H, 0, .17, 0, .42, .045, .66, 0x3a4a52, 11, room); for (const s of [-1, 1]) for (const e of [-.24, .24]) pbox(H, s * .19, 0, e, .045, .15, .15, 0x1c2024, 0, room);
  for (const s of [-.19, .19]) pbox(H, s, .2, -.32, .03, .76, .03, 0xffc23a, 11, room); pbox(H, 0, .93, -.32, .41, .035, .035, 0x23282e, 0, room); pbox(H, 0, .215, -.17, .36, .24, .24, 0xd9692c, 0, room); pbox(H, 0, .455, -.17, .2, .03, .04, 0x23282e, 11, room); pbox(H, 0, .33, -.17, .37, .02, .25, 0xf4efe4, 0, room);
  pbox(H, 0, .215, .16, .38, .14, .33, 0x5b6a70, 0, room); pbox(H, 0, .35, .16, .33, .012, .28, 0x23282e, 0, room); if (part) { const q = PARTS9[f.k]; pbox(H, 0, .35, .16, Math.min(.36, q[1] > .25 ? q[1] : q[0]), Math.min(.1, q[2]), q[1] > .25 ? q[0] : Math.min(.28, q[2]), part > 0 ? q[3] : q[4], part > 0 && f.k !== 'belt' ? 0 : 17, room); }
  if (packed) { for (const s of [-1, 0, 1]) pbox(H, .235, .26, s * .2, .03, .34, .2, s ? 0xf4efe4 : 0xe8553a, 0, room); if (f && highUp9(f)) for (const s of [-.1, .1]) { pbox(H, -.245, .22, s, .035, 1.25, .035, 0xc8ced0, 11, room); if (s > 0) for (let i = 0; i < 4; i++) pbox(H, -.245, .4 + i * .28, 0, .03, .025, .2, 0xc8ced0, 11, room); } }
}
/** Where it stands in the store when nobody needs it: beside the mate's place, where there is room. */
function cartHome(c) {
  if (c.home9 !== undefined) return c.home9; const s = c.S[1][1].s, G2 = storey(s.pl, 0), cs = Math.cos(s.yaw), sn = Math.sin(s.yaw); let best = null, bd = 1e9; if (!G2?.cost) return null; for (let i = -7; i <= 7; i++) for (let j = -7; j <= 7; j++) for (const q of [0, 1]) { const u = i * .2, v = j * .2, x = s.x + cs * u + sn * v, z = s.z - sn * u + cs * v, e = Math.hypot(u, v); if (e < .62 || e >= bd) continue; let ok = true; for (const a of [-.25, 0, .25]) for (const b of [-.4, 0, .4]) { const p = q ? b : a, r = q ? a : b; if (G2.cost(...toL(G2.F, x + cs * p + sn * r, z - sn * p + cs * r)) > 5) ok = false; } if (ok) { bd = e; best = { x, y: s.y, z, a: s.yaw + q * HPI }; } } return c.home9 = best;
}
const AHEAD9 = .6, FROM9 = [0, 0, 0, 0], mix9 = (a, b, k) => a + Math.atan2(Math.sin(b - a), Math.cos(b - a)) * k;
/** On the way: with both hands, or up in the arms where there are steps. */
function pushCart(c, q) {
  if (c.cartUp > .5) { armR(.35, .16, 1.25, .1); armL(.35, .16, 1.25, .1); TARGET[12] -= .06; } else { armTo(0, tall(c), -.17, .3, .95, .12); armTo(1, tall(c), .17, .3, .95, .12); TARGET[12] += .05; } give(c, 'cart', 3, 0, AHEAD9, 0, 0, q);
}
function drawCart(c, H, x, y, z, yaw, q, room) {
  const k = MENDS.calls[q.with.call], back = q === k.S[1][4], t = c.T - q.t0, d = Math.hypot(x - (c.cx9 ?? x), z - (c.cz9 ?? z)); if (d > .02) { const steep = d < 2 && Math.abs(y - c.cy9) / d > .12; c.cartUp = clamp((c.cartUp || 0) + (steep ? .12 : -.05), 0, 1); c.cx9 = x; c.cz9 = z; c.cy9 = y; } else c.cx9 ??= x, c.cy9 ??= y, c.cz9 ??= z; const e = c.cartUp || 0, s = e * e * (3 - 2 * e); let X = H[0], Y = H[1] + s * .42, Z = H[2], A = yaw;
  const from = back ? parkedAt(k) : cartHome(k), g = between01(t, 0, 1.3); if (from && g < 1) { X = lerp(from[0] ?? from.x, X, g); Z = lerp(from[2] ?? from.z, Z, g); A = mix9(from[3] ?? from.a, A, g); } if (s > .01) { X -= Math.sin(yaw) * s * .12; Z -= Math.cos(yaw) * s * .12; } cartAt9(X, Y, Z, A, k.f, back ? -1 : 1, 1, room);
}
const parkedAt = c => { const q = STANDS9[c.f.st].cart, [x, z] = nearF(c.f, q[0], q[1]); return [x, c.f.y, z, c.f.a + q[2] * HPI * c.f.sg]; };
/** A bag they had with them lies on the cart: how far to the left of them, ahead and up. */
function onCart9(c, q) { const k = MENDS.calls[q.with.call], f = k.f, u = c.T - q.t0, up = k.two[k.fit] === c ? climbs(k, u) : 0, P9 = parkedAt(k), cs = Math.cos(q.s.yaw), sn = Math.sin(q.s.yaw), x = P9[0] - q.s.x, z = P9[2] - q.s.z; return [x * cs - z * sn, x * sn + z * cs, .47 - up]; }
/** Where somebody who has just come in pushes it to its place. */
const puts9 = (c, to) => { const o = c.two[1], q = o.segs[o.i], u = c.D9 ?? 9, k = between01(u, 0, 1.3), s = q?.s; return k >= 1 || !s ? to : [lerp(s.x + Math.sin(s.yaw) * AHEAD9, to[0], k), to[1], lerp(s.z + Math.cos(s.yaw) * AHEAD9, to[2], k), mix9(s.yaw, to[3], k)]; };
// ---------- what stands about while they are there
function barrier9(f, u, v, w, tm, k = 1) {
  for (const s of [-1, 1]) { slat9(f, [u + s * (w / 2 - .1), 0, v - .17 * k], [u + s * (w / 2 - .1), .98, v], .035, .035, 0x3a4a52); slat9(f, [u + s * (w / 2 - .1), 0, v + .17 * k], [u + s * (w / 2 - .1), .98, v], .035, .035, 0x3a4a52); }
  const n = 6; for (const y of [.5, .78]) for (let i = 0; i < n; i++) slab9(f, u + (i + .5 - n / 2) * w / n, y, v, w / n, .17, .03, (i + (y > .6)) & 1 ? 0xf4efe4 : 0xe8553a, 0); const on = Math.sin(tm * 5) > .2; slab9(f, u + w / 2 - .1, .98, v, .09, .11, .09, on ? 0xffb03a : 0x9a6420, on ? 14 : 0);
}
/** A pair of steps: from the feet at v0 up to `top`, the props leaning away to the wall. */
function steps9(f, u, v0, top) { const v1 = v0 - .13 - top * .2, vb = Math.max(.12, v1 - .2 - top * .16); for (const s of [-.2, .2]) { slat9(f, [u + s, 0, v0], [u + s * .8, top + .42, v1], .035, .06, 0xc8ced0); slat9(f, [u + s, 0, vb], [u + s * .8, top + .1, v1 - .03], .03, .03, 0xc8ced0); } const n = Math.round(top / .27); for (let i = 1; i <= n; i++) slab9(f, u, i * top / n - .03, lerp(v0, v1, i * top / n / (top + .42)), .37, .03, i === n ? .2 : .09, i === n ? 0xe8553a : 0xaab3b7); }
/** How high up the fitter is, u seconds after they came, and how fast they climb. */
function climbs(c, u) { const f = c.f, h = highUp9(f), M9 = MEND_T(c.D); if (!h) return 0; const w = 1 + h * 1.1, a = between01(u, M9.up, M9.up + w) * (1 - between01(u, M9.down - w, M9.down)), dip = Math.max(0, h - 1.32) * between01(u, M9.out - 2.2, M9.out - .4) * (1 - between01(u, M9.in + .4, M9.in + 2.2)); return Math.round((h * a - dip) / .27 * 8) / 8 * .27; }
/** The middle of what they work on, and where the part goes over from one to the other. */
const workAt = f => { const h = f.head; return f.k === 'sign' ? inF(f, .72, h[1] - f.y, .14) : f.k === 'belt' ? inF(f, 0, .06, -.02) : f.k === 'lift' ? inF(f, .06, 1.12, .02) : f.k === 'door' ? inF(f, .52, .34, .08) : f.k === 'pipe' ? inF(f, 0, 1.46, .2) : [h[0], h[1] - .12, h[2]]; };
/** Where the part is that is going in or out: the place, and who has hold of it (1 the fitter, 2 the mate, 3 both, 0 it is where it belongs). */
const PART9 = [0, 0, 0, 0, 0];
function partAt(c, u) {
  const f = c.f, M9 = MEND_T(c.D), W = workAt(f), S = STANDS9[f.st], cart = parkedAt(c), o = PART9, up = Math.min(1.32, highUp9(f)), mid = inF(f, (S.me[0] + S.aid[0]) / 2, up ? 1.05 + up * .62 : f.k === 'pipe' ? 1.15 : .75, (S.me[1] + S.aid[1]) / 2 - .1), top = [cart[0], cart[1] + .42, cart[2]]; let k = -1, old = 1; if (u > M9.out && u < M9.out + 4.2) k = (u - M9.out) / 4.2; else if (u > M9.in - 4.2 && u < M9.in) { k = (M9.in - u) / 4.2; old = 0; } if (k < 0) return null;
  const a = k < .5 ? W : mid, b = k < .5 ? mid : top, e = between01(k < .5 ? k * 2 : k * 2 - 1, 0, 1); for (let i = 0; i < 3; i++) o[i] = lerp(a[i], b[i], e); o[1] += Math.sin(e * Math.PI) * (k < .5 ? .03 : .16); o[3] = k < .44 ? 1 : k < .56 ? 3 : 2; o[4] = old; return o;
}
/** Somebody at the thing itself. */
function mendPose(c, q, s, who, room) {
  const k = MENDS.calls[q.with.call], f = k.f, fit = k.two[k.fit] === c, u = c.T - q.t0, y = fit ? climbs(k, u) : 0; let x = s.x, z = s.z, going = 0; if (fit && highUp9(f)) { const a = y / highUp9(f), lean = .3 * a + .1 * Math.min(1, y * 4), [X, Z] = nearF(f, 0, -lean); x += X - f.x; z += Z - f.z; going = Math.abs(climbs(k, u + .12) - y) > .02 ? .55 : 0; } who(x, s.y + y, z, s.yaw, y * 11, going, room);
}
function mending(c, q, t, x, y, z, yaw) {
  const k = MENDS.calls[q.with.call], f = k.f, fit = k.two[k.fit] === c, u = c.T - q.t0, M9 = MEND_T(k.D), cs = Math.cos(yaw), sn = Math.sin(yaw), me = P9 => [(P9[0] - x) * cs - (P9[2] - z) * sn, (P9[0] - x) * sn + (P9[2] - z) * cs, P9[1] - y], h = tall(c), S = STANDS9[f.st], both = (A, w, what) => { handTo(c, 0, A[0] - w, A[1], A[2], { twist: .3 }); armTo(1, h, A[0] + w, A[1], A[2], .3); watch(c, A[0], A[1], A[2]); };
  const p = partAt(k, u); if (p && (p[3] & (fit ? 1 : 2))) { const A = me(p); both(A, .1); if (!fit || p[3] === 1) { const g = PARTS9[f.k], [U, V, Y] = A; give(c, 'part9', 3, U, V, Y - g[1] / 2, 0, [g, p[4]]); } return; }
  if (fit) {
    if (u < M9.up) { const e = between01(u, 1.4, 2.6) * (1 - between01(u, M9.up - 1.2, M9.up)); if (highUp9(f) && e > 0) both([0, .34, 1.12], .19); else if (e > 0) { hold9(c, 0, -.1, .4, .95 * h, 'pencil'); armTo(1, h, .1, .36, .95 * h, .5); give(c, 'clipboard', 1); } return; } if (u > M9.down) { if (highUp9(f) && u < M9.down + 3) both([0, .34, 1.12], .19); return; }
    const W = me(workAt(f)), r = Math.hypot(W[0], W[1]), a = r > .62 ? .62 / r : 1, U = W[0] * a, V = W[1] * a, Y = W[2]; const climbing = Math.abs(climbs(k, u + .2) - (y - f.y)) > .03; if (climbing) { armTo(0, h, -.17, .3, 1.15 * h + .12 * Math.sin(u * 5), .2); armTo(1, h, .17, .3, 1.15 * h - .12 * Math.sin(u * 5), .2); return; }
    if (u > M9.out && u < M9.in) { handTo(c, 1, U + .06, V, Y); watch(c, U, V, Y); hold9(c, 0, U - .08 + .05 * Math.sin(u * 4), V, Y + .02, 'cloth'); return; } if (u > M9.done) { watch(c, U, V, Y); hold9(c, 0, U - .05 + .09 * Math.sin(u * 3), V, Y + .05, 'cloth'); return; }
    const tool = f.k === 'pipe' || f.k === 'belt' ? 'wrench' : 'driver', b = Math.sin(u * 2.3), rest = beat(u, 7.5) > .86; if (rest) { hold9(c, 0, U - .16, V - .1, Y - .1, tool); watch(c, U, V, Y); return; } handTo(c, 0, U - .06 - .05 * Math.cos(b), V, Y + .05 * b, { twist: .3 + .35 * b }); armTo(1, h, U + .12, V, Y + .02, .3); give(c, tool, 0); watch(c, U, V, Y); return;
  }
  if (u < 1.3) { const A = me(puts9(k, parkedAt(k))); both([clamp(A[0], -.4, .4), .36, .95], .17); return; } if (u < 5.2 || u > k.D - 5.2) { const A = me(inF(f, S.bar[0], .8, S.bar[1])), r = Math.hypot(A[0], A[1]); if (r > .2 && A[1] > .1) both([A[0] * Math.min(1, .5 / r), A[1] * Math.min(1, .5 / r), .84], .2); return; }
  if (highUp9(f) && u > M9.up - .5 && u < M9.down + 2) { const A = me(inF(f, S.me[0] + .16, 1.15, S.me[1] - .22)), r = Math.hypot(A[0], A[1]), a = Math.min(1, .6 / r); armTo(0, h, A[0] * a - .04, A[1] * a, 1.22, .2); if (beat(u, 11) < .7) armTo(1, h, A[0] * a + .1, A[1] * a, 1.02, .2); TARGET[17] = -.45; TARGET[16] = clamp(Math.atan2(A[0], A[1]), -.7, .7); return; }
  const n = Math.floor(u / 9 + c.id) % 3; if (n) CHORE.list(c, t); else watch(c, ...me(workAt(f)));
}
// ---------- everything that is out of order, a few times a second: which, and what stands there
function mendsNow() {
  mendsOn(day9); const L = MEND9.on, cx = camera.position.x, cz = camera.position.z; L.length = 0; MEND9.jam.length = MEND9.out.length = 0; for (const c of MENDS.calls) {
    const u = mendAt(c), f = faultNow(c), M9 = MEND_T(c.D), bad = u < M9.done, there = u >= 0 && u < c.D; if (!bad && !there && !(f.k === 'pipe' && u < c.D + 90)) continue; const near = f.k === 'lift' && (Math.abs(camera.position.y - f.y) > 5 || !placeOn(f.at[0].pl)) ? 999 : Math.hypot(f.x - cx, f.z - cz); L.push({ c, u, f, M9, bad, there, near }); if (!bad) continue; if (f.k === 'belt') MEND9.out.push(BELTS[f.belt]); if (f.k === 'door') MEND9.jam.push(HOUSES[f.h]?.live.doors[f.d]); }
  for (const b of BELTS) b.off = MEND9.out.includes(b);
}
const beltOut = b => !!b.off;
/** A door that will neither shut nor open: it stands two thirds open and twitches. */
const jammed = d => { const L = MEND9.on.find(q => q.f.k === 'door' && HOUSES[q.f.h]?.live.doors[q.f.d] === d), T9 = game.time, try9 = beat(T9, 5.3); if (L?.there && L.u > 5) return .74; return .72 + (try9 < .12 ? -.09 * Math.sin(try9 / .12 * Math.PI) + .015 * Math.sin(T9 * 60) : 0); };
/** Does a lamp that is failing give light at this moment? */
const flickers = (s, t) => s < 200 ? hash1(Math.floor(t * 11)) > .25 + .5 * Math.sin(t * .7) ** 2 : hash1(Math.floor(t * .55)) > .9 && hash1(Math.floor(t * 13)) > .55;
const roomIn9 = f => { const s = f.at[0]; return s.pl.ch ? s.pl.ch.spots[s.i]?.room || 0 : 0; };
/** What stands still about it; with the goods, five times a second. */
function mendThings() {
  mendsNow(); const tm = game.time; for (const c of MENDS.calls) { const at = cartHome9(c); if (at) cartAt9(at.x, at.y, at.z, at.a, c.f, at.part, 1, at.room); }
  for (const { c, u, f, M9, bad, there, near } of MEND9.on) {
    if (near > 70) continue; const S = STANDS9[f.st], q = S.bar; room9 = roomIn9(f); if (f.k === 'pipe') { const p = bad ? 1 : clamp(1 - (u - M9.done) / 90, 0, 1), since = mod(clk - c.since), w = .52 * Math.min(1, .25 + since / 160) * Math.sqrt(p); if (w > .05) { const [x, z] = nearF(f, .06, .5); putGood(goodBalls, x, f.y + .004, z, f.a, w * .72, .006, w * .5, 0x7f979c, 12, 0); const [a, b] = nearF(f, -.26, .68); putGood(goodBalls, a, f.y + .003, b, f.a + .5, w * .4, .005, w * .24, 0x7f979c, 12, 0); } if (u < c.D - 4) { const v = .345; slab9(f, 0, 0, v, .2, .2, .2, 0x4a6fa5, 0); slab9(f, 0, .2, v, .23, .025, .23, 0x3a5a8a, 0); slab9(f, 0, .19, v, .17, .037, .17, 0x31454c, 5); } }
    if (f.k === 'belt' && u < c.D - 3) { const b = BELTS[f.belt]; barrier9({ ...f, sg: 1 }, 0, -b.len - 1.05, 1.1, tm); if (!there || u < 3) barrier9(f, 0, .95, 1.1, tm); for (const [z, y] of [[-.03, .04], [.12, .01]]) if (there && u > 7 && u < M9.done) slab9(f, 0, y, z, .7, .02, .1, 0x23282e, 0); }
    if (there || f.k === 'lift') { if ((u > 3 || f.k === 'lift') && u < c.D - 3) barrier9(f, q[0], q[1], q[3], tm); if (highUp9(f) && u > 2.4 && u < M9.down + 2.6) steps9(f, S.me[0], S.me[1] - .08, highUp9(f)); }
  } room9 = 0;
}
/** In the store before they set out and after they have come back, and all day long. */
function cartHome9(c) { const o = c.two[1], S = c.S[1], t = mod(clk), at = q => t >= mod(q.t0) && t < mod(q.t0) + q.t1 - q.t0; if ([S[2], S[3], S[4]].some(at) || Math.hypot(c.store.b.x - camera.position.x, c.store.b.z - camera.position.z) > 40 || !placeOn(c.store)) return null; const s = S[1].s, h = cartHome(c); if (!h || Math.abs(h.y - camera.position.y) > 5) return null; h.room = c.store.ch?.spots[s.i]?.room || 0; h.part = at(S[1]) && mod(S[1].t1) - t < 5 ? 1 : at(S[5]) && t - mod(S[5].t0) < 4 ? -1 : 0; return h; }
/** What moves: the cart while it is put down, drops, and lamps that flicker. Every picture. */
function mendStep() {
  const tm = game.time; for (const e of MEND9.on) {
    const { c, f, near } = e, u = mendAt(c), M9 = MEND_T(c.D); if (u >= 0 && u < c.D && near < 70) { c.D9 = u; const a = puts9(c, parkedAt(c)); cartAt9(a[0], a[1], a[2], a[3], f, u < M9.in - 4.2 ? u > M9.out + 4.2 ? -1 : 1 : u < M9.in ? -1 : -1, u < 2.6 || u > c.D - 2.6, roomIn9(f)); if (u > M9.out + 4.2 && u < M9.in - 4.2) { const q = PARTS9[f.k], H = flat(a[0], a[1], a[2], a[3]); pbox(H, 0, .46, .13, q[1] > .25 ? q[1] : Math.min(.34, q[0]), .07, .12, q[3], 0, roomIn9(f)); } }
    if (u < M9.done && f.k === 'pipe' && near < 30) for (const o of [0, .47]) { const k = beat(tm + o * 3, .83 + o), W = f.head, y = 1.44 - Math.max(0, k - .35) ** 2 * 2.8; if (y > .24) { const [x, z] = nearF(f, .02 + o * .05, .28); ball(x, f.y + y, z, k < .35 ? .006 + k * .03 : .014, 0x9fc4cc, 0); } }
  } if (typeof darken === 'function') darken(tm);
}
/** Barriers, ladders and carts, for whoever walks by: lists of x, y, z and who. */
function mendStills(L) { for (const { c, u, f, there, near } of MEND9.on) if (near < 90) { const S = STANDS9[f.st], put = (a, b) => { const [x, z] = nearF(f, a, b); L.push(x, f.y, z, MEND9.post); }; if (there || f.k === 'lift' && u < 0) { const q = S.bar; for (const s of [-.5, 0, .5]) put(q[0] + s * q[3], q[1]); if (there) put(S.cart[0], S.cart[1]); if (highUp9(f)) put(S.me[0], S.me[1] - .3); } else if (f.k === 'pipe' && u < 0) put(0, .35); } }
/** The same for the player, who cannot walk through them. */
function mendWalls(push) { for (const { c, u, f, there, near } of MEND9.on) { if (near > 12) continue; const F = f.F9 ??= mkFrame(f.x, f.z, f.a), S = STANDS9[f.st], box9 = (a, v, w, d, h) => push([a * f.sg - w / 2, f.y, v - d / 2, a * f.sg + w / 2, f.y + h, v + d / 2, F]); if (there || f.k === 'lift' && u < 0) { const q = S.bar; box9(q[0], q[1], q[3], .3, 1.1); const e = S.cart[2] === 0; box9(S.cart[0], S.cart[1], e ? .44 : .7, e ? .7 : .44, .95); if (highUp9(f)) box9(S.me[0], S.me[1] - .35, .5, .7, 1.4); } if (f.k === 'belt' && u < c.D - 3) { const b = BELTS[f.belt]; push([-.55, b.y0 + b.rise, -b.len - 1.2, .55, b.y0 + b.rise + 1.1, -b.len - .9, F]); if (!there) push([-.55, f.y, .8, .55, f.y + 1.1, 1.1, F]); } } }
/** Whoever comes along where an escalator stands still takes the steps beside it. */
function besideBelt() { for (const b of MEND9.out) { if (POS[1] < b.y0 - .3 || POS[1] > b.y0 + b.rise + .3) continue; const [u, v] = toL(b.F, POS[0], POS[2]); if (Math.abs(u) > .8 || v < -2.4 || v > b.len + 3.6) continue; const k = v < 0 ? between01(v, -2.4, -1.1) : 1 - between01(v, b.len + 2.4, b.len + 3.6), s = -b.up; const [x, z] = toW(b.F, lerp(u, s * 1.15 + u * .4, k), v); POS[0] = x; POS[2] = z; return; } }
