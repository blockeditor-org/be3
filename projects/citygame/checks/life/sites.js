// The public places of city/sites.js: people come to every one of them, every spot in it can be reached, somebody stands behind
// every counter, and one can walk in at each gate and out at any other without leaving the place.
census(); for (const p of PS) buildNet(p); seatSlots(); populate();
for (const s of SITES) {
  const slots = PLACES.filter(q => q.p === s.p).flatMap(q => q.slots).filter(q => q.pl.out && siteAt(q) === s), lost = slots.filter(q => q.n < 0), acts = {};
  for (const c of PEOPLE) for (const q of c.segs) if (!q.a && q.s.pl.out && siteAt(q.s) === s) acts[q.act] = (acts[q.act] || 0) + 1;
  ok(`${s.name}: everything in it can be reached`, slots.length > 5 && !lost.length, `${slots.length} spots; ${lost.slice(0, 5).map(q => `${q.k} ${q.x.toFixed(1)},${q.y.toFixed(1)},${q.z.toFixed(1)}`)}`);
  ok(`${s.name}: people come`, Object.values(acts).reduce((a, b) => a + b, 0) > slots.length, acts);
  for (const o of OUTS) if (siteAt(o.staff) === s && o.staff.pl.out) ok(`${s.name}: ${o.shop || 'fruit'} has a keeper`, o.crew.length > 0);
  const N = NET[s.p], at = g => N.near(g[0], g[1], 4).filter(n => Math.abs(n.y - g[2]) < .3).sort((a, b) => Math.hypot(a.x - g[0], a.z - g[1]) - Math.hypot(b.x - g[0], b.z - g[1])), inside = n => s.gates.some(g => Math.abs(n.y - g[2]) < .3 && Math.hypot(n.x - g[0], n.z - g[1]) < 4) || inPoly(s.ground, n.x, n.z) && n.y < s.y1 && n.y > s.y0 - .5;
  const from = at(s.gates[0]), been = new Set(from), Q = [...from]; while (Q.length) for (const l of Q.pop().e) { const n = N[l.to]; if (!been.has(n) && inside(n)) { been.add(n); Q.push(n); } }
  ok(`${s.name}: every gate leads to every other`, s.gates.every(g => at(g).some(n => been.has(n))), s.gates.map(g => at(g).some(n => been.has(n))));
}
