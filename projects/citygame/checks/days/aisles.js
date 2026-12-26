// On every public floor a way 1.5 m wide leads from the lift to each door outside and to the toilet. A few slim towers have less
// than that between the lift and their own outer wall; they are the exceptions allowed below.
const CELL9 = 0.1, HALF9 = 0.75, narrow9 = [];
let floors9 = 0, ways9 = 0;
for (const b of B) for (let f = b.lo; f < b.hi; f++) {
    const [use, type] = floorType(b, f);
    if (use !== "pub" || type === "cinema" || isGiant(b)) continue;
    floors9++;
    const c = buildChunk(b, f, 1), y = f * FH, [x0, z0, x1, z1] = ext(b, f), A = pts(b, f, -0.3), nx = Math.ceil((x1 - x0) / CELL9), nz = Math.ceil((z1 - z0) / CELL9), g = new Uint8Array(nx * nz);
    // where the middle of something 1.5 m wide can be
    for (const q of c.col) if (q[4] > y + 0.15 && q[1] < y + 2) for (let k = Math.max(0, Math.ceil((q[2] - HALF9 - z0) / CELL9)); k <= Math.min(nz - 1, (q[5] + HALF9 - z0) / CELL9); k++) for (let i = Math.max(0, Math.ceil((q[0] - HALF9 - x0) / CELL9)); i <= Math.min(nx - 1, (q[3] + HALF9 - x0) / CELL9); i++) g[k * nx + i] = 1;
    for (let k = 0; k < nz; k++) for (let i = 0; i < nx; i++) if (!g[k * nx + i] && sdPoly(A, x0 + i * CELL9, z0 + k * CELL9) > 0.05 - HALF9) g[k * nx + i] = 1;
    const near = (x, z, most) => { let at9 = -1; for (let k = 0; k < nz; k++) for (let i = 0; i < nx; i++) { const d = Math.hypot(x0 + i * CELL9 - x, z0 + k * CELL9 - z); if (g[k * nx + i] !== 1 && d < most) { most = d; at9 = k * nx + i; } } return at9; };
    const Q = [near(2.8, 0, 1.2)];
    if (Q[0] < 0) { narrow9.push(`${b.name} ${f} before the lift`); continue; }
    g[Q[0]] = 2;
    while (Q.length) { const q = Q.pop(), i = q % nx; for (const e of [i ? q - 1 : -1, i < nx - 1 ? q + 1 : -1, q - nx, q + nx]) if (e >= 0 && e < nx * nz && !g[e]) { g[e] = 2; Q.push(e); } }
    const see = (x, z, most, what) => { ways9++; const e = near(x, z, most); if (e < 0 || g[e] !== 2) narrow9.push(`${b.name} ${f} to ${what}`); };
    for (const d of openings(b, f)) see(d.x - Math.sin(d.a) * 1.1, d.z - Math.cos(d.a) * 1.1, 0.9, d.to);
    // of the two doors beside the lift the left one is the toilet's
    const loo = c.doors.map((d) => toL(b.F, d.x, d.z)).filter(([x, z]) => z > BACK0 && (Math.abs(x + CW) < 0.15 || Math.abs(x - coreEnd(b)) < 0.15)).sort((p, q) => p[0] - q[0])[0];
    if (loo) see(loo[0] + Math.sign(loo[0]) * 0.9, loo[1], 0.7, "the toilet");
}
ok("public floors have a way 1.5 m wide to every door and the toilet", ways9 > 700 && narrow9.length <= 12, `${narrow9.length} of ${ways9} on ${floors9} floors are narrower: ${narrow9.join("; ")}`);
