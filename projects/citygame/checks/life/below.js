// Who works below, whether the plant is ever left alone, and whether the air adds up.
census(); for (const p of PS) buildNet(p); seatSlots(); populate();
for (const d of UNDER) {
    const name = PLAT[d.p].name, pl = PLACES.find((q) => q.under === d), crew = PEOPLE.filter((c) => c.job?.s.pl === pl), keep = crew.filter((c) => c.job.s.k === "oxy"), lost = pl.slots.filter((s) => s.n < 0 && s.k !== "chair" && s.k !== "desk").map((s) => `${s.k} ${s.x.toFixed(1)},${s.y.toFixed(1)},${s.z.toFixed(1)}`);
    ok(`${name}: every place below can be walked to`, pl.slots.length > 10 && !lost.length, lost);
    ok(`${name}: people work there and go their rounds`, keep.length === 3 && crew.length > 3 && crew.every((c) => c.gauges > 0), crew.map((c) => `${c.job.t} ${c.gauges || 0}`).join(", "));
    const empty = [];
    for (let t = 0; t < DAYS; t += 30) if (!keep.some((c) => c.segs.some((q) => mod(t - q.t0) < q.t1 - q.t0 && (q.a ? q.a.pl === pl && q.b.pl === pl : q.s.pl === pl)))) empty.push(clockText(t));
    ok(`${name}: the oxygen plant is kept from morning to night`, empty.length < 16, `${empty.length / 4} hours alone`);
    const a = d.airbook, sum = new Set();
    for (let t = 0; t < DAYS; t += 7) sum.add(level(a.air, t) + level(a.out, t) + level(a.tank, t));
    ok(`${name}: the oxygen is always the same`, sum.size === 1 && [a.air, a.out, a.tank].every((q) => q.net === 0 && q.v.every((v) => v >= 0)), [...sum].slice(0, 3));
}
