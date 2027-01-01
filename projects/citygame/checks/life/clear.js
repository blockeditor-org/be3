// Nobody walks through anything: every way that anybody takes outdoors, below the decks or up and down the stairs of a tower
// on platform `part` is followed step by step past whatever would stop the player.
const p = +values.part, seen = new Set(), hits = new Map();
const inside = (x, y, z) => (HASH.get(hk(Math.floor(x) >> 3, Math.floor(y + 0.9) >> 3, Math.floor(z) >> 3)) || []).find((c) => {
    if (c[1] > y + 1.5 || c[4] < y + 0.7) return false; // hip to shoulder: a kerb or a step is no obstacle, nor is a lintel
    const [u, v] = c[6] && c[6] !== F_WORLD ? toL(c[6], x, z) : [x, z];
    return u > c[0] && u < c[3] && v > c[2] && v < c[5];
});
let ways = 0, steps = 0;
for (const c of PEOPLE) for (const q of c.segs) if (q.a) for (const l of legs(c, q)) {
    if (l.k !== "out" || l.p !== p) continue;
    const key = l.raw.map((a) => a.map((v) => v.toFixed(1)).join()).join(" ");
    if (seen.has(key)) continue;
    seen.add(key); ways++;
    if (!l.soft) stroll(l, c);
    for (let i = 1; i < l.P.length; i++) {
        const a = l.P[i - 1], b = l.P[i], n = Math.max(1, Math.ceil(Math.hypot(b[0] - a[0], b[2] - a[2]) / 0.12));
        for (let k = 0; k < n; k++) {
            const at = [0, 1, 2].map((j) => lerp(a[j], b[j], k / n)), hit = inside(...at);
            steps++;
            if (!hit) continue;
            // a table may be brushed in the last step to a seat at it, as at the chess tables
            if (hit[4] - hit[1] < 0.8 && [l.P[0], l.P.at(-1)].some((e) => Math.hypot(e[0] - at[0], e[2] - at[2]) < 1)) continue;
            const e = hits.get(hit) || { ways: new Set(), at };
            e.ways.add(key); hits.set(hit, e);
        }
    }
}
const L = [...hits].sort((a, b) => b[1].ways.size - a[1].ways.size);
ok(`${PLAT[p].name}: nobody walks through a wall, a fence or anything else`, ways > 300 && !L.length, `${L.length} things on ${ways} ways, ${steps} steps${L.slice(0, +(values.top || 8)).map(([c, e]) => `; ${e.ways.size} ways at ${e.at.map((v) => v.toFixed(2)).join()} (${c.slice(0, 6).map((v) => v.toFixed(2)).join()})`).join("")}`);
