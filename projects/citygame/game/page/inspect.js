// I: point at anything and see what it is; a click copies it as text for a bug report.
const insp = { on: false, hit: null, t: 0, lines: null, scene: null, note: '' }, BUILD = 'r31';
/** Boxes round every 96 triangles of a mesh, made the first time a ray comes near it. */
function blocksOf(g) {
  const u = g.userData; if (u.bl) return u.bl; const P = g.attributes.position.array, I = g.index ? g.index.array : null, n = I ? I.length : P.length / 3, K = 288, A = u.bl = new Float32Array(Math.ceil(n / K) * 6);
  for (let b = 0, o = 0; b < n; b += K, o += 6) { A[o] = A[o + 1] = A[o + 2] = 1e9; A[o + 3] = A[o + 4] = A[o + 5] = -1e9; for (let i = b; i < Math.min(n, b + K); i++) { const v = (I ? I[i] : i) * 3; for (let k = 0; k < 3; k++) { const q = P[v + k]; if (q < A[o + k]) A[o + k] = q; if (q > A[o + k + 3]) A[o + k + 3] = q; } } } return A;
}
const solidMeshes = fn => scene.traverseVisible(m => { const u = m.isMesh && !m.isInstancedMesh && m.geometry.userData; if (u && (u.marks || u.names) && m.material !== MAT.glass && m.material !== MAT.glassFar) fn(m, m.geometry); });
/** Nearest front face along a ray, over everything built. */
function castRay(o, d, max = 300) {
  let best = null, bt = max; const inv = new THREE.Matrix4(), a = new THREE.Vector3(), e = new THREE.Vector3(), c = new THREE.Vector3();
  solidMeshes((m, g) => {
    if (!g.boundingSphere) g.computeBoundingSphere(); c.copy(g.boundingSphere.center).applyMatrix4(m.matrixWorld).sub(o); const k = c.dot(d), r = g.boundingSphere.radius; if (k < -r || k - r > bt || c.lengthSq() - k * k > r * r) return;
    inv.copy(m.matrixWorld).invert(); a.copy(o).applyMatrix4(inv); e.copy(d).transformDirection(inv); const A = blocksOf(g), P = g.attributes.position.array, I = g.index ? g.index.array : null, n = I ? I.length : P.length / 3, O = [a.x, a.y, a.z], D = [e.x, e.y, e.z];
    for (let q = 0, b = 0; q < A.length; q += 6, b += 288) {
      let lo = 0, hi = bt; for (let k = 0; k < 3 && lo <= hi; k++) { if (Math.abs(D[k]) < 1e-9) { if (O[k] < A[q + k] || O[k] > A[q + k + 3]) hi = -1; continue; } const u = (A[q + k] - O[k]) / D[k], v = (A[q + k + 3] - O[k]) / D[k]; lo = Math.max(lo, Math.min(u, v)); hi = Math.min(hi, Math.max(u, v)); } if (lo > hi) continue;
      for (let i = b; i < Math.min(n, b + 288); i += 3) {
        const x = (I ? I[i] : i) * 3, y = (I ? I[i + 1] : i + 1) * 3, z = (I ? I[i + 2] : i + 2) * 3, ax = P[y] - P[x], ay = P[y + 1] - P[x + 1], az = P[y + 2] - P[x + 2], bx = P[z] - P[x], by = P[z + 1] - P[x + 1], bz = P[z + 2] - P[x + 2], px = D[1] * bz - D[2] * by, py = D[2] * bx - D[0] * bz, pz = D[0] * by - D[1] * bx, det = ax * px + ay * py + az * pz; if (det < 1e-9) continue;
        const tx = O[0] - P[x], ty = O[1] - P[x + 1], tz = O[2] - P[x + 2], u = (tx * px + ty * py + tz * pz) / det; if (u < 0 || u > 1) continue; const qx = ty * az - tz * ay, qy = tz * ax - tx * az, qz = tx * ay - ty * ax, v = (D[0] * qx + D[1] * qy + D[2] * qz) / det; if (v < 0 || u + v > 1) continue; const t = (bx * qx + by * qy + bz * qz) / det; if (t > .05 && t < bt) { bt = t; best = { m, g, i, t }; }
      }
    }
  });
  return best;
}
/** Everything that moves or is drawn by the hundred: people, doors, goods, drones. */
function castLoose(o, d, max) {
  let best = null, bt = max; const box3 = (name, x, y, z, r, w, h, l) => { const c = Math.cos(r), s = Math.sin(r), X = o.x - x, Z = o.z - z, O = [X * c - Z * s, o.y - y, X * s + Z * c], D = [d.x * c - d.z * s, d.y, d.x * s + d.z * c], A = [-w / 2, 0, -l / 2], E = [w / 2, h, l / 2]; let lo = 0, hi = bt; for (let k = 0; k < 3; k++) { if (Math.abs(D[k]) < 1e-9) { if (O[k] < A[k] || O[k] > E[k]) return; continue; } const u = (A[k] - O[k]) / D[k], v = (E[k] - O[k]) / D[k]; lo = Math.max(lo, Math.min(u, v)); hi = Math.min(hi, Math.max(u, v)); } if (lo < hi && lo > .05) { bt = lo; best = { name, t: lo, box: [x, y, z, r, w, h, l] }; } };
  const N = crowdNow.seen; for (let i = 0; i < N.length; i += 4) box3('person: ' + N[i].name, N[i + 1], N[i + 2], N[i + 3], 0, .5, 1.75, .5);
  for (const [m, nm] of [[doorMesh, 'sliding door'], [goodBoxes, 'loose goods (box)'], [goodBalls, 'loose goods (round)']]) if (m) { const A = m.instanceMatrix.array; for (let i = 0; i < m.count; i++) { const k = i * 16, w = Math.hypot(A[k], A[k + 2]), l = Math.hypot(A[k + 8], A[k + 10]), ball = m === goodBalls; if (w > .001) box3(nm, A[k + 12], A[k + 13] - (ball ? A[k + 5] : 0), A[k + 14], Math.atan2(-A[k + 2], A[k]), w * (ball ? 2 : 1), A[k + 5] * (ball ? 2 : 1), l * (ball ? 2 : 1)); } }
  return best;
}
/** Which named thing does this triangle belong to? Returns [name, number, first index, end index]. */
function markAt(g, i) { const M = g.userData.marks; if (!M || !M.length) return ['', 0, 0, g.index ? g.index.count : g.attributes.position.count]; let lo = 0, hi = M.length / 3 - 1; while (lo < hi) { const k = (lo + hi + 1) >> 1; if (M[k * 3] <= i) lo = k; else hi = k - 1; } return [M[lo * 3 + 2], M[lo * 3 + 1], M[lo * 3], lo * 3 + 3 < M.length ? M[lo * 3 + 3] : g.index.count]; }
/** The triangles of what was hit: the whole named thing, or for bare structure the pieces that share corners with the one hit. */
function bodyOf(h) {
  const { g, i } = h; if (g.userData.names) { const q = Math.floor(i / 6); return { name: 'sign' + (g.userData.names[q] ? ' on ' + g.userData.names[q] : ''), n: 0, tris: [q * 6, q * 6 + 3] }; } const [name, n, a, b] = markAt(g, i); if (name && b - a < 60000) { const tris = []; for (let k = a; k < b; k += 3) tris.push(k); return { name, n, tris }; }
  const I = g.index.array, P = g.attributes.position.array, lo = Math.max(a, i - 1500), hi = Math.min(b, i + 1500), at = new Map(), key = v => Math.round(P[v * 3] * 500) + ',' + Math.round(P[v * 3 + 1] * 500) + ',' + Math.round(P[v * 3 + 2] * 500); for (let k = lo; k < hi; k++) { const q = key(I[k]); let L = at.get(q); if (!L) at.set(q, L = []); L.push(k - (k - lo) % 3); }
  const seen = new Set([i]), Q = [i]; while (Q.length && seen.size < 400) { const t = Q.pop(); for (let k = 0; k < 3; k++) for (const u of at.get(key(I[t + k]))) if (!seen.has(u)) { seen.add(u); Q.push(u); } } return { name: '', n: 0, tris: [...seen] };
}
/** Outline in world space: the edges where a face ends or bends, and the box round it all. */
function edgesOf(h, tris) {
  const { g, m } = h, I = g.index ? g.index.array : null, P = g.attributes.position.array, E = new Map(), v = new THREE.Vector3(), lo = [1e9, 1e9, 1e9], hi = [-1e9, -1e9, -1e9], step = Math.ceil(tris.length / 6000);
  for (let q = 0; q < tris.length; q += step) { const W = [0, 1, 2].map(k => { const o = (I ? I[tris[q] + k] : tris[q] + k) * 3; v.set(P[o], P[o + 1], P[o + 2]).applyMatrix4(m.matrixWorld); const r = [v.x, v.y, v.z]; for (let j = 0; j < 3; j++) { lo[j] = Math.min(lo[j], r[j]); hi[j] = Math.max(hi[j], r[j]); } return r; }), a = W[0], b = W[1], c = W[2], u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], w = [c[0] - a[0], c[1] - a[1], c[2] - a[2]], n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]], l = Math.hypot(...n) || 1; for (let k = 0; k < 3; k++) { const s = W[k].map(x => Math.round(x * 500)).join(), t = W[(k + 1) % 3].map(x => Math.round(x * 500)).join(), K = s < t ? s + t : t + s, e = E.get(K); if (!e) E.set(K, { p: [...W[k], ...W[(k + 1) % 3]], n: n.map(x => x / l), sharp: true }); else e.sharp = e.n[0] * n[0] / l + e.n[1] * n[1] / l + e.n[2] * n[2] / l < .8; } }
  const p = []; for (const e of E.values()) if (e.sharp) p.push(...e.p); return { p, lo, hi };
}
function whereIs(x, y, z) {
  const p = platAt(x), f2 = v => v.toFixed(2); for (const h of HOUSES) if (h.p === p && Math.abs(h.x - x) < 9 && Math.abs(h.z - z) < 9 && y > h.y - .3 && y < h.y + h.n * h.fh + 3 && sdPoly(h.fp, x, z) < 1.2) { const [u, w] = toL(h.F, x, z); return `house ${HOUSES.indexOf(h)}${h.shop ? ' (' + h.shop + ')' : ''}, own position ${f2(u)} ${f2(y - h.y)} ${f2(w)}`; }
  for (const b of B) if (b.p === p && Math.hypot(b.x - x, b.z - z) < b.rad + 2 && y > b.lo * FH - 8 && y < b.hi * FH + 40) { const f = clamp(Math.floor(y / FH + .02), b.lo, b.hi), [u, w] = toL(b.F, x, z); if (sdPoly(pts(b, Math.min(b.hi - 1, f)), u, w) < 1.9) return `${b.name}, floor ${flo(f, b)}, own position ${f2(u)} ${f2(y - f * FH)} ${f2(w)}`; }
  const u = UPS.find(u => u.p === p && y > u.h - 1.2 && y < u.h + 4 && inUp(u, x, z)); return u ? 'deck ' + u.name : PLAT[p].name + (y < 9 ? ' street' : ', in the air');
}
/** Names of other things whose triangles reach into the box of this one. */
function touching(h, name, n, lo, hi) {
  const out = new Map(), M4 = new THREE.Matrix4(), v = new THREE.Vector3(), L = lo.map(q => q + .03), H = hi.map(q => q - .03), c = lo.map((q, k) => (q + hi[k]) / 2), r = Math.hypot(...lo.map((q, k) => hi[k] - q)) / 2; if (r > 12) return [];
  solidMeshes((m, g) => { if (!g.boundingSphere) g.computeBoundingSphere(); v.copy(g.boundingSphere.center).applyMatrix4(m.matrixWorld); if (Math.hypot(v.x - c[0], v.y - c[1], v.z - c[2]) > r + g.boundingSphere.radius) return; const A = blocksOf(g), P = g.attributes.position.array, I = g.index ? g.index.array : null, N = I ? I.length : P.length / 3; M4.copy(m.matrixWorld).invert(); v.set(...c).applyMatrix4(M4); const k = [v.x, v.y, v.z];
    for (let q = 0, b = 0; q < A.length; q += 6, b += 288) { if (k.some((s, j) => s + r < A[q + j] || s - r > A[q + j + 3])) continue; for (let i = b; i < Math.min(N, b + 288); i += 3) { const a = [1e9, 1e9, 1e9], e = [-1e9, -1e9, -1e9]; for (let s = 0; s < 3; s++) { const o = (I ? I[i + s] : i + s) * 3; v.set(P[o], P[o + 1], P[o + 2]).applyMatrix4(m.matrixWorld); const w = [v.x, v.y, v.z]; for (let j = 0; j < 3; j++) { a[j] = Math.min(a[j], w[j]); e[j] = Math.max(e[j], w[j]); } } if (a.some((s, j) => s > H[j] || e[j] < L[j])) continue; const mk = g.userData.names ? ['sign', 0] : markAt(g, i); if (m === h.m && mk[1] === n && mk[0] === name || g.userData.names && h.g === g) continue; const K = mk[0] || 'part of the building'; out.set(K, (out.get(K) || 0) + 1); } } });
  return [...out].sort((a, b) => b[1] - a[1]).slice(0, 7).map(e => e[0]);
}
function toggleInspect(on = !insp.on) { if (bench) on = false; insp.on = on; insp.t = 0; insp.hit = null; insp.note = ''; $('#itext').hidden = true; $('#ki').textContent = on ? 'stop identifying' : 'identify an object'; document.body.classList.toggle('insp', on); if (on && game.map) toggleMap(); if (insp.lines) insp.lines.visible = false; drawInspect(); }
function inspectText(h) { const f = v => v.map(q => q.toFixed(2)).join(' '); return `Lantern and Mast ${BUILD}: ${h.name}\n   where: ${h.where}\n   world: ${f([h.hitAt.x, h.hitAt.y, h.hitAt.z])} (middle ${f(h.lo.map((q, k) => (q + h.hi[k]) / 2))}), size ${h.lo.map((q, k) => (h.hi[k] - q).toFixed(2)).join(' x ')}, colour ${h.col}\n   next to: ${(h.h ? touching(h.h, h.tag, h.n, h.lo, h.hi) : []).join(', ') || 'nothing within its box'}\n   ref: ${h.ref}\n   seen from: ${f([P.x, P.y, P.z])}, facing ${P.yaw.toFixed(3)} ${P.pitch.toFixed(3)}, ${clockText()}\n`; }
function drawInspect() { const h = insp.hit; if (!insp.on) return; if (insp.note && performance.now() > insp.till) insp.note = ''; $('#iname').textContent = h ? h.name : 'Nothing in reach'; $('#iwhere').textContent = h ? h.where.replace(/, own position.*/, '') + ', ' + h.dist.toFixed(1) + ' m away' : ''; $('#inote').textContent = insp.note || (h ? 'Click to copy' : ''); }
/** Called every frame while the tool is out; looks again ten times a second. */
function stepInspect(dt) {
  if (!insp.on || (insp.t -= dt) > 0) return; insp.t = .1; const o = camera.position.clone(), d = new THREE.Vector3(0, 0, -1).applyQuaternion(camera.quaternion); let h = castRay(o, d); /* what is hit may have risen by more or less than the eye has: once more from where it sees the ray come from */ const seen = q => { const w = o.clone().addScaledVector(d, q.t); return game.eyeUp - riseAt(w.x, w.y, w.z); }, dy = h && !riding9() ? seen(h) : 0; if (Math.abs(dy) > .02) { o.y += dy; h = castRay(o, d) || h; } const l = castLoose(o, d, h ? h.t : 60);
  if (!insp.lines) { insp.scene = new THREE.Scene(); insp.lines = new THREE.LineSegments(new THREE.BufferGeometry(), new THREE.LineBasicMaterial({ color: 0xffe14a, depthTest: false, transparent: true })); insp.lines.frustumCulled = false; insp.scene.add(insp.lines); }
  let p = [], R = null; if (l) { const [x, y, z, r, w, H, q] = l.box, c = Math.cos(r), s = Math.sin(r), V = [0, 1, 2, 3, 4, 5, 6, 7].map(k => { const u = (k & 1 ? w : -w) / 2, v = (k & 4 ? q : -q) / 2; return [x + u * c + v * s, y + (k & 2 ? H : 0), z - u * s + v * c]; }); for (const [a, b] of [[0, 1], [2, 3], [4, 5], [6, 7], [0, 2], [1, 3], [4, 6], [5, 7], [0, 4], [1, 5], [2, 6], [3, 7]]) p.push(...V[a], ...V[b]); R = { name: l.name, lo: [x - w / 2, y, z - q / 2], hi: [x + w / 2, y + H, z + q / 2], ref: 'moving', col: '-', n: -1, h: null, dist: l.t }; }
  else if (h) { const key = h.m.uuid + ':' + h.i; if (insp.key === key && insp.hit) { insp.hit.dist = h.t; return drawInspect(); } insp.key = key; const b = bodyOf(h), q = edgesOf(h, b.tris), v = (h.g.index ? h.g.index.array[h.i] : h.i), C2 = h.g.attributes.acol; p = q.p; const hex2 = C2 ? '#' + [0, 1, 2].map(k => C2.array[v * 4 + k].toString(16).padStart(2, '0')).join('') + ' material ' + C2.array[v * 4 + 3] : 'print'; R = { name: b.name || h.m.userData.nm || 'part of the building', lo: q.lo, hi: q.hi, ref: `piece ${b.n}, triangle ${h.i / 3 | 0} of ${(h.g.index ? h.g.index.count : h.g.attributes.position.count) / 3 | 0}`, col: hex2, n: b.n, tag: b.name, h, dist: h.t }; }
  if (R) { const P2 = o.clone().addScaledVector(d, R.dist); R.where = whereIs(P2.x, P2.y, P2.z); R.hitAt = P2; } if (l || !h) insp.key = null; insp.hit = R; insp.lines.geometry.dispose(); insp.lines.geometry = new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(p, 3)); insp.lines.visible = !!R; drawInspect();
}
const riding9 = () => lift.riding;
function drawInspectLines() { if (insp.on && insp.lines?.visible) { const q = insp.hit?.hitAt; insp.lines.position.y = q && !riding9() ? riseAt(q.x, q.y, q.z) - game.eyeUp : 0; renderer.setRenderTarget(null); renderer.render(insp.scene, camera); } }
/** Copies what the dot is on. Where the page may not use the clipboard, a hidden field does it, and failing that the text is shown to be copied by hand. */
async function copyInspect() {
  const h = insp.hit; if (!h) return; const t = inspectText(h); let ok = false; $('#itext').hidden = true; try { await navigator.clipboard.writeText(t); ok = true; } catch (e) { }
  if (!ok) { const a = document.createElement('textarea'); a.value = t; a.style.cssText = 'position:fixed;opacity:0'; document.body.append(a); a.select(); try { ok = document.execCommand('copy'); } catch (e) { } a.remove(); $('#v').focus(); }
  if (!ok) { unlock(); const e = $('#itext'); e.textContent = t; e.hidden = false; getSelection().selectAllChildren(e); } insp.note = ok ? 'Copied' : 'Press Ctrl+C to copy'; insp.till = performance.now() + (ok ? 1600 : 20000); if (ok) sound.tone(880, .12, .08); drawInspect();
}
function inspectKey(k) { if (k !== 'KeyI') return false; toggleInspect(); return true; }
