// The page reads the city from what tools/bake.mjs wrote down, and nothing that is only there while it is built is missing later:
// a tour through every place and a whole day, on which no step of a frame may fail. part=0..4: a fifth of the places each.
export default async (p, ok, { part = 0 }) => {
    const from = await p.evaluate(() => [LOAD.steps.map((s) => s[0]), LOAD.why || "", ((LOAD.last - LOAD.t0) / 1000).toFixed(1)]);
    ok("the city was read, not built", from[0].includes("people and things") && !from[0].includes("walls"), from);
    await p.evaluate(() => { document.querySelector("#go").click(); window.requestAnimationFrame = () => 0; paused = false; post.render = () => {}; }); // what is drawn, the other checks look at
    const places = await p.evaluate(() => {
        window.stops9 = [];
        for (const b of B) for (const f of new Set([b.lo, b.g, b.g + 1, (b.g + b.hi) >> 1, b.hi - 1, b.hi])) { const [x, z] = toW(b.F, 2.8, 0); stops9.push([x, f * FH + 0.05, z]); }
        for (const h of HOUSES) stops9.push([h.x, h.y + 0.05, h.z]);
        for (const q of PLACES) if (q.site || q.under) for (const s of q.slots.filter((_, i) => i % 25 === 0)) stops9.push([s.x, s.y + 0.05, s.z]);
        for (const u of UPS) if (u.dp?.length) stops9.push([u.dp[0][0], u.h + 0.05, u.dp[0][1]]);
        return stops9.length;
    });
    const tours = 80; let been = 0; const heap = [];
    for (let k = +part; k < tours; k += 5) {
        been += await p.evaluate(async ([k, tours]) => {
        let n = 0; for (let i = k; i < stops9.length; i += tours) { const [x, y, z] = stops9[i]; Object.assign(P, { x, y, z, sit: null, rise: null, train: null, vx: 0, vy: 0, vz: 0 }); clk = ((i / stops9.length) * 24 * HOUR + 7 * HOUR) % (24 * HOUR); for (let j = 0; j < 3; j++) { P.yaw += 2.1; frame(1 / 30); } if (++n % 3 === 0) { gc(); await new Promise((r) => setTimeout(r)); } /* a page that never pauses hands nothing back, not even what it sent to the graphics card */ } return n;
    }, [k, tours]);
        heap.push(await p.evaluate(async () => { gc(); await new Promise((r) => setTimeout(r, 30)); gc(); return Math.round(performance.memory.usedJSHeapSize / 1e6); }));
    }
    ok("what is left behind is given back", heap.at(-1) < heap[2] * 1.15 + 20, heap.join(" ") + " MB");
    ok("been everywhere", been > 120 && Math.abs(been - places / 5) < 20, `${been} of ${places}`);
    if (+part === 0) { // rooms are furnished again whenever somebody comes near, and people sit where the chairs were when their day was made
        const moved = await p.evaluate(() => PLACES.filter((pl) => pl.b).flatMap((pl) => { const n = buildChunk(pl.b, pl.f, 1).spots.filter((s) => !pl.slots.some((q) => q.k === s.k && Math.hypot(q.x - s.x, q.y - s.y, q.z - s.z) < 0.02)).length; return n ? [`${pl.b.name} ${pl.f}: ${n}`] : []; }));
        ok("every room is furnished as when people's day was made", !moved.length, moved);
    }
    const way = await p.evaluate(() => { let n = 0; for (const c of PEOPLE.filter((_, i) => i % 9 === 0)) for (const q of c.segs) if (q.a && q.a.pl.p === q.b.pl.p) { legs(c, q); n++; } return n; });
    ok("ways are found", way > 500, way);
    const bad = await p.evaluate(() => [...TROUBLE.errors.values()].map((q) => q.step + ": " + q.n + " " + q.stack.slice(0, 260)));
    ok("nothing failed on the way", !bad.length, bad);
};
