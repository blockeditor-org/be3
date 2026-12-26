// The city in a few big pieces for the graphics card. Every house, storey and pane is a mesh of its own for whoever builds, tests or
// points at it, but having hundreds of them drawn one by one costs a processor more than anything else in a frame. So their
// triangles lie one behind another in shared buffers, and one order a material names the stretches that are in view.
/** What a vertex is made of: [name, numbers, bytes, GL type, normalized]. It stands where it is in the city, and `up` says what it rises by (game/city/rise.js)
 *  and what the band there takes up, so that the graphics card need not work it out again for a million of them in every picture. */
const BATCHED = { solid: [['position', 3, 12, 'FLOAT', false], ['up', 2, 4, 'SHORT', true], ['anrm', 4, 4, 'BYTE', true], ['acol', 4, 4, 'UNSIGNED_BYTE', true], ['room', 1, 4, 'FLOAT', false]], sign: [['position', 3, 12, 'FLOAT', false], ['up', 2, 4, 'SHORT', true], ['auv', 2, 8, 'FLOAT', false], ['em', 1, 4, 'FLOAT', false], ['room', 1, 4, 'FLOAT', false]] };
/** How everything stands: where its middle is and which way it is turned. The number of the frame travels in `room`, above the 8192 rooms. */
const FRAMES9 = { n: 512, at: new Map(), data: null, tex: null, ROOMS: 8192 }, batches = [];
class Batch {
  /** room for nv vertices and ni indices; `spare` says that things come and go. */
  constructor(name, mat, kind, nv, ni) {
    const gl = this.gl = renderer.getContext(); Object.assign(this, { name, kind, nv, ni, near: [], far: [], freeV: [[0, nv]], freeI: [[0, ni]] }); const g = this.g = new THREE.BufferGeometry(), size = { FLOAT: 4, SHORT: 2, BYTE: 1, UNSIGNED_BYTE: 1, UNSIGNED_INT: 4 };
    const make = (bytes, type, k, count, norm) => { const b = gl.createBuffer(); if (type === 'UNSIGNED_INT') { /* what a buffer is first bound as is what it is for good */ const was = gl.getParameter(gl.VERTEX_ARRAY_BINDING); gl.bindVertexArray(null); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, b); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, null); gl.bindVertexArray(was); } gl.bindBuffer(gl.COPY_WRITE_BUFFER, b); gl.bufferData(gl.COPY_WRITE_BUFFER, bytes, gl.STATIC_DRAW); const A = new THREE.GLBufferAttribute(b, gl[type], k, size[type], count); A.normalized = norm; A.gpuType = THREE.FloatType; return A; };
    for (const [k, n, bytes, type, norm] of BATCHED[kind]) g.setAttribute(k, make(bytes * nv, type, n, nv, norm)); g.setIndex(make(4 * ni, 'UNSIGNED_INT', 1, ni, false)); gl.bindBuffer(gl.COPY_WRITE_BUFFER, null); g.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e5);
    this.sides = [[FAR, this.far], [NEAR, this.near]].map(([mask, L]) => { const m = new THREE.Mesh(g, mat); m.name = name; m.frustumCulled = false; m.matrixAutoUpdate = m.matrixWorldAutoUpdate = false; m.layers.mask = mask; m.isBatchedMesh = true; m.L = L; m._multiDrawStarts = new Int32Array(64); m._multiDrawCounts = new Int32Array(64); m._multiDrawCount = 0; scene.add(m); return m; }); batches.push(this);
  }
  /** The first gap of that length, or null. */
  static take(L, n) { for (let i = 0; i < L.length; i++) if (L[i][1] >= n) { const a = L[i][0]; L[i][0] += n; L[i][1] -= n; if (!L[i][1]) L.splice(i, 1); return a; } return null; }
  static give(L, a, n) { let i = 0; while (i < L.length && L[i][0] < a) i++; L.splice(i, 0, [a, n]); if (L[i + 1] && a + n === L[i + 1][0]) { L[i][1] += L[i + 1][1]; L.splice(i + 1, 1); } if (i && L[i - 1][0] + L[i - 1][1] === a) { L[i - 1][1] += L[i][1]; L.splice(i, 1); } }
  /** Puts what `geo` holds from vertex a to b into the buffers. False if there is no room. */
  put(m, geo = m.geometry, cover = false) {
    const A = geo.attributes, I = geo.index?.array, n = A.position.count, Q = this.patches(geo), nw = I ? I.length : n, ni = nw + (Q ? Q.more.length : 0), f = frameNo(m); if (f < 0) return false; const v0 = Batch.take(this.freeV, n); if (v0 === null) return false; const i0 = Batch.take(this.freeI, ni); if (i0 === null) { Batch.give(this.freeV, v0, n); return false; }
    const gl = this.gl, send = (attr, bytes, at, d) => { gl.bindBuffer(gl.COPY_WRITE_BUFFER, attr.buffer); gl.bufferSubData(gl.COPY_WRITE_BUFFER, at * bytes, d); }; const O = Q && (Q.order || usedFirst(Q, n)), Y9 = geo.lie9, P9 = Y9 ? Y9.P9 : inCity(A.position.array, m.matrixWorld.elements, O?.from, n); geo.lie9 = null; let U9 = null;
    for (const [k, , bytes] of BATCHED[this.kind]) { let d = A[k]?.array; if (k === 'position') d = P9; else if (k === 'up') d = U9 = Y9 ? Y9.up : riseUp(P9, A.acol && this.kind === 'solid' ? A.acol.array : null, O?.from, n); else if (k === 'room') { const q = new Float32Array(n), add = f * FRAMES9.ROOMS; if (d) for (let i = 0; i < n; i++) q[i] = d[O ? O.from[i] : i] + add; else q.fill(add); d = q; } else if (O && d) d = new d.constructor(byFour(d, O.from, n).buffer) /* normals and colours: four bytes each */; send(this.g.attributes[k], bytes, v0, d); }
    geo.patches = null; const D = Q ? Q.index : I, J = new Uint32Array(ni); if (I) { for (let i = 0; i < nw; i++) J[i] = (O ? O.to[D[i]] : D[i]) + v0; for (let i = nw; i < ni; i++) J[i] = O.to[Q.more[i - nw]] + v0; } else for (let i = 0; i < ni; i++) J[i] = i + v0; if (cover) coverFrom(P9, U9, J, v0, nw, Q, cover === 2); send(this.g.index, 4, i0, J); gl.bindBuffer(gl.COPY_WRITE_BUFFER, null); m.lies = { b: this, v0, n, i0, ni, nw, rows: Q && raisedRows(Q.rows, m), groups: null, runs: null }; if (Q) Object.assign(m.lies, groupRows(m.lies.rows, Q.cells)); return true;
  }
  /** Has the patches of a new storey worked out beside the page, which takes a picture or two. False if there is no need or no way to. */
  static soon(m) {
    const g = m.geometry, I = g.index?.array; if (m.material !== MAT.main || !(I?.length > 3000) || g.patches) return false; let w = Batch.helper; if (w === undefined) { try { w = new Worker('page/unpack.js'); w.asked = new Map(); w.onmessage = e => { const q = w.asked.get(e.data.id); w.asked.delete(e.data.id); if (q?.waiting) { if (e.data.q) q.patches = e.data.q; q.waiting = 0; } }; w.onerror = () => { Batch.helper = null; for (const q of w.asked.values()) q.waiting = 0; }; } catch (e) { w = null; } Batch.helper = w; } if (!w) return false;
    const P9 = g.attributes.position.array.slice(), I9 = I.slice(), id = Batch.asked = (Batch.asked || 0) + 1; g.waiting = 1 /* pictures so far */; w.asked.set(id, g); w.postMessage({ id, P: P9, I: I9 }, [P9.buffer, I9.buffer]); return true;
  }
  /** Works out where the points of a large storey lie, a picture before it is put() into the buffers. False if there is no need. */
  static ready(m) { const g = m.geometry, A = g.attributes, n = A.position.count, O = g.patches?.order; if (!O || g.lie9 || n < 6000 || !A.acol) return false; m.updateMatrix(); m.updateWorldMatrix(true, false); const P9 = inCity(A.position.array, m.matrixWorld.elements, O.from, n); g.lie9 = { P9, up: riseUp(P9, A.acol.array, O.from, n) }; return true; }
  /** page/patch.js, unless there is too little of it or it is seen through. */
  patches(geo) { return this.kind === 'solid' && !this.name.startsWith('glass') && geo.index?.array.length > 300 ? geo.patches ||= patchUp(geo.attributes.position.array, geo.index.array) : null; }
  drop(m) { const q = m.lies; Batch.give(this.freeV, q.v0, q.n); Batch.give(this.freeI, q.i0, q.ni); m.lies = null; }
  /** Names the stretches for this frame: nearest first, panes from behind. */
  order(whole) {
    for (const m of this.sides) {
      const L = m.L, n = L.length, far = m.layers.mask === FAR; L.sort(this.name.startsWith('glass ') ? farFirst : nearFirst); PIECES.n = 0;
      for (let i = 0; i < n; i++) { const q = L[i].lies; if (q.rows && !whole) seenPatches(L[i], far); else { PIECES.mesh = PIECES.n; PIECES.add(q.i0, q.nw); } }
      if (m._multiDrawStarts.length < PIECES.n) { m._multiDrawStarts = new Int32Array(PIECES.n * 2); m._multiDrawCounts = new Int32Array(PIECES.n * 2); } for (let i = 0; i < PIECES.n; i++) { m._multiDrawStarts[i] = PIECES.a[i] * 4; m._multiDrawCounts[i] = PIECES.c[i]; } m._multiDrawCount = PIECES.n; PIECES.all += PIECES.n; for (let i = 0; i < PIECES.n; i++) PIECES.tris += PIECES.c[i] / 3; m.visible = PIECES.n > 0; if (n) m.matrixWorld.elements[14] = 0;
    }
  }
}
/** The bytes of normals or colours in another order. */
function byFour(d, from, n) { const a = new Uint32Array(d.buffer, d.byteOffset, n), o = new Uint32Array(n); for (let i = 0; i < n; i++) o[i] = a[from[i]]; return o; }
/** Where in the city the points of a mesh are. */
function inCity(P9, e, from, n) { const o = new Float32Array(n * 3), c = e[0], s = e[8], X = e[12], Z = e[14]; for (let i = 0, k = 0; i < n; i++, k += 3) { const q = (from ? from[i] : i) * 3, x = P9[q], z = P9[q + 2]; o[k] = c * x + s * z + X; o[k + 1] = P9[q + 1]; o[k + 2] = c * z - s * x + Z; } return o; }
/** What each of them rises by, and what the band there takes up, in shares of eight metres: the same as risen() in page/shaders.js. */
function riseUp(P9, C, from, n) {
  const o = new Int16Array(n * 2), N = RISE.n, half = (N - 1) / 2, cell = RISE.cell; let p = -1, x0 = 1, x1 = 0, L, cx = 0;
  for (let i = 0; i < n; i++) {
    const x = P9[i * 3], y = P9[i * 3 + 1], z = P9[i * 3 + 2]; if (x < x0 || x > x1) { p = platAt(x); L = LEVELS[p]; cx = PLAT[p].cx; x0 = -1e9; x1 = 1e9; for (const q of PLAT) { const m = (q.cx + cx) / 2; if (q.cx < cx) x0 = Math.max(x0, m); if (q.cx > cx) x1 = Math.min(x1, m); } if (p === GIANT.p || !RISE.at[p]?.length) L = null; } if (L === null) continue;
    const d = C !== null && C[(from ? from[i] : i) * 4 + 3] >= 224 ? FH : RISE.band; let k = -1; while (k + 1 < L.length && y >= L[k + 1] * FH - d - .005) k++; if (k < 0) continue;
    const a = (x - cx) / cell + half, b = z / cell + half, u = Math.floor(a), v = Math.floor(b), e0 = N * .003 - .5, e1 = N * .997 - .5; if (a <= e0 || b <= e0 || a >= e1 || b >= e1 || u < 0 || v < 0 || u > N - 2 || v > N - 2) continue; const f = a - u, g = b - v, j = v * N + u, at = H => (H[j] * (1 - f) + H[j + 1] * f) * (1 - g) + (H[j + N] * (1 - f) + H[j + N + 1] * f) * g;
    const h = at(RISE.at[p][k]), t = (y - L[k] * FH) / d + 1; if (t > 1.02) { o[i * 2] = Math.round(h * 4095.875); continue; } const l = k ? at(RISE.at[p][k - 1]) : 0, w = t < 0 ? 0 : t > 1 ? 1 : t; o[i * 2] = Math.round((l + (h - l) * w) * 4095.875); o[i * 2 + 1] = Math.round((h - l) * 4095.875);
  } return o;
}
/** Stretches of an index buffer: where each starts and how long it is. A phone makes an order of its own of each, and that costs it as
 *  much as hundreds of triangles do, so what lies less than `gap` further on in the same mesh is drawn along with it. Nothing is
 *  joined across what begins at one of the `walls`: the kind of leaves that is not to be seen now, fine or plain. */
