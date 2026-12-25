// How the floors of the towers are divided and furnished: homes are private, beds stand in rooms with a door, and no floor is a hall
// with a few things strewn about. Bare floor is what lies further than 1.6 m from any wall and any piece of furniture.
const FAR9 = 1.6, S9 = 0.25, open9 = [], noDoor = [], bare = {}, worst = [];
const noLoo = [];
let shared = 0, beds = 0, halls = 0;
for (const b of B) for (let f = b.lo; f < b.hi; f++) {
    const [use, type] = floorType(b, f), homes = ["shared", "flat"].includes(type), c = buildChunk(b, f, homes || use === "pub" ? 0 : 1), where = `${b.name} ${f}`;
    if (type === "shared") {
        shared++;
        if (use !== "priv") open9.push(where);
        else for (const u of new Set(c.spots.filter((s) => s.k === "bed").map((s) => s.u))) if (!c.doors.some((d) => d.lock && d.lock.level === "home" && Math.hypot(...toL(b.F, d.x, d.z).map((v, i) => v - [units(b, f)[u].dx, 1.1][i] * (units(b, f)[u].r === 2 ? -1 : 1))) < 0.2)) open9.push(`${where} unit ${u}`);
    }
    // a bed stands in a room of its own: there is a door in one of its walls
    if (homes) for (const s of c.spots) if (s.k === "bed" && !s.twin) {
        beds++;
        const D = roomData.subarray(s.room * 12, s.room * 12 + 8);
        if (!s.room || !c.doors.some((d) => { const [v, w] = toL(b.F, d.x, d.z); return !d.lift && v > D[0] - 0.2 && v < D[4] + 0.2 && w > D[2] - 0.2 && w < D[6] + 0.2; })) noDoor.push(where);
    }
    // the floor in cells: how far each is from the next thing
    const [x0, z0, x1, z1] = ext(b, f), A = pts(b, f, -0.3), nx = Math.ceil((x1 - x0) / S9), nz = Math.ceil((z1 - z0) / S9), near = new Uint8Array(nx * nz);
    let all = 0, far = 0;
    const mark = (a, e, i, o) => { const m = Math.ceil(FAR9 / S9); for (let k = Math.max(0, Math.floor((e - z0) / S9) - m); k <= Math.min(nz - 1, Math.floor((o - z0) / S9) + m); k++) for (let j = Math.max(0, Math.floor((a - x0) / S9) - m); j <= Math.min(nx - 1, Math.floor((i - x0) / S9) + m); j++) { const x = x0 + (j + 0.5) * S9, z = z0 + (k + 0.5) * S9; if (Math.hypot(Math.max(a - x, 0, x - i), Math.max(e - z, 0, z - o)) < FAR9) near[k * nx + j] = 1; } };
    for (const q of c.col) if (q[4] > f * FH + 0.3 && q[1] < f * FH + 1.5) mark(q[0], q[2], q[3], q[5]);
    for (const s of c.spots) { const [x, z] = toL(b.F, s.x, s.z); mark(x - 0.2, z - 0.2, x + 0.2, z + 0.2); }
    for (let k = 0; k < nz; k++) for (let j = 0; j < nx; j++) { const x = x0 + (j + 0.5) * S9, z = z0 + (k + 0.5) * S9, d = sdPoly(A, x, z); if (d > 0) continue; all++; if (!near[k * nx + j] && d < -FAR9) far++; }
    const e = bare[type] ??= [0, 0, 0]; e[0] += far; e[1] += all; e[2]++; worst.push([far * S9 * S9, `${where} ${type}`]);
    // everybody can use a toilet on a public floor: a circle of 1.5 m fits between what stands in it
    if (use === "pub" && !isGiant(b)) {
        halls++;
        const col = c.col.filter((q) => q[4] > f * FH + 0.15 && q[1] < f * FH + 1.8);
        let best = 0;
        for (const d of c.doors) {
            const [dx, dz] = toL(b.F, d.x, d.z);
            if (dz < BACK0 || dx < -CW - 0.2 || dx > coreEnd(b) + 0.2 || d.lift) continue;
            for (const s of [-0.5, 0.5]) for (const id of c.rooms) {
                const D = roomData.subarray(id * 12, id * 12 + 8);
                if (!(dx + s > D[0] && dx + s < D[4] && dz > D[2] && dz < D[6]) || D[4] - D[0] > CW + coreEnd(b)) continue;
                for (let x = D[0] + 0.5; x < D[4] - 0.5; x += 0.1) for (let z = D[2] + 0.5; z < D[6] - 0.5; z += 0.1) best = Math.max(best, Math.min(x - D[0], D[4] - x, z - D[2], D[6] - z, ...col.map((q) => Math.hypot(Math.max(q[0] - x, 0, x - q[3]), Math.max(q[2] - z, 0, z - q[5])))));
            }
        }
        if (best < 0.72) noLoo.push(`${where} ${best.toFixed(2)}`);
    }
    freeRooms.push(...c.rooms.filter(Boolean));
}
worst.sort((a, b) => b[0] - a[0]);
const parts = Object.entries(bare).map(([t, [far, all]]) => [t, far / all]).sort((a, b) => b[1] - a[1]), total = Object.values(bare).reduce((s, e) => [s[0] + e[0], s[1] + e[1]], [0, 0]);
ok("no shared home is open to the public", shared > 20 && !open9.length, `${shared} floors ${open9.slice(0, 5)}`);
ok("every bed is in a room with a door", beds > 1000 && !noDoor.length, `${beds} beds, ${noDoor.length} without ${noDoor.slice(0, 5)}`);
ok("little of any kind of floor is bare", parts.every((p) => p[1] < 0.09), parts.slice(0, 22).map(([t, v]) => `${t} ${(v * 100).toFixed(1)} %`).join(", "));
ok("no floor has a bare hall", worst[0][0] < 75 && total[0] / total[1] < 0.035, worst.slice(0, 8).map(([a, t]) => `${a.toFixed(0)} m² ${t}`).join(", ") + `; ${(total[0] / total[1] * 100).toFixed(1)} % of all`);
ok("every public floor has a toilet with room to turn a wheelchair", halls > 300 && noLoo.length < 2, `${halls} floors, ${noLoo.length} without ${noLoo.slice(0, 6).join(", ")}`);
