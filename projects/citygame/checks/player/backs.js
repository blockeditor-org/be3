// The rooms behind the walls of Warren's lanes (city/backs.js): whatever looks like a door or a shutter there is one. Each opens, onto
// a room one can stand in, its lock tells a visitor from the crew, somebody comes to it on most days, and the shops have their hours.
const { floors } = crag(), kinds = new Set(BACKS.map(n => n.kind));
ok("there are rooms of every kind", BACKS.length > 20 && Object.keys(BACK_KINDS).every(k => kinds.has(k)), `${BACKS.length} rooms of ${kinds.size} kinds`);
{
    const bad = BACKS.flatMap(n => n.bays.filter(([u, v]) => !floors[n.f].rock[bayAt(u, v)] || BESIDE.some(([a, b]) => voidAt(n.f, u + a, v + b))).map(q => [n.name, ...q]));
    ok("they are cut out of rock, away from the hull", !bad.length, bad.slice(0, 5));
}
{
    const bad = [], locked = [];
    for (const n of BACKS) for (const d of n.doors) {
        if (d.staff) continue;
        const F = d.F ??= mkFrame(d.x, d.z, d.a), out = [0, 1.4], y = n.f * FH; H.in(F, ...out, y);
        if (n.K.staff) { if (H.go(F, 0, -1.1, 200, 0.12, false)) locked.push([n.name, "lets anybody in"]); H.in(F, ...out, y); }
        if (!H.go(F, 0, -1.05) || Math.abs(P.y - y) > 0.05) { bad.push([n.name, "in", ...toL(F, P.x, P.z).map(v => +v.toFixed(2))]); continue; }
        if (!siteAir(P.x, P.y + 0.1, P.z)?.room) bad.push([n.name, "stands in no room"]);
        H.step(90); if (!H.go(F, ...out, 400, 0.12, false)) bad.push([n.name, "out", ...toL(F, P.x, P.z).map(v => +v.toFixed(2))]);
    }
    ok("every door in the walls opens onto a room one can stand in", !bad.length, bad.slice(0, 6)); ok("the rooms of the crews are locked", !locked.length, locked);
}
{
    const lost = BACKS.flatMap(n => n.slots.filter(s => s.n < 0).map(s => [n.name, s.k])), been = new Map(BACKS.map(n => [n, new Set()]));
    for (const c of PEOPLE) for (const q of c.segs) if (!q.a && q.s.back) been.get(q.s.back).add(c);
    const none = BACKS.filter(n => n.kind !== "cut" && !been.get(n).size).map(n => n.name), use = BACKS.map(n => `${n.name} ${been.get(n).size}`);
    ok("every place in them can be reached", !lost.length, lost); ok("somebody comes to every one of them today", !none.length, none.length ? `nobody: ${none}` : use.join(", "));
    const N = NET[GIANT.p]; for (const n of BACKS) if (n.kind === "cut") { const S = SITES.find(s => s.back).net, a = S["in" + n.i].i, b = S["out" + n.i].i; let m = 0; for (const c of PEOPLE) for (const q of c.segs) if (q.a && q.a.pl.p === n.p && q.b.pl.p === n.p && q.a.n >= 0 && q.b.n >= 0) { const w = wayNodes(n.p, q.a.n, q.b.n); if (w?.includes(a) && w.includes(b)) m++; } ok(`${n.name}: people take it`, m > 0, m); }
}
{
    const L = BACKS.flatMap(n => n.doors.filter(d => d.staff)), day = L.map(d => { let up = 0, down = 0; for (let h = 0; h < 24; h++) isOpen(d.staff.o, h * HOUR + 30) ? up++ : down++; return [d.staff.trade, up, down]; });
    ok("every shutter is up for part of the day and down for the rest", L.length > 2 && day.every(([, a, b]) => a > 3 && b > 3), day);
}
