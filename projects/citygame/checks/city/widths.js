// The width code. Every public way outdoors is at least 1.5 m wide and 2.3 m high between whatever stands beside and over it,
// and may pinch to 0.9 m for no more than a metre. The plan of what stands there (a quarter-metre grid) finds the tight places
// along the ways people walk; those are measured against the walls and things themselves.
const WIDE = 1.5, PINCH = .9, SHORT = 1, HIGH = 2.3, REACH = 2, STEP = .05;
const cells = new Map(), key = (x, z) => Math.floor(x / 4) * 4096 + Math.floor(z / 4);
for (const b of STAT) { const w = b.w ??= worldBox(b); for (let i = Math.floor(w[0] / 4); i <= Math.floor(w[3] / 4); i++) for (let k = Math.floor(w[2] / 4); k <= Math.floor(w[5] / 4); k++) { const c = i * 4096 + k; cells.has(c) ? cells.get(c).push(b) : cells.set(c, [b]); } }
const blocked = (x, y, z) => (cells.get(key(x, z)) || []).some(b => { if (b[4] < y + .3 || b[1] > y + HIGH) return false; const F = b[6], [u, v] = F && F !== F_WORLD ? toL(F, x, z) : [x, z]; return u > b[0] && u < b[3] && v > b[2] && v < b[5]; });
/** The widest gap across the way at a point of it: people keep to the free side, so it need not lie round the point itself. */
const width = (x, y, z, nx, nz, floor) => { let best = 0, run = 0; for (let t = -REACH; t <= REACH; t += STEP) { const X = x + nx * t, Z = z + nz * t; run = floor(X, Z) && !blocked(X, y, Z) ? run + STEP : 0; best = Math.max(best, run); } return best; };
let all = 0;
for (const g of GRIDS) {
  const D = g.edt(SOLID | TALL_ | AIR), floor = (x, z) => { const c = g.at(x, z); return c >= 0 && g.H[c] === g.H[c]; }, N = g.u ? g.u.nav : NAV[g.p].filter(n => !n.up), bad = []; let metres = 0, least = 9;
  for (const a of N) for (const b of a.e) {
    if (a.st && b.st || a.y !== b.y || a.x > b.x || a.x === b.x && a.z > b.z) continue; const L = Math.hypot(b.x - a.x, b.z - a.z), nx = (b.z - a.z) / L, nz = -(b.x - a.x) / L; let run = 0, worst = 9, at = 0; metres += L; let far = 0;
    for (let t = 0; t <= L; t += .1) { const x = lerp(a.x, b.x, t / L), z = lerp(a.z, b.z, t / L), c = g.at(x, z); if (c >= 0 && D[c] > WIDE) { run = 0; worst = 9; continue; } const w = width(x, a.y, z, nx, nz, floor); least = Math.min(least, w); if (w < WIDE - STEP) { run += .1; worst = Math.min(worst, w); if (worst < PINCH - STEP || run > SHORT) { far = 1; at = [x, z]; break; } } else { run = 0; worst = 9; } }
    if (far) bad.push(`${at.map(v => v.toFixed(1))} ${worst.toFixed(2)} m`);
  }
  all += metres; ok(`${g.u ? g.u.name : PLAT[g.p].name + ' streets'}: every way is wide enough`, metres > 0 && !bad.length, `${metres | 0} m, ${least < 9 ? 'narrowest ' + least.toFixed(2) + ' m' : 'nothing tight'}, ${bad.length} too narrow ${bad.slice(0, 5).join('; ')}`);
}
