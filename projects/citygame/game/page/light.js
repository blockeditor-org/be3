// Light. While the city loads, it is turned into a coarse 3D grid of surfaces, and light is traced through that grid:
// sun, sky, planet and lamps, with bounces. The result is a volume the shaders read anywhere, by day (A) and from lamps (B).
const LV = { W: 208, y0: -36, H: 223.6, c: 1.3, nx: 160, nz: 160, ny: 172 }, LAMPS = [];
const LIN = Float32Array.from({ length: 256 }, (_, i) => Math.pow(i / 255, 2.2));
const lampAt = (x, y, z, r, c, i) => LAMPS.push({ x, y, z, r, c: c.split(',').map(v => LIN[+v]), i });
function gatherLamps() {
  LIGHTS.forEach((L, p) => { for (const [x, z, r, c, y] of L) lampAt(x, y ?? (deckH(x, z) ?? 0) + 3.3, z, r + 3, c, 9); });
  const tints = [['255,190,120', '255,150,90', '255,170,100', '255,215,150'], ['190,220,255', '140,220,220', '255,215,160', '200,225,255'], ['255,205,150', '255,180,100', '190,230,215', '255,225,180']];
  for (const b of B) if (!b.sealed) b.dp.forEach((d, i) => { const y = deckH(...d); if (y !== null) lampAt(d[0], y + 2.9, d[1], 8.5, tints[b.p][(b.id + i) % 4], 5); });
  HOUSES.forEach((h, i) => { if (i % 3) lampAt(h.door[0], h.y + 2.4, h.door[1], 6.5, tints[0][i % 4], 2.6); });
  for (const u of UPS) u.dp.forEach((d, i) => lampAt(d[0], u.h + 2.9, d[1], 8.5, tints[u.p][i % 4], 4.5));
}
/** Which lamps reach each 4 m cell, strongest first, eight at most. */
function clusterLamps() {
  const nx = 52, ny = 56, nz = 52, cells = new Map(), pos = new Float32Array(Math.max(1, LAMPS.length + 1) * 8);
  LAMPS.forEach((l, i) => { const p = platAt(l.x), ox = PLAT[p].cx - 104; pos.set([l.x, l.y, l.z, l.r, l.c[0] * l.i, l.c[1] * l.i, l.c[2] * l.i, 0], (i + 1) * 8); const lo = v => Math.max(0, Math.floor(v / 4)), R = l.r;
    for (let y = lo(l.y - R - LV.y0); y <= Math.min(ny - 1, (l.y + R - LV.y0) / 4); y++) for (let z = lo(l.z - R + 104); z <= Math.min(nz - 1, (l.z + R + 104) / 4); z++) for (let x = lo(l.x - R - ox); x <= Math.min(nx - 1, (l.x + R - ox) / 4); x++) { const e = (v, c) => Math.max(0, Math.abs(v - (c * 4 + 2)) - 2), d = Math.hypot(e(l.x - ox, x), e(l.y - LV.y0, y), e(l.z + 104, z)); if (d >= R) continue; const w = 1 - d * d / R / R, k = (y * nz + z) * nx * PLAT.length + x + p * nx; let c = cells.get(k); if (!c) cells.set(k, c = []); c.push([l.i * w * w / (d * d + 2), i + 1]); } });
  const T3 = new Uint16Array(nx * 2 * PLAT.length * nz * ny * 4); for (const [k, c] of cells) { c.sort((a, b) => b[0] - a[0]); c.slice(0, 8).forEach((q, j) => T3[k * 8 + j] = q[1]); }
  const t = new THREE.Data3DTexture(T3, nx * 2 * PLAT.length, nz, ny); t.format = THREE.RGBAIntegerFormat; t.type = THREE.UnsignedShortType; t.internalFormat = 'RGBA16UI'; t.minFilter = t.magFilter = THREE.NearestFilter; t.unpackAlignment = 1; t.needsUpdate = true; U.uLC.value = t;
  const d = new THREE.DataTexture(pos, 2, pos.length / 8, THREE.RGBAFormat, THREE.FloatType); d.needsUpdate = true; U.uLD.value = d;
}
/** Scatter every triangle's area into the grid: how much of each cell is filled, its colour, and what it gives off. */
async function voxelise(glass) {
  const { nx, ny, nz, c, y0 } = LV, SX = nx * PLAT.length, N = SX * nz * ny, A = new Float32Array(N), Q = [0, 1, 2].map(() => new Float32Array(N)), ex = SX / 2, ez = nz / 2, ey = ny / 2, EN = ex * ez * ey, E = [0, 1, 2].map(() => new Float32Array(EN));
  const cell = (x, y, z) => { const p = platAt(x), i = Math.floor((x - PLAT[p].cx + 104) / c), j = Math.floor((z + 104) / c), k = Math.floor((y - y0) / c); return i < 0 || j < 0 || k < 0 || i >= nx || j >= nz || k >= ny ? -1 : (k * nz + j) * SX + i + p * nx; };
  const ecell = q => { const i = q % SX, j = Math.floor(q / SX) % nz, k = Math.floor(q / SX / nz); return ((k >> 1) * ez + (j >> 1)) * ex + (i >> 1); };
  const paint = (m, isGlass) => { const g = m.geometry, P = g.attributes.position.array, K = g.attributes.acol.array, I = g.index.array, e = m.matrix.elements, cs = e[0], sn = e[8], tx = e[12], tz = e[14]; let s = .37;
    for (let t = 0; t < I.length; t += 3) { const a = I[t] * 3, b = I[t + 1] * 3, d = I[t + 2] * 3, ax = P[a], ay = P[a + 1], az = P[a + 2], ux = P[b] - ax, uy = P[b + 1] - ay, uz = P[b + 2] - az, vx = P[d] - ax, vy = P[d + 1] - ay, vz = P[d + 2] - az, cx = uy * vz - uz * vy, cy = uz * vx - ux * vz, cz = ux * vy - uy * vx, ar = Math.sqrt(cx * cx + cy * cy + cz * cz) / 2; if (ar < 1e-4) continue;
      const n = Math.min(4000, Math.ceil(ar * 2.4)), w = ar / n, k = I[t] * 4, mt = isGlass ? K[k + 3] : K[k + 3] & 31, r = LIN[K[k]], gr = LIN[K[k + 1]], bl = LIN[K[k + 2]], em = isGlass ? (mt > 89 ? .55 : .06) : mt === 14 ? 3 : mt === 6 || mt === 9 ? 1.5 : 0, op = isGlass ? 0 : mt === 7 ? w * .5 : w;
      for (let i = 0; i < n; i++) { s += .61803398875; let u = s % 1, v = (s * 1.32471795724 + i * .7548776662) % 1; if (n === 1) u = v = .333; else if (u + v > 1) { u = 1 - u; v = 1 - v; } const x = ax + ux * u + vx * v, y = ay + uy * u + vy * v, z = az + uz * u + vz * v, q = cell(tx + x * cs + z * sn, y, tz - x * sn + z * cs); if (q < 0) continue; if (op) { A[q] += op; Q[0][q] += r * op; Q[1][q] += gr * op; Q[2][q] += bl * op; } if (em) { const o = ecell(q), f = em * w; E[0][o] += r * f; E[1][o] += gr * f; E[2][o] += bl * f; } } } };
  let n = 0; for (const m of glass.solid) { paint(m, 0); if (++n % 60 === 0) await tick(); } for (const m of glass) paint(m, 1); await tick();
  // floors and cores of the towers are built as you approach, so stand in for them here
  for (const b of B) for (let f = b.lo; f <= b.hi; f++) { const P = footAt(b, Math.min(f, b.hi - 1)), R = b.rad + 1; for (let x = -R; x <= R; x += c) for (let z = -R; z <= R; z += c) { const X = b.x + x, Z = b.z + z; if (!inPoly(P, X, Z)) continue; const put = (y, w, k) => { const q = cell(X, y, Z); if (q >= 0) { A[q] += w; Q[0][q] += .62 * w * k; Q[1][q] += .55 * w * k; Q[2][q] += .46 * w * k; } }; put(f * FH - .1, 1.6, 1); if (f < b.hi && Math.hypot(x, z) < 3.4) for (let y = .6; y < 4; y += c) put(f * FH + y, 1, 1); } }
  const O = new Uint8Array(N * 4), F = new Uint8Array(EN * 4), cap = c * c * .8; for (let i = 0; i < N; i++) if (A[i] > .01) { const o = Math.min(1, A[i] / cap), k = o / A[i] * 255; O[i * 4] = Q[0][i] * k; O[i * 4 + 1] = Q[1][i] * k; O[i * 4 + 2] = Q[2][i] * k; O[i * 4 + 3] = o * 255; }
  const ea = 255 / 4 / (4 * c * c); for (let i = 0; i < EN; i++) for (let k = 0; k < 3; k++) F[i * 4 + k] = Math.min(255, E[k][i] * ea * 2);
  const tex = (d, w, h, l) => { const t = new THREE.Data3DTexture(d, w, h, l); t.format = THREE.RGBAFormat; t.type = THREE.UnsignedByteType; t.magFilter = THREE.LinearFilter; t.minFilter = THREE.LinearMipmapLinearFilter; t.generateMipmaps = true; t.needsUpdate = true; t.onUpdate = () => { t.image.data = null; t.onUpdate = null; }; return t; };
  U.uOcc = { value: tex(O, SX, nz, ny) }; U.uEm = { value: tex(F, ex, ez, ey) };
}
const VW = 832 * PLAT.length, VH = 1456;
async function bakeLight(bar) {
  gatherLamps(); clusterLamps(); const t0 = performance.now(); await voxelise(Object.assign(FIXED.filter(m => m.material === MAT.glassFar), { solid: FIXED.filter(m => m.shell) })); game.voxT = performance.now() - t0;
  let passes = window.GI_PASSES ?? (RICH ? 10 : 5); const mk = () => { const r = new THREE.WebGLMultipleRenderTargets(VW, VH, 4, { type: THREE.HalfFloatType, format: THREE.RGBAFormat, depthBuffer: false, minFilter: THREE.LinearFilter, magFilter: THREE.LinearFilter }); r.scissorTest = true; return r; }; let a = mk(), b = mk();
  const bind = r => ['uVA', 'uWA', 'uVB', 'uWB'].forEach((k, i) => U[k].value = r.texture[i]);
  for (const r of [a, b]) { r.scissor.set(0, 0, VW, VH); renderer.setRenderTarget(r); renderer.setClearColor(0, 0); renderer.clear(); }
  const src = { src: BAKE_FS }, BANDS = 7;
  // time one strip (the second call, once the shader is compiled) and choose how many passes this machine can do in about eight seconds
  if (window.GI_PASSES === undefined) { const gl = renderer.getContext(), sync = () => { renderer.setRenderTarget(post.l[0]); gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.FLOAT, new Float32Array(4)); }; bind(a); let t = 0; for (const h of [8, 104]) { b.scissor.set(0, 0, VW, h); pass(src, { ...U, uPass: { value: 0 }, uPasses: { value: passes } }, b); const s = performance.now(); sync(); t = performance.now() - s; } passes = Math.max(3, Math.min(passes, Math.floor(8000 / (t * 14 + 1)))); game.giStrip = t; }
  for (let n = 0; n < passes; n++) { bind(a); for (let k = 0; k < BANDS; k++) { b.scissor.set(0, VH / BANDS * k, VW, VH / BANDS); pass(src, { ...U, uPass: { value: n }, uPasses: { value: passes } }, b); await tick(); } [a, b] = [b, a]; bar?.((n + 1) / passes); }
  bind(a); b.dispose(); U.uOcc.value.dispose(); U.uEm.value.dispose(); renderer.setRenderTarget(null); game.gi_ = a; game.giPasses = passes; game.giT = performance.now() - t0;
}
// ---------- moving shadows: people, trains and you
const dyn = {
  init() { const n = RICH ? 2048 : 768, rt = this.rt = new THREE.WebGLRenderTarget(n, n, { depthTexture: new THREE.DepthTexture(n, n, THREE.UnsignedIntType) }), d = rt.depthTexture; d.compareFunction = THREE.LessEqualCompare; d.minFilter = d.magFilter = THREE.LinearFilter; U.uDS.value = d; this.n = n; renderer.setRenderTarget(rt); renderer.clear(); renderer.setRenderTarget(null); /* at night it is not drawn, and the card refuses whatever reads a shadow map that has never been drawn into */
    const sh = NPC => new THREE.ShaderMaterial({ glslVersion: THREE.GLSL3, vertexShader: VS, fragmentShader: 'precision highp float; out vec4 o; void main(){o=vec4(1.);}', uniforms: U, side: THREE.DoubleSide, defines: NPC ? { NPC: 1 } : {} });
    this.s = new THREE.Scene(); const plain = folk.each[RICH ? 1 : 2].g /* an outline is all that a shadow shows */, npc = sh(1); this.g = folk.each.slice(0, 2).map(e => { const g = new THREE.InstancedBufferGeometry(); g.index = plain.index; for (const k in plain.attributes) g.setAttribute(k, POSE_KEYS.includes(k) ? e.g.attributes[k] : plain.attributes[k]); const m = new THREE.Mesh(g, npc); m.frustumCulled = false; this.s.add(m); return g; }); this.t = trains.map(t => { const q = new THREE.Mesh(game.TR.geo, sh(0)); q.matrixAutoUpdate = false; this.s.add(q); return q; });
    this.c = new THREE.OrthographicCamera(-28, 28, 28, -28, 5, 300); this.c.position.copy(SUN); this.c.lookAt(0, 0, 0); this.c.updateMatrixWorld(); this.X = new THREE.Vector3().setFromMatrixColumn(this.c.matrixWorld, 0); this.Y = new THREE.Vector3().setFromMatrixColumn(this.c.matrixWorld, 1); },
  stale: true, // nobody has moved since it was last drawn, unless this says so
  render() { if (U.uDay.value < .01 || !this.stale) return; this.stale = false; const c = this.c, q = 56 / this.n, v = camera.position, a = v.dot(this.X), b = v.dot(this.Y); c.position.copy(v).addScaledVector(SUN, 120).addScaledVector(this.X, Math.round(a / q) * q - a).addScaledVector(this.Y, Math.round(b / q) * q - b); c.updateMatrixWorld(); this.g.forEach((g, k) => { g.instanceCount = folk.each[k].sent || 0; }); this.t.forEach((m, i) => { trains[i].g.updateMatrixWorld(); m.matrix.copy(trains[i].g.matrixWorld); m.matrixWorldNeedsUpdate = true; }); renderer.setRenderTarget(this.rt); renderer.clear(); renderer.render(this.s, c); U.uDM.value.multiplyMatrices(c.projectionMatrix, c.matrixWorldInverse); }
};
