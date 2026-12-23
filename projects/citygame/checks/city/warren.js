// Warren is closed on all sides, its streets reach every block on every level.
const { p, X, Z, lid, rect: [, , U1, V1] } = GIANT, T = B.filter((b) => b.p === p), streets = UPS.filter((u) => u.p === p);
ok("every level has its streets", streets.length === LEVELS[p].length + 1 && streets.every((u) => u.area > 2000), streets.map((u) => `${u.name} ${Math.round(u.area)} m²`).join(", "));
ok("every block has a door on every level it reaches", T.every((b) => LEVELS[p].every((f) => f >= b.hi || (b.doors[f] || []).some((d) => d.deck || d.join))), T.flatMap((b) => LEVELS[p].filter((f) => f < b.hi && !(b.doors[f] || []).some((d) => d.deck || d.join)).map((f) => `${b.name} ${f}`)).slice(0, 8));
{
    const solids = [...new Set([...HASH.values()].flat())].map((b) => [worldBox(b), b[6] || F_WORLD, b]).filter(([w]) => w[0] < X + 1 && w[3] > -X - 1);
    const shut = (x, y, z) => solids.some(([w, F, b]) => { if (x < w[0] || x > w[3] || y < w[1] || y > w[4] || z < w[2] || z > w[5]) return false; const [u, v] = toL(F, x, z); return u > b[0] && u < b[3] && v > b[2] && v < b[5]; });
    const open = [];
    for (let f = 0; f < lid; f++) for (const side of [0, 1, 2, 3]) {
        const long = side & 1 ? V1 : U1;
        for (let k = -long + 0.5; k < long; k++) {
            if (side & 1 && Math.abs(k) < 2 && (f === 2 || f === 3)) continue; // where the trains go in and out
            let hit = false; // the wall, or the railing of a balcony
            for (let d = -0.6; d <= 1.7 && !hit; d += 0.05) { const out = (side & 1 ? X : Z) + d, [x, z] = side & 1 ? [side === 1 ? out : -out, k * M] : [k * M, side ? -out : out]; hit = shut(x, f * FH + 0.4, z); }
            if (!hit) open.push([f, side, k]);
        }
    }
    ok("the hull is closed", !open.length, `${open.length} bays open ${JSON.stringify(open.slice(0, 6))}`);
}
{
    const over = HOUSES.filter((h) => h.p === p && h.y + h.n * h.fh + 2.2 > lid * FH);
    ok("every house fits under the lid", !over.length, over.map((h) => h.id));
}