const PIECES = {
  a: new Int32Array(4096), c: new Int32Array(4096), n: 0, gap: 2400 /* more where they cannot be ordered all in one call, see orderBatches() */, all: 0, tris: 0, mesh: 0 /* the first that belongs to this mesh */, walls: [-1, -1],
  add(a, c) {
    const i = this.n - 1; if (i >= 0) { const e = this.a[i] + this.c[i]; const [f, p] = this.walls; if (a === e || a > e && a - e <= this.gap && i >= this.mesh && !(f >= e && f < a) && !(p >= e && p < a)) { if (i < this.mesh) this.mesh = i; this.c[i] = a + c - this.a[i]; return; } }
    if (this.n === this.a.length) for (const k of ['a', 'c']) { const o = new Int32Array(this.n * 2); o.set(this[k]); this[k] = o; } this.a[this.n] = a; this.c[this.n++] = c;
  }
};
/** What is seen from where, for seenPatches(): see cull(). `points` is how many points of the picture a metre covers a metre away. */
const VIEW9 = { x: 0, y: 0, z: 0, e: null, tw: 1, th: 1, tw0: 1, th0: 1, lw: 1, lh: 1, points: 800 };
/** How many points of the picture something has to take up to be drawn: on a small screen three of them are a hair's breadth. */
let FINE9 = TOUCH ? 2.5 : 1; // and where the graphics card is slow, see thrift() in page/pace.js
/** How many points of the picture a metre of leaves takes up where its plain kind will do (page/patch.js, TUFT): the large and the small. */
const TUFTS = { large: 55, small: 130 };
/** Adds what of a mesh is worth drawing: it faces the eye, is in the picture, and is not finer than a point of it. */
function seenPatches(m, far) {
  const { rows: A, i0, groups: B2, runs: R9 } = m.lies, M = m.matrixWorld.elements, V = VIEW9, c = M[0], s = M[8], X = V.x - M[12], Z = V.z - M[14], ex = c * X - s * Z, ey = V.y, ez = s * X + c * Z, e = V.e; // the eye and the view as the mesh has them
  const rx = c * e[0] - s * e[2], ry = e[1], rz = s * e[0] + c * e[2], ux = c * e[4] - s * e[6], uy = e[5], uz = s * e[4] + c * e[6], bx = c * e[8] - s * e[10], by = e[9], bz = s * e[8] + c * e[10], { tw, th, lw, lh, points } = V, hide = HIDDEN.at !== null, wx = M[12], wz = M[14];
  PIECES.mesh = PIECES.n; const W = PIECES.walls; W[0] = W[1] = -1; const near1 = points / TUFTS.large, near2 = points / TUFTS.small; let big = 0, small = 0;
  for (let g = 0, i = 0, q = 0, n = A.length; i < n; g += 6) {
    const end = B2[g + 4], last = B2[g + 5]; { // all patches of one place at once
      const x = B2[g] - ex, y = B2[g + 1] - ey, z = B2[g + 2] - ez, r = B2[g + 3], k = -(x * bx + y * by + z * bz); if (far ? k + r < 40 : k - r > 42 || k + r < 0) { i = end; q = last; continue; }
      const u = x * rx + y * ry + z * rz, v = x * ux + y * uy + z * uz; if ((u < 0 ? -u : u) - k * tw > r * lw || (v < 0 ? -v : v) - k * th > r * lh || hide && hiddenBall(wx + c * B2[g] + s * B2[g + 2], B2[g + 1], wz - s * B2[g] + c * B2[g + 2], r)) { i = end; q = last; continue; }
      const d = Math.sqrt(x * x + y * y + z * z) - r; big = d < near1 ? -1 : 1; small = d < near2 ? -2 : 2;
    }
    for (; q < last; q += 6) { // and all that face one way
      const stop = R9[q], t = R9[q + 1]; if (t !== 0 && (t === big || t === small)) { W[t < 0 ? 1 : 0] = i0 + A[i]; i = stop; continue; } if (ex * R9[q + 2] + ey * R9[q + 3] + ez * R9[q + 4] < R9[q + 5]) { i = stop; continue; }
      for (; i < stop; i += PATCH.row) {
        const x = A[i + 2] - ex, y = A[i + 3] - ey, z = A[i + 4] - ez, r = A[i + 5], k = -(x * bx + y * by + z * bz); if (far ? k + r < 40 : k - r > 42 || k + r < 0) continue;
        const way = A[i + 11]; if (way < 0 && ex * A[i + 7] + ey * A[i + 8] + ez * A[i + 9] < A[i + 10]) continue;
        const u = x * rx + y * ry + z * rz, v = x * ux + y * uy + z * uz; if ((u < 0 ? -u : u) - k * tw > r * lw || (v < 0 ? -v : v) - k * th > r * lh) continue;
        const d2 = x * x + y * y + z * z; if (d2 > r * r * 4) { if (A[i + 6] * points < (k - r) * FINE9) continue; /* k, not the distance: towards the edges of the picture things look larger */ if (way === 0 && A[i + 10] < 1 && x * A[i + 7] + y * A[i + 8] + z * A[i + 9] > A[i + 10] * Math.sqrt(d2) + r * 2) continue; }
        if (hide && A[i + 1] > 30 && hiddenBall(wx + c * A[i + 2] + s * A[i + 4], A[i + 3], wz - s * A[i + 2] + c * A[i + 4], r)) continue; PIECES.add(i0 + A[i], A[i + 1]);
      }
    }
  }
}
/** A ball round all patches of a place, and where the next place begins; and the stretches in each that are of one kind and lie in planes that face
 *  one way, with that way and how far along it the hindmost plane lies. Anything else is a stretch that faces no way in particular. */
