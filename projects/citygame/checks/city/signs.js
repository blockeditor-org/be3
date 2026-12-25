// A walker who follows nothing but the signs, from every door to every tower.
for (const w of GUIDE.flat()) {
  const S = w.starts(), near = i => w.posts.some(q => Math.hypot(q.x - w.N[i].x, q.z - w.N[i].z) < 9 && w.sees(w.N[i], q)); let trips = 0, lost = 0, turns = 0, bare = 0; const ex = [];
  for (const [i, f] of S) for (const t of [...w.T, "Station"]) if (t !== f && w.tab.get(t).d[i] < 1e8) { trips++; const r = w.walk(i, t, (k, first) => { if (first) return; turns++; if (!near(k)) bare++; }); if (r < 0) { lost++; if (ex.length < 4) ex.push((f.name || f) + " > " + (t.name || t)); } }
  const where = PLAT[w.p].name + " " + (w.u ? w.u.name : "street"), signed = turns ? 1 - bare / turns : 1; ok(where + ": nobody walks in circles", !lost, `${trips} trips ${ex}`); if (turns > 100) ok(where + ": bends have a sign near", signed > .85, (signed * 100).toFixed(1) + " %");
}
for (const p of PS) for (const d of DIST[p]) ok(d.name + " has a landmark and a map", !!d.mark && SCREENS.some(s => ["map", "slab"].includes(s.k) && distAt(platAt(s.x), s.x, s.z) === d));
// Somebody who reads one sign after another, on every level, over every door and beside every lift, gets from anywhere to every
// address, and to the trains to every other platform.
for (const p of PS) {
    const net = SIGNNET[p];
    // the shortest ways there are, with no regard to signs
    const keep = net.tab, best = new Map();
    net.tab = new Map();
    for (const t of net.T) {
        const any = {};
        net.lay(any, net.at.flatMap((q, i) => (q.b === t ? [i] : [])));
        best.set(t, net.tab.get(any).d);
    }
    net.tab = keep;
    const lost = [], astray = [], over = [];
    let trips = 0;
    const go = (from, t) => {
        let i = from, l = 0, hops = 0;
        for (;;) {
            const q = net.at[i];
            if (q.b && q.b === t) return l;
            const read = net.aim(i, t), e = net.tab.get(read).e[i];
            if (!e || ++hops > 3000) return -1;
            // inside a tower one goes by its boards: they have to name this very step
            if (q.b && e.ride === undefined && hops < 400 && !net.out(q.b, q.f, read)?.o) return -1;
            l += e.l;
            if (net.at[e.z].trains) {
                const w = q.w, y = w?.u ? w.u.h : 0;
                const there = q.b ? e.o.to === "Trains" : y ? GATES[p].some((g) => g.used && Math.abs(g.f * FH - y) < 0.1 && Math.hypot(g.x - e.q[0], g.z - e.q[1]) < 2) : !through(p);
                if (!there) astray.push(i);
                return l;
            }
            i = e.z;
        }
    };
    const heads = net.at.map((q, i) => i).filter((i) => !net.at[i].trains && (net.at[i].w ? i % 3 === 0 : true));
    for (const i of heads)
        for (const t of [...net.T, "Station"]) {
            const d = net.tab.get(t).d[i], q = net.at[i];
            if (d > 1e8) {
                if (net.tab.get("Station").d[i] < 1e8) lost.push(`${t.name || t} from ${q.b ? adr(q.b) + " " + q.f : (q.w.u?.name || "street")}`);
                continue;
            }
            trips++;
            const l = go(i, t);
            if (l < 0) lost.push(`${t.name || t} from ${q.b ? adr(q.b) + " " + q.f : (q.w.u?.name || "street") + " " + q.i}`);
            else if (best.has(t) && best.get(t)[i] > 20) over.push(l / best.get(t)[i]);
        }
    over.sort((a, b) => a - b);
    ok(`${PLAT[p].name}: the signs lead from everywhere to every address`, trips > 5000 && !lost.length, `${trips} trips, ${lost.length} lost ${lost.slice(0, 5).join("; ")}`);
    ok(`${PLAT[p].name}: the signs to the station lead to the trains`, !astray.length, astray.length);
    ok(`${PLAT[p].name}: going by districts is not much of a detour`, over[(over.length * 0.95) | 0] < 1.45, `half under ${over[over.length >> 1].toFixed(2)}, nineteen in twenty under ${over[(over.length * 0.95) | 0].toFixed(2)}`);
    // what is written: every sign names every place, unless one stands in front of it already
    const short = [], sizes = [];
    let count = 0;
    for (const w of net.W)
        for (const { i } of w.posts) {
            count++;
            const L = w.ways(i), said = L.flatMap((q) => q.chips.map((c) => c[0])), W = net.wants(w.from + i);
            sizes.push(said.length);
            for (const t of W) {
                const d = net.tab.get(t).d[w.from + i], name = t === "Station" ? "Station" : (t.dist || t).name;
                if (d > 1e8 || w.dir(i, t) === null) { if (d > 16) short.push(`${t.name || t} at ${w.u?.name || "street"} ${i}`); continue; }
                if (!said.some((s) => s.includes(name))) short.push(`${name} at ${w.u?.name || "street"} ${i}`);
            }
        }
    sizes.sort((a, b) => a - b);
    ok(`${PLAT[p].name}: every sign names every place`, count > 50 && !short.length, `${count} signs, ${sizes[sizes.length >> 1]} names on most, at most ${sizes.at(-1)}, missing ${short.length} ${short.slice(0, 6).join("; ")}`);
}
for (const p of PS) { const n = SCREENS.filter(s => s.k === "books" && platAt(s.x) === p).length; ok(`the city's books are up on a wall of ${PLAT[p].name}`, n > 0, n); }
