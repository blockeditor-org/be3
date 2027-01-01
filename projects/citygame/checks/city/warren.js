// Warren is carved out of a crag: mostly rooms, narrow lanes between them, nothing in the way of anything else, and a bore for the trains.
const { p } = GIANT, T = B.filter((b) => b.p === p), streets = UPS.filter((u) => u.p === p), { blocks, floors, wells, cave, rim } = crag();
const every = (fn) => { const o = []; for (let f = 0; f < CTOP; f++) for (let i = 0; i < CN; i++) { const e = fn(f, i, bayU(i), bayV(i)); if (e) o.push([f, bayU(i), bayV(i), e]); } return o; };
{
    const want = STREETS.slice(1).flatMap((f) => (PARTS[f] || [""]).map((q) => [f, q])).filter(([f, q]) => floors[f].way.some((w, i) => w && partOf(f, bayU(i), bayV(i)) === (q ? (q === PARTS[f][1] ? 1 : -1) : 0)));
    ok("every level has its streets", streets.length === want.length, streets.map((u) => `${u.name} ${Math.round(u.area)} m²`).join(", "));
    const bays = floors.reduce((n, F) => [n[0] + F.own.filter((o) => o >= 0).length, n[1] + F.way.filter(Boolean).length], [0, 0]).map((n) => Math.round(n * M * M));
    ok("it is rooms with lanes between them, not a hall with rooms in it", bays[1] < bays[0] * 0.15, `${bays[0]} m² of rooms, ${bays[1]} m² of lanes and squares`);
    const wide = STREETS.map((f) => { const { way } = floors[f], at = (u, v) => inRock(u, v) && way[bayAt(u, v)] === 1; let n = 0, all = 0; for (let i = 0; i < CN; i++) if (way[i] === 1) { all++; const u = bayU(i), v = bayV(i); if ([-1, 0].some((a) => [-1, 0].some((b) => at(u + a, v + b) && at(u + a + 1, v + b) && at(u + a, v + b + 1) && at(u + a + 1, v + b + 1)))) n++; } return n / all; });
    ok("most lanes are one bay wide", wide.reduce((a, b) => a + b) / wide.length < 0.45, wide.map((w) => w.toFixed(2)));
}
ok("nothing takes a bay that something else has", !every((f, i, u, v) => (floors[f].own[i] >= 0) + (floors[f].way[i] > 0) + floors[f].rock[i] > 1 && "twice" || floors[f].own[i] >= 0 && cave(u, v, f) && "in " + cave(u, v, f)[0] || floors[f].own[i] >= 0 && rim(u, v, f) >= 1 && "outside").length, JSON.stringify(every((f, i, u, v) => floors[f].own[i] >= 0 && rim(u, v, f) >= 1 && "outside").slice(0, 5)));
ok("nothing stands on the roof of a block", !blocks.some((b) => { const [u0, v0, u1, v1] = b.floors[b.hi - 1]; for (let f = b.hi; f < CTOP; f++) for (let v = v0; v <= v1; v++) for (let u = u0; u <= u1; u++) if (bayKind(f, u, v)) return true; return false; }));
ok("every block has a door on the ground and most have one on a level above it", T.every((b) => b.dp.length) && T.filter((b) => LEVELS[p].some((f) => f < b.hi && (b.doors[f] || []).some((d) => d.deck))).length > T.length * 0.8, T.filter((b) => !LEVELS[p].some((f) => (b.doors[f] || []).some((d) => d.deck))).map((b) => b.name));
{
    const bad = T.flatMap((b) => Object.entries(b.doors).flatMap(([f, L]) => L.filter((d) => !d.join).map((d) => { const e = doorAt(b, +f, d.ang), [x, z] = toW(b.F, e.x + Math.sin(e.a) * 1.2, e.z + Math.cos(e.a) * 1.2); return bayKind(+f, Math.round(x / M), Math.round(z / M)) || (+f && !bayKind(f - 1, Math.round(x / M), Math.round(z / M)) && !floors[f].way[bayAt(Math.round(x / M), Math.round(z / M))]) ? `${b.name} ${f} ${d.to}` : 0; }).filter(Boolean)));
    ok("every door leads to somewhere one can stand", !bad.length, bad.slice(0, 6));
}
ok("stairs lead from street to street", STEPS.filter((s) => s.p === p).length === wells.length && wells.length > 8, `${STEPS.filter((s) => s.p === p).length} of ${wells.length}`);
{ // around Warren is no air: every wall, ceiling and floor between people and the void has to be there, and shut
    const at = (x, y, z) => (HASH.get(hk(Math.floor(x) >> 3, Math.floor(y) >> 3, Math.floor(z) >> 3)) || []).some((b) => { if (y < b[1] || y > b[4]) return false; const [X, Z] = b[6] && b[6] !== F_WORLD ? toL(b[6], x, z) : [x, z]; return X > b[0] && X < b[3] && Z > b[2] && Z < b[5]; });
    const shut = (x, y, z, dx, dz) => { for (let t = 0; t < 0.6; t += 0.04) if (at(x + dx * t, y, z + dz * t)) return true; return false; }, leaks = [];
    const probe = (f, u, v, who) => { for (const [a, b] of BESIDE) if (voidAt(f, u + a, v + b)) if (!(f === 0 && u === DOCKWAY.u && v === DOCKWAY.v && a === BESIDE[DOCKWAY.k][0] && b === BESIDE[DOCKWAY.k][1])) /* there is the Dock */ for (const s of [-1.1, 0, 1.1]) for (const y of [0.2, 1.6, 3.2]) if (!shut((u + a * 0.38) * M + b * s, f * FH + y, (v + b * 0.38) * M + a * s, a, b)) leaks.push(`${who} ${f} ${u} ${v} ${a} ${b} ${s} ${y}`); };
    every((f, i, u, v) => { if (inBooks(f, u, v)) { probe(f, u, v, "library"); if (f === BOOKROOM[2] - 1 && !at(u * M, (f + 1) * FH - 0.4, v * M)) leaks.push(`no lid on the library ${u} ${v}`); } else if (airAt(f, u, v)) { probe(f, u, v, "air"); if (voidAt(f + 1, u, v) && !at(u * M, (f + 1) * FH - 0.15, v * M)) leaks.push(`no lid ${f} ${u} ${v}`); if (lidAt(f + 1, u, v)) leaks.push(`under a roof ${f} ${u} ${v}`); } else if (floors[f].own[i] >= 0) probe(f, u, v, T[floors[f].own[i]].name); });
    ok("nothing people use is open to space", !leaks.length, [leaks.length, ...leaks.slice(0, 8)]);
    ok("nobody walks out onto a roof or a terrace", T.every((b) => attic(b) && !Object.values(b.doors).flat().some((d) => d.to === "Terrace")) && !HOUSES.some((h) => h.p === p && rockTop(h.x, h.z, h.y) > 1e8));
}
ok("the bore is free from end to end", !every((f, i, u, v) => (f === 2 || f === 3) && Math.abs(v) < 2 && bayKind(f, u, v) && "blocked").length);
{
    const G = GATES[p], y = 12;
    const near = G.map((g) => NAV[p].some((n) => n.up?.f === 3 && Math.hypot(n.x - g.x, n.z - g.z) < 3.5));
    ok("the station has two ways in on each side, each onto a lane", G.length === 4 && G.every((g) => g.used) && near.every(Boolean), near);
}
{
    const over = HOUSES.filter((h) => h.p === p && [...h.fp, [h.x, h.z]].some((c) => h.y + h.n * h.fh > rockTop(...c, h.y)));
    ok("every small house fits under the ceiling of its cave", !over.length, over.map((h) => h.id));
}
