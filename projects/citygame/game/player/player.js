// The player: where they are, what stands in their way, walking, flying and sitting. Nothing here draws or listens to a key; `keys` and
// `stick` say what is pressed, whoever presses it.
let scene, camera, started = false, near = [], stick = null; const keys = {};
const P = { x: 0, y: 0, z: 0, vy: 0, yaw: 0, pitch: 0, ground: false, eye: 0, fuel: 1, safe: null, vx: 0, vz: 0, step: 0, in: null, train: null };
const lift = { b: null, y: 0, to: 0, f: 0, v: 0, moving: false, riding: false };
// ---------- collision
const W2 = .28, TALL = 1.72;
function gather() {
  near = []; const seen = new Set(); for (let x = Math.floor(P.x - 1.5) >> 3; x <= Math.floor(P.x + 1.5) >> 3; x++) for (let y = Math.floor(P.y - 2) >> 3; y <= Math.floor(P.y + 3) >> 3; y++) for (let z = Math.floor(P.z - 1.5) >> 3; z <= Math.floor(P.z + 1.5) >> 3; z++) for (const b of HASH.get(hk(x, y, z)) || []) if (!seen.has(b)) { seen.add(b); push(b); }
  const f = Math.floor(P.y / FH + .02); for (const b of B) if (Math.hypot(P.x - b.x, P.z - b.z) < b.rad + 2) for (let q = f - 1; q <= f + 1; q++) { const c = lift.riding && lift.moving ? live.get(b.id * 64 + q + 16) : ensure(b, q); if (!c) continue; for (const k of c.col) push(k); for (const d of c.doors) if ((d.lift || d.lk && !d.lk.own && !within(d, d.lk)) && d.open < .7) { const w = d.w / 2; push([-w, d.y, -.06, w, d.y + d.h, .06, d.F ??= mkFrame(d.x, d.z, d.a)]); } }
  for (const g of HOUSES) if (Math.abs(g.x - P.x) + Math.abs(g.z - P.z) < 12 && g.live) for (const d of g.live.doors) if (d.lk && d.open < .7 && !within(d, d.lk)) { const w = d.w / 2; push([-w, d.y, -.06, w, d.y + d.h, .06, d.F ??= mkFrame(d.x, d.z, d.a)]); }
  for (const h of backRooms(4)) for (const d of h.doors) if (d.open < .7 && (d.staff || d.lk && !d.lk.own && !within(d, d.lk))) { const w = d.w / 2; push([-w, d.y, -.06, w, d.y + d.h, .06, d.F ??= mkFrame(d.x, d.z, d.a)]); }
  P.ups = UPS.filter(u => Math.abs(u.h - P.y) < 6 && P.x > u.x0 - 2 && P.x < u.x1 + 2 && P.z > u.z0 - 2 && P.z < u.z1 + 2);
  for (const b of CAGES) if (Math.hypot(P.x - b.x, P.z - b.z) < 7) for (const d of b.live.doors) if (d.open < .7) push([-.65, d.y, -.06, .65, d.y + d.h, .06, d.F ??= mkFrame(d.x, d.z, d.a)]);
  if (lift.b && !(lift.riding && lift.moving)) { push([1.4 + lift.b.dx, lift.y - .3, 1.2, 4.1 + lift.b.dx, lift.y + .05, 4, lift.b.F]); }
  pushBelow(); mendWalls(push);
  for (const t of trains) if (Math.abs(P.x - t.x) < 30 && Math.abs(P.z) < 8 && P.y > 8 && P.y < 19) { const s = t.w, tr = b => { const a = b[0] * s, c = b[3] * s, d = b[2] * s, e = b[5] * s; push([t.x + Math.min(a, c), 12 + b[1], t.z + Math.min(d, e), t.x + Math.max(a, c), 12 + b[4], t.z + Math.max(d, e)]); }; for (const b of game.TR.col) tr(b); for (const d of game.TR.doors) { if (t.open < .7) tr([d - .8, 0, 1.5, d + .8, 2.2, 1.6]); tr([d - .8, 0, -1.6, d + .8, 2.2, -1.5]); } }
  if (Math.abs(P.x - stopX(GIANT.p)) < 32 && P.y > 10 && P.y < 16) for (const g of [1, -1]) if (screenOpen(g) < .7) { const z = g * (SCREEN.z + SCREEN.w / 2); for (const d of game.TR.doors) push([stopX(GIANT.p) + d * g - .86, 12, z - .08, stopX(GIANT.p) + d * g + .86, 14.3, z + .08]); }
}
/** The rooms behind Warren's lanes whose doors are within r metres of the player, or of the camera. */
function* backRooms(r, P2 = P) { for (const s of SITES) if (s.back) for (const h of s.live) if (Math.hypot(h.b.x - P2.x, h.b.z - P2.z) < r + (h.back.kind === 'cut' ? 20 : 3) && Math.abs(h.y - P2.y) < 9) yield h; }
function push(b) { const F = b[6]; let x = P.x, z = P.z; if (F && F !== F_WORLD) [x, z] = toL(F, x, z); if (b[3] > x - 2 && b[0] < x + 2 && b[5] > z - 2 && b[2] < z + 2 && b[4] > P.y - 1.5 && b[1] < P.y + 3.4) near.push(b); }
/** Ground height under a point, unless a tower stands there (towers bring their own floor). */
function ground(x, z) { const h = deckH(x, z); if (h === null) return null; for (const b of B) if (Math.abs(b.x - x) < 20 && Math.abs(b.z - z) < 20 && inPoly(b.fp, x, z)) return null; return h; }
let hitF = null;
/** Highest thing overlapping the player's box at (x,y,z), or -1e9. The box is tested square-on in each collider's own frame. */
const hit = (x, y, z) => { let top = -1e9, F0 = null, X = x, Z = z; hitF = null; for (const b of near) { if (b[4] <= y + .001 || b[1] >= y + TALL) continue; const F = b[6] || F_WORLD; if (F !== F0) { F0 = F; if (F === F_WORLD) { X = x; Z = z; } else { const u = x - F.x, v = z - F.z; X = u * F.c - v * F.s; Z = u * F.s + v * F.c; } } if (b[3] > X - W2 && b[0] < X + W2 && b[5] > Z - W2 && b[2] < Z + W2 && b[4] > top) { top = b[4]; hitF = F; } } for (const u of P.ups || []) if (y < u.h - .001 && y + TALL > u.h - .45 && u.h > top && inUp(u, x, z)) { top = u.h; hitF ??= F_WORLD; } if (y < 8.1 && y > -6) { const g = ground(x, z); if (g !== null && g > y + .001 && g > top && !dugOut(x, y, z)) { top = g; hitF ??= F_WORLD; } } return top; };
function tryStep(nx, nz) {
  const t = hit(nx, P.y, nz); if (t < -1e8) { P.x = nx; P.z = nz; return true; } const F = hitF;
  if (t - P.y < .42 && (P.ground || P.vy < 1) && hit(nx, t + .002, nz) < -1e8) { P.eye -= t + .002 - P.y; P.y = t + .002; P.x = nx; P.z = nz; P.ground = true; return true; } hitF = F; return false;
}
/** Move, and when something is in the way slide along it, whatever its angle. */
function slide(dx, dz) {
  if (tryStep(P.x + dx, P.z + dz)) return; let F = hitF;
  for (let k = 0; k < 3 && F; k++) { const u = dx * F.c - dz * F.s, v = dx * F.s + dz * F.c, A = [u * F.c, -u * F.s], Z = [v * F.s, v * F.c], [p, q] = Math.abs(u) > Math.abs(v) ? [A, Z] : [Z, A]; let next = null; for (const m of [p, q]) if (Math.hypot(...m) > 1e-5) { if (tryStep(P.x + m[0], P.z + m[1])) return damp(m); if (hitF !== F) next = hitF; } F = next; }
  // straight on into a corner, which a hand's breadth to the side one would pass: step round it
  const l = Math.hypot(dx, dz), X = dx / l, Z = dz / l; for (const s of [.05, -.05, .12, -.12]) { const x = P.x - Z * s, z = P.z + X * s; if (hit(x, P.y, z) < -1e8 && hit(x + X * .08, P.y, z + Z * .08) < -1e8) { if (tryStep(x + dx, z + dz)) return; } }
  P.vx *= .5; P.vz *= .5;
}
function damp(m) { const l = m[0] * m[0] + m[1] * m[1], d = (P.vx * m[0] + P.vz * m[1]) / l; P.vx = lerp(P.vx, m[0] * d, .5); P.vz = lerp(P.vz, m[1] * d, .5); }
function move(dx, dy, dz) {
  const n = Math.max(1, Math.ceil(Math.max(Math.abs(dx), Math.abs(dz)) / .2, Math.ceil(Math.abs(dy) / .3))); const m = Math.max(n, Math.ceil(Math.abs(dy) / .3)); const was = P.ground;
  for (let i = 0; i < m; i++) { if (dx || dz) slide(dx / m, dz / m); const y = P.y + dy / m; if (dy) { const t = hit(P.x, y, P.z); if (t < -1e8) { P.y = y; P.ground = false; } else { if (dy < 0) { P.ground = true; if (t <= P.y + .05) P.y = t + .002; } P.vy = 0; dy = 0; } } }
  if (was && !P.ground && P.vy <= 0) { let lo = 0; for (let d = .05; d <= .36; d += .05) if (hit(P.x, P.y - d, P.z) > -1e8) { lo = d; break; } if (lo) { const t = hit(P.x, P.y - lo, P.z); if (t <= P.y + .01) { P.eye += P.y - t - .002; P.y = t + .002; P.ground = true; P.vy = 0; } } }
}
// ---------- lifts
const carPos = () => { const [x, z] = toW(lift.b.F, 2.8 + lift.b.dx, 2.6); return { x, z }; };
const toLocal = (b, x, z) => toL(b.F, x, z);
// ---------- player
function respawn(p) { P.sit = P.rise = P.hull = null; [P.x, P.z] = stationXZ(p, through(p) ? 23.4 : 21.7, through(p) ? 5.2 : 0); P.y = 12.05; P.yaw = PLAT[p].s * Math.PI / 2 - .25; P.pitch = .02; P.vy = 0; P.eye = 0; }
function rescue(t) { if (game.saving) return; game.saving = true; $('#fade').style.opacity = 1; setTimeout(() => { if (P.safe) { [P.x, P.y, P.z] = P.safe; P.vy = P.vx = P.vz = 0; } else respawn(platAt(P.x)); $('#fade').style.opacity = 0; game.saving = false; say(t + ' A rescue drone set you back down.', 4); }, 420); }
function player(dt) {
  let f = (keys.KeyW || keys.ArrowUp ? 1 : 0) - (keys.KeyS || keys.ArrowDown ? 1 : 0), s = (keys.KeyD || keys.ArrowRight ? 1 : 0) - (keys.KeyA || keys.ArrowLeft ? 1 : 0), run = keys.ShiftLeft || keys.ShiftRight; if (stick) { f = -stick.dy; s = stick.dx; run = Math.hypot(f, s) > .95; } if (P.hull) return alongHull(dt, f, s); if (P.sit) return sitting(dt, f, s); if (P.rise) return rising(dt);
  const l = Math.max(1, Math.hypot(f, s)), sp = (mine.what === 'crate' ? 3 : run ? 7.6 : 3.9) / l, cy = Math.cos(P.yaw), sy = Math.sin(P.yaw), tx = (-sy * f + cy * s) * sp, tz = (-cy * f - sy * s) * sp, k = 1 - Math.exp(-dt * (P.ground ? 13 : 3.5)); P.vx = lerp(P.vx, tx, k); P.vz = lerp(P.vz, tz, k);
  gather(); if (f < -.3 && P.ground && !(lift.riding && lift.moving) && trySit(tx, tz)) return sitting(dt, f, s); P.jet = false; if (keys.Space) { if (P.ground && !P.held) { P.vy = 5.2; P.ground = false; } else if (!P.ground && P.fuel > 0 && P.vy < 3.5) { P.vy += 26 * dt; P.fuel = Math.max(0, P.fuel - dt / 2.2); P.jet = true; } P.held = 1; } else P.held = 0; if (P.ground) P.fuel = Math.min(1, P.fuel + dt * 1.4);
  if (!(lift.riding && lift.moving)) { P.vy = Math.max(-38, P.vy - 12.5 * dt); if (P.ground && P.vy < 0) P.vy = -1; const q = P.ground && beltAt(P.x, P.y, P.z); move((P.vx + (q ? q.vx : 0)) * dt, P.vy * dt, (P.vz + (q ? q.vz : 0)) * dt); } else { P.vy = 0; const [lx, lz] = toLocal(lift.b, P.x + P.vx * dt, P.z + P.vz * dt), a = clamp(lx, 2.0 + lift.b.dx, 3.6 + lift.b.dx), b = clamp(lz, 1.62, 3.55); [P.x, P.z] = toW(lift.b.F, a, b); }
  P.house = null; for (const h of HOUSES) if (Math.abs(h.x - P.x) < 6 && Math.abs(h.z - P.z) < 6 && P.y > h.y - .5 && P.y < h.y + h.n * h.fh - .3 && inPoly(h.fp, P.x, P.z)) P.house = h;
  P.in = null; for (const b of B) { if (Math.hypot(P.x - b.x, P.z - b.z) > b.rad) continue; const fl = Math.floor(P.y / FH + .1), [x, z] = toL(b.F, P.x, P.z); if (fl >= b.lo && P.y < b.hi * FH + 5 && inPoly(pts(b, Math.min(b.hi - 1, fl)), x, z)) P.in = b; }
  const v = Math.hypot(P.vx, P.vz); if (P.ground && v > .5) { P.step += v * dt; if (P.step > (run ? 2.5 : 1.7)) { P.step = 0; sound.foot(); } } if (P.ground && !P.train && !(Math.abs(P.z) < 3.8 && P.y > 10 && P.y < 11.9) && !lift.moving) { if ((P.sT = (P.sT || 0) + dt) > .6) { P.safe = [P.x, P.y + .05, P.z]; P.sT = 0; } } else P.sT = 0; if (P.y < -62 || inBubble(P)) rescue('You stepped off the edge.'); const sway = onSway(P, v, dt);
  P.eye *= Math.exp(-dt * 14); P.bob = lerp(P.bob || 0, P.ground ? Math.min(v / 5, 1) : 0, .1); game.bt = (game.bt || 0) + v * dt * 3.4;
  { const q = P.ground && beltAt(P.x, P.y, P.z); P.belt = lerp(P.belt || 0, q ? 1 : 0, 1 - Math.exp(-dt * 9)); if (P.belt < .01) P.belt = 0; P.ramp = lerp(clamp(P.eye, -1, 1), q ? beltY(q, toL(q.F, P.x, P.z)[1]) - P.y : 0, P.belt); }
  camera.position.set(P.x, P.y + 1.62 + P.ramp + Math.sin(game.bt) * .022 * P.bob, P.z); camera.rotation.set(P.pitch, P.yaw, 0); if (sway) { camera.position.y += sway * .035; camera.rotation.z = sway * .011; }
}
// ---------- sitting: turn your back to a seat and step back into it
function* seatsNear() { for (const h of nearRooms()) if (h.spots.seats && Math.hypot(h.b.x - P.x, h.b.z - P.z) < h.b.rad + 1 && (h.house || Math.abs(h.f * FH - P.y) < 2)) yield* h.spots.seats; for (const q of PLAT) if (Math.abs(q.cx - P.x) < 95) yield* q.spots.seats; if (P.in && P.in.roofSpots?.seats) yield* P.in.roofSpots.seats; if (P.train) { const t = P.train, g = t.w; for (const [i, s] of game.TR.spots.seats.entries()) yield { ...s, x: t.x + s.x * g, z: t.z + s.z * g, y: 12, top: s.top + 12, yaw: s.yaw + (g < 0 ? Math.PI : 0), t, lx: s.x * g, si: i }; } }
function trySit(dx, dz) { const l = Math.hypot(dx, dz) || 1; let best = null, bd = .95; for (const s of seatsNear()) { if (Math.abs(s.y - P.y) > .35 || (s.t ? TRAIN.occ?.[s.t.k][s.si] >= crowdNow.tick - 1 : seatTaken(s))) continue; const ex = s.x - P.x, ez = s.z - P.z, d = Math.hypot(ex, ez); if (d < bd && (d < .2 || (ex * dx + ez * dz) / d / l > .8)) { best = s; bd = d; } } if (!best) return false; P.sit = best; P.back = [P.x, P.z, best.t ? best.t.x : 0]; P.sitK = 0; P.from = [P.x, P.z]; P.sitY = camera.position.y; P.hold = true; P.vx = P.vz = P.vy = 0; const want = best.yaw + Math.PI, a = Math.atan2(Math.sin(want - P.yaw), Math.cos(want - P.yaw)); P.turn = Math.abs(a) > 1.2 ? a : 0; sound.burst(220, .25, .25); return true; }
function sitting(dt, f, s) {
  const q = P.sit, t = q.t, x = t ? t.x + q.lx : q.x; P.sitK = Math.min(1, P.sitK + dt * 2.6); const e = P.sitK * P.sitK * (3 - 2 * P.sitK); if (P.turn) { const d = P.turn * Math.min(1, dt * 6); P.yaw += d; P.turn -= d; if (Math.abs(P.turn) < .01) P.turn = 0; }
  const ox = t ? t.x - P.back[2] : 0; P.x = lerp(P.from[0] + ox, x + Math.sin(q.yaw) * .06, e); P.z = lerp(P.from[1], q.z + Math.cos(q.yaw) * .06, e); P.y = q.y + .002; P.ground = true; P.bob = 0; P.fuel = Math.min(1, P.fuel + dt); camera.position.set(P.x, lerp(P.sitY, q.top + .76, e), P.z); camera.rotation.set(P.pitch, P.yaw, 0);
  if (P.hold) { if (f <= 0 && !s && !keys.Space) P.hold = false; } else if (P.sitK === 1 && (f > .3 || Math.abs(s) > .3 || keys.Space)) stand(x, ox);
}
/** Pick a free spot to stand, then let rising() carry the view there. */
function stand(x, ox) {
  const q = P.sit, c0 = [P.x, P.z], tryAt = (a, b) => { P.x = a; P.z = b; gather(); return hit(a, P.y + .02, b) < -1e8 && hit(a, P.y - .3, b) > -1e8; }; P.y = q.y + .002; const eye = camera.position.y; let ok = tryAt(P.back[0] + ox, P.back[1]);
  for (let r = .5; r < 1.5 && !ok; r += .15) for (let i = 0; i < 12 && !ok; i++) { const a = q.yaw + (i & 1 ? 1 : -1) * Math.ceil(i / 2) * .52; ok = tryAt(x + Math.sin(a) * r, q.z + Math.cos(a) * r); } if (!ok) { P.x = P.back[0] + ox; P.z = P.back[1]; }
  P.rise = { k: 0, a: c0, b: [P.x, P.z], eye, t: q.t, tx: q.t ? q.t.x : 0 }; [P.x, P.z] = c0; P.sit = null; P.held = 1; P.eye = 0; P.vx = P.vy = P.vz = 0; sound.burst(260, .2, .18);
}
/** Lean forward over the feet first, then straighten up. */
function rising(dt) {
  const r = P.rise, s = v => v * v * (3 - 2 * v); r.k = Math.min(1, r.k + dt * 1.75); const ox = r.t ? r.t.x - r.tx : 0, m = s(Math.min(1, r.k * 1.35)), u = s(clamp((r.k - .22) / .78, 0, 1)), full = P.y + 1.62; P.x = lerp(r.a[0], r.b[0], m) + ox; P.z = lerp(r.a[1], r.b[1], m); P.ground = true; P.bob = 0; if (r.t) P.train = r.t;
  camera.position.set(P.x, lerp(r.eye, full, u) - Math.sin(Math.min(1, r.k * 2.2) * Math.PI) * .07, P.z); camera.rotation.set(P.pitch - Math.sin(r.k * Math.PI) * .09, P.yaw, 0); if (r.k === 1) { P.rise = null; P.vy = 0; }
}
