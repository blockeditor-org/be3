// The service levels below the streets: nothing of the city above stands in them, they lie inside the rim, their ways keep
// the width code, and the handrail outside keeps clear of whatever hangs below the deck.
for (const d of UNDER) {
    const name = PLAT[d.p].name, mine = new Set(d.cols), seen = new Set(), bad = [], span = (a) => { const [x0, z0] = underW(d, a[1], a[2]), [x1, z1] = underW(d, a[3], a[4]); return [Math.min(x0, x1), Math.min(z0, z1), Math.max(x0, x1), Math.max(z0, z1)]; };
    for (const L of HASH.values()) for (const b of L) {
        if (mine.has(b) || seen.has(b) || b[1] > -0.35 || b[4] < -20) continue;
        seen.add(b);
        const w = worldBox(b);
        for (const a of d.air) {
            const [x0, z0, x1, z1] = span(a);
            if (w[0] > x1 || w[3] < x0 || w[2] > z1 || w[5] < z0 || b[1] > a[6] - 0.05 || b[4] < a[5]) continue;
            let inside = false;
            for (let x = x0 + 0.05; x < x1 && !inside; x += 0.1) for (let z = z0 + 0.05; z < z1 && !inside; z += 0.1) {
                const [u, v] = b[6] && b[6] !== F_WORLD ? toL(b[6], x, z) : [x, z];
                inside = u > b[0] && u < b[3] && v > b[2] && v < b[5];
            }
            if (inside) bad.push(`${a[0]} ${b.slice(0, 6).map((v) => v.toFixed(1))}`);
        }
    }
    ok(`${name}: nothing from above reaches into the service level`, seen.size > 0 && !bad.length, bad.slice(0, 4));
    ok(`${name}: it lies inside the rim`, d.air.every((a) => [[1, 2], [3, 4], [1, 4], [3, 2]].every(([i, k]) => sdPoly(RIM[d.p], ...underW(d, a[i], a[k])) < -0.4)));
    const close = B.filter((b) => b.p === d.p && b.lo < b.g && hullWay(d).some((q) => sdPoly(footAt(b, b.lo), ...underW(d, q.at[0], q.at[2])) < 1.2)).map((b) => b.name);
    ok(`${name}: the way outside keeps clear of the basements`, !close.length, close);
    // width and height along every way that is not a stair, between the colliders themselves
    const cols = d.cols.filter((c) => c[1] < -0.3), at9 = (x, y, z, r, h) => cols.some((c) => { if (c[4] < y + 0.3 || c[1] > y + h) return false; const F = c[6], [u, v] = F && F !== F_WORLD ? toL(F, x, z) : [x, z]; return u > c[0] - r && u < c[3] + r && v > c[2] - r && v < c[5] + r; });
    const tight = [];
    let metres = 0;
    for (const w of d.ways) {
        const [a, b, how] = w.split(" ");
        if (how) continue;
        const A = d.nodes[a], Z = d.nodes[b], y = A[2] ?? FLOOR9, L = Math.hypot(Z[0] - A[0], Z[1] - A[1]), n = [(Z[1] - A[1]) / L, -(Z[0] - A[0]) / L];
        let run = 0;
        metres += L;
        for (let t = 0; t <= L; t += 0.1) {
            const u = lerp(A[0], Z[0], t / L), z = lerp(A[1], Z[1], t / L);
            let best = 0, now = 0;
            for (let s = -2; s <= 2; s += 0.05) { const [x, v] = underW(d, u + n[0] * s, z + n[1] * s); now = at9(x, y, v, 0, 2.3) ? 0 : now + 0.05; best = Math.max(best, now); }
            run = best < 1.45 ? run + 0.1 : 0;
            if (best < 0.9 || run > 1) { tight.push(`${w} ${best.toFixed(2)} m at ${u.toFixed(1)}, ${z.toFixed(1)}`); break; }
        }
    }
    ok(`${name}: every way below is wide and high enough`, metres > 80 && !tight.length, `${metres | 0} m, ${tight.slice(0, 5).join("; ")}`);
    const pipes = d.air.filter((a) => a[0] !== "door" && a[0] !== "port" && a[6] - a[5] < 2.3).map((a) => a[0]);
    ok(`${name}: no room is lower than the code allows`, !pipes.length, pipes);
}
