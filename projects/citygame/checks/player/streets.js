// The stair street from bottom to top and down again, into the houses on every landing, and the shopping street indoors from end to end.
for (const c of CLIMBS) {
    const bad = [], at = (k) => (k - 1) * STEPM + FLIGHT + (STEPM - FLIGHT) / 2 - 0.2, tall = (f) => Math.abs(P.y - f * FH) < 0.1;
    H.in(c.F, 0, -1.5, c.y0);
    for (let k = 1; k <= c.n; k++) {
        if (!H.go(c.F, 0, at(k), 600) || !tall(c.f0 + k)) { bad.push(["up", k, +P.y.toFixed(2)]); break; }
        for (const b of c.ends) {
            const d = openings(b, c.f0 + k).find((d) => d.climb), inn = [d.x - Math.sin(d.a) * 1.1, d.z - Math.cos(d.a) * 1.1];
            if (!H.go(b.F, ...inn) || !tall(c.f0 + k)) bad.push(["into", b.name, k]);
            H.in(c.F, 0, at(k), (c.f0 + k) * FH);
        }
    }
    for (let k = c.n - 1; k >= 0; k--) if (!H.go(c.F, 0, k ? at(k) : -1.5, 600) || !tall(c.f0 + k)) { bad.push(["down", k, +P.y.toFixed(2)]); break; }
    ok(`${c.name} leads up, down and into the houses`, !bad.length, JSON.stringify(bad));
    H.in(c.F, 0, c.len + 0.8, c.y0);
    ok(`the vault under ${c.name} can be walked`, H.go(c.F, 0, STEPM + 1), `${toL(c.F, P.x, P.z).map((v) => v.toFixed(1))}`);
}
const shops = B.filter((b) => b.shops), rows = shops.filter((b) => !CLIMBS.some((c) => c.ends.includes(b)));
{
    const f = rows[0].shops[0], z = 0, first = rows[0], last = rows[rows.length - 1];
    H.in(first.F, ext(first, f)[0] + 1.6, z, f * FH);
    const [x, y] = toL(first.F, ...toW(last.F, ext(last, f)[2] - 1.6, z));
    ok("the street indoors runs from end to end", rows.length > 2 && H.go(first.F, x, y, 2400), `${rows.length} houses, ${x.toFixed(0)} m, stopped at ${toL(first.F, P.x, P.z)[0].toFixed(0)} m`);
}
{
    const bad = []; let n = 0; clk = 11 * HOUR;
    for (const b of shops) for (const f of b.shops) units(b, f).forEach((u, i) => {
        const o = OUTS.find((o) => o.pl.b === b && o.pl.f === f && o.staff.u === i), s = u.r ? -1 : 1; n++;
        if (!o || o.shop !== tradeAt(b, f, i)) return bad.push([b.name, f, i, "no shop"]);
        if (!o.crew.length) bad.push([b.name, f, i, "nobody works there"]);
        H.in(b.F, s * u.dx, 0, f * FH); H.go(b.F, s * u.dx, s * (u.z0 + 1.2), 160);
        const [, z] = toL(b.F, P.x, P.z); if (isOpen(o, clk) && z * s < u.z0 + 0.8) bad.push([b.name, f, i, "shut out", +z.toFixed(1)]);
    });
    ok("every shop on a corridor has its trade, its people and a way in", n > 20 && !bad.length, `${n} shops ${JSON.stringify(bad.slice(0, 6))}`);
}
