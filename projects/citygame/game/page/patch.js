// The surface of a mesh in patches: small stretches of triangles that lie close together, face the same way and are about as fine.
// Most of a city cannot be seen from anywhere: it faces the other way, is off to one side, or is finer than a point of the picture.
// A patch says all that about its triangles at once, so they need not be sent to the graphics card at all.
// Also runs in the worker that unpacks the city (page/unpack.js), so nothing here knows of the page.
/** What is written down for each (a row): first index, how many; middle, radius; how large its triangles are at most; which way they
 *  face, and then either (next number -1) how far along that way the hindmost lies, or how far apart the directions are, as a sine; half the height. */
const PATCH = { row: 13, tris: 240, reach: 7, few: 48 };
/** P: places, I: indices. Gives the same triangles in the order of their patches, and the patches. */
function patchUp(P, I) {
  const n = I.length / 3, C = new Float32Array(n * 3), N9 = new Float32Array(n * 3), size = new Float32Array(n), key = new Uint8Array(n), many = new Int32Array(64), at = new Uint32Array(n); let u = 0;
  // most triangles come in pairs that make a rectangle: those stay together
  for (let t = 0; t < n; t++, u++) {
    const o = t * 3, a = I[o] * 3, b = I[o + 1] * 3, c = I[o + 2] * 3, ax = P[a], ay = P[a + 1], az = P[a + 2], ux = P[b] - ax, uy = P[b + 1] - ay, uz = P[b + 2] - az, vx = P[c] - ax, vy = P[c + 1] - ay, vz = P[c + 2] - az;
    let nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx, l = Math.sqrt(nx * nx + ny * ny + nz * nz), pair = 0, s2 = 0; const wx = vx - ux, wy = vy - uy, wz = vz - uz, e = Math.sqrt(Math.max(ux * ux + uy * uy + uz * uz, vx * vx + vy * vy + vz * vz, wx * wx + wy * wy + wz * wz));
    if (t + 1 < n && I[o + 3] === I[o] && I[o + 4] === I[o + 2]) { const d = I[o + 5] * 3, x = P[d] - ax, y = P[d + 1] - ay, z = P[d + 2] - az; const kx = vy * z - vz * y, ky = vz * x - vx * z, kz = vx * y - vy * x; pair = Math.abs(x * nx + y * ny + z * nz) < l * 1e-4 && kx * nx + ky * ny + kz * nz > 0 ? 1 : 0; if (pair) { const f = Math.sqrt(Math.max(x * x + y * y + z * z, vx * vx + vy * vy + vz * vz, (x - vx) ** 2 + (y - vy) ** 2 + (z - vz) ** 2)); s2 = Math.min(f / 1.4, Math.sqrt(kx * kx + ky * ky + kz * kz) / (f || 1) / .22); } }
    const h = pair ? 1 / 2 : 1 / 3; C[u * 3] = ax + (pair ? vx : ux + vx) * h; C[u * 3 + 1] = ay + (pair ? vy : uy + vy) * h; C[u * 3 + 2] = az + (pair ? vz : uz + vz) * h; l ||= 1e-9; N9[u * 3] = nx /= l; N9[u * 3 + 1] = ny /= l; N9[u * 3 + 2] = nz /= l;
    const s = size[u] = Math.max(s2, Math.min(e / 1.4, l / (e || 1) / .22)) /* fine is what is short, or very thin */, X = Math.abs(nx), Z = Math.abs(nz), f = ny > .72 ? 0 : ny < -.72 ? 1 : X > .999 ? nx > 0 ? 2 : 3 : Z > .999 ? nz > 0 ? 4 : 5 : 6 + (nx > 0 ? 1 : 0) + (nz > 0 ? 2 : 0) + (X > Z ? 4 : 0);
    many[key[u] = f * 4 + (s < .035 ? 0 : s < .14 ? 1 : s < .6 ? 2 : 3)]++; at[u] = t * 2 + pair; t += pair;
  }
  const from = new Int32Array(65), T = new Uint32Array(u); for (let k = 0; k < 64; k++) from[k + 1] = from[k] + many[k]; { const w = from.slice(); for (let i = 0; i < u; i++) T[w[key[i]]++] = i; }
  const J = new I.constructor(I.length), rows = []; let j0 = 0;
  const close = (a, z) => { // one patch: T[a..z)
    let x0 = 1e9, y0 = 1e9, z0 = 1e9, x1 = -1e9, y1 = -1e9, z1 = -1e9, s = 0, nx = 0, ny = 0, nz = 0, w = 1, back = 1e9; const was = j0;
    for (let i = a; i < z; i++) { const t = T[i], q = at[t], o = (q >> 1) * 3, m = q & 1 ? 6 : 3; if (size[t] > s) s = size[t]; nx += N9[t * 3]; ny += N9[t * 3 + 1]; nz += N9[t * 3 + 2]; for (let j = 0; j < m; j++) { const v = J[j0++] = I[o + j]; if (j === 3 || j === 4) continue; const x = P[v * 3], y = P[v * 3 + 1], q9 = P[v * 3 + 2]; if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y; if (q9 < z0) z0 = q9; if (q9 > z1) z1 = q9; } }
    const l = Math.sqrt(nx * nx + ny * ny + nz * nz) || 1; nx /= l; ny /= l; nz /= l; for (let i = a; i < z; i++) { const t = T[i] * 3, d = N9[t] * nx + N9[t + 1] * ny + N9[t + 2] * nz, k = C[t] * nx + C[t + 1] * ny + C[t + 2] * nz; if (d < w) w = d; if (k < back) back = k; }
    rows.push(was, j0 - was, (x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2, Math.sqrt((x1 - x0) ** 2 + (y1 - y0) ** 2 + (z1 - z0) ** 2) / 2, s, nx, ny, nz, w > .999999 ? back - .03 : w > 0 ? Math.sqrt(1 - w * w) : 9, w > .999999 ? -1 : 0, (y1 - y0) / 2);
  };
  const split = (a, z) => {
    if (z - a <= PATCH.few / 2) return close(a, z); let x0 = 1e9, y0 = 1e9, z0 = 1e9, x1 = -1e9, y1 = -1e9, z1 = -1e9; for (let i = a; i < z; i++) { const o = T[i] * 3, x = C[o], y = C[o + 1], q = C[o + 2]; if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y; if (q < z0) z0 = q; if (q > z1) z1 = q; }
    const dx = x1 - x0, dy = y1 - y0, dz = z1 - z0, d = Math.max(dx, dy, dz); if (d < PATCH.reach || z - a <= PATCH.tris / 2 && d < PATCH.reach * 3) return close(a, z); const j = d === dx ? 0 : d === dy ? 1 : 2, m = (j ? j === 1 ? y0 + y1 : z0 + z1 : x0 + x1) / 2;
    let i = a, e = z; while (i < e) { if (C[T[i] * 3 + j] < m) i++; else { const q = T[--e]; T[e] = T[i]; T[i] = q; } } if (i === a || i === z) return close(a, z); split(a, i); split(i, z);
  };
  for (let k = 0; k < 64; k++) if (many[k]) split(from[k], from[k + 1]); return { index: J, rows: new Float32Array(rows) };
}
