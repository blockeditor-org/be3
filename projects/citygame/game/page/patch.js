// The surface of a mesh in patches: small stretches of triangles that lie close together, face the same way and are about as fine.
// Most of a city cannot be seen from anywhere: it faces the other way, is off to one side, or is finer than a point of the picture.
// A patch says all that about its triangles at once, so they need not be sent to the graphics card at all.
// Also runs in the worker that unpacks the city (page/unpack.js), so nothing here knows of the page.
/** What is written down for each (a row): first index, how many; middle, radius; how large its triangles are at most; which way they
 *  face, and then either (next number -1) how far along that way the hindmost lies, or how far apart the directions are, as a sine; half the height; whether it is a tuft (see TUFT); and whether any of it is seen from other platforms. What is long and thin stays by itself, since on a slope such a one may even turn round. */
const KEYS = 700, PATCH = { row: 15, tris: 480, reach: 5, few: 24, cell: 16 };
/** Leaves are balls of eighty triangles (blob() in city/build.js), and half of all triangles in a green street are theirs. From further off a ball
 *  of twenty does, on twelve of the same corners. The first eighty, as letters from '0' on, each four of which make one of the twenty.
 *  Rows say 1 (large) or 2 (small) for the fine kind and -1 or -2 for the plain one; which of them is drawn is settled for a whole place at once. */
const TUFT = { fine: Array.from('0120314303511621765717866926:98:6:;99<29=<;=9=><<02<?0>?<?407@87A@5A7AB@3C53DC4D3DEC?F4?GF>G?GHF=I>=JI;J=JKI:L;:ML8M:MNLOPQORPBROREPPSQPTSETPTHSSUQSVUHVSVKUUWQUXWKXUXNWWOQWYONYWYBORCERACBARA5CTFHTDFEDTD4FVIKVGIHGVG>IXLNXJLKJXJ;LY@BYM@NMYM8@', c => c.charCodeAt(0) - 48), plain: [], small: .2 };
for (let q = 0; q < 240; q += 12) { const s = TUFT.fine.slice(q, q + 12); TUFT.plain.push(...s.filter(v => s.indexOf(v) === s.lastIndexOf(v))); }
/** Adds the plain kind of every tuft behind the triangles, and says for each triangle what it belongs to. */
function tufts(P, I) {
  const F = TUFT.fine, n = I.length, at = []; for (let o = 0; o + 240 <= n; o += 3) { const k = I[o]; if (I[o + 1] !== k + 1 || I[o + 5] !== k + 1 || I[o + 6] !== k + 4 || I[o + 239] !== k + F[239]) continue; let j = 0; while (j < 240 && I[o + j] === k + F[j]) j++; if (j < 240) continue; at.push(o); o += 237; }
  const lod = new Int8Array(n / 3 + at.length * 20), mid = new Float32Array(at.length * 3), of = new Int32Array(at.length ? lod.length : 0); if (!at.length) return { I, lod, mid, of }; const all = new I.constructor(n + at.length * 60); all.set(I); let e = n;
  for (let j = 0; j < at.length; j++) { const o = at[j], k = I[o], a = (k + 2) * 3, b = (k + 33) * 3 /* two corners across from each other */, both = [[o / 3, 80], [e / 3, 20]]; for (const [t, c] of both) of.fill(j, t, t + c); for (let i = 0; i < 3; i++) mid[j * 3 + i] = (P[a + i] + P[b + i]) / 2; const big = Math.hypot(P[a] - P[b], P[a + 1] - P[b + 1], P[a + 2] - P[b + 2]) / 2 > TUFT.small ? 1 : 2; lod.fill(big, o / 3, o / 3 + 80); lod.fill(-big, e / 3, e / 3 + 20); for (const v of TUFT.plain) all[e++] = k + v; }
  return { I: all, lod, mid, of };
}
/** P: places, I: indices. Gives the same triangles in the order of their patches, the patches (the plain tufts, in `more`, count on from the last of the others), and
 *  at which of these each place of `cell` metres begins, since a whole place can often be passed over at once. */
