// A walker who follows nothing but the signs, from every door to every tower.
for (const w of GUIDE.flat()) {
  const S = w.starts(), near = i => w.posts.some(q => Math.hypot(q.x - w.N[i].x, q.z - w.N[i].z) < 9 && w.sees(w.N[i], q)); let trips = 0, lost = 0, turns = 0, bare = 0; const ex = [];
  for (const [i, f] of S) for (const t of [...w.T, "Station"]) if (t !== f && w.tab.has(t)) { trips++; const r = w.walk(i, t, (k, first) => { if (first) return; turns++; if (!near(k)) bare++; }); if (r < 0) { lost++; if (ex.length < 4) ex.push((f.name || f) + " > " + (t.name || t)); } }
  const where = PLAT[w.p].name + " " + (w.u ? w.u.name : "street"), signed = turns ? 1 - bare / turns : 1; ok(where + ": nobody walks in circles", !lost, `${trips} trips ${ex}`); if (turns > 100) ok(where + ": bends have a sign near", signed > .85, (signed * 100).toFixed(1) + " %");
}
for (const p of PS) for (const d of DIST[p]) ok(d.name + " has a landmark and a map", !!d.mark && SCREENS.some(s => ["map", "slab"].includes(s.k) && distAt(platAt(s.x), s.x, s.z) === d));
// The station: from every spot of every level the signs lead to the trains themselves, over stairs and by lifts if need be.
for (const W of GUIDE.filter(Boolean)) {
    const lost = [], mute = W.filter((w) => !w.tab.has("Station")).map((w) => w.u ? w.u.name : "street");
    let trips = 0;
    for (const w of W) w.N.forEach((n, i) => {
        let v = w, k = i, hops = 0, to = null;
        if (!v.tab.has("Station") || v.tab.get("Station").d[k] > 1e8) return; // a corner that nothing leads to
        trips++;
        while (hops++ < 6) { to = v.exit(k, "Station"); if (!to || !to[3]) break; v = to[3]; k = v.near(...to[4]); }
        const p = w.p, y = v.u ? v.u.h : 0, there = to && !to[3] && (y ? GATES[p].some((g) => g.used && Math.abs(g.f * FH - y) < 0.1 && Math.hypot(g.x - to[0][0], g.z - to[0][1]) < 2) : !through(p));
        if (!there) lost.push(`${w.u ? w.u.name : "street"} ${n.x.toFixed(0)},${n.z.toFixed(0)}`);
    });
    ok(`${PLAT[W[0].p].name}: the signs to the station lead to the trains`, trips > 300 && !lost.length && !mute.length, `${trips} spots, ${lost.length} astray ${lost.slice(0, 4)} without a sign: ${mute}`);
}
for (const p of PS) { const n = SCREENS.filter(s => s.k === "books" && platAt(s.x) === p).length; ok(`the city's books are up on a wall of ${PLAT[p].name}`, n > 0, n); }
