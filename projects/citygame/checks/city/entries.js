// The levels above the street leave buildings out, and the buildings without a street door can be reached all the same.
// Warren is one building, whose lanes lead to nearly every block on every level.
for (const p of PS.filter((p) => p !== GIANT.p)) {
    const f = LEVELS[p][0], T = B.filter((b) => b.p === p && meets(b, f) === "wall"), on = T.filter((b) => (b.doors[f] || []).some((d) => !d.join));
    ok(`${PLAT[p].name}: the first level up does not reach every building`, on.length > T.length * 0.3 && on.length < T.length * 0.75, `${on.length} of ${T.length}`);
    const shut = B.filter((b) => b.p === p && b.sealed), bad = [];
    for (const b of shut) {
        const seen = new Set([b]), next = [b];
        let street = false;
        while (next.length && !street) {
            const c = next.pop();
            if (!c.sealed) street = true;
            for (let g = c.lo; g < c.hi; g++) for (const o of levelFrom(c, g).keys()) if (!seen.has(o)) { seen.add(o); next.push(o); }
        }
        if (!street || b.via.sealed || !openings(b, b.entry).length || openings(b, b.g).length) bad.push(b.name);
    }
    ok(`${PLAT[p].name}: buildings without a street door have a way in`, shut.length > 2 && !bad.length, `${shut.length} buildings ${JSON.stringify(bad)}`);
}
{
    const bad = [];
    for (const b of B) {
        const L = floorRows(b);
        let f = b.hi;
        for (const r of L) { if (r.to !== f) bad.push([b.name, r.to, "floors missing"]); f = r.f - 1; }
        if (f !== b.lo - 1) bad.push([b.name, f, "ends early"]);
        for (let g = b.lo; g < b.hi; g++) if (isNet(b, g) && !L.some((r) => r.out && r.f === g)) bad.push([b.name, g, "way out not shown"]);
        if (!L.some((r) => r.out)) bad.push([b.name, "no way out"]);
    }
    ok("the board beside the lift shows every floor and every way out", !bad.length, JSON.stringify(bad.slice(0, 6)));
}
