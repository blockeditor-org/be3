// A walker who follows nothing but the signs, from every door to every tower.
for (const w of [...GUIDE[0], ...GUIDE[1]]) {
  const S = w.starts(), near = i => w.posts.some(q => Math.hypot(q.x - w.N[i].x, q.z - w.N[i].z) < 9 && w.sees(w.N[i], q)); let trips = 0, lost = 0, turns = 0, bare = 0; const ex = [];
  for (const [i, f] of S) for (const t of w.T) if (t !== f && w.tab.has(t)) { trips++; const r = w.walk(i, t, (k, first) => { if (first) return; turns++; if (!near(k)) bare++; }); if (r < 0) { lost++; if (ex.length < 4) ex.push((f.name || f) + " > " + t.name); } }
  const where = PLAT[w.p].name + " " + (w.u ? w.u.name : "street"), signed = turns ? 1 - bare / turns : 1; ok(where + ": nobody walks in circles", !lost, `${trips} trips ${ex}`); if (turns > 100) ok(where + ": bends have a sign near", signed > .85, (signed * 100).toFixed(1) + " %");
}
for (const p of [0, 1]) for (const d of DIST[p]) ok(d.name + " has a landmark and a map", !!d.mark && SCREENS.some(s => s.k === "map" && distAt(s.x > 0 ? 1 : 0, s.x, s.z) === d));
