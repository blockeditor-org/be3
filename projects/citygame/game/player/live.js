// What goes on around the player: floors furnished as they come near, trains, doors, people, parcels.
let trains = [], drones, doorMesh, carMesh, dropMesh;
/** Clock and trains; T lets time run faster. */
function stepTime(dt) { game.time += dt; lapse = started && keys.KeyT && !bench ? Math.min(P.train || lift.riding ? 8 : 60, Math.max(4, lapse * (1 + dt * 1.2))) : 1; clk = mod(clk + dt * lapse); stepTrains(dt); }
function stepPlayer(dt) { player(dt); stepLift(dt); if (lift.riding && !P.sit) camera.position.y = P.y + 1.62; }
function stepAround(dt) { stream(); doorsAndPeople(dt); if (started) atLocker(); }
/** Things that never move: their matrices are settled once. */
const FIXED = [], NEAR = 4, FAR = 2, BOTH = 1;
function fix(m) { m.updateMatrix(); m.matrixAutoUpdate = false; m.updateWorldMatrix(true, false); m.matrixWorldAutoUpdate = false; m.frustumCulled = false; const g = m.geometry; if (!g.boundingSphere) g.computeBoundingSphere(); m.ball = g.boundingSphere.clone().applyMatrix4(m.matrixWorld); FIXED.push(m); return m; }
function unfix(m) { const i = FIXED.indexOf(m); if (i >= 0) { FIXED[i] = FIXED[FIXED.length - 1]; FIXED.pop(); } }
// ---------- streaming
const live = new Map();
function chunkDist(b, f) { const c = camera.position, [x, z] = toL(b.F, c.x, c.z), dy = Math.max(0, f * FH - c.y, c.y - (f + 1) * FH); if (b.poly) return Math.hypot(Math.max(0, Math.hypot(x, z) - (f === b.hi ? 6 : b.poly.R(f))), dy); const E = f === b.hi && !attic(b) ? rectAt(9, 9) : ext(b, Math.min(f, b.hi - 1)); return Math.hypot(Math.max(0, E[0] - x, x - E[2]), dy, Math.max(0, E[1] - z, z - E[3])); }
function ensure(b, f) { if (f < b.lo || f > b.hi) return; const k = b.id * 64 + f + 16; let c = live.get(k); if (!c) { c = buildChunk(b, f); live.set(k, c); c.pl = placeOf.get(k); if (c.pl) { c.pl.ch = c; if (!c.pl.roof) c.spots.forEach((s, i) => s.ref = c.pl.slots[i]); } scene.add(c.mesh); fix(c.mesh); if (c.sign) { scene.add(c.sign); fix(c.sign); } } c.used = game.time; return c; }
function stream() {
  for (const h of HOUSES) { const d = Math.hypot(camera.position.x - h.x, camera.position.z - h.z); h.mesh.visible = d < 45 && Math.abs(camera.position.y - h.y - 6) < 30; h.glass.visible = d < 42; }
  for (const [m, x, z] of game.detail) m.visible = Math.abs(camera.position.x - x) < 290;
  const c = camera.position, want = []; for (const b of B) { const d = Math.max(0, Math.hypot(c.x - b.x, c.z - b.z) - b.rad); b.glass.visible = d < 36; if (d > 35) continue; const f0 = Math.floor(c.y / FH); for (let f = Math.max(b.lo, f0 - 8); f <= Math.min(b.hi, f0 + 8); f++) { const q = chunkDist(b, f); if (q < 34) want.push([q, b, f]); } }
  want.sort((a, b) => a[0] - b[0]); let n = 0; const t0 = performance.now(); for (const [q, b, f] of want) { const k = b.id * 64 + f + 16; if (live.has(k)) live.get(k).used = game.time; else if (lift.riding && lift.moving && b === lift.b) continue; else if (q < .1 || (freeRooms.length > 200 && (performance.now() - t0 < 5 || game.eager))) { ensure(b, f); n++; } }
  for (const [k, h] of live) { const on = h.used === game.time; h.mesh.visible = on; if (h.sign) h.sign.visible = on; if (!on && (game.time - h.used > 25 || freeRooms.length < 500)) { scene.remove(h.mesh); unfix(h.mesh); h.mesh.geometry.dispose(); if (h.sign) { scene.remove(h.sign); unfix(h.sign); h.sign.geometry.dispose(); } freeRooms.push(...h.rooms.filter(Boolean)); live.delete(k); if (h.pl) h.pl.ch = null; } }
}
// ---------- trains
/** Where train k is at t: `at` a platform (call i of its round), or on the way from there `to` the next one, and for how much longer. */
function trainAt(k, t) { t = (t + k * CYC / 2) % CYC; const i = Math.floor(t / LEG), at = CALLS[i], to = CALLS[(i + 1) % CALLS.length], u = t - i * LEG; if (u < TRAIN.dwell) return { x: stopX(at), at, i, left: TRAIN.dwell - u }; const q = (u - TRAIN.dwell) / TRAIN.run; return { x: lerp(stopX(at), stopX(to), q * q * q * (q * (q * 6 - 15) + 10)), to, i, left: LEG - u }; }
/** The two trains, standing at the first platform. */
function makeTrains() { const TR = game.TR; for (const k of [0, 1]) { const g = new THREE.Group(); g.add(new THREE.Mesh(TR.geo, MAT.main), new THREE.Mesh(TR.glass, MAT.glassFar), new THREE.Mesh(TR.glass, MAT.glass)); g.rotation.y = k * Math.PI; g.position.set(stopX(LINE[0]), 12, k ? -1.85 : 1.85); scene.add(g); trains.push({ g, k, x: stopX(LINE[0]), z: g.position.z, open: 0, dx: 0 }); } }
function stepTrains(dt) {
  P.train = null; for (const t of trains) { const s = trainAt(t.k, clk), x0 = t.x; t.x = s.x; t.dx = s.x - x0; t.s = s; const o = s.at !== undefined && s.left > 1.4 && s.left < TRAIN.dwell - .5 ? 1 : 0; if (o !== t.want && lapse < 9 && Math.abs(P.x - t.x) < 45 && Math.abs(P.y - 12) < 8) o ? sound.ding() : sound.whoosh(); t.want = o; t.open = clamp(t.open + (o ? 1 : -1) * dt * 1.8, 0, 1); t.g.position.x = t.x;
    const inside = Math.abs(P.x - x0) < 23.5 && Math.abs(P.z - t.z) < 1.62 && P.y > 11.9 && P.y < 14.6; if (inside) { P.x += t.dx; P.train = t; } else if (Math.abs(P.x - t.x) < 27 && Math.abs(P.z - t.z) < 1.9 && P.y > 10 && P.y < 11.95 && Math.abs(t.dx) > .01) rescue('Mind the tracks.'); }
}
// ---------- doors, people, drones
function* nearRooms() { for (const h of live.values()) if (h.mesh.visible) yield h; for (const h of HOUSES) if (h.mesh.visible) yield h.live; }
/** Send only items a to b of a buffer to the graphics card. */
function sendPart(A, a, b) { if (b <= a) return; const k = A.itemSize; A.clearUpdateRanges(); A.addUpdateRange(a * k, (b - a) * k); A.needsUpdate = true; }
function doorsAndPeople(dt) {
  atDoor = null; const M4 = doorMesh.instanceMatrix.array, AC = doorMesh.geometry.attributes.acol, AR = doorMesh.geometry.attributes.room; let n = 0; const put = (x, y, z, r, w, h, d, c, m, room) => { if (n >= DOORS) return; const o = n * 16, cs = Math.cos(r), sn = Math.sin(r); M4[o] = cs * w; M4[o + 1] = 0; M4[o + 2] = -sn * w; M4[o + 3] = 0; M4[o + 4] = 0; M4[o + 5] = h; M4[o + 6] = M4[o + 7] = 0; M4[o + 8] = sn * d; M4[o + 9] = 0; M4[o + 10] = cs * d; M4[o + 11] = 0; M4[o + 12] = x; M4[o + 13] = y; M4[o + 14] = z; M4[o + 15] = 1; { const A = AC.array, k = n * 4; A[k] = c >> 16; A[k + 1] = c >> 8 & 255; A[k + 2] = c & 255; A[k + 3] = m; } AR.array[n] = room; n++; };
  let cars = 0; folk.n.fill(0); const who = (c, hold, x, y, z, yaw, ph, amp, room, col) => { const d = Math.hypot(x - cx, y + 1 - cy, z - cz), k = d < CROWD[0].d ? 0 : d < CROWD[1].d ? 1 : 2, open = gesture(c, hold, x, y, z, yaw, ph, amp, dt, k === 2), ly = clamp(-amp - 1, 0, 1), q = c.segs[c.i]; drawFolk(k, x, y, z, yaw, c.pose, lookNo(c, onDuty(c, q.a ? q.b.pl === q.a.pl ? q.a.pl : null : q.s.pl)), room, ly, ly > .5 ? col : open); }, cx = camera.position.x, cy = camera.position.y, cz = camera.position.z, tm = game.time;
  if (game.crowd !== false) crowdStep(dt, who, cx, cy, cz); roomLights(dt); goodsStep(dt);
  for (const h of nearRooms()) for (const d of h.doors) { const qx = P.x - d.x, qy = (P.y - d.y) * 2, qz = P.z - d.z, q = Math.sqrt(qx * qx + qy * qy + qz * qz), npc = h.pl && doorBusy(h.pl, d); const cs = d.lift && carAt(d.lift); let o = q > 14 ? false : d.lift ? q < 2.5 : opensFor(h, d, q, dt); if (cs) o = cs.f === d.f && cs.open > 0; if ((o || npc && !cs) && d.open === 0 && q < 4 && lapse < 9) sound.whoosh(.35); d.open = cs ? o ? cs.open : 0 : clamp(d.open + (o || npc ? 1 : -1) * dt * 4, 0, 1); if (d.lk && q < 14) reader(d, put); if (cs && d.open > 0 && d.lift !== lift.b && cars < 8) { const m = game.cars[cars++], [x, z] = toW(d.lift.F, 2.8, 2.6); m.position.set(x, d.f * FH, z); m.rotation.y = d.lift.a; } const e = d.open * d.open * (3 - 2 * d.open), w = d.w / 2; for (const s of [-1, 1]) { const a = s * (w / 2 + e * (w - .06)); put(d.x + a * (d.cs ??= Math.cos(d.a)), d.y, d.z - a * (d.sn ??= Math.sin(d.a)), d.a, w - .006, d.h, .05, d.c, d.m || 0, d.room); } }
  game.cars.forEach((m, i) => m.visible = i < cars);
  for (const t of trains) for (const d of game.TR.doors) for (const s of [-1, 1]) { const g = t.k ? -1 : 1, a = s * (.4 + t.open * .78); put(t.x + (d + a) * g, 12, t.z + 1.56 * g, 0, .8, 2.2, .05, 0xf7f3ea, 0, 0); }
  doorMesh.count = n; sendPart(doorMesh.instanceMatrix, 0, n); sendPart(AC, 0, n); sendPart(AR, 0, n); { const me = started && !P.sit; if (me) myShadow(); sendFolk(me ? 1 : 0); }
  const m = new THREE.Matrix4(); for (let i = 0; i < 26; i++) { const dir = i % 4 < 2 ? 1 : -1, r = 106 + (i * 7 % 5) * 5, a = dir * (tm * (7 + i % 5) / r + i * 2.4), c = PLAT[i & 1].cx; m.makeRotationY(a + (dir > 0 ? 0 : Math.PI)); m.setPosition(c + Math.sin(a) * r, 14 + (i * 37 % 90) + Math.sin(tm + i) * .4, Math.cos(a) * r); drones.setMatrixAt(i, m); } drones.instanceMatrix.needsUpdate = true;
}
// ---------- the meshes of all that moves
function extras() {
  const unit = new Mesher(64); G = unit; C = []; R = 0; T = { r: 0, c: 1, s: 0, x: 0, y: 0, z: 0 }; box(-.5, 0, -.5, .5, 1, .5, 0xffffff); const ug = unit.geo(), ig = new THREE.BufferGeometry(); ig.index = ug.index; ig.setAttribute('position', ug.attributes.position); ig.setAttribute('anrm', ug.attributes.anrm);
  const N = DOORS; ig.setAttribute('acol', new THREE.InstancedBufferAttribute(new Uint8Array(N * 4), 4, true)); ig.setAttribute('room', new THREE.InstancedBufferAttribute(new Float32Array(N), 1)); doorMesh = new THREE.InstancedMesh(ig, MAT.inst, N); doorMesh.frustumCulled = false; scene.add(doorMesh);
  makeFolk();
  // lift car, origin at the shaft centre on the floor
  G = new Mesher(600); const lr = R = newRoom(-1.14, 0, -1.4, 1.14, 2.5, 1.34, 0xfff2dc, 1); box(-1.1, -.08, -1.38, 1.1, .05, 1.3, 0x8a5a38, 3); box(-1.17, 2.5, -1.39, 1.17, 2.6, 1.37, 0xf4efe4); box(-.8, 2.47, -.8, .8, 2.5, .8, 0xfff2dc, 6); box(-1.1, 0, 1.3, 1.1, 2.5, 1.355, 0xc79a68, 3); box(-1.16, 0, -1.38, -1.1, 2.5, 1.36, 0xc79a68, 3); box(1.1, 0, -1.38, 1.16, 2.5, 1.36, 0xc79a68, 3); box(-1.11, .7, -1.14, -1.074, 2.14, .3, 0x3a4048, 11); for (const s of [1]) box(s * 1.06 - .02, .95, -1, s * 1.06 + .02, 1, 1.2, 0xe0b04c, 11);  carMesh = new THREE.Mesh(G.geo(), MAT.main); carMesh.visible = false; scene.add(carMesh);
  G = new Mesher(600); R = 0; bx(0, 0, 0, .56, 1.1, .46, 0xe8553a, 0); bx(0, 1.1, 0, .6, .05, .5, 0xf4efe4, 0); for (const s of [-1, 1]) { box(-.22, .5, s * .24 - .012, .22, .95, s * .24 + .012, 0xf4efe4, 0); box(-.12, .84, s * .255 - .008, .12, .88, s * .255 + .008, 0x23282e, 11); } cyl(0, 1.15, 0, .07, .07, .1, 0xffb35a, 6, 12); blob(0, 1.27, 0, .075, 0xffb35a, 6); dropMesh = new THREE.Mesh(G.geo(), MAT.main); scene.add(dropMesh);
  G = new Mesher(900); bx(0, -.2, 0, 1.6, .5, .9, 0xf4efe4, 0); bx(0, .3, 0, .9, .25, .6, 0xe8553a, 0); bx(0, -.7, 0, .8, .5, .7, 0xc79a68, 1); for (const a of [-1, 1]) for (const b of [-1, 1]) { cyl(a * .95, .1, b * .7, .42, .42, .1, 0x3a4a52, 11, 12); } bx(.8, 0, .2, .06, .12, .12, 0xffffff, 6); bx(-.8, 0, 0, .06, .12, .4, 0xff5a3a, 6); drones = new THREE.InstancedMesh(G.geo(), MAT.main, 26); drones.frustumCulled = false; scene.add(drones);
  game.cars = [0, 1, 2, 3, 4, 5, 6, 7].map(() => { const m = new THREE.Mesh(carMesh.geometry, MAT.main); m.visible = false; scene.add(m); return m; });
}
// ---------- parcels
/** One parcel in three goes to the doorstep of a small house, the others to a room in a tower. */
function newJob(first) {
  const j = {}; if (!first && Math.random() < .35) { const H = HOUSES.filter(h => h !== game.job.h), h = H[Math.random() * H.length | 0], [x, z] = stepOf(h); Object.assign(j, { h, b: h.near, f: h.host && !h.up ? h.near.hi : null }); [j.x, j.z] = toW(h.F, x, z); j.y = h.y + .03; dropMesh.rotation.y = h.a + (h.long ? HPI : 0); game.job = j; dropMesh.position.set(j.x, j.y, j.z); return; }
  for (let k = 0; k < 400; k++) { const b = B[Math.random() * B.length | 0]; if (first ? b.p !== 0 || Math.hypot(b.x - PLAT[0].cx - 30, b.z) > 48 || b.g > 0 : b === game.job?.b) continue; if (!first && Math.random() < .5 && b.p === game.job.b.p) continue; const f = b.lo + (Math.random() * (b.hi - b.lo) | 0), ty = floorType(b, f); if (ty[0] !== 'priv' || ty[1] === 'store') continue; const us = units(b, f), u = us[Math.random() * us.length | 0]; Object.assign(j, { b, f, u, word: PRIVATE[ty[1]][1] }); break; }
  const { b, f, u } = j; at(0, 0, 0, u.r, () => { [j.x, j.z] = toW(b.F, wx(u.dx, 2.7), wz(u.dx, 2.7)); }); j.y = f * FH + .03; j.path = null; dropMesh.rotation.y = b.a + u.r * HPI; game.job = j; dropMesh.position.set(j.x, j.y, j.z); }
function deliver() { game.done++; try { localStorage.setItem('lm-done', game.done); } catch (e) { } sound.chord(); news(); newJob(); }
/** Standing at the right locker hands the parcel over. */
function atLocker() { const j = game.job; if (!P.train && (j.h || P.in === j.b && Math.round(P.y / FH) === j.f) && Math.hypot(P.x - j.x, P.z - j.z) < 1.4 && Math.abs(P.y - j.y) < 1) deliver(); }
