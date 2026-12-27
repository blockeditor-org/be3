// Below the deck, for the player: the platforms that go up and down, the airlocks, the suits, and the walk along the outside of
// the hull. Out there the player has both hands on a rail, and the rail is all there is: they are somewhere on it, a number of
// metres from its start, so there is nowhere to fall to and nothing to get stuck behind.
P.suit = null; P.hull = null; P.air = null; P.thin = 0; // suit: on or not; hull: where on the rail; air: the piece of air one stands in; thin: 1 in a vacuum
const SHAFTS = []; // the places of city/sites.js with a lift like those below
let belowMesh = null, suitGeo = null;
const HOOKS = 5, SUITS0 = 3, REACH9 = .62; // hooks at an airlock, suits on them to begin with, metres of rail to a hand's reach
const inBox9 = (u, z, h, e = 0) => Math.abs(u - h.u) < .8 + e && Math.abs(z - h.z) < .8 + e;
/** A box of moving things from two corners in the platform's metres; where the place itself stands askew, the box carries its frame. */
const box9 = (d, a, b) => { if (d.F && Math.abs(d.F.s * d.F.c) > 1e-6) return [a[0], a[1], a[2], b[0], b[1], b[2], d.F]; const [x0, z0] = underW(d, a[0], a[2]), [x1, z1] = underW(d, b[0], b[2]); return [Math.min(x0, x1), a[1], Math.min(z0, z1), Math.max(x0, x1), b[1], Math.max(z0, z1)]; };
/** The gate of a hoist at one of its landings: side 0 faces +z, 1 +u, 2 -z, 3 -u. */
const gateBox = (h, y, open) => { const n = [[0, 1], [1, 0], [0, -1], [-1, 0]][h.side], w = .8, t = .03, up = open * 1.9; return n[0] ? [[h.u + n[0] * w - t, y + up, h.z - w], [h.u + n[0] * w + t, y + 1.1 + up * .45, h.z + w]] : [[h.u - w, y + up, h.z + n[1] * w - t], [h.u + w, y + 1.1 + up * .45, h.z + n[1] * w + t]]; };
const gateSolid = (h, y) => { const [a, b] = gateBox(h, y, 0); return [a, [b[0], y + 2.2, b[2]]]; };
const doorBox = (d, l, y) => { const a = d.air.find(q => q[0] === 'door' && Math.abs(q[3] - l.u0) < .01); return { u0: a[1] + .1, u1: a[3] - .1, z0: a[2], z1: a[4], y0: a[5], y1: a[6] }; };
function setBelow() {
  for (const d of SITES) for (const h of d.hoists || []) { Object.assign(h, { at: h.y[0], to: h.y[0], v: 0, open: h.y.map((_, i) => +!i), d }); SHAFTS.push(d); }
  for (const d of UNDER) { for (const h of d.hoists) Object.assign(h, { at: h.y[1], to: h.y[1], v: 0, open: [0, 1], d }); d.locks.forEach((l, i) => Object.assign(l, { d, i, air: 1, inner: 1, outer: 0, want: 'in', n: SUITS0, box: doorBox(d, l) })); }
}
const pushHoist = (d, h) => { push(box9(d, [h.u - .78, h.at - .1, h.z - .78], [h.u + .78, h.at, h.z + .78])); h.y.forEach((y, i) => { if (h.open[i] < .8) push(box9(d, ...gateSolid(h, y))); }); };
/** What moves down here and stands in the way. */
function pushBelow() {
  for (const d of SHAFTS) if (siteNear(d, P.x, P.z, 12)) for (const h of d.hoists) pushHoist(d, h);
  for (const d of UNDER) { if (Math.abs(P.x - PLAT[d.p].cx) > 105 || P.y > 5) continue; const add = (a, b) => push(box9(d, a, b));
    for (const h of d.hoists) pushHoist(d, h);
    for (const l of d.locks) { const b = l.box; if (l.inner < .75) add([b.u0, b.y0, b.z0], [b.u1, b.y1, b.z1]); if (!l.down) add([l.hatch[0] + .02, l.y, l.z0], [l.hatch[0] + .3, l.y + 2.5, l.z1]); } // the way out is not walked: hands take over at the rail
  }
}
/** Below the lowest deck of a hanging quarter, against the bubble that holds its air. */
const inBubble = P2 => HUNGS.some(q => { const { x, z, a, b, y, h } = q.bubble, [u, v] = toL(q.site.F, P2.x, P2.z); return P2.y < y - h - 1 && Math.abs(u - x) < a + 6 && Math.abs(v - z) < b + 6; });
/** How far the hanging bridge has swung under whoever walks on it, -1 to 1; it creaks. Null anywhere else. */
function onSway(P2, v, dt) {
  const b = RIG.bridge, [u, z] = toL(RIG.site.F, P2.x, P2.z), on = P2.ground && Math.abs(u - b.x) < b.w / 2 + .1 && z > b.z0 && z < b.z1 && Math.abs(P2.y - rigSag(z)) < .4; b.swing = lerp(b.swing || 0, on ? Math.sin((z - b.z0) / (b.z1 - b.z0) * Math.PI) * (.25 + Math.min(1, v / 4)) : 0, 1 - Math.exp(-dt * 2)); if (b.swing < .004) return null;
  b.creak = (b.creak || 0) - dt * (.3 + v * .4); if (on && b.creak <= 0) { b.creak = 1.1; sound.burst(190 + 60 * Math.sin(game.time * 7), .35, .05); } return b.swing * Math.sin(game.time * 1.9);
}
/** Street level is solid ground, except where it was dug out. */
const dugOut = (x, y, z) => !!underAir(x, y, z, .1) || !!siteAir(x, y, z, .1);
const lockHere = () => { for (const d of UNDER) if (Math.abs(P.x - PLAT[d.p].cx) < 105 && P.y < 0) { const [u, z] = underL(d, P.x, P.z); for (const l of d.locks) if (Math.abs(P.y - l.y) < 1.2) { if (u > l.u0 - .05 && u < l.u1 + .4 && z > l.z0 && z < l.z1) return { l, d, u, z, in: 1 }; if (Math.hypot(u - l.u0, z - (l.box.z0 + l.box.z1) / 2) < 2.4) return { l, d, u, z, in: 0 }; } } return null; };
const rackHere = () => { for (const d of UNDER) if (Math.abs(P.x - PLAT[d.p].cx) < 105 && P.y < 0) { const [u, z] = underL(d, P.x, P.z); for (const l of d.locks) if (Math.abs(P.y - l.y) < 1.2) { const [su, sz, r] = l.suits, c = Math.cos(r * HPI), s = Math.sin(r * HPI), du = u - su, dz = z - sz, a = du * c - dz * s, b = du * s + dz * c; if (Math.abs(a) < 1.9 && b > 0 && b < 1.5) return l; } } return null; };
const hoistHere = () => { for (const d of [...UNDER, ...SHAFTS]) if (d.F ? siteNear(d, P.x, P.z, 12) : Math.abs(P.x - PLAT[d.p].cx) < 105 && P.y < 4) { const [u, z] = underL(d, P.x, P.z); for (const h of d.hoists) { if (inBox9(u, z, h) && Math.abs(P.y - h.at) < .5) return { h, on: 1 }; const n = [[0, 1], [1, 0], [0, -1], [-1, 0]][h.side], i = h.y.findIndex(y => Math.abs(P.y - y) < .6); if (i >= 0 && Math.hypot(u - h.u - n[0] * 1.4, z - h.z - n[1] * 1.4) < 1.1) return { h, on: 0, i }; } } return null; };
/** Where a lift goes from here: with more than two stops, down for whoever looks down, else up. */
const nextStop = h => { const i = h.y.indexOf(h.at), n = h.y.length; return h.y[i === 0 ? 1 : i === n - 1 ? n - 2 : i + (P.pitch < -.3 ? -1 : 1)]; };
/** What E or a click would do here, in words, or null. */
function hintBelow() {
  if (P.hull || P.sit) return null; const q = hoistHere(); if (q) { if (q.on) return Math.abs(q.h.at - q.h.to) > .01 ? null : nextStop(q.h) < q.h.at ? 'go down' : q.h.y.indexOf(q.h.at) ? 'go up, or look down to go down' : 'go up'; return q.h.to === q.h.y[q.i] ? null : 'call the lift'; }
  const k = lockHere(); if (k && k.in) return k.l.want === 'in' ? P.suit ? 'open the hatch' : 'put on a suit first' : 'let the air back in'; const r = rackHere(); return !r ? null : P.suit ? r.n < HOOKS ? 'hang the suit back' : null : r.n ? 'put on a suit' : null;
}
/** Press whatever is at hand: the button of a lift, the panel of an airlock, or a suit on its hook. */
function useBelow() {
  if (P.hull || P.sit) return false; const q = hoistHere(); if (q) { const h = q.h, to = q.on ? nextStop(h) : h.y[q.i]; if (Math.abs(h.at - h.to) < .01 && to !== h.to) { h.to = to; sound.tone(660, .12, .1); } return true; }
  const k = lockHere(); if (k && k.in) { const l = k.l; if (l.want === 'in' && !P.suit) { sound.tone(180, .3, .14); l.no = 2.5; return true; } l.want = l.want === 'in' ? 'out' : 'in'; sound.tone(880, .1, .1); return true; }
  const r = rackHere(); if (r) { if (P.suit) { if (r.n < HOOKS) { r.n++; P.suit = null; } } else if (r.n) { r.n--; P.suit = 1; } sound.burst(900, .5, .16); return true; } return false;
}
/** Is the player in the inner doorway? It stays open for as long as they are. */
const inDoor = l => { const [u, z] = underL(l.d, P.x, P.z), b = l.box, r = W2 + .1; return !P.hull && Math.abs(P.y - l.y) < 1.5 && u > b.u0 - r && u < b.u1 + r && z > b.z0 - r && z < b.z1 + r; };
/** Doors and air of a lock: never both doors at once. */
function stepLock(l, dt) {
  const was = l.air, out = l.want === 'out'; l.no = Math.max(0, (l.no || 0) - dt); const to = (v, w, s) => v < w ? Math.min(w, v + dt * s) : Math.max(w, v - dt * s); if (out) { l.inner = to(l.inner, l.inner >= .75 && inDoor(l) ? 1 : 0, 1.4); if (!l.inner) l.air = to(l.air, 0, .4); if (!l.air) l.outer = to(l.outer, 1, 1.1); } else { l.outer = to(l.outer, 0, 1.4); if (!l.outer) l.air = to(l.air, 1, .5); if (l.air === 1) l.inner = to(l.inner, 1, 1.4); }
  if (l.air !== was) { l.hiss = (l.hiss || 0) - dt; if (l.hiss <= 0 && P.y < 0) { l.hiss = .35; sound.burst(2600 * l.air + 500, .5, .1 * (.3 + l.air)); } }
}
function stepHoist(h, dt) {
  if (h.at === h.to && h.open.every((o, i) => o === +(h.at === h.y[i]))) { h.moving = false; return; }
  const on = !P.hull && !P.sit && (() => { const [u, z] = underL(h.d, P.x, P.z); return inBox9(u, z, h, .05) && Math.abs(P.y - h.at) < .35; })(), shut = h.open.every(v => v < .05), away = h.to - h.at; h.moving = Math.abs(away) > .001;
  if (h.moving && shut) { h.v = Math.min(1.7, h.v + dt * 1.5, .25 + Math.abs(away) * 1.6); const s = Math.sign(away) * Math.min(Math.abs(away), h.v * dt); h.at += s; if (Math.abs(h.to - h.at) < .002) { h.at = h.to; h.v = 0; sound.ding(); } if (on && !P.jet) { P.y = h.at + .002; P.vy = 0; P.ground = true; } h.hum = (h.hum || 0) - dt; if (on && h.hum <= 0) { h.hum = .5; sound.burst(150, .6, .1); } }
  h.y.forEach((y, i) => { const o = !h.moving && h.at === y ? 1 : 0; if (o !== h.open[i]) { const [u, z] = underL(h.d, P.x, P.z), n = [[0, 1], [1, 0], [0, -1], [-1, 0]][h.side], jam = !o && Math.abs(P.y - y) < 1.5 && Math.abs((u - h.u) * n[0] + (z - h.z) * n[1] - .8) < .36 && Math.abs((u - h.u) * n[1] + (z - h.z) * n[0]) < 1.1; if (!jam) h.open[i] = clamp(h.open[i] + (o ? 1 : -1) * dt * 2, 0, 1); else if (h.open[i] < .8 && on) h.open[i] = 1; } });
}
// ---------- outside
const wayAt = (d, s) => { const W = hullWay(d), L = W[W.length - 1].s; s = clamp(s, 0, L); let a = 0, b = W.length - 1; while (b - a > 1) { const m = (a + b) >> 1; if (W[m].s <= s) a = m; else b = m; } const t = (s - W[a].s) / (W[b].s - W[a].s || 1), v = (k, j) => lerp(W[a][k][j], W[b][k][j], t), n = 1 / (W[b].s - W[a].s || 1); return { at: [0, 1, 2].map(j => v('at', j)), rail: [0, 1, 2].map(j => v('rail', j)), dir: [0, 1, 2].map(j => (W[b].at[j] - W[a].at[j]) * n) }; };
const hullEnd = d => hullWay(d)[hullWay(d).length - 1].s;
/** Take hold of the rail at one end of it. */
function takeRail(l) { const d = l.d; P.hull = { d, s: l.i ? hullEnd(d) : 0, v: 0, from: [camera.position.x, camera.position.y, camera.position.z], k: 0, off: 0, ov: 0, hand: 0, grip: [0, 0] }; const s = P.hull.s; P.hull.grip = [s - .2, s + .2]; P.vx = P.vy = P.vz = 0; P.jet = false; sound.burst(300, .2, .2); }
/** Hand over hand: forward is wherever one looks, along the rail. Space pushes off, and the tether brings one back. */
function alongHull(dt, f, r) {
  const q = P.hull, d = q.d, L = hullEnd(d), s9 = PLAT[d.p].s, w = wayAt(d, q.s), cy = Math.cos(P.yaw), sy = Math.sin(P.yaw), cp = Math.cos(P.pitch), sp = Math.sin(P.pitch), look9 = [(-sy * cp) * s9, sp, (-cy * cp) * s9], side = [cy * s9, 0, -sy * s9], dot = v => v[0] * w.dir[0] + v[1] * w.dir[1] + v[2] * w.dir[2];
  let a = f * dot(look9) + r * dot(side); if (f && Math.abs(dot(look9)) < .3 && !r) a = f * (q.last || 1) * .6; if (Math.abs(a) > .08) { if (f) q.last = Math.sign(a) * Math.sign(f); a = Math.sign(a) * Math.max(.45, Math.min(1, Math.abs(a))); } else a = 0;
  q.v = lerp(q.v, a * (keys.ShiftLeft || keys.ShiftRight ? 2.5 : 1.7), 1 - Math.exp(-dt * 2.6)); if (!a && Math.abs(q.v) < .01) q.v = 0; q.s += q.v * dt * (.72 + .28 * Math.cos(q.hand * 6.283)); q.hand += Math.abs(q.v) * dt / REACH9;
  if (keys.Space && !P.held && q.off < .1) { q.ov = 1.5; P.held = 1; sound.burst(180, .2, .16); } if (!keys.Space) P.held = 0; q.ov -= dt * (q.off * 1.5 + .25 * Math.sign(q.off)); q.off = Math.max(0, q.off + q.ov * dt); if (!q.off) { if (q.ov < -.4) sound.burst(220, .15, .15); q.ov = 0; }
  const ends = d.locks.map(l => l.i ? L - q.s : q.s); d.locks.forEach((l, i) => { if (ends[i] < 5) l.want = 'out'; const room = ends[i] < (i ? 3.4 : 3.2) && l.outer < .9; if (room) { q.s = i ? L - (3.4) : 3.2; q.v = Math.min(0, q.v * (i ? 1 : -1)) * (i ? 1 : -1); } if (ends[i] <= .02 && q.v * (i ? 1 : -1) > .05 && q.k === 1) q.done = l; }); q.s = clamp(q.s, 0, L);
  const e = wayAt(d, q.s), n = [0, 1, 2].map(j => e.at[j] - e.rail[j]), nl = Math.hypot(...n) || 1, near9 = Math.min(1, Math.min(...ends) / 3), t9 = game.time, sway = [Math.sin(t9 * .7) * .035, Math.sin(t9 * .53 + 1) * .045, Math.cos(t9 * .61) * .035].map(v => v * near9), at = [0, 1, 2].map(j => e.at[j] + n[j] / nl * q.off * near9 + sway[j]), [x, z] = underW(d, at[0], at[2]);
  q.k = Math.min(1, q.k + dt * 1.4); const k = q.k * q.k * (3 - 2 * q.k); camera.position.set(lerp(q.from[0], x, k), lerp(q.from[1], at[1], k), lerp(q.from[2], z, k)); camera.rotation.set(P.pitch, P.yaw, Math.sin(t9 * .45) * .02 * near9 + Math.sin(q.hand * 3.1416) * .012); P.x = camera.position.x; P.y = camera.position.y - 1.62; P.z = camera.position.z; P.ground = false; P.bob = 0; P.fuel = 1; P.eye = 0; P.in = P.house = null;
  const reach = q.s + Math.sign(q.v || 0) * .22, h = Math.floor(q.hand) & 1; if (Math.floor(q.hand) !== q.beat) { q.beat = Math.floor(q.hand); q.grip[h] = reach + Math.sign(q.v || 1) * .25; sound.burst(140, .08, .12); }
  if (q.done) { const l = q.done, [u, v] = l.down ? [l.u0 + .75, l.hatch[1]] : [l.hatch[0] - 1.25, l.hatch[1]]; const [X, Z] = underW(d, u, v); P.x = X; P.z = Z; P.y = l.y + .02; P.eye = 0; P.hull = null; P.vx = P.vy = P.vz = 0; P.ground = true; P.safe = [P.x, P.y + .05, P.z]; P.left = l; l.want = 'in'; camera.position.set(X, P.y + 1.62, Z); sound.burst(240, .2, .25); }
}
/** Every frame, wherever the player is; cheap while they are not down here. */
function stepBelow(dt) {
  if (!belowMesh) return; for (const d of SHAFTS) for (const h of d.hoists) stepHoist(h, dt); const deep = P.y < -.3; P.air = deep && !P.hull ? underAir(P.x, P.y + .1, P.z, .1) : null; for (const d of UNDER) { const here = Math.abs(P.x - PLAT[d.p].cx) < 105; for (const h of d.hoists) stepHoist(h, dt); for (const l of d.locks) { stepLock(l, dt); if (!here || P.y > -1) l.want = 'in'; } }
  if (!P.hull && deep) { const k = lockHere(); if (k) { const { l, u, z } = k; if (!k.in && l.want === 'out') l.want = 'in'; if (k.in) { const near9 = l.down ? Math.hypot(u - l.hatch[0], z - l.hatch[1]) < .62 : u > l.hatch[0] - .55 && Math.abs(z - l.hatch[1]) < .62; if (P.left === l && !near9) P.left = null; if (near9 && l.outer > .95 && P.suit && P.left !== l) takeRail(l); } } else P.left = null; }
  const inL = P.hull ? null : lockHere(); P.thin = P.hull ? 1 : inL && inL.in ? 1 - inL.l.air : 0; drawBelow();
}
/** Can anything of what is below a platform be seen from here: from down there, or from the street near a way down? */
function showsBelow(d) {
  const c = camera.position, p = PLAT[d.p], u = (c.x - p.cx) * p.s, z = c.z * p.s; if (Math.abs(u) > 130 || c.y > 30) return false; if (c.y < -.6) return true;
  for (const q of d.stairs) if (Math.hypot(q.u + 2.5 - u, q.z - z) < 45) return true; for (const h of d.hoists) if (h.y[1] === 0 && Math.hypot(h.u - u, h.z - z) < 45) return true; return false;
}
const DRAWN9 = { was: new Float64Array(96), n: 0, moved: false }, note9 = v => { const q = DRAWN9; if (q.was[q.n] !== v) { q.was[q.n] = v; q.moved = true; } q.n++; };
const lampOf = l => l.no > 0 ? Math.floor(l.no * 6) & 1 ? 0xff4a3a : 0x5a1a14 : l.air === 1 ? 0x5fe08a : l.air ? 0xffb35a : 0xff4a3a;
const showsShaft = d => siteNear(d, camera.position.x, camera.position.z, 30);
/** Has anything of it changed since it was last drawn? */
function movedBelow() {
  DRAWN9.n = 0; DRAWN9.moved = !!P.hull; note9(P.hull ? 1 : 0); for (const d of SHAFTS) { const on = showsShaft(d); note9(on ? 1 : 0); if (on) for (const h of d.hoists) { note9(h.at); note9(h.moving ? 1 : 0); h.open.forEach(note9); } } for (const d of UNDER) { const on = showsBelow(d); note9(on ? camera.position.y < 1 ? 2 : 1 : 0); if (!on) continue; for (const h of d.hoists) { note9(h.at); note9(h.open[0]); note9(h.open[1]); note9(h.moving ? 1 : 0); } for (const l of d.locks) { note9(l.inner); note9(l.outer); note9(lampOf(l)); note9(l.n); } } return DRAWN9.moved;
}
/** Boxes for all that moves, and the suits on their hooks. */
function drawBelow() {
  if (!movedBelow()) return;
  const m = belowMesh, M4 = m.instanceMatrix.array, A = m.geometry.attributes, room = (u, y, z, d) => { const [x, w] = underW(d, u, z); return roomBelow(x, y, w); }; let n = 0; const put = (d, a, b, c, mt, r) => { if (n >= m.cap) return; const q = box9(d, a, b), o = n * 16, F9 = q[6] || F_WORLD, w = q[3] - q[0], e = q[5] - q[2], [X, Z] = toW(F9, (q[0] + q[3]) / 2, (q[2] + q[5]) / 2); M4.fill(0, o, o + 16); M4[o] = w * F9.c; M4[o + 2] = -w * F9.s; M4[o + 5] = q[4] - q[1]; M4[o + 8] = e * F9.s; M4[o + 10] = e * F9.c; M4[o + 12] = X; M4[o + 13] = q[1]; M4[o + 14] = Z; M4[o + 15] = 1; const k = n * 4; A.acol.array[k] = c >> 16; A.acol.array[k + 1] = c >> 8 & 255; A.acol.array[k + 2] = c & 255; A.acol.array[k + 3] = mt; A.room.array[n] = r; n++; };
  const hoist8 = (d, h, W) => { const r = h.at > -.4 && !d.F ? 0 : room(h.u, h.at + .5, h.z, d), y = h.at, c = W ? 0xe8703a : 0x8a5a38; put(d, [h.u - .78, y - .1, h.z - .78], [h.u + .78, y, h.z + .78], c, W ? 11 : 3, r); const b = [[-1, -1], [1, -1], [1, 1], [-1, 1]][h.side]; put(d, [h.u + b[0] * .66 - .04, y, h.z + b[1] * .66 - .04], [h.u + b[0] * .66 + .04, y + 1.05, h.z + b[1] * .66 + .04], 0x23282e, 11, r); put(d, [h.u + b[0] * .66 - .06, y + 1.05, h.z + b[1] * .66 - .06], [h.u + b[0] * .66 + .06, y + 1.1, h.z + b[1] * .66 + .06], h.moving ? 0xffd05a : 0x5fe08a, 14, r); h.y.forEach((v, i) => { const [a, e] = gateBox(h, v, h.open[i]), R9 = v === 0 && !d.F ? 0 : room(h.u, v + .5, h.z, d); for (let k = 0; k < 3; k++) { const t = k / 2 * .92; put(d, [a[0], lerp(a[1], e[1], t), a[2]], [e[0], lerp(a[1], e[1], t) + .07, e[2]], k & 1 ? 0xf4f6f6 : W ? 0xe8703a : 0xe0b04c, 11, R9); } }); };
  for (const d of SHAFTS) if (showsShaft(d)) for (const h of d.hoists) hoist8(d, h, 0);
  for (const d of UNDER) {
    const show = showsBelow(d), W = d.p; for (const l of d.locks) l.hung.forEach((s, i) => s.visible = show && i < l.n && camera.position.y < 1); if (!show) continue;
    for (const h of d.hoists) hoist8(d, h, W);
    for (const l of d.locks) { const b = l.box, r = room(l.u0 + .5, l.y + .5, (l.z0 + l.z1) / 2, d), w = (b.z1 - b.z0) / 2, k = l.inner * l.inner * (3 - 2 * l.inner) * (w - .05), c = W ? 0xe9eef0 : 0xc98a3a; for (const s of [-1, 1]) { const m9 = (b.z0 + b.z1) / 2, z0 = s < 0 ? b.z0 : m9 + k, z1 = s < 0 ? m9 - k : b.z1; put(d, [b.u0, b.y0, z0], [b.u1, b.y1, z1], c, 11, r); put(d, [b.u0 - .01, b.y0 + 1, z0], [b.u1 + .01, b.y0 + 1.14, z1], 0xe8b03a, 0, r); }
      const [hu, hz] = l.hatch, o = l.outer * l.outer * (3 - 2 * l.outer); if (l.down) { const to = 1.16 * o; put(d, [hu - .6, l.y - .16, hz - .6 - to], [hu + .6, l.y - .04, hz + .6 - to], 0x9aa6ac, 11, r); put(d, [hu - .4, l.y - .04, hz - .06 - to], [hu + .4, l.y - .005, hz + .06 - to], 0xe8b03a, 11, r); } else { put(d, [hu + .06, l.y + 2.2 * o, hz - .7], [hu + .18, l.y + 2.2, hz + .7], 0x9aa6ac, 11, r); if (o < .9) put(d, [hu + .02, l.y + 1 + 1.1 * o, hz - .4], [hu + .06, l.y + 1.1 + 1.1 * o, hz + .4], 0xe8b03a, 11, r); }
      const lamp = lampOf(l); put(d, [l.u0 + .05, l.y + 2.2, l.box.z0 - .1], [l.u0 + .12, l.y + 2.28, l.box.z1 + .1], lamp, 14, r); }
  }
  if (P.hull) { const q = P.hull, d = q.d; for (const [i, g] of q.grip.entries()) { const e = wayAt(d, g), lift9 = (Math.floor(q.hand) & 1) !== i && Math.abs(q.v) > .1 ? Math.sin((q.hand % 1) * 3.1416) * .07 : 0, n = [0, 1, 2].map(j => e.at[j] - e.rail[j]), l = Math.hypot(...n) || 1, k = Math.min(1, q.off * 2), c = d.p ? 0xf4f6f6 : 0xe0a040, a = e.rail.map((v, j) => v + n[j] / l * (lift9 + q.off * k * .5)); put(d, [a[0] - .06, a[1] - .05, a[2] - .055], [a[0] + .06, a[1] + .06, a[2] + .055], 0x3a4048, 4, 0); const b = a.map((v, j) => v + n[j] / l * .16); put(d, [b[0] - .065, b[1] - .07, b[2] - .065], [b[0] + .065, b[1] + .05, b[2] + .065], c, 4, 0); } const e = wayAt(d, q.s), [u, z] = underL(d, camera.position.x, camera.position.z), T9 = [u, camera.position.y - .75, z]; for (let i = 0; i < 9; i++) { const t = i / 8, p9 = [0, 1, 2].map(j => lerp(e.rail[j], T9[j], t) - (j === 1 ? Math.sin(t * 3.1416) * .16 : 0)); put(d, p9.map(v => v - .012), p9.map(v => v + .012), 0xe8553a, 4, 0); } }
  m.count = n; m.visible = n > 0; if (!n) return; sendPart(m.instanceMatrix, 0, n); sendPart(A.acol, 0, n); sendPart(A.room, 0, n);
}
/** The meshes of all that. */
function extrasBelow() {
  setBelow(); const N = 200, ig = new THREE.BufferGeometry(), g = doorMesh.geometry; ig.index = g.index; ig.setAttribute('position', g.attributes.position); ig.setAttribute('anrm', g.attributes.anrm); ig.setAttribute('acol', new THREE.InstancedBufferAttribute(new Uint8Array(N * 4), 4, true)); ig.setAttribute('room', new THREE.InstancedBufferAttribute(new Float32Array(N), 1)); belowMesh = new THREE.InstancedMesh(ig, MAT.inst, N); belowMesh.cap = N; belowMesh.frustumCulled = false; scene.add(belowMesh);
  for (const d of UNDER) for (const l of d.locks) { const P9 = PLAT[d.p], [u, z, r] = l.suits; l.hung = []; for (let k = 0; k < HOOKS; k++) { G = new Mesher(2000); at(P9.cx, 0, 0, P9.s > 0 ? 0 : 2, () => at(u, l.y, z, r, () => { const [x, w] = toW(FR, wx(0, .3), wz(0, .3)); R = roomBelow(x, l.y + .5, w); at(-1.4 + k * .7, .03, 0, 0, () => suit9(!d.p)); })); const m = new THREE.Mesh(G.geo(), MAT.main); m.visible = false; scene.add(m); l.hung.push(m); } }
}
