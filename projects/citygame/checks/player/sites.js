// On foot through the public places of city/sites.js: along every way in them, there and back, and in and out of their gates.
// Every place has turns to take: what `turn` counts is shared out over the four parts of this check.
let turn = 0;
const mine = () => turn++ % 4 === +(values.part ?? 0);
for (const s of SITES) {
        const bad = [], leg = (way, what) => {
        H.in(s.F, ...way[0]);
        for (const [i, [x, z, y]] of way.slice(1).entries()) if (!H.go(s.F, x, z, 700) || Math.abs(P.y - y) > (i < way.length - 2 ? 0.42 : 0.25)) /* half way, a stair may be a step off */ return bad.push([what, ...toL(s.F, P.x, P.z).map((v) => +v.toFixed(1)), +P.y.toFixed(1)]);
    };
    let n = 0;
    if (s.nodes) for (const w of s.ways) { n++; if (!mine()) continue; const [a, b, mid = []] = typeof w === "string" ? w.split(" ") : w, way = [s.nodes[a], ...mid, s.nodes[b]]; leg(way, `${a} to ${b}`); leg([...way].reverse(), `${b} to ${a}`); }
    else for (const t of s.trails) { n++; if (!mine()) continue; const way = t.map(([x, z, y]) => [...toL(s.F, x, z), y]); leg(way, "in"); leg([...way].reverse(), "out"); }
    ok(`${s.name}: every way can be walked, there and back`, n > 0 && !bad.length, `${n} ways ${JSON.stringify(bad.slice(0, 6))}`);
    if (s.net && mine()) {
        const shut = [];
        for (const [k, q] of Object.entries(s.net)) if (k.startsWith("gate")) { const on = q.e.map((e) => NET[s.p][e.to]).filter((o) => !Object.values(s.net).includes(o)); if (!on.length || !on.some((o) => { H.put(q.x, q.y, q.z); if (!H.go(F_WORLD, o.x, o.z, 700, 0.3)) return false; return H.go(F_WORLD, q.x, q.z, 700, 0.3) && Math.abs(P.y - q.y) < 0.3; })) shut.push([k, on.length, ...toL(s.F, P.x, P.z).map((v) => +v.toFixed(1)), +P.y.toFixed(1)]); }
        ok(`${s.name}: one can walk on from every gate`, !shut.length, JSON.stringify(shut));
    }
    for (const h of s.hoists || []) if (mine()) {
        const wait = (f) => { for (let i = 0; i < 1500; i++) { if (f()) return true; H.step(1); } return false; }, side = [[0, 1], [1, 0], [0, -1], [-1, 0]][h.side], out = [h.u + side[0] * 1.5, h.z + side[1] * 1.5], off = [], last = h.y.length - 1;
        const ride = (i, k, pitch) => { H.in(s.F, ...out, h.y[i]); useBelow(); P.pitch = pitch; if (!wait(() => h.open[i] > 0.95) || !H.go(s.F, h.u, h.z)) return off.push([i, k, "on"]); useBelow(); if (!wait(() => h.open[k] > 0.95 && h.at === h.y[k]) || Math.abs(P.y - h.y[k]) > 0.06 || !H.go(s.F, ...out) || Math.abs(P.y - h.y[k]) > 0.06) off.push([i, k, "off", +P.y.toFixed(2)]); };
        for (let i = 0; i < last; i++) ride(i, i + 1, 0);
        for (let i = last; i > 0; i--) ride(i, i - 1, -0.6);
        P.pitch = 0;
        ok(`${s.name}: the lift goes to every floor and back`, !off.length, `${h.y.length} stops ${JSON.stringify(off)}`);
    }
}
