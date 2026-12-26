// Doors far away. A floor is furnished only while the player is near, and its doors, which move, are drawn with it. But a door in
// an outer wall is seen from across the street, too: without it one looks right through the tower. So every such door has a
// second one here that stands there, shut, for as long as nobody draws the real one.
const STILL9 = { L: [], mesh: null, full: null, turned: false };
/** Who draws the real ones: a floor of a tower, once there is one, a house, a glass lift or a room behind Warren's lanes. */
function makeShut() {
  const L = STILL9.L = []; let n = 0; const add = (host, D) => { if (D.length) { L.push({ host, D, i: n, on: true }); n += D.length * 2; } };
  for (const [k, pl] of placeOf) if (pl.outer) add(() => live.get(k), pl.outer); const same = d => ({ d, room: d.room, back: d.back ?? d.room });
  for (const h of HOUSES) add(() => h.live, h.live.doors.map(same)); for (const b of CAGES) add(() => b.live, b.live.doors.map(same)); for (const s of SITES) if (s.back) for (const h of s.live) add(() => h, h.doors.map(same));
  const g = doorMesh.geometry, ig = new THREE.BufferGeometry(), AC = new Uint8Array(n * 4), AR = new Float32Array(n), F9 = STILL9.full = new Float32Array(n * 16); ig.index = g.index; ig.setAttribute('position', g.attributes.position); ig.setAttribute('anrm', g.attributes.anrm);
  for (const { D, i } of L) D.forEach((q, j) => { const { d } = q, s = Math.sin(d.a), c = Math.cos(d.a), w = d.w - .012; [.0125, -.0125].forEach((k, e) => { const v = i + j * 2 + e; F9.set([c * w, 0, -s * w, 0, 0, d.h, 0, 0, s * .025, 0, c * .025, 0, d.x + s * k, d.y, d.z + c * k, 1], v * 16); AC.set([d.c >> 16, d.c >> 8 & 255, d.c & 255, d.m || 0], v * 4); AR[v] = e ? q.back : q.room; }); });
  ig.setAttribute('acol', new THREE.InstancedBufferAttribute(AC, 4, true)); ig.setAttribute('room', new THREE.InstancedBufferAttribute(AR, 1)); const m = STILL9.mesh = new THREE.InstancedMesh(ig, MAT.inst, n); m.instanceMatrix.array.set(F9); m.frustumCulled = false; scene.add(m);
}
/** Takes away those whose floor has just drawn its own doors, and puts back those whose floor has not. */
function stepShut(tick) {
  const A = STILL9.mesh.instanceMatrix; for (const q of STILL9.L) { const on = q.host()?.drawn !== tick; if (on === q.on) continue; q.on = on; STILL9.turned = true; const a = q.i * 16, n = q.D.length * 32; if (on) A.array.set(STILL9.full.subarray(a, a + n), a); else A.array.fill(0, a, a + n); A.addUpdateRange(a, n); A.needsUpdate = true; }
}
