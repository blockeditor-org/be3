'use strict';
// Which triangles of the city a picture needs, written down as one list for each buffer they lie in (page/batch.js). This goes on beside
// the page, in the worker of page/cover.js, which also knows what is hidden; where there is none, or it cannot wait, the page does it itself.
/** Stretches of triangles, where each starts and how long it is. */
const PIECES = {
  a: new Int32Array(4096), c: new Int32Array(4096), n: 0, all: 0, tris: 0, 
  add(a, c) {
    const i = this.n - 1; if (i >= 0 && this.a[i] + this.c[i] === a) { this.c[i] += c; return; }
    if (this.n === this.a.length) for (const k of ['a', 'c']) { const o = new Int32Array(this.n * 2); o.set(this[k]); this[k] = o; } this.a[this.n] = a; this.c[this.n++] = c;
  }
};
/** What is seen from where, for seenPatches(): see cull(). `points` is how many points of the picture a metre covers a metre away. */
const VIEW9 = { x: 0, y: 0, z: 0, e: null, tw: 1, th: 1, tw0: 1, th0: 1, lw: 1, lh: 1, points: 800, afar: 0 /* a bit for each platform that is seen from another one */ };
/** How many points of the picture something has to take up to be drawn: on a small screen three of them are a hair's breadth. */
let FINE9 = typeof TOUCH !== 'undefined' && TOUCH ? 2.5 : 1; // and where the graphics card is slow, see thrift() in page/pace.js
/** A small card is on time as long as a picture has no more than that many triangles. Where a view has more, small things go a little sooner, until it fits. */
const FIT9 = { on: typeof TOUCH !== 'undefined' && TOUCH, least: 2.5, most: 4, tris: 4e5 };
function fitFine(tris) { const f = FIT9; if (!f.on) return; if (tris > f.tris * 1.05) FINE9 = Math.min(f.most, FINE9 * 1.05); else if (tris < f.tris * .85) FINE9 = Math.max(f.least, FINE9 / 1.02); }
/** How many points of the picture a metre of leaves takes up where its plain kind will do (page/patch.js, TUFT): the large and the small. */
const TUFTS = { large: 55, small: 130 };
const HIDDEN = { w: 0, h: 0, maps: [], at: null, got: null, use: true, left: 0, busy: 0, cost: 0, spare: null, x: 0, y: 0, z: 0, yaw: 0, t: 0, speed: 0 };
/** Before the next picture: the newest that has come back is the one to go by, unless the eye has jumped since. */
function hiddenTake(now = performance.now()) {
  const H = HIDDEN, V = VIEW9, f = H.got; if (f) { H.got = null; if (H.at) H.spare = H.at.D; H.at = f; H.w = f.w; H.h = f.h; H.maps.length = 0; for (let a = f.w, b = f.h, o = 0; ; a = a + 1 >> 1, b = b + 1 >> 1) { H.maps.push({ w: a, h: b, d: f.D.subarray(o, o += a * b) }); if (a < 2 && b < 2) break; } }
  const a = H.at; if (!a) return; if (!H.use || now - a.t > 400 || (a.x - V.x) ** 2 + (a.y - V.y) ** 2 + (a.z - V.z) ** 2 > a.gone ** 2) { H.at = null; return; } a.still = a.e[8] * V.e[8] + a.e[9] * V.e[9] + a.e[10] * V.e[10] > .99999;
}
/** Whether a ball, where it is drawn, lies behind what was seen. Only for what has stood there all along. */
function hiddenBall(X, Y, Z, r) {
  const H = HIDDEN, a = H.at; if (a === null) return false; const e = a.e, x = X - a.x, y = Y - a.y, z = Z - a.z, k = -(x * e[8] + y * e[9] + z * e[10]), n = k - r; if (n < 2) return false; const u = x * e[0] + y * e[1] + z * e[2], v = x * e[4] + y * e[5] + z * e[6], w = H.w, h = H.h, mu = .5 * w, mv = .5 * h, su = mu / a.tw, sv = mv / a.th, f = k + r;
  let u0 = (u - r) / (u < r ? n : f) * su + mu, u1 = (u + r) / (u > -r ? n : f) * su + mu, v0 = (v - r) / (v < r ? n : f) * sv + mv, v1 = (v + r) / (v > -r ? n : f) * sv + mv; if (u1 < 0 || v1 < 0 || u0 >= w || v0 >= h) return false;
  if (u0 < 0 || v0 < 0 || u1 >= w || v1 >= h) { if (!a.still) return false; if (u0 < 0) u0 = 0; if (v0 < 0) v0 = 0; if (u1 >= w) u1 = w - 1; if (v1 >= h) v1 = h - 1; }
  let s = Math.max(u1 - u0, v1 - v0), l = 0; while (s > 1.5) { s /= 2; l++; } const M = H.maps[l < H.maps.length ? l : H.maps.length - 1], D = M.d, q = M.w, i0 = u0 >> l, i1 = u1 >> l, j1 = v1 >> l; for (let j = v0 >> l; j <= j1; j++) for (let i = i0; i <= i1; i++) if (D[j * q + i] > n) return false; H.left++; return true;
}
/** Adds what of a mesh is worth drawing: it faces the eye, is in the picture, and is not finer than a point of it. */
function seenPatches(q9, far) {
  const { rows: A, groups: B2, runs: R9, c, s, x: wx, z: wz } = q9, V = VIEW9, X = V.x - wx, Z = V.z - wz, ex = c * X - s * Z, ey = V.y, ez = s * X + c * Z, e = V.e; // the eye and the view as the mesh has them
  const rx = c * e[0] - s * e[2], ry = e[1], rz = s * e[0] + c * e[2], ux = c * e[4] - s * e[6], uy = e[5], uz = s * e[4] + c * e[6], bx = c * e[8] - s * e[10], by = e[9], bz = s * e[8] + c * e[10], { tw, th, lw, lh, points } = V, hide = HIDDEN.at !== null, afar = (V.afar >> q9.p & 1) === 1;
  const near1 = points / TUFTS.large, near2 = points / TUFTS.small; const leaf = Math.min(FINE9, 2.5), fine = q9.trim ? FINE9 : Math.min(FINE9, 1.2) /* a wall may not go: there is nothing behind it */; let big = 0, small = 0;
  for (let g = 0, i = 0, q = 0, n = A.length; i < n; g += 6) {
    const end = B2[g + 4], last = B2[g + 5]; { // all patches of one place at once
      const x = B2[g] - ex, y = B2[g + 1] - ey, z = B2[g + 2] - ez, r = B2[g + 3], k = -(x * bx + y * by + z * bz); if (far ? k + r < 40 : k - r > 42 || k + r < 0) { i = end; q = last; continue; }
      const u = x * rx + y * ry + z * rz, v = x * ux + y * uy + z * uz; if ((u < 0 ? -u : u) - k * tw > r * lw || (v < 0 ? -v : v) - k * th > r * lh || hide && hiddenBall(wx + c * B2[g] + s * B2[g + 2], B2[g + 1], wz - s * B2[g] + c * B2[g + 2], r)) { i = end; q = last; continue; }
      const d = Math.sqrt(x * x + y * y + z * z) - r; big = d < near1 ? -1 : 1; small = d < near2 ? -2 : 2;
    }
    for (; q < last; q += 7) { // and all that face one way
      const stop = R9[q], t = R9[q + 1]; if (afar && R9[q + 6] === 0) { i = stop; continue; } if (t !== 0 && (t === big || t === small)) { i = stop; continue; } if (ex * R9[q + 2] + ey * R9[q + 3] + ez * R9[q + 4] < R9[q + 5]) { i = stop; continue; }
      for (; i < stop; i += PATCH.row) {
        const x = A[i + 2] - ex, y = A[i + 3] - ey, z = A[i + 4] - ez, r = A[i + 5], k = -(x * bx + y * by + z * bz); if (far ? k + r < 40 : k - r > 42 || k + r < 0) continue;
        const way = A[i + 11]; if (way < 0 && ex * A[i + 7] + ey * A[i + 8] + ez * A[i + 9] < A[i + 10]) continue;
        const u = x * rx + y * ry + z * rz, v = x * ux + y * uy + z * uz; if ((u < 0 ? -u : u) - k * tw > r * lw || (v < 0 ? -v : v) - k * th > r * lh) continue;
        const d2 = x * x + y * y + z * z; if (d2 > r * r * 4) { if (A[i + 6] * points < (k - r) * (t !== 0 ? leaf : fine)) continue; /* k, not the distance: towards the edges of the picture things look larger */ if (way === 0 && A[i + 10] < 1 && x * A[i + 7] + y * A[i + 8] + z * A[i + 9] > A[i + 10] * Math.sqrt(d2) + r * 2) continue; }
        if (hide && A[i + 1] > 12 && hiddenBall(wx + c * A[i + 2] + s * A[i + 4], A[i + 3], wz - s * A[i + 2] + c * A[i + 4], r)) continue; PIECES.add(A[i], A[i + 1]);
      }
    }
  }
}
/** Lists being drawn up. L: what is in view, as [batch, side, what lies there]; i: which is next, k: how long the list is; table: for each batch where its part begins, how much of it is far and near, and a number that tells it from others. */
const ORDER = { L: [], i: 0, k: 0, all: 0, done: 0, tris: 0, bits: 0, whole: false, list: new Uint32Array(3e5), table: [], n: 0, busy: false, asked: 0, got: null, made: false, shots: 0 /* a bit for each platform that is left out, since a picture of it hangs there (page/afar.js) */, b: 0, sent: 0 };
const weight9 = q => 2 + (q.rows ? q.rows.length / PATCH.row : 0);
/** Begins with the lists. plan: for each batch what is to be drawn of it far off and near. whole: with all it has. */
function orderPlan(plan, whole = false) {
  const o = ORDER; o.L.length = o.i = o.k = o.all = o.done = o.tris = o.bits = 0; o.whole = whole; o.table = plan.map(() => [0, 0, 0, 0]); plan.forEach((sides, b) => sides.forEach((L, s) => { for (const q of L) { o.all += weight9(q); o.L.push([b, s, q]); } o.L.push([b, s, null]); }));
}
/** Goes on until that share of it is done. True when the lists are ready. */
function orderStep(share = 1) {
  const o = ORDER, L = o.L, to = o.all * share; while (o.i < L.length && (o.done <= to || share >= 1)) {
    const [b, s, q] = L[o.i++], T = o.table[b]; if (!q) { if (s) { T[2] = o.k - T[0] - T[1]; if (b + 1 < o.table.length) o.table[b + 1][0] = o.k; } else T[1] = o.k - T[0]; T[3] = Math.imul(T[3] ^ o.k - T[0], 16777619); continue; }
    PIECES.n = 0; o.done += weight9(q); if (q.rows && !o.whole) seenPatches(q, s === 0); else PIECES.add(0, q.nw);
    const { a: A, c: C, n: N } = PIECES, { J, v0 } = q; let k = o.k, sum = Math.imul(T[3] ^ q.id, 16777619), D = o.list, e = k; for (let i = 0; i < N; i++) k += C[i]; if (D.length < k) { D = new Uint32Array(k * 1.5 | 0); D.set(o.list.subarray(0, e)); o.list = D; }
    for (let i = 0; i < N; i++) { const s = A[i], z = s + C[i]; sum = Math.imul(Math.imul(sum ^ s, 16777619) ^ z, 16777619); if (J) for (let j = s; j < z;) D[e++] = J[j++] + v0; else for (let j = s; j < z;) D[e++] = v0 + j++; } o.k = k; T[3] = sum; o.bits += N;
  }
  if (o.i < L.length) return false; o.tris = o.k / 3; return true;
}
