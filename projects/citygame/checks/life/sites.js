// The public places of city/sites.js: people come to every one of them, every spot in it can be reached, somebody stands behind
// every counter, and one can get from each gate to any other without leaving the place, on foot or in its lifts.
census(); for (const p of PS) buildNet(p); seatSlots(); populate();
for (const s of SITES) if (!s.back) {
  const slots = PLACES.filter(q => q.p === s.p).flatMap(q => q.slots).filter(q => q.pl.out && siteAt(q) === s), lost = slots.filter(q => q.n < 0), acts = {};
  for (const c of PEOPLE) for (const q of c.segs) if (!q.a && q.s.pl.out && siteAt(q.s) === s) acts[q.act] = (acts[q.act] || 0) + 1;
  ok(`${s.name}: everything in it can be reached`, slots.length > 5 && !lost.length, `${slots.length} spots; ${lost.slice(0, 5).map(q => `${q.k} ${q.x.toFixed(1)},${q.y.toFixed(1)},${q.z.toFixed(1)}`)}`);
  ok(`${s.name}: people come`, Object.values(acts).reduce((a, b) => a + b, 0) > slots.length, acts);
  for (const o of OUTS) if (siteAt(o.staff) === s && o.staff.pl.out) ok(`${s.name}: ${o.shop || 'fruit'} has a keeper`, o.crew.length > 0);
  const N = NET[s.p], at = g => (s.net ? Object.values(s.net) : N.near(g[0], g[1], 4)).filter(n => Math.abs(n.y - g[2]) < .3 && Math.hypot(n.x - g[0], n.z - g[1]) < 4).sort((a, b) => Math.hypot(a.x - g[0], a.z - g[1]) - Math.hypot(b.x - g[0], b.z - g[1])), inside = n => s.net ? n.k === 'site' : s.gates.some(g => Math.abs(n.y - g[2]) < .3 && Math.hypot(n.x - g[0], n.z - g[1]) < 4) || inPoly(s.ground, n.x, n.z) && n.y < s.y1 && n.y > s.y0 - .5;
  const from = at(s.gates[0]), been = new Set(from), Q = [...from]; while (Q.length) for (const l of Q.pop().e) { const n = N[l.to]; if (!been.has(n) && inside(n)) { been.add(n); Q.push(n); } if (!Q.length) for (const h of s.hoists || []) { const [x, z] = toW(s.F, h.u, h.z), S9 = Object.values(s.net || {}).filter(n => Math.hypot(n.x - x, n.z - z) < 4 && h.y.some(y => Math.abs(n.y - y) < .3)); if (S9.some(n => been.has(n))) for (const n of S9) if (!been.has(n)) { been.add(n); Q.push(n); } } }
  ok(`${s.name}: every gate leads to every other`, s.gates.every(g => at(g).some(n => been.has(n))), s.gates.map(g => at(g).some(n => been.has(n))));
  // the width code (checks/city/widths.js), for the ways that are on no street plan
  if (!s.net) continue; const blocked = (x, y, z) => s.cols.some(b => { if (b[4] < y + .3 || b[1] > y + 2.25) return false; const [u, v] = toL(b[6], x, z); return u > b[0] && u < b[3] && v > b[2] && v < b[5]; }), bad = []; let least = 9, metres = 0;
  for (const a of Object.values(s.net)) for (const l of a.e) { const b = N[l.to]; if (b.k !== 'site' || b.i < a.i) continue; const P = l.pts || [[a.x, a.y, a.z], [b.x, b.y, b.z]]; for (let i = 1; i < P.length; i++) { const [x0, y0, z0] = P[i - 1], [x1, y1, z1] = P[i], L = Math.hypot(x1 - x0, z1 - z0), nx = (z1 - z0) / L, nz = (x0 - x1) / L; let run = 0; metres += L; if (L < .1) continue;
    for (let t = 0; t <= L; t += .1) { const x = lerp(x0, x1, t / L), y = lerp(y0, y1, t / L) + (y0 === y1 ? 0 : .15), z = lerp(z0, z1, t / L); let w = 0, free = 0; for (let q = -2; q <= 2; q += .05) { free = blocked(x + nx * q, y, z + nz * q) ? 0 : free + .05; w = Math.max(w, free); } least = Math.min(least, w); run = w < 1.45 ? run + .1 : 0; if (w < .85 || run > 1) { const [u, v] = toL(s.F, x, z); bad.push(`${u.toFixed(1)},${y.toFixed(1)},${v.toFixed(1)} ${w.toFixed(2)} m`); break; } } } }
  ok(`${s.name}: every way is wide enough`, !bad.length, `${metres | 0} m, narrowest ${least.toFixed(2)} m, ${bad.length} too narrow ${bad.slice(0, 6).join('; ')}`);
}
