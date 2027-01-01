// Every escalator carries somebody who stands still on it from one end to the other, and people ride it the way it runs.
const bad = [];
for (const b of BELTS) {
    const y = b.up > 0 ? b.y0 : b.y0 + b.rise, to = b.up > 0 ? b.y0 + b.rise : b.y0;
    H.in(b.F, 0, b.up > 0 ? b.len - 0.3 : 0.3, y + (b.up > 0 ? 0.2 : 0), 15);
    let t = 0, last = P.y, jerk = 0;
    for (; t < 45 && Math.abs(P.y - to) > 0.05; t += 1 / 60) {
        const eye = camera.position.y; player(1 / 60);
        if (t > 1) jerk = Math.max(jerk, Math.abs(camera.position.y - eye));
        last = P.y;
    }
    if (Math.abs(last - to) > 0.05) bad.push(["stuck", b.p, b.F.x.toFixed(0), b.F.z.toFixed(0), +last.toFixed(2), to]);
    else if (jerk > 0.06) bad.push(["jerks", b.p, b.F.x.toFixed(0), b.F.z.toFixed(0), +jerk.toFixed(3)]);
}
ok("every escalator carries whoever stands on it", BELTS.length === 10 && !bad.length, `${BELTS.length} ${JSON.stringify(bad)}`);

const n = new Map(BELTS.map((b) => [b, 0])), wrong = [];
for (const c of PEOPLE) for (const q of c.segs) if (q.a) for (const l of legs(c, q)) {
    if (l.k !== "out") continue;
    if (!l.soft) stroll(l.base || l, c);
    for (let i = 1; i < l.P.length; i++) {
        const [a, z] = [l.P[i - 1], l.P[i]], d = z[1] - a[1];
        if (Math.abs(d) < 0.5) continue;
        const b = beltAt((a[0] + z[0]) / 2, (a[1] + z[1]) / 2, (a[2] + z[2]) / 2);
        if (!b) continue;
        n.set(b, n.get(b) + 1);
        if (Math.sign(d) !== b.up) wrong.push([c.name, b.F.x.toFixed(0), b.F.z.toFixed(0)]);
    }
}
ok("people ride every escalator, the way it runs", !wrong.length && [...n.values()].every((v) => v > 20), `${[...n.values()].join(" ")}, ${wrong.length} the wrong way ${JSON.stringify(wrong.slice(0, 5))}`);
