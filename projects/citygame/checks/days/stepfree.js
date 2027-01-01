// The code for getting about on wheels. From the trains there is a way without a step to every street, deck, public place and
// service level, by floors that are level, slopes no steeper than 1:12 and lifts; and no deck or bridge is steeper than that.
const p = +values.part, LIMIT = 1 / 12; buildNet(p);
const N = NET[p], lifts = N.map(() => []), gate = [[0, 1], [1, 0], [0, -1], [-1, 0]];
for (const d of [...UNDER, ...SITES]) if (d.p === p) for (const h of d.hoists || []) {
  const [a, b] = gate[h.side], [x, z] = underW(d, h.u + a * 1.6, h.z + b * 1.6), stops = h.y.map(y => N.filter(n => Math.abs(n.y - y) < .5 && Math.hypot(n.x - x, n.z - z) < 17).sort((s, t) => Math.hypot(s.x - x, s.z - z) - Math.hypot(t.x - x, t.z - z))[0]);
  ok(`${PLAT[p].name}: the ${h.name} lift lets people out onto a way at every stop`, stops.every(Boolean), stops.map((n, i) => n ? 1 : `none at ${h.y[i]}`).join(' ')); const S = stops.filter(Boolean); for (const s of S) for (const t of S) if (s !== t) lifts[s.i].push(t.i);
}
const seen = new Uint8Array(N.length), Q = [N.findIndex(n => n.k === 'platform')]; seen[Q[0]] = 1;
while (Q.length) { const i = Q.pop(), a = N[i], go = j => { if (!seen[j]) { seen[j] = 1; if (!N[j].leaf) Q.push(j); } }; for (const e of a.e) { const b = N[e.to]; if (Math.abs(a.y - b.y) < .3 || a.k === 'core' || b.k === 'core') go(e.to); } lifts[i].forEach(go); }
const scaffold = new Set(REFITS.flatMap(s => s.p === p ? Object.values(s.net) : [])); // stairs only, and nobody but those who work on it goes there
const cut = N.filter((n, i) => N.on[i] && !seen[i] && !scaffold.has(n)), by = new Map(); for (const n of cut) { const k = `${n.k} at ${Math.round(n.y)} m`, q = by.get(k) || [0, n]; q[0]++; by.set(k, q); }
ok(`${PLAT[p].name}: every place can be reached without a step`, N.length > 100 && !cut.length, `${N.length - cut.length} of ${N.length}; ${[...by].map(([k, [m, n]]) => `${m} x ${k} near ${n.x.toFixed(0)},${n.z.toFixed(0)}`).join('; ')}`);
// slopes: decks by their own grid, bridges along their middle
LEVELS[p].forEach((f, l) => { if (!RISE.at[p][l]) return; let steep = 0, where = '', cells = 0, lo = 9, hi = 0; const see = (x, z, u, w, d) => { const h = riseOf(p, x, z, l), s = Math.abs(riseOf(p, u, w, l) - h) / d; cells++; lo = Math.min(lo, h); hi = Math.max(hi, h); if (s > steep) { steep = s; where = `${x.toFixed(1)},${z.toFixed(1)}`; } };
  for (const u of UPS) if (u.p === p && u.f === f) for (let k = 0; k < u.nz; k++) for (let i = 0; i < u.nx; i++) { const x = u.x0 + i * u.g, z = u.z0 + k * u.g; if (inUp(u, x, z)) for (const [a, b] of [[.8, 0], [0, .8]]) if (inUp(u, x + a, z + b)) see(x, z, x + a, z + b, .8); }
  for (const q of BRIDGES) if (q.p === p && q.A.f === f) { const L = Math.hypot(q.Z.x - q.A.x, q.Z.z - q.A.z), at9 = t => [lerp(q.A.x, q.Z.x, t / L), lerp(q.A.z, q.Z.z, t / L)]; for (let t = 0; t + .5 <= L; t += .5) see(...at9(t), ...at9(t + .5), .5); }
  ok(`${PLAT[p].name}, level ${f}: no way is steeper than 1:12`, cells > 0 && steep <= LIMIT + .002, `1:${(1 / Math.max(steep, 1e-3)).toFixed(1)} at ${where}; heights from ${lo.toFixed(1)} to ${hi.toFixed(1)} m more`); });
