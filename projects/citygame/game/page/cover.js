// What stands behind something else, worked out without the graphics card: the large walls, floors and roofs of the city are drawn into a
// small picture of depths, in plain numbers. Runs in a worker of its own, so nobody waits for it, and nothing here knows of the page:
// page/hidden.js asks for it and leaves out what lies behind.
/** Faces smaller than `least` square metres hide too little to be worth it; `across` and `down` are how often each point of the map is looked at; `far` is up to where houses are always there to be seen. */
const WALLS9 = { least: .5, across: 2, down: 3, cell: 12, far: 185, got: [], G: null, F: null, S: null, Z: null, M: null };
/** Sorts the faces by place, and the largest first in each. All that was sent holds ten numbers for each face: a corner, the ways to the two next to it, and whether it is
 *  a triangle (0), a rectangle or anything else with four corners that lean the same way (1), or the same as a window pane (2), which nobody sees through from afar. */
function coverSet() {
  const { got, cell: W } = WALLS9, by = new Map(); let n = 0; for (const L of got) for (let o = 0; o < L.length; o += 10, n++) { const k = Math.floor((L[o] + (L[o + 3] + L[o + 6]) / 2) / W) * 4194304 + Math.floor((L[o + 1] + (L[o + 4] + L[o + 7]) / 2) / W + 256) * 8192 + Math.floor((L[o + 2] + (L[o + 5] + L[o + 8]) / 2) / W + 2048) * 2 + (L[o + 9] === 2 ? 1 : 0); let q = by.get(k); if (!q) by.set(k, q = []); q.push([Math.hypot(L[o + 4] * L[o + 8] - L[o + 5] * L[o + 7], L[o + 5] * L[o + 6] - L[o + 3] * L[o + 8], L[o + 3] * L[o + 7] - L[o + 4] * L[o + 6]) * (L[o + 9] ? 1 : .5), L, o]); }
  const F = new Int16Array(n * 9), S = new Float32Array(n), G = new Float32Array(by.size * 8); let at = 0, g = 0; for (const [k, q] of by) { // a place: its middle, its radius, its faces from and to, whether they are panes, and what one step of their numbers is
    q.sort((a, b) => b[0] - a[0]); const lo = [1e9, 1e9, 1e9], hi = [-1e9, -1e9, -1e9]; let most = 0; for (const [, L, o] of q) for (let i = 0; i < 3; i++) { const a = L[o + i], u = L[o + 3 + i], v = L[o + 6 + i]; lo[i] = Math.min(lo[i], a, a + u, a + v, a + u + v); hi[i] = Math.max(hi[i], a, a + u, a + v, a + u + v); } const mid = lo.map((v, i) => (v + hi[i]) / 2); for (let i = 0; i < 3; i++) most = Math.max(most, hi[i] - lo[i]); const step = most / 32000;
    G.set([...mid, Math.hypot(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) / 2 + .01, at, at + q.length, k & 1, step], g); g += 8; for (const [area, L, o] of q) { for (let i = 0; i < 9; i++) F[at * 9 + i] = Math.round((L[o + i] - (i < 3 ? mid[i] : 0)) / step); S[at++] = L[o + 9] ? area : -area; } }
  Object.assign(WALLS9, { F, S, G, got: null });
}
/** The largest (way 1) or smallest (-1) within R points of each, from A into B. */
function around(A, B, w, h, R, way) {
  const M = WALLS9.M[0]; for (let y = 0; y < h; y++) for (let x = 0, o = y * w; x < w; x++) { let m = A[o + x]; for (let k = x > R ? x - R : 0, q = Math.min(w - 1, x + R); k <= q; k++) { const v = A[o + k]; if (way > 0 ? v > m : v < m) m = v; } M[o + x] = m; }
  for (let y = 0; y < h; y++) { const a = y > R ? y - R : 0, q = Math.min(h - 1, y + R); for (let x = 0; x < w; x++) { let m = M[y * w + x]; for (let k = a; k <= q; k++) { const v = M[k * w + x]; if (way > 0 ? v > m : v < m) m = v; } B[y * w + x] = m; } }
}
/** How many points all the maps of a picture w by h have, each half as fine as the one before. */
function coverSize(w, h) { let n = 0; for (; ; w = w + 1 >> 1, h = h + 1 >> 1) { n += w * h; if (w < 2 && h < 2) return n; } }
/** The maps for an eye at x, y, z: e its matrix, tw and th how far the picture reaches a metre away, w and h its points. In `D` is then how far the furthest thing is
 *  that can be seen in each point or the two around it, 1e6 where it is open, and behind that ever coarser maps of the same. `near`: see below. */
