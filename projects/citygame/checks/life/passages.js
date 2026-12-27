// The passages under the terraces (the places of city/sites.js that are `dug`) are worth walking through: from many a place to
// another the way through them is a good deal shorter than the way round, and residents take it on their way elsewhere.
census(); for (const p of PS) buildNet(p); seatSlots(); populate();
/** Metres from node i to every other; with `shut`, not through the nodes in it. */
const far9 = (N, i, shut) => { const d = new Float64Array(N.length).fill(1e9), Q = [[0, i]]; d[i] = 0; while (Q.length) { let b = 0; for (let k = 1; k < Q.length; k++) if (Q[k][0] < Q[b][0]) b = k; const [k, v] = Q.splice(b, 1)[0]; if (k > d[v] || N[v].leaf && v !== i) continue; for (const e of N[v].e) if (!shut?.has(e.to) && k + e.l < d[e.to] - 1e-6) Q.push([d[e.to] = k + e.l, e.to]); } return d; };
for (const s of SITES) if (s.dug && s.y0 > 0) { // what hangs under a platform is somewhere to go to, not a way through
  const N = NET[s.p], own = new Set(Object.values(s.net).map(n => n.i)), lanes = N.filter(n => n.k === 'lane' && N.on[n.i] && !own.has(n.i)), some = lanes.filter((_, i) => i % 9 === 0); let pairs = 0, best = [1, ''];
  for (const a of some) { const u = far9(N, a.i), v = far9(N, a.i, own); for (const b of lanes) if (v[b.i] > u[b.i] * 1.2 && v[b.i] > u[b.i] + 10) { pairs++; const q = v[b.i] / u[b.i]; if (q > best[0]) best = [q, `${u[b.i] | 0} m instead of ${v[b.i] > 1e8 ? 'no way' : (v[b.i] | 0) + ' m'}, ${[a, b].map(n => toL(s.F, n.x, n.z).map(q => q.toFixed(0)).join())}`]; } }
  let through = 0; const who = new Set(); for (const c of PEOPLE) for (const { a, b } of c.segs) { if (!a || !b || a.pl.p !== s.p || b.pl.p !== s.p || a.pl.site === s || b.pl.site === s || a.n < 0 || b.n < 0) continue; const w = wayNodes(s.p, a.n, b.n); if (w && w.filter(n => own.has(n)).length > 3) { through++; who.add(c); } }
  console.log(`${s.name}: ${pairs} of ${some.length * lanes.length} pairs of corners are 20% nearer through it; the best ${best[1]}; ${who.size} residents walk through it ${through} times`);
  ok(`${s.name}: it is a short cut`, pairs > 0, pairs); ok(`${s.name}: people walk through it to somewhere else`, through > 0, through);
}
