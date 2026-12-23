// Down into the service level, along every way of it both ways, up and down on the lifts, out through one airlock and in through
// the other, and no way to be left outside.
const d = UNDER[+values.part], name = PLAT[d.p].name, N = d.nodes, SIDES = [[0, 1], [1, 0], [0, -1], [-1, 0]];
const go = (u, z, n = 500, near = 0.15) => H.go(F_WORLD, ...underW(d, u, z), n, near), put = (u, z, y) => { const [x, w] = underW(d, u, z); H.put(x, y, w); }, use = () => openDoor();
const wait = (f, n = 1200) => { for (let i = 0; i < n; i++) { if (f()) return true; H.step(1); } return false; }, level9 = (y) => Math.abs(P.y - y) < 0.06, seen = () => [...underL(d, P.x, P.z), P.y].map((v) => v.toFixed(2)).join(" "), yOf = (k) => N[k][2] ?? FLOOR9;
const spiral = () => Array.from({ length: SPIRAL.n / 2 }, (_, i) => spiralAt(i * 2)).map((a) => [Math.cos(a) * 11.9, Math.sin(a) * 11.9]);
for (const w of d.ways) {
    const [a, b, how] = w.split(" "), A = N[a], Z = N[b], mid = how === "*hall" ? [[8.9, -8.2]] : how === "*spiral" ? spiral() : [], there = [...mid, Z], back = [...mid.slice().reverse(), A];
    put(A[0], A[1], yOf(a));
    const one = there.every(([u, z]) => go(u, z, 1500)) && level9(yOf(b)), y1 = seen(), two = one && back.every(([u, z]) => go(u, z, 1500)) && level9(yOf(a));
    ok(`${name}: ${a} to ${b} and back`, one && two, `${y1}, ${seen()}`);
}
for (const h of d.hoists) {
    const n = SIDES[h.side], out = [h.u + n[0] * 1.5, h.z + n[1] * 1.5];
    for (const [i, k] of [[0, 1], [1, 0]]) {
        put(...out, h.y[i]); use();
        const came = wait(() => h.open[i] > 0.95), on = go(h.u, h.z); use();
        const went = wait(() => h.open[k] > 0.95), right = level9(h.y[k]), off = go(...out);
        ok(`${name}: the lift ${h.name} goes ${k ? "up" : "down"}`, came && on && went && right && off && level9(h.y[k]), seen());
    }
}
const inLock = (l) => { const [u, z] = underL(d, P.x, P.z); return !P.hull && u > l.u0 && u < l.u1 && z > l.z0 && z < l.z1 && Math.abs(P.y - l.y) < 0.1; }, mid9 = (l) => (l.box.z0 + l.box.z1) / 2;
const toRail = (l) => { put(l.u0 - 1.2, mid9(l), l.y); wait(() => l.inner > 0.95); const a = go(l.u0 + 0.9, mid9(l)); use(); const b = wait(() => l.outer > 0.95); for (let i = 0; i < 90 && !P.hull; i++) go(...l.hatch, 4, 0.05); H.keys({}); return a && b && !!P.hull; };
/** Climb with eyes on the way; k = 1 towards the far end. */
const climb = (k, n) => { let i = 0; for (; i < n && P.hull; i++) { const v = wayAt(d, P.hull.s).dir.map((q) => q * k), s = PLAT[d.p].s; P.yaw = Math.atan2(-v[0] * s, -v[2] * s); P.pitch = clamp(Math.asin(clamp(v[1], -1, 1)), -1.5, 1.5); H.keys({ KeyW: 1 }); H.step(1); } H.keys({}); return i; };
for (const [a, b] of [[0, 1], [1, 0]]) {
    const l = d.locks[a], m = d.locks[b], [u, z, r] = l.suits, hung = l.n;
    P.suit = null; put(l.u0 + 0.9, mid9(l), l.y); use(); H.step(300);
    ok(`${name}: ${l.name} stays shut without a suit`, l.outer === 0 && l.inner === 1 && !P.hull);
    put(u + Math.sin(r * HPI) * 0.8, z + Math.cos(r * HPI) * 0.8, l.y); use();
    ok(`${name}: a suit from the hook at ${l.name}`, P.suit && l.n === hung - 1, l.n);
    ok(`${name}: out through ${l.name}`, toRail(l), seen());
    let both = 0; const n = climb(a ? -1 : 1, 7000);
    ok(`${name}: and in through ${m.name}`, inLock(m), `${(n / 60).toFixed(0)} s, ${seen()}`);
    wait(() => { if (m.inner > 0 && m.outer > 0) both++; return m.inner > 0.95; });
    ok(`${name}: from there back into the air`, go(m.u0 - 1.2, mid9(m)) && !both && P.thin === 0, seen());
}
{ // press anything for four minutes outside: always on the rail or in a lock, never far from the hull, and home again after it
    P.suit = 1; toRail(d.locks[0]); P.hull.s = hullEnd(d) / 2; const r = rng(5), K = ["KeyW", "KeyS", "KeyA", "KeyD", "Space", "ShiftLeft"]; let bad = 0, far = 0, out = 0;
    for (let i = 0; i < 480; i++) { P.yaw = r() * 6.28; P.pitch = r() * 3 - 1.5; const o = {}; for (const k of K) if (r() < 0.4) o[k] = 1; H.keys(o); if (r() < 0.2) use(); H.step(30); const e = P.hull && wayAt(d, P.hull.s).at, [u, z] = underL(d, P.x, P.z); if (P.hull) out++, far = Math.max(far, P.hull.k < 1 ? 0 : Math.hypot(u - e[0], P.y + 1.62 - e[1], z - e[2])); else if (P.y > 0.5 || !underAir(P.x, P.y + 0.2, P.z)) bad++; }
    H.keys({}); H.step(60); climb(1, 9000);
    ok(`${name}: nobody floats away, whatever they press`, !bad && far > 0.5 && far < 3 && out > 60 && !P.hull, `${far.toFixed(1)} m at most, ${out / 2} s outside, ${seen()}`);
}
