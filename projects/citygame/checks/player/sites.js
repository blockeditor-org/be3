// On foot through the public places of city/sites.js: along every way in them, there and back, and in and out of their gates.
for (const s of SITES) {
        const bad = [], leg = (way, what) => {
        H.in(s.F, ...way[0]);
        for (const [x, z, y] of way.slice(1)) if (!H.go(s.F, x, z, 700) || Math.abs(P.y - y) > 0.25) return bad.push([what, ...toL(s.F, P.x, P.z).map((v) => +v.toFixed(1)), +P.y.toFixed(1)]);
    };
    let n = 0;
    if (s.nodes) for (const w of s.ways) { const [a, b, mid = []] = typeof w === "string" ? w.split(" ") : w, way = [s.nodes[a], ...mid, s.nodes[b]]; leg(way, `${a} to ${b}`); leg([...way].reverse(), `${b} to ${a}`); n++; }
    else for (const t of s.trails) { const way = t.map(([x, z, y]) => [...toL(s.F, x, z), y]); leg(way, "in"); leg([...way].reverse(), "out"); n++; }
    ok(`${s.name}: every way can be walked, there and back`, n > 0 && !bad.length, `${n} ways ${JSON.stringify(bad.slice(0, 6))}`);
}
