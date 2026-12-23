// What one sees outdoors: no two surfaces of a different look lie in each other, where they would flicker, and nobody sees
// a face from behind, where there would be a hole. `part` is the platform.
const p = +values.part, { name, cx } = PLAT[p], soup = new Soup(MESHES.filter((q) => q[1] === "main").map((q) => q[0]), [cx - 130, -90, -130, cx + 130, 150, 130]);
const at = (q) => q.map((v) => v.toFixed(2)).join(), what = (i) => `${soup.name(i)} m${soup.mat(i)}`;
// under a floor nobody looks, so what is left of a tower's inside is checked with its rooms, by days/rooms.js
const inside = (q) => B.some((b) => b.p === p && Math.hypot(b.x - q[0], b.z - q[2]) < b.rad + 1 && q[1] > b.lo * FH - 0.1 && q[1] < b.hi * FH - 0.1 && sdPoly(footAt(b, clamp(Math.floor(q[1] / FH + 0.05), b.lo, b.hi - 1)), q[0], q[2]) < -0.12);
const both = soup.fights().filter((q) => !inside(q.at)), sum = both.reduce((s, q) => s + q.area, 0), big = both.filter((q) => q.area > 0.06).sort((a, b) => b.area - a.area);
ok(`${name}: no surface lies in another`, soup.n > 1e6 && !big.length && sum < 3, `${sum.toFixed(2)} m² in ${both.length} places${big.slice(0, 6).map((q) => `; ${q.area.toFixed(2)} m² ${what(q.i)} and ${what(q.j)} at ${at(q.at)}`).join("")}`);
ok(`${name}: every face is lit from the side it is seen from`, !soup.flip.length, tally(soup.flip, what, (i) => at([0, 1, 2].map((k) => soup.V[i * 9 + k]))).slice(0, 6));

// Eyes along the streets, the decks and the service level, wherever a person can stand.
const eyes = [], r = rng(5 + p), under = UNDER.find((u) => u.p === p), grids = GRIDS.filter((g) => g.p === p);
const taken = (x, y, z, R = 0.3) => (HASH.get(hk(Math.floor(x) >> 3, Math.floor(y + 1) >> 3, Math.floor(z) >> 3)) || []).some((c) => { if (c[4] < y + 0.3 || c[1] > y + 1.8) return false; const F = c[6], [u, v] = F && F !== F_WORLD ? toL(F, x, z) : [x, z]; return u > c[0] - R && u < c[3] + R && v > c[2] - R && v < c[5] + R; });
while (eyes.length < 1500) {
    const g = grids[(r() * grids.length) | 0], c = (r() * g.B.length) | 0, x = g.x0 + (c % g.nx) * CS, z = g.z0 + Math.floor(c / g.nx) * CS;
    if (g.H[c] === g.H[c] && !(g.B[c] & 3) && !taken(x, g.H[c], z)) eyes.push([x, g.H[c] + 1.62, z]);
}
if (under) for (const [n, u0, z0, u1, z1, y0] of under.air) if (!/stairs|door|port|shaft/.test(n)) for (let u = u0 + 0.35; u <= u1 - 0.35; u += 0.9) for (let v = z0 + 0.35; v <= z1 - 0.35; v += 0.9) { const [x, z] = underW(under, u, v); if (!taken(x, y0, z)) eyes.push([x, y0 + 1.62, z]); }
const behind = [];
let rays = 0;
for (const e of eyes) for (let k = 0; k < 120; k++) {
    const y = r() * 2 - 1, a = r() * 6.283, s = Math.sqrt(1 - y * y), v = [Math.cos(a) * s, y, Math.sin(a) * s], h = soup.ray(e, v, 40);
    rays++;
    if (h && h[2]) behind.push({ i: h[1], e, at: e.map((q, j) => q + v[j] * h[0]) });
}
ok(`${name}: nobody sees a face from behind`, rays > 1e5 && behind.length < rays * 1e-4, `${behind.length} of ${rays} looks from ${eyes.length} places${tally(behind, (q) => what(q.i), (q) => `${at(q.at)} from ${at(q.e)}`).slice(0, +(values.top || 6)).map((t) => `; ${t}`).join("")}`);
{ const L = soup.pierced(); ok(`${name}: nothing runs through anything else`, !L.length, `${L.length}${tally(L, (q) => `${q.name} through ${q.by}`, (q) => `${q.at.map((v) => v.toFixed(1)).join()} by ${q.d.toFixed(2)}`).slice(0, +(values.top || 8)).map((t) => `; ${t}`).join("")}`); }
{ const L = soup.adrift(); ok(`${name}: nothing hangs in the air`, !L.length, `${L.length}${tally(L, (q) => q.name, (q) => at(q.at)).slice(0, +(values.top || 8)).map((t) => `; ${t}`).join("")}`); }