function coverMap({ x: ex, y: ey, z: ez, e, tw, th, w, h, near }, D) {
  const { G, F, S, across, down, far } = WALLS9, W = w * across, H = h * down, N = W * H; let Z = WALLS9.Z; if (!Z || Z.length !== N) Z = WALLS9.Z = new Float32Array(N); else Z.fill(0); const lw = Math.hypot(1, tw), lh = Math.hypot(1, th), order = []; // Z: one through the distance, 0 where nothing is
  const e0 = e[0], e1 = e[1], e2 = e[2], e4 = e[4], e5 = e[5], e6 = e[6], e8 = e[8], e9 = e[9], e10 = e[10], mu = W / 2, mv = H / 2, su = mu / tw, sv = mv / th, fine = (2 * tw / w) ** 2 * 2, A = new Float64Array(12), X = new Float64Array(6), Y = new Float64Array(6), K = new Float64Array(6);
  for (let g = 0; g < G.length; g += 8) { const x = G[g] - ex, y = G[g + 1] - ey, z = G[g + 2] - ez, r = G[g + 3], k = -(x * e8 + y * e9 + z * e10); if (k + r < .1 || k - r > far || G[g + 6] && Math.sqrt(x * x + y * y + z * z) - r < 44 /* from close by one looks through them */ || Math.abs(x * e0 + y * e1 + z * e2) - k * tw > r * lw || Math.abs(x * e4 + y * e5 + z * e6) - k * th > r * lh) continue; order.push([k - r, g]); } order.sort((a, b) => a[0] - b[0]);
  for (const [k0, g] of order) { const least = k0 > 0 ? k0 * k0 * fine : 0, q = G[g + 7], px = G[g] - ex, py = G[g + 1] - ey, pz = G[g + 2] - ez, both = G[g + 6] > 0; for (let t = G[g + 4], end = G[g + 5]; t < end; t++) {
    const s = S[t], c = s > 0 ? 4 : 3; if ((c === 4 ? s : -s) < least) break; const o = t * 9, x = px + F[o] * q, y = py + F[o + 1] * q, z = pz + F[o + 2] * q, ax = F[o + 3] * q, ay = F[o + 4] * q, az = F[o + 5] * q, bx = F[o + 6] * q, by = F[o + 7] * q, bz = F[o + 8] * q, side = x * (ay * bz - az * by) + y * (az * bx - ax * bz) + z * (ax * by - ay * bx); if (side >= 0 && !both) continue; // seen from behind
    const u0 = x * e0 + y * e1 + z * e2, v0 = x * e4 + y * e5 + z * e6, k9 = -(x * e8 + y * e9 + z * e10), ua = ax * e0 + ay * e1 + az * e2, va = ax * e4 + ay * e5 + az * e6, ka = -(ax * e8 + ay * e9 + az * e10), ub = bx * e0 + by * e1 + bz * e2, vb = bx * e4 + by * e5 + bz * e6, kb = -(bx * e8 + by * e9 + bz * e10);
    A[0] = u0; A[1] = v0; A[2] = k9; A[3] = u0 + ua; A[4] = v0 + va; A[5] = k9 + ka; if (c === 4) { A[6] = u0 + ua + ub; A[7] = v0 + va + vb; A[8] = k9 + ka + kb; A[9] = u0 + ub; A[10] = v0 + vb; A[11] = k9 + kb; } else { A[6] = u0 + ub; A[7] = v0 + vb; A[8] = k9 + kb; }
    let n = 0, cut = 0; for (let i = 2; i < c * 3; i += 3) if (A[i] < .1) cut++; if (cut === c) continue;
    if (!cut) for (; n < c; n++) { const k = K[n] = 1 / A[n * 3 + 2]; X[n] = A[n * 3] * k * su + mu; Y[n] = A[n * 3 + 1] * k * sv + mv; }
    else for (let i = 0; i < c; i++) { const a = i * 3, b = (i + 1) % c * 3, ka = A[a + 2], kb = A[b + 2]; if (ka >= .1) { K[n] = 1 / ka; X[n] = A[a] / ka * su + mu; Y[n++] = A[a + 1] / ka * sv + mv; } if (ka < .1 !== kb < .1) { const q = (.1 - ka) / (kb - ka); K[n] = 10; X[n] = (A[a] + (A[b] - A[a]) * q) * 10 * su + mu; Y[n++] = (A[a + 1] + (A[b + 1] - A[a + 1]) * q) * 10 * sv + mv; } }
    let i1 = 1, i2 = 2, two = 0; for (let i = 1; i + 1 < n; i++) { const d = (X[i] - X[0]) * (Y[i + 1] - Y[0]) - (Y[i] - Y[0]) * (X[i + 1] - X[0]); if (Math.abs(d) > Math.abs(two)) { two = d; i1 = i; i2 = i + 1; } } if (Math.abs(two) < 1e-6) continue; const ux = X[i1] - X[0], uy = Y[i1] - Y[0], vx = X[i2] - X[0], vy = Y[i2] - Y[0];
    const kx = ((K[i1] - K[0]) * vy - (K[i2] - K[0]) * uy) / two, ky = ((K[i2] - K[0]) * ux - (K[i1] - K[0]) * vx) / two; let lo = Y[0], hi = Y[0]; for (let i = 1; i < n; i++) { if (Y[i] < lo) lo = Y[i]; if (Y[i] > hi) hi = Y[i]; } if (hi < .5 || lo > H) continue;
    for (let j = Math.max(0, Math.ceil(lo - .5)), last = Math.min(H - 1, Math.ceil(hi - .5) - 1); j <= last; j++) {
      const y = j + .5; let a = 1e9, b = -1e9; for (let i = 0; i < n; i++) { const m = i + 1 < n ? i + 1 : 0, y0 = Y[i], y1 = Y[m]; if (y0 <= y !== y1 <= y) { const x = X[i] + (X[m] - X[i]) * (y - y0) / (y1 - y0); if (x < a) a = x; if (x > b) b = x; } }
      const c = (j * 2654435761 >>> 0) / 4294967296 /* no two rows look at the same places, or a gap that stands upright would fall between them all the way up */, i0 = Math.max(0, Math.ceil(a - c)), i1 = Math.min(W - 1, Math.ceil(b - c) - 1); let k = K[0] + (i0 + c - X[0]) * kx + (y - Y[0]) * ky; for (let i = j * W + i0, z = j * W + i1; i <= z; i++, k += kx) if (k > Z[i]) Z[i] = k;
    } } }
  const n = w * h, [, Q, C] = WALLS9.M?.[0].length === n ? WALLS9.M : WALLS9.M = [0, 0, 0].map(() => new Float32Array(n)); for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) { let m = 1e9; for (let j = y * down, z = j + down; j < z; j++) for (let i = j * W + x * across, q = i + across; i < q; i++) if (Z[i] < m) m = Z[i]; D[y * w + x] = m > 0 ? 1.002 / m + .05 : 1e6; }
  // the furthest of those around each point: what is further than `near` moves by no more than two points until the map is used; next to nearer things it takes the eight around, and next to very near ones nothing is hidden
  around(D, Q, w, h, 8, -1); around(D, C, w, h, 8, 1); around(D, D, w, h, 2, 1); for (let i = 0; i < n; i++) if (Q[i] < near) D[i] = Q[i] < near / 4 ? 1e6 : C[i];
  for (let from = 0, a = w, b = h; a > 1 || b > 1;) { const to = from + a * b, c = a + 1 >> 1, d = b + 1 >> 1; for (let y = 0; y < d; y++) for (let x = 0; x < c; x++) { let m = 0; for (let j = y * 2; j < y * 2 + 2 && j < b; j++) for (let i = x * 2; i < x * 2 + 2 && i < a; i++) if (D[from + j * a + i] > m) m = D[from + j * a + i]; D[to + y * c + x] = m; } from = to; a = c; b = d; }
  return D;
}
if (typeof document === 'undefined' && typeof postMessage === 'function') {
  importScripts('patch.js', 'choose.js'); const lie = new Map();
  onmessage = ({ data: q }) => {
    if (q.back) { if (!ORDER.list.length) ORDER.list = q.back; return; } if (q.plan) { const o = ORDER, t = performance.now(); Object.assign(VIEW9, q.view); FINE9 = q.fine; hiddenTake(q.now); const at = HIDDEN.at; if (!q.hide) HIDDEN.at = null; if (q.spare) o.list = q.spare; orderPlan(q.plan.map(s => s.map(L => L.map(id => lie.get(id))))); orderStep(); HIDDEN.at = at; const list = o.list; o.list = new Uint32Array(0); return postMessage({ n: q.n, shot: q.shot, list, table: o.table, k: o.k, tris: o.tris, bits: o.bits, took: performance.now() - t }, [list.buffer]); }
    if (q.lies) return lie.set(q.lies.id, q.lies); if (q.drop) return lie.delete(q.drop); if (q.L) return WALLS9.got.push(q.L); if (q.all) return coverSet();
    const t = performance.now(), D = coverMap(q, q.D); HIDDEN.got = { ...q, D: D.slice() }; q.took = performance.now() - t; postMessage(q, [D.buffer]);
  };
}