function groupRows(A, cells) {
  const o = new Float32Array(cells.length * 6), R = []; for (let q = 0; q < cells.length; q++) {
    const g = q * 6, i = cells[q], e = o[g + 4] = q + 1 < cells.length ? cells[q + 1] : A.length; let x0 = 1e9, y0 = 1e9, z0 = 1e9, x1 = -1e9, y1 = -1e9, z1 = -1e9; for (let k = i; k < e; k += PATCH.row) { const x = A[k + 2], y = A[k + 3], z = A[k + 4], r = A[k + 5]; x0 = Math.min(x0, x - r); x1 = Math.max(x1, x + r); y0 = Math.min(y0, y - r); y1 = Math.max(y1, y + r); z0 = Math.min(z0, z - r); z1 = Math.max(z1, z + r); }
    const x = o[g] = (x0 + x1) / 2, y = o[g + 1] = (y0 + y1) / 2, z = o[g + 2] = (z0 + z1) / 2; let r = 0; for (let k = i; k < e; k += PATCH.row) r = Math.max(r, Math.hypot(A[k + 2] - x, A[k + 3] - y, A[k + 4] - z) + A[k + 5]); o[g + 3] = r * 1.0001;
    for (let k = i; k < e;) { const lod = A[k + 13], flat = A[k + 11] < 0, nx = A[k + 7], ny = A[k + 8], nz = A[k + 9]; let back = flat ? A[k + 10] : -1e9, j = k + PATCH.row; for (; j < e && A[j + 13] === lod && A[j + 11] < 0 === flat && (!flat || A[j + 7] === nx && A[j + 8] === ny && A[j + 9] === nz); j += PATCH.row) if (flat) back = Math.min(back, A[j + 10]); R.push(j, lod, flat ? nx : 0, flat ? ny : 0, flat ? nz : 0, flat ? back - 1e-3 : -1); k = j; }
    o[g + 5] = R.length;
  } return { groups: o, runs: Float32Array.from(R) };
}
/** Patches as they are drawn: raised with the ground they stand on (game/city/rise.js). What is on a slope may face any way. */
function raisedRows(A, m) {
  const e = m.matrixWorld.elements, p = platAt(m.ball.center.x); if (!RISE.at[p]?.length) return A; A = A.slice(); for (let i = 0; i < A.length; i += PATCH.row) {
    const x = A[i + 2], z = A[i + 4], r = A[i + 5], [a, b] = riseRange(p, e[0] * x + e[8] * z + e[12], e[2] * x + e[10] * z + e[14], A[i + 3], r); const y = A[i + 3], v = A[i + 12]; A[i + 6] *= 1 + (b - a) / FH; if (LEVELS[p].some(f => y - v < f * FH + .01 && y + v > f * FH - RISE.band - .01)) A[i + 6] += b - a; /* what lies in a band is drawn out */ A[i + 3] += (a + b) / 2; A[i + 5] += (b - a) / 2; if (b - a < .01) { if (A[i + 11] < 0) A[i + 10] += A[i + 8] * a; } else if (Math.abs(A[i + 8]) > .002 || A[i + 11] === 0) { A[i + 10] = 9; A[i + 11] = 0; }
  } return A;
}
/** The least and the most that anything rises by within r of a place, in tiles of four metres. */
function riseRange(p, x, z, y, r) {
  const n = RISE.n, w = 8, N = Math.ceil(n / w), T = RISE.tiles ??= []; T[p] ??= RISE.at[p].map(H => { const o = new Float32Array(N * N * 2); for (let j = 0; j < N; j++) for (let i = 0; i < N; i++) { let a = 9, b = 0; for (let v = j * w; v <= Math.min(n - 1, j * w + w); v++) for (let u = i * w; u <= Math.min(n - 1, i * w + w); u++) { const h = H[v * n + u]; if (h < a) a = h; if (h > b) b = h; } o[(j * N + i) * 2] = a; o[(j * N + i) * 2 + 1] = b; } return o; });
  const L = LEVELS[p], u = ((x - PLAT[p].cx) / RISE.cell + (n - 1) / 2) / w, v = (z / RISE.cell + (n - 1) / 2) / w, q = r / RISE.cell / w, lo = y - r, hi = y + r; let a = 9, b = 0; if (lo < L[0] * FH) a = 0;
  for (let k = 0; k < T[p].length; k++) { if (hi < L[k] * FH - FH - .1 || k + 1 < L.length && lo > L[k + 1] * FH) continue; const H = T[p][k]; for (let j = Math.floor(v - q); j <= v + q; j++) for (let i = Math.floor(u - q); i <= u + q; i++) { if (i < 0 || j < 0 || i >= N || j >= N) { a = 0; continue; } const o = (j * N + i) * 2; if (H[o] < a) a = H[o]; if (H[o + 1] > b) b = H[o + 1]; } } return a > b ? [0, 0] : [a, b];
}
const nearFirst = (a, b) => a.deep - b.deep, farFirst = (a, b) => b.deep - a.deep;
/** The number of the frame a mesh stands in, or -1 if it does more than stand on its place turned about its own axis. */
function frameNo(m) {
  const e = m.matrixWorld.elements; if (Math.abs(e[5] - 1) > 1e-6 || e[13] || Math.abs(Math.hypot(e[0], e[8]) - 1) > 1e-5) return -1; const k = e[0] + ' ' + e[8] + ' ' + e[12] + ' ' + e[14]; let i = FRAMES9.at.get(k); if (i !== undefined) return i;
  i = FRAMES9.at.size; if (i >= FRAMES9.n) return -1; FRAMES9.at.set(k, i); FRAMES9.data.set([e[0], e[8], e[12], e[14]], i * 4); FRAMES9.tex.needsUpdate = true; return i;
}
/** Signs hang all over the city but come in one piece: cut it up by place, so that only those in view are drawn. */
function signParts(m) {
  const A = m.geometry.attributes, n = A.position.count, by = new Map(), P9 = A.position.array; for (let i = 0; i < n; i += 6) { const k = `${Math.floor(P9[i * 3] / 24)} ${Math.floor(P9[i * 3 + 1] / 16)} ${Math.floor(P9[i * 3 + 2] / 24)}`; let L = by.get(k); if (!L) by.set(k, L = []); L.push(i); }
  return [...by.values()].map(L => { const g = new THREE.BufferGeometry(); for (const [k, s] of BATCHED.sign) { const a = A[k]?.array, o = new Float32Array(L.length * 6 * s); if (a) L.forEach((v, j) => o.set(a.subarray(v * s, (v + 6) * s), j * 6 * s)); g.setAttribute(k, new THREE.BufferAttribute(o, s)); } const q = new THREE.Mesh(g, m.material); q.matrixAutoUpdate = false; return q; });
}
/** Once everything that stands still is `fix`ed: from here on it is no longer in the scene, only in these buffers. */
function makeBatches() {
  const F = FRAMES9; F.data = new Float32Array(F.n * 4); F.tex = new THREE.DataTexture(F.data, F.n, 1, THREE.RGBAFormat, THREE.FloatType); U.uFrames = { value: F.tex };
  const as = m => new THREE.ShaderMaterial({ glslVersion: m.glslVersion, vertexShader: m.vertexShader, fragmentShader: m.fragmentShader, uniforms: U, defines: { ...m.defines, BATCH: 1 }, side: m.side, transparent: m.transparent, depthWrite: m.depthWrite, blending: m.blending, blendSrc: m.blendSrc, blendDst: m.blendDst, blendSrcAlpha: m.blendSrcAlpha, blendDstAlpha: m.blendDstAlpha });
  const thin = new Set([...HOUSES.map(h => h.mesh), ...UNDER.map(d => d.mesh), ...game.detail.filter(e => e[3]).map(e => e[0])]) /* not always there, so nothing is hidden by it */, M9 = { main: as(MAT.main), glass: as(MAT.glass), glassFar: as(MAT.glassFar), sign: as(MAT.sign) }, sets = new Map(), add = (k, m) => { let L = sets.get(k); if (!L) sets.set(k, L = []); L.push(m); }, all = scene.children.filter(m => m.isMesh && m.material === MAT.sign && !m.ball);
  for (const m of all) { m.updateMatrixWorld(); for (const q of signParts(m)) { fix(q); add('sign', q); } }
  for (const m of FIXED) { const k = m.material === MAT.main ? 'main ' + platAt(m.ball.center.x) : m.material === MAT.glass ? 'glass ' + platAt(m.ball.center.x) : m.material === MAT.glassFar ? 'glassFar ' + platAt(m.ball.center.x) : 0; if (k && !m.isInstancedMesh && m.geometry.attributes.position.count) add(k, m); }
  FLAT9.push(...all); for (const m of all) scene.remove(m);
  for (const [k, L] of [...sets].sort((a, b) => a[0] < b[0] ? -1 : 1)) { let nv = 0, ni = 0; for (const m of L) { const g = m.geometry, n = g.attributes.position.count; nv += n; ni += (g.index ? g.index.count : n) + (k.startsWith('main') ? Batch.prototype.patches.call({ kind: 'solid', name: k }, g)?.more.length || 0 : 0); } const b = new Batch(k, M9[k.split(' ')[0]], k === 'sign' ? 'sign' : 'solid', nv, ni); for (const m of L) if (b.put(m, m.geometry, thin.has(m) ? false : k.startsWith('main') ? 1 : k.startsWith('glassFar') ? 2 : false)) m.removeFromParent(); } hiddenStart();
  shutParts(); batches.rooms = new Batch('rooms', M9.main, 'solid', 1500000, 3600000); batches.names = new Batch('names', M9.sign, 'sign', 160000, 160000);
}
/** What stands on a storey that has just been furnished. False if it has to be drawn by itself. */
const batchUp = m => { const q = batchTry(m); if (!q) game.crammed = game.time; return q; };
const batchTry = m => { const b = m.material === MAT.main ? batches.rooms : m.material === MAT.sign ? batches.names : null; return !!b && m.geometry.attributes.position.count > 0 && b.put(m); };
const FLAT9 = [];
/** The shut doors of game/player/shut.js, of which there are thousands: only those of the floors in view are handed on, near and far apart. */
const SHUT9 = { sides: null, seen: [[], []], last: [[], []] };
function shutParts() {
  const S = STILL9.mesh; if (!S) return; scene.remove(S); SHUT9.sides = [FAR, NEAR].map(mask => { const g = new THREE.BufferGeometry(), n = S.count, m = new THREE.InstancedMesh(g, S.material, n); g.index = S.geometry.index; for (const k of ['position', 'anrm']) g.setAttribute(k, S.geometry.attributes[k]); for (const [k, s, A] of [['acol', 4, Uint8Array], ['room', 1, Float32Array]]) g.setAttribute(k, new THREE.InstancedBufferAttribute(new A(n * s), s, k === 'acol')); m.count = 0; m.visible = m.frustumCulled = false; m.layers.mask = mask; m.name = 'shut doors'; scene.add(m); return m; });
  for (const q of STILL9.L) { const b = new THREE.Box3(), v = new THREE.Vector3(); for (const { d } of q.D) for (const h of [0, d.h]) { v.set(d.x, d.y + h + riseAt(d.x, d.y, d.z), d.z); b.expandByPoint(v); } const s = b.getBoundingSphere(new THREE.Sphere()); q.ball = [s.center.x, s.center.y, s.center.z, s.radius + 1.5]; }
}
function shutSeen(test) {
  if (!SHUT9.sides) return; const [F9, N9] = SHUT9.seen; STILL9.turned = false; F9.length = N9.length = 0; for (const q of STILL9.L) { if (!q.on) continue; const [x, y, z, r] = q.ball, k = test(x, y, z, r); if (!k || HIDDEN.at !== null && hiddenBall(x, y, z, r)) continue; if (k & (FAR | BOTH)) F9.push(q.i); if (k & (NEAR | BOTH)) N9.push(q.i); }
  SHUT9.sides.forEach((m, j) => { const L = SHUT9.seen[j], was = SHUT9.last[j]; m.visible = L.length > 0; if (L.length === was.length) { let i = 0; while (i < L.length && L[i] === was[i]) i++; if (i === L.length) return; } was.length = 0; for (const i of L) was.push(i); const S = STILL9.mesh, G9 = m.geometry.attributes, A = S.geometry.attributes, by = SHUT9.by ??= new Map(STILL9.L.map(q => [q.i, q.D.length * 2])); let n = 0;
    for (const i of L) { const c = by.get(i); m.instanceMatrix.array.set(STILL9.full.subarray(i * 16, (i + c) * 16), n * 16); G9.acol.array.set(A.acol.array.subarray(i * 4, (i + c) * 4), n * 4); G9.room.array.set(A.room.array.subarray(i, i + c), n); n += c; }
    m.count = n; if (n) for (const [a, s] of [[m.instanceMatrix, 16], [G9.acol, 4], [G9.room, 1]]) { a.clearUpdateRanges(); a.addUpdateRange(0, n * s); a.needsUpdate = true; } });
}
/** Every mesh of the city that is a thing by itself, drawn from a batch or not. */
function eachMesh(fn) { for (const m of FIXED) if (m.lies && m.visible && m.material !== MAT.sign) fn(m); for (const m of FLAT9) fn(m); scene.traverseVisible(m => { if (m.isMesh && !m.isBatchedMesh) fn(m); }); }
/** The city as the sun sees it: all of it, whatever is in view. */
function allBatches(which) { for (const b of batches) { b.near.length = b.far.length = 0; } for (const m of FIXED) if (m.lies && which(m)) { m.deep = 0; m.lies.b.far.push(m); } for (const b of batches) b.order(true); }
/** After cull(): hands each batch what is to be drawn of it. */
function orderBatches() { PIECES.all = PIECES.tris = 0; if (PIECES.gl !== renderer) { PIECES.gl = renderer; if (!renderer.extensions.get('WEBGL_multi_draw')) PIECES.gap = 7200; } for (const b of batches) b.near.length = b.far.length = 0; for (let i = 0; i < inView.length; i++) { const m = inView[i], q = m.lies, k = m.layers.mask; if (!q || !k) continue; if (k & (FAR | BOTH)) q.b.far.push(m); if (k & (NEAR | BOTH)) q.b.near.push(m); } for (const b of batches) b.order(); }
/** What moves or hangs by itself is drawn near or far as well, not twice, and not at all behind the eye. */
function cullLoose(c, test) {
  for (const o of scene.children) { if (o.isInstancedMesh || o.isBatchedMesh || o === sky || o === shellGroup || o.ball || !o.visible || o.geometry?.isInstancedBufferGeometry) continue; let r = o.r9; if (r === undefined) { const s = new THREE.Box3().setFromObject(o).getBoundingSphere(new THREE.Sphere()); r = o.r9 = o.isMesh && !o.frustumCulled && !o.leaves || !(s.radius < 60) ? 0 : s.center.distanceTo(o.position) + s.radius + RISE.most + 1; } if (!r) { for (const m of o.many9 ??= o.isGroup ? (L => { o.traverse(m => m.isMesh && m.frustumCulled && L.push(m)); return L; })([]) : []) { const e = m.matrixWorld.elements, g = m.geometry, s = g.boundingSphere || (g.computeBoundingSphere(), g.boundingSphere), c9 = s.center; m.layers.mask = test(e[0] * c9.x + e[4] * c9.y + e[8] * c9.z + e[12], e[1] * c9.x + e[5] * c9.y + e[9] * c9.z + e[13], e[2] * c9.x + e[6] * c9.y + e[10] * c9.z + e[14], s.radius * m.matrixWorld.getMaxScaleOnAxis()); } continue; } const k = test(o.position.x, o.position.y, o.position.z, r); if (o.k9 !== k) { o.k9 = k; o.traverse(q => { q.layers.mask = k; }); } }
}
