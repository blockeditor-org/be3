// The way shown to a player who asks for it: it is found from anywhere to anywhere, and whoever does what it says gets there.
const PART = +(values.part ?? 0), r = rng(90 + PART);
Math.random = rng(190 + PART); // parcels are given out by it: a walk that fails has to fail again
newJob(true);
const pick = (L) => L[Math.floor(r() * L.length)];
const starts = () => {
    const p = pick(PS), k = r();
    if (k < 0.5) { const n = pick(NET[p].filter((n) => n.k === "lane" && NET[p].on[n.i])); return [n.x, n.y, n.z, "a street"]; }
    const b = pick(B.filter((b) => b.p === p)), f = b.lo + Math.floor(r() * (b.hi - b.lo)), [x, z] = toW(b.F, LX, LZ - 0.6);
    return [x, f * FH, z, adr(b) + " floor " + f, b];
};
const aim = (k) => { guide.pin = null; guide.home = false; if (k < 0.5) guide.pin = pick(B); else if (k < 0.65) guide.home = !!HOME; else newJob(); };
if (PART === 0) {
    const none = [], torn = [], off = [], late = []; let n = 0;
    for (let i = 0; i < 400; i++) {
        const [x, y, z, name, b] = starts(); aim(r()); P.x = x; P.y = y + 0.05; P.z = z; P.in = b || null; P.house = P.train = null; lift.riding = false; if (arrived()) continue; n++;
        const t = performance.now(), R = findRoute(), g = goalNow(), what = `${name} to ${g.name}`; if (performance.now() - t > 60) late.push(what); if (!R) { none.push(what); continue; }
        for (const l of R.L) if (l.k === "walk") for (let i = 1; i < l.P.length; i++) { const a = l.P[i - 1], c = l.P[i]; if (Math.abs(a[1] - c[1]) > 0.5 && Math.hypot(a[0] - c[0], a[2] - c[2]) < 0.6 * Math.abs(a[1] - c[1])) torn.push(`${what}: ${a.map((v) => v.toFixed(1))} to ${c.map((v) => v.toFixed(1))}`); }
        const first = R.L.find((l) => l.k === "walk")?.P[0], last = R.L.at(-1).P?.at(-1); if (!first || Math.hypot(first[0] - x, first[2] - z) > 3) off.push(what + " start");
        if (g.pt ? !last || Math.hypot(last[0] - g.pt[0], last[2] - g.pt[2]) > 1 || Math.abs(last[1] - g.pt[1]) > 0.3 : g.k === "tower" && (!last || Math.hypot(last[0] - g.b.x, last[2] - g.b.z) > g.b.rad)) off.push(what + " end");
    }
    ok("there is a way from everywhere to everywhere", n > 300 && !none.length, `${n} ways, none for ${none.slice(0, 6).join("; ")}`);
    ok("it never leaps from one height to another", !torn.length, `${torn.length} ${torn.slice(0, 4).join("; ")}`);
    ok("it begins where one stands and ends at the goal", !off.length, `${off.length} ${off.slice(0, 6).join("; ")}`);
    ok("it is worked out quickly once a goal is known", late.length < n * 0.35, `${late.length} of ${n} took over 60 ms`);
}
// Somebody who only ever does what the way says next.
const follow = (max) => {
    let still = 0, sx = 0, sz = 0, sy = 0; const done = game.done;
    for (let k = 0; k < max; k++) {
        stepRoute(1 / 60); if (!guide.on || game.done > done) return true; const l = guide.R?.L[0], keys9 = {};
        if (l?.k === "walk") {
            let q = l.P[l.P.length - 1], s = 0; for (let i = 0; i < l.P.length; i++) { const d = Math.hypot(l.P[i][0] - P.x, l.P[i][2] - P.z); s = i ? s + Math.hypot(l.P[i][0] - l.P[i - 1][0], l.P[i][2] - l.P[i - 1][2]) : 0; if (d > 0.45 && s > 0.45) { q = l.P[i]; break; } }
            const dx = q[0] - P.x, dz = q[2] - P.z, end = Math.hypot(l.P.at(-1)[0] - P.x, l.P.at(-1)[2] - P.z), n = guide.R.L[1];
            if (n?.k === "lift" && end < 1.6) { const [x, z] = toW(n.b.F, LX + (lift.b === n.b ? ride2.b.dx : 0), lift.open > 0.9 && !lift.moving && lift.f === n.f0 ? 2.6 : 0.4); P.yaw = Math.atan2(-(x - P.x), -(z - P.z)); if (Math.hypot(x - P.x, z - P.z) > 0.25) keys9.KeyW = 1; }
            else if (n?.k === "train" && end < 2.2) { const t = trains.find((t) => t.w === n.w && t.s?.at === platAt(P.x) && t.open > 0.9 && !t.s.last); P.yaw = n.w > 0 ? 0 : Math.PI; if (t) { const door = T_DOORS.reduce((m, d) => Math.abs(t.x + d - P.x) < Math.abs(t.x + m - P.x) ? d : m), dx = t.x + door - P.x; P.yaw = Math.abs(dx) > 0.35 ? Math.atan2(-dx, 0) : P.yaw; keys9.KeyW = 1; } }
            else { P.yaw = Math.atan2(-dx, -dz); keys9.KeyW = 1; }
            if (atDoor) openDoor();
        } else if (l?.k === "lift" && lift.riding) { const [x, z] = toW(l.b.F, LX + ride2.b.dx, 2.6); if (Math.hypot(x - P.x, z - P.z) > 0.4) { P.yaw = Math.atan2(-(x - P.x), -(z - P.z)); keys9.KeyW = 1; } if (!ride2.want.has(l.f1)) press(l.f1); if (!lift.moving && lift.f === l.f1) guide.due = 0; }
        else if (l?.k === "train" && P.train) { const s = P.train.s; if (s.at === l.to && P.train.open > 0.9) { P.yaw = P.train.w > 0 ? Math.PI : 0; keys9.KeyW = 1; } }
        H.keys(keys9); frame(1 / 60); if (Math.hypot(P.x - sx, P.z - sz, P.y - sy) > 0.5) { still = 0; sx = P.x; sz = P.z; sy = P.y; } else if (++still > 60 * 100) return false;
    }
    return false;
};
if (PART > 0) {
    const bad = []; let n = 0;
    for (let i = 0; i < 4; i++) {
        const p = PS[(i + PART) % PS.length], s = pick(NET[p].filter((n) => n.k === "lane" && NET[p].on[n.i])); do aim([0.1, 0.9, 0.2, 0.6][i]); while (goalNow().p !== (i % 4 === 3 ? pick(PS) : p) && r() < 0.98);
        H.put(s.x, s.y, s.z); if (arrived()) continue; guide.on = false; toggleGuide(); n++; const what = `${[s.x, s.y, s.z].map(Math.round)} to ${goalNow().name}`;
        const t0 = performance.now(), c0 = game.time; const there = follow(60 * 420); console.log(what, there, Math.round(game.time - c0) + ' s of play', Math.round((performance.now() - t0) / 1000) + ' s'); if (!there) bad.push(`${what}: stuck at ${[P.x, P.y, P.z].map((v) => v.toFixed(1))} before ${guide.R?.L.map((l) => l.k + (l.b ? " " + adr(l.b) + " " + l.f0 + ">" + l.f1 : l.to ?? "")).join(", ")}`); guide.on = false;
    }
    if (PART === 1) { // to a door beside the lifts, where the way goes close by the corner of a wall
        const b = B.find((b) => b.name === "Damper"), u = b && units(b, 4).at(-2); guide.pin = null; guide.home = false;
        if (u) { const j = { b, f: 4, u, word: "a flat", path: null }; at(0, 0, 0, u.r, () => { [j.x, j.z] = toW(b.F, wx(u.dx, 2.7), wz(u.dx, 2.7)); }); j.y = 4 * FH + 0.03; game.job = j; H.put(45, 12, 49); guide.on = false; toggleGuide(); n++; if (!follow(60 * 200)) bad.push(`past the lifts of Damper: stuck at ${[P.x, P.y, P.z].map((v) => v.toFixed(1))}`); }
    }
    ok("whoever follows it gets there", n >= 3 && !bad.length, `${n - bad.length} of ${n}  ${bad.join(" | ")}`);
}
