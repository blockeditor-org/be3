// Who works below, whether the plant is ever left alone, and whether the air adds up.
census(); for (const p of PS) buildNet(p); seatSlots(); populate();
for (const d of UNDER) {
    const name = PLAT[d.p].name, pl = PLACES.find((q) => q.under === d), crew = PEOPLE.filter((c) => c.job?.s.pl === pl), keep = crew.filter((c) => c.job.s.k === "oxy"), lost = pl.slots.filter((s) => s.n < 0 && s.k !== "chair" && s.k !== "desk").map((s) => `${s.k} ${s.x.toFixed(1)},${s.y.toFixed(1)},${s.z.toFixed(1)}`);
    ok(`${name}: every place below can be walked to`, pl.slots.length > 10 && !lost.length, lost);
    ok(`${name}: people work there and go their rounds`, keep.length === 3 && crew.length > 3 && crew.every((c) => c.gauges > 0), crew.map((c) => `${c.job.t} ${c.gauges || 0}`).join(", "));
    const empty = [];
    for (let t = 0; t < DAYS; t += 5) if (!keep.some((c) => c.segs.some((q) => mod(t - q.t0) < q.t1 - q.t0 && (q.a ? q.a.pl === pl && q.b.pl === pl : q.s.pl === pl)))) empty.push(clockText(t));
    ok(`${name}: somebody is at the oxygen plant day and night`, !empty.length, empty.slice(0, 5));
    // the breath the plant counts on against who is there, on trains not sure until they are off
    const wrong = [], a = d.airbook;
    let most = 0, least = 1e9;
    for (let k = 0; k < 48; k++) {
        const t = k * 60;
        let sure = 0, maybe = 0;
        for (const c of PEOPLE) {
            const q = c.segs.find((s) => mod(t - s.t0) < s.t1 - s.t0);
            if (!q || (q.tr && mod(t - q.t0) >= q.tr.tb - q.t0 && mod(t - q.t0) <= q.tr.ot - q.t0)) maybe++;
            else sure += platAt(!q.a ? q.s.x : q.tr && mod(t - q.t0) > q.tr.ot - q.t0 ? q.b.x : q.a.x) === d.p;
        }
        most = Math.max(most, sure); least = Math.min(least, sure);
        if (a.n[k] < sure || a.n[k] > sure + maybe) wrong.push(`${clockText(t)}: ${a.n[k]}, seen ${sure} to ${sure + maybe}`);
    }
    ok(`${name}: the air counts everybody who is there`, !wrong.length && most > least + 100, wrong.length ? wrong.slice(0, 4) : `${least} to ${most}`);
    const breath = a.n.reduce((s, n) => s + n * GASP, 0), freed = a.tank.ev.reduce((s, [, n]) => s + Math.max(0, n), 0);
    ok(`${name}: the plant frees as much as is breathed`, breath === freed && [a.air, a.out, a.tank].every((q) => q.net === 0), [breath, freed]);
}