function patchUp(P, was9, afar = null) {
  const { I, lod, mid, of } = tufts(P, was9), n = I.length / 3, whole = was9.length, C = new Float32Array(n * 3), N9 = new Float32Array(n * 3), size = new Float32Array(n), key = new Uint32Array(n), at = new Uint32Array(n), far9 = new Uint8Array(mid.length / 3) /* the same for tufts, once their first triangle has been looked at */; let u = 0;
  // most triangles come in pairs that make a rectangle: those stay together
  for (let t = 0; t < n; t++, u++) {
    const o = t * 3, a = I[o] * 3, b = I[o + 1] * 3, c = I[o + 2] * 3, ax = P[a], ay = P[a + 1], az = P[a + 2], ux = P[b] - ax, uy = P[b + 1] - ay, uz = P[b + 2] - az, vx = P[c] - ax, vy = P[c + 1] - ay, vz = P[c + 2] - az;
    let nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx, l = Math.sqrt(nx * nx + ny * ny + nz * nz), pair = 0, s2 = 0; const wx = vx - ux, wy = vy - uy, wz = vz - uz, e = Math.sqrt(Math.max(ux * ux + uy * uy + uz * uz, vx * vx + vy * vy + vz * vz, wx * wx + wy * wy + wz * wz));
    if (t + 1 < n && I[o + 3] === I[o] && I[o + 4] === I[o + 2]) { const d = I[o + 5] * 3, x = P[d] - ax, y = P[d + 1] - ay, z = P[d + 2] - az; const kx = vy * z - vz * y, ky = vz * x - vx * z, kz = vx * y - vy * x; pair = Math.abs(x * nx + y * ny + z * nz) < l * 1e-4 && kx * nx + ky * ny + kz * nz > 0 ? 1 : 0; if (pair) { const f = Math.sqrt(Math.max(x * x + y * y + z * z, vx * vx + vy * vy + vz * vz, (x - vx) ** 2 + (y - vy) ** 2 + (z - vz) ** 2)); s2 = Math.min(f / 1.4, Math.sqrt(kx * kx + ky * ky + kz * kz) / (f || 1) / .22); } }
    const h = pair ? 1 / 2 : 1 / 3; C[u * 3] = ax + (pair ? vx : ux + vx) * h; C[u * 3 + 1] = ay + (pair ? vy : uy + vy) * h; C[u * 3 + 2] = az + (pair ? vz : uz + vz) * h; l ||= 1e-9; const l0 = l; N9[u * 3] = nx /= l; N9[u * 3 + 1] = ny /= l; N9[u * 3 + 2] = nz /= l;
    const s = size[u] = Math.max(s2, Math.min(e / 1.4, l / (e || 1) / .22)) /* fine is what is short, or very thin */, X = Math.abs(nx), Z = Math.abs(nz), f = ny > .72 ? 0 : ny < -.72 ? 1 : X > .999 ? nx > 0 ? 2 : 3 : Z > .999 ? nz > 0 ? 4 : 5 : 6 + (nx > 0 ? 1 : 0) + (nz > 0 ? 2 : 0) + (X > Z ? 4 : 0);
    let far = 1; if (afar) { if (lod[t]) { const j = of[t]; if (far9[j] === 0) { far9[j] = 1; if (t * 3 < whole) for (let i = t; i < t + 80; i++) if (afar[i]) far9[j] = 2; } far = far9[j] - 1; } else far = afar[t] | (pair ? afar[t + 1] : 0); } key[u] = ((far * 5 + lod[t] + 2) * 14 + f) * 5 + (e > 3 && l0 / e < .4 ? 4 : s < .05 ? 0 : s < .12 ? 1 : s < .3 ? 2 : 3); at[u] = t * 2 + pair; t += pair;
  }
  const lo = [1e9, 1e9, 1e9], hi = [-1e9, -1e9, -1e9], W = PATCH.cell; for (let i = 0; i < u * 3; i++) { const j = i % 3; if (C[i] < lo[j]) lo[j] = C[i]; if (C[i] > hi[j]) hi[j] = C[i]; } const ax = Math.floor((hi[0] - lo[0]) / W) + 1, ay = Math.floor((hi[1] - lo[1]) / W) + 1, az = Math.floor((hi[2] - lo[2]) / W) + 1, all = u ? ax * ay * az * KEYS : 0, many = new Int32Array(all); // that many places, and KEYS of triangles in each
  for (let i = 0; i < u; i++) { const t = at[i] >> 1, whole9 = lod[t] !== 0, M = whole9 ? mid : C, o = (whole9 ? of[t] : i) * 3 /* a tuft lies in one place with all it has */, place = (v, k, n9) => Math.max(0, Math.min(n9 - 1, Math.floor((v - lo[k]) / W))); many[key[i] += ((place(M[o + 1], 1, ay) * az + place(M[o + 2], 2, az)) * ax + place(M[o], 0, ax)) * KEYS]++; }
  const from = new Int32Array(all + 1), T = new Uint32Array(u); for (let k = 0; k < all; k++) from[k + 1] = from[k] + many[k]; { const w = from.slice(); for (let i = 0; i < u; i++) T[w[key[i]]++] = i; }
  const J = new I.constructor(I.length), rows = []; let fine0 = 0, plain0 = whole;
  const close = (a, z) => { // one patch: T[a..z)
    let x0 = 1e9, y0 = 1e9, z0 = 1e9, x1 = -1e9, y1 = -1e9, z1 = -1e9, s = 0, nx = 0, ny = 0, nz = 0, w = 1, back = 1e9; const kind = lod[at[T[a]] >> 1], was = kind < 0 ? plain0 : fine0; let j0 = was;
    for (let i = a; i < z; i++) { const t = T[i], q = at[t], o = (q >> 1) * 3, m = q & 1 ? 6 : 3; if (size[t] > s) s = size[t]; nx += N9[t * 3]; ny += N9[t * 3 + 1]; nz += N9[t * 3 + 2]; for (let j = 0; j < m; j++) { const v = J[j0++] = I[o + j]; if (j === 3 || j === 4) continue; const x = P[v * 3], y = P[v * 3 + 1], q9 = P[v * 3 + 2]; if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y; if (q9 < z0) z0 = q9; if (q9 > z1) z1 = q9; } }
    const l = Math.sqrt(nx * nx + ny * ny + nz * nz) || 1; nx /= l; ny /= l; nz /= l; for (let i = a; i < z; i++) { const t = T[i] * 3, d = N9[t] * nx + N9[t + 1] * ny + N9[t + 2] * nz, k = C[t] * nx + C[t + 1] * ny + C[t + 2] * nz; if (d < w) w = d; if (k < back) back = k; }
    rows.push(was, j0 - was, (x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2, Math.sqrt((x1 - x0) ** 2 + (y1 - y0) ** 2 + (z1 - z0) ** 2) / 2, s, nx, ny, nz, w > .999999 ? back - .03 : w > 0 ? Math.sqrt(1 - w * w) : 9, w > .999999 ? -1 : 0, (y1 - y0) / 2, kind, key[T[a]] % KEYS < KEYS / 2 ? 0 : 1); if (kind < 0) plain0 = j0; else fine0 = j0;
  };
  const split = (a, z) => {
    if (z - a <= PATCH.few / 2) return close(a, z); let x0 = 1e9, y0 = 1e9, z0 = 1e9, x1 = -1e9, y1 = -1e9, z1 = -1e9; for (let i = a; i < z; i++) { const o = T[i] * 3, x = C[o], y = C[o + 1], q = C[o + 2]; if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y; if (q < z0) z0 = q; if (q > z1) z1 = q; }
    const dx = x1 - x0, dy = y1 - y0, dz = z1 - z0, d = Math.max(dx, dy, dz); if (d < PATCH.reach || z - a <= PATCH.tris / 2 && d < PATCH.reach * 3) return close(a, z); const j = d === dx ? 0 : d === dy ? 1 : 2, m = (j ? j === 1 ? y0 + y1 : z0 + z1 : x0 + x1) / 2;
    let i = a, e = z; while (i < e) { if (C[T[i] * 3 + j] < m) i++; else { const q = T[--e]; T[e] = T[i]; T[i] = q; } } if (i === a || i === z) return close(a, z); split(a, i); split(i, z);
  };
  const cells = []; for (let k = 0; k < all; k++) { if (k % KEYS === 0 && from[k + KEYS] > from[k]) cells.push(rows.length); if (many[k]) split(from[k], from[k + 1]); } return { index: J.subarray(0, whole), more: J.slice(whole), rows: new Float32Array(rows), cells: Uint32Array.from(cells) };
}
/** Vertices in the order in which the patches ask for them: what is drawn together then lies together in memory, which a phone is slow to go through. */
function usedFirst(Q, n) {
  const to = new Int32Array(n).fill(-1), from = new Uint32Array(n); let k = 0; for (const I of [Q.index, Q.more]) for (let i = 0; i < I.length; i++) { const v = I[i]; if (to[v] < 0) { to[v] = k; from[k++] = v; } } if (k < n) for (let v = 0; v < n; v++) if (to[v] < 0) { to[v] = k; from[k++] = v; } return { to, from };
}
