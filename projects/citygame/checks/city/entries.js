// The levels above the street leave buildings out, and the buildings without a street door can be reached all the same.
for (const p of [0, 1]) {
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
