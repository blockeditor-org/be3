// What hangs on the walls of public floors and workplaces hangs in the building, on a wall, and covers no sign.
const HUNG = ["mural", "frames", "pinWall", "showcase", "hooks", "wallBars", "neon", "trellis", "gauges", "bills", "highShelf", "dials", "keyWall"];
let hung = null, sink = null; for (const k of HUNG) { const make = F[k]; F[k] = (...a) => { if (!TRYING && hung) { sink = S; hung.push([k, tryOn(() => make(...a))]); } return make(...a); }; }
const out = [], over = []; let floors = 0, all = 0, signs = 0;
for (const b of B) for (let f = b.lo; f < b.hi; f++) {
    const type = floorType(b, f)[1], where = `${b.name} ${f} ${type}`, A = footAt(b, f); if (["flat", "shared"].includes(type)) continue;
    hung = []; sink = null; buildChunk(b, f); floors++; all += hung.length;
    // each corner of each box, a turned rectangle in the plane, and its height
    for (const [k, Q] of hung) if (!Q.length || Q.some((q) => q[1] - q[4] < f * FH || q[1] + q[4] > f * FH + 3.75 || [[-1, -1], [1, -1], [1, 1], [-1, 1]].some(([i, j]) => sdPoly(A, q[0] + i * q[3] * q[6] + j * q[5] * q[7], q[2] - i * q[3] * q[7] + j * q[5] * q[6]) > -0.1))) out.push(`${where}: ${k} at ${Q.length ? toL(b.F, Q[0][0], Q[0][2]).map((v) => v.toFixed(1)) : "-"}`);
    // a sign is six corners in the space of the tower
    if (sink) for (let i = 0; i + 17 < sink.p.length; i += 18) {
        signs++; let x = 0, y = 0, z = 0; for (let k = 0; k < 18; k += 3) { x += sink.p[i + k] / 6; y += sink.p[i + k + 1] / 6; z += sink.p[i + k + 2] / 6; } const [X, Z] = toW(b.F, x, z);
        const on = hung.find(([, Q]) => Q.some((q) => { const dx = X - q[0], dz = Z - q[2]; return Math.abs(y - q[1]) < q[4] && Math.abs(dx * q[6] - dz * q[7]) < q[3] + 0.04 && Math.abs(dx * q[7] + dz * q[6]) < q[5] + 0.02; })); if (on) over.push(`${where}: ${on[0]} at ${sink.k[i / 18]}`);
    }
}
ok("nothing hangs outside its storey", floors > 300 && all > 2000 && !out.length, `${all} hangings on ${floors} floors, ${out.length} ${JSON.stringify(out.slice(0, 6))}`);
ok("what hangs covers no sign", signs > 5000 && !over.length, `${signs} signs, ${over.length} ${JSON.stringify(over.slice(0, 6))}`);
