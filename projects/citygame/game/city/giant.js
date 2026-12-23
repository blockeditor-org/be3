// Warren: one building as large as a platform. Its blocks are towers like any other, with stairs and a lift of their own, but all
// of them stand on one grid of window bays inside one hull and under one lid. What lies between them is indoors: the ground, and
// a whole floor of streets on every level of LEVELS. The trains run right through the middle, along the nave.
// Everything here is measured in bays from the middle of the building, u along the line and v across it.
const GIANT = { p: 2, rect: [-26.5, -20.5, 26.5, 20.5], X: 26.5 * M, Z: 20.5 * M, lid: 13, courts: [] };
/** The outline of a rectangle of bays, in the same order as the walls of a tower. */
const rectP = (p, [u0, v0, u1, v1]) => [[u0, v1], [u1, v1], [u1, v0], [u0, v0]].map(([u, v]) => [PLAT[p].cx + u * M, v * M]);
/** How wide the blocks of a row are, and the gaps after them, so that both ends of the row stand against the hull. */
function giantRow(r, courts) {
  const full = GIANT.rect[2] * 2; for (;;) { const o = []; let u = 0, c = 0; for (;;) { const w = pickR(r, [5, 6, 7, 7, 8, 9, 9, 10, 11]); u += w; o.push({ w, gap: 0 }); if (u >= full) break; const court = c < courts && o.length > 1 && r() < .4, g = court ? 6 : pickR(r, [1, 1, 2, 2, 2, 3]); c += court; o[o.length - 1].gap = g; u += g; } if (u === full && c === courts) return o; }
}
/** Two rows of blocks on each side of the nave. Here and there a block reaches over the street beside it, for a few floors, until it
 * touches the next one: then the corridors of the two run on into each other. */
function planGiant() {
  const { p, rect: [U0, , , V1], courts } = GIANT, r = rng(2718), grp = []; let k = 0;
  for (const s of [-1, 1]) for (const outer of [0, 1]) {
    let u = U0; const row = giantRow(r, outer ? 1 : 2), core = s * (outer ? V1 - 2.5 : 9), away = outer ? -s : s; // the side a block can be deeper on: that of the long street between the rows
    row.forEach(({ w, gap }, i) => {
      const cu = u + Math.floor(w / 2) + .5, deep = (r() < .5 ? 1 : 0) + outer, first = !i, last = i === row.length - 1, hi = outer || first || last ? ri(r, 14, 17) : r() < .4 ? 11 : ri(r, 14, 16), base = [u - cu, away < 0 ? -2.5 - deep : -2.5, u + w - cu, away > 0 ? 2.5 + deep : 2.5], T = [[0, base]];
      if (gap && gap < 4 && w + gap < 14 && r() < .75) { const over = [...base], f = 2 * ri(r, 1, 4); over[2] += gap; T.push([f, over], [f + 2 * ri(r, 1, 2), base]); }
      if (w > 7 && hi > 11 && r() < .5) { const top = [...base]; top[first ? 2 : 0] += first ? -2 : 2; if (top[0] <= -2.5 && top[2] >= 2.5) T.push([12, top]); }
      grp.push(mkBuilding(p, PLAT[p].names[k++], cu * M, core * M, 0, { grp, hi, hat: 'none', lo: outer && r() < .6 ? -3 - (r() * 4 | 0) : 0, tiers: T.map(([f, [x0, z0, x1, z1]]) => [f, (x1 - x0) * M, (z1 - z0) * M, (x0 + x1) / 2 * M, (z0 + z1) / 2 * M]) }, r));
      u += w; if (gap > 3) { const v = outer ? [V1 - 5, V1] : [7.5, 11]; courts.push({ outer, rect: [u + 1.5, s > 0 ? v[0] : -v[1], u + gap - 1.5, s > 0 ? v[1] : -v[0]] }); } u += gap;
    });
  }
}
/** The holes in the streets of one level: the nave with the ways across it, and the courts, some of which are filled in on some levels. */
function giantVoids(f) {
  const [U0, , U1] = GIANT.rect, half = { 5: 4.5, 7: 3.5, 9: 4.5, 11: 2.5 }[f], cross = { 5: [-17, 17], 7: [-8, 21], 9: [0, -21], 11: [-13, 9] }[f], o = GIANT.courts.filter((c, i) => (i + (f >> 1)) % 3).map(c => c.rect); if (!half) return o; let u = U0; for (const c of [...cross].sort((a, b) => a - b)) { o.push([u, -half, c - 1.5, half]); u = c + 1.5; } o.push([u, -half, U1, half]); return o;
}
/** Every rectangle inside `box` that keeps clear of the holes and cannot be made any larger. */
function largest(box, holes) {
  const cut = k => [...new Set([box[k], box[k + 2], ...holes.flatMap(h => [h[k], h[k + 2]])])].filter(v => v >= box[k] && v <= box[k + 2]).sort((a, b) => a - b), U = cut(0), V = cut(1), free = q => !holes.some(h => q[0] < h[2] && q[2] > h[0] && q[1] < h[3] && q[3] > h[1]), o = [];
  for (let a = 0; a < U.length; a++) for (let b = a + 1; b < U.length; b++) for (let c = 0; c < V.length; c++) for (let d = c + 1; d < V.length; d++) if (free([U[a], V[c], U[b], V[d]]) && !(a && free([U[a - 1], V[c], U[b], V[d]])) && !(b < U.length - 1 && free([U[a], V[c], U[b + 1], V[d]])) && !(c && free([U[a], V[c - 1], U[b], V[d]])) && !(d < V.length - 1 && free([U[a], V[c], U[b], V[d + 1]]))) o.push([U[a], V[c], U[b], V[d]]); return o;
}
/** The streets above the ground: a whole floor on every level. At the height of the trains the line keeps the two sides apart. */
function giantStreets() {
  const { p, rect: [U0, , U1, V1] } = GIANT, r = rng(1213 + p); coarse(p);
  LEVELS[p].forEach((f, tier) => { const sides = f === 3 ? [1, -1] : [0], holes = giantVoids(f); for (const s of sides) { const box = s ? [U0, s > 0 ? 1.6 : -V1, U1, s > 0 ? V1 : -1.6] : GIANT.rect, gates = s ? GATES[p].filter(g => Math.sign(g.z) === s) : []; for (const g of gates) g.used = true; const name = WALKS[p][tier] + (s ? s > 0 ? ' South' : ' North' : ''); if (!finishDeck({ p, f, h: f * FH, tier, parts: largest(box, holes).map(q => ({ P: rectP(p, q) })), gates, net: 1, name }, r)) console.warn('no way round ' + name); } SKY[p].push(f); });
}

// ---------- hull and lid
/** Which block stands in a bay of the hull, or of the lid (r = -1), at floor f. */
const giantAt = (f, u, v) => B.find(b => b.p === GIANT.p && f >= b.g && f < b.hi && inPoly(footAt(b, f), PLAT[b.p].cx + u * M, v * M));
/** What is not closed by the walls of a block is closed here: kind of wall for every bay of side r, floor by floor. */
function hullBays(r) {
  const [, , U1, V1] = GIANT.rect, n = r & 1 ? V1 * 2 : U1 * 2, h = (r & 1 ? U1 : V1) - .3, c = [1, 0, -1, 0][r], s = [0, 1, 0, -1][r], o = []; for (let f = 0; f < GIANT.lid; f++) for (let i = 0; i < n; i++) { const w = -n / 2 + i + .5, u = w * c + h * s, v = h * c - w * s; let k = giantAt(f, u, v) ? '' : hsh(i >> 2, f >> 1, 61 + r) < .55 || GIANT.courts.some(q => q.outer && u > q.rect[0] - 1 && u < q.rect[2] + 1 && Math.sign(v) === Math.sign(q.rect[1] + q.rect[3])) ? 'glass' : hsh(i >> 1, f, 71 + r) < .4 ? 'port' : 'wall'; if (r & 1 && Math.abs(w) < 1.6 && (f === 2 || f === 3)) k = f === 2 ? 'sill' : ''; if (r & 1 && Math.abs(w) < 4.4 && f > 3) k = 'glass'; (o[f] ??= []).push(k); } return o;
}
/** Runs of equal neighbours: [value, from, to]. */
const runsOf = L => { const o = []; L.forEach((k, i) => { const q = o[o.length - 1]; if (q && q[0] === k) q[2] = i + 1; else o.push([k, i, i + 1]); }); return o; };
const HULLC = [0x9a5a3c, 0x7d8a86, 0x4d6b67, 0xb8a48a, 0x5b6460];
function giantHull() {
  R = 0; const { X, Z, lid } = GIANT, frame = 0x3b4644, y = lid * FH;
  for (let r = 0; r < 4; r++) at(PLAT[GIANT.p].cx, 0, 0, r, () => { const h = r & 1 ? X : Z, x0 = -(r & 1 ? Z : X); hullBays(r).forEach((L, f) => { for (const [k, a, b] of runsOf(L)) { if (!k) continue; const u = x0 + a * M, v = x0 + b * M, y0 = f * FH, c = HULLC[hsh(a >> 1, f, r) * 5 | 0];
    if (k === 'glass') { solid(u, y0, h - .1, v, y0 + FH, h + .1); box(u, y0, h - .12, v, y0 + .5, h + .14, frame, 11); for (let i = a; i <= b; i++) { const q = x0 + i * M; box(q - .06, y0 + .5, h - .1, q + .06, y0 + FH, h + .12, frame, 11); } }
    else if (k === 'sill') box(u, y0, h - .2, v, y0 + 2.2, h + .3, 0xe8553a, 11, 1);
    else if (k === 'wall') { box(u, y0, h - .15, v, y0 + FH, h + .1, c, 1, 1); for (let q = u + .7; q < v; q += 1.37) box(q - .05, y0 + .1, h + .1, q + .05, y0 + FH - .1, h + .2, frame, 11); }
    else for (let i = a; i < b; i++) { const q = x0 + (i + .5) * M; for (const [a0, b0, a1, b1] of [[-M / 2, 0, M / 2, 1.1], [-M / 2, 2.9, M / 2, FH], [-M / 2, 1.1, -.9, 2.9], [.9, 1.1, M / 2, 2.9]]) box(q + a0, y0 + b0, h - .15, q + a1, y0 + b1, h + .1, c, 1); solid(q - M / 2, y0, h - .15, q + M / 2, y0 + FH, h + .1); at(q, y0 + 2, 0, 0, () => { for (const [a0, b0, a1, b1] of [[-.9, -.9, .9, -.74], [-.9, .74, .9, .9], [-.9, -.74, -.74, .74], [.74, -.74, .9, .74]]) box(a0, b0, h - .2, a1, b1, h + .22, 0xd9a13a, 11); }); } } });
    if (r & 1) { for (const [a, b, c, d] of [[-4.6, 9.9, -4, 16.6], [4, 9.9, 4.6, 16.6], [-4.6, 16, 4.6, 16.6]]) box(a, b, h - .3, c, d, h + 1.4, 0xe8553a, 11, 1); for (const s of [-1, 1]) box(Math.min(s * 4, s * 4.3), 12.2, h + 1.4, Math.max(s * 4, s * 4.3), 16, h + 1.5, 0xffd9a0, 14); } });
  // the lid: plates between the blocks that stick out of it, and glass over the nave and the courts
  for (const [k, u0, v0, u1, v1] of lidPlates()) if (!k) box(u0 * M, y, v0 * M, u1 * M, y + .35, v1 * M, HULLC[hsh(u0, v0, 5) * 5 | 0], 1, 1); else { for (let u = u0; u <= u1; u += 2) box(u * M - .1, y - .5, v0 * M, u * M + .1, y + .1, v1 * M, frame, 11); for (let v = v0; v <= v1; v += 2) box(u0 * M, y - .25, v * M - .07, u1 * M, y + .1, v * M + .07, frame, 11); solid(u0 * M, y, v0 * M, u1 * M, y + .15, v1 * M); }
  // the keel
  const rn = rng(77); let a = X - 8, b = Z - 19, h = -4; for (let i = 0; i < 6; i++) { const d = 4 + rn() * 3; box(-a, h - d, -b, a, h, b, HULLC[i % 5], 1); box(-a - .3, h - d, -b - .3, a + .3, h - d + .35, b + .3, 0xffd9a0, 14); for (let q = -a + 3; q < a; q += 6 + rn() * 8) for (const s of [-1, 1]) box(q, h - d - rn() * 2, s * b - .6, q + 1 + rn() * 2, h, s * b + .6, HULLC[rn() * 5 | 0], 11); h -= d; a *= .78; b *= .8; }
}
/** The lid in rectangles as large as possible: [1 for glass, u0, v0, u1, v1]. */
function lidPlates() {
  const [U0, V0, U1, V1] = GIANT.rect, n = U1 - U0, m = V1 - V0, K = []; for (let j = 0; j < m; j++) for (let i = 0; i < n; i++) { const u = U0 + i + .5, v = V0 + j + .5; K.push(giantAt(GIANT.lid, u, v) ? -1 : Math.abs(v) < 4.5 || GIANT.courts.some(c => u > c.rect[0] && u < c.rect[2] && v > c.rect[1] && v < c.rect[3]) ? 1 : 0); }
  const o = []; for (let j = 0; j < m; j++) for (let i = 0; i < n; i++) { const k = K[j * n + i]; if (k < 0) continue; let a = i, b = j; while (a < n && K[j * n + a] === k) a++; for (;;) { b++; if (b >= m) break; let ok = true; for (let q = i; q < a; q++) if (K[b * n + q] !== k) ok = false; if (!ok) break; } for (let q = j; q < b; q++) for (let w = i; w < a; w++) K[q * n + w] = -1; o.push([k, U0 + i, V0 + j, U0 + a, V0 + b]); } return o;
}
/** What a building this size needs hangs under its ceilings: ducts and pipes along the long streets, wherever nothing is in their way. */
function giantPipes(mesh) {
  G = mesh; R = 0; const r = rng(4711), [U0, , U1] = GIANT.rect; for (const f of [...LEVELS[GIANT.p], GIANT.lid]) for (const s of [-1, 1]) for (const v of [6.2, 12.62, 12.84, 13.1, 13.36, 14.4]) {
    if (r() < .25) continue; const duct = r() < .3, w = duct ? .3 : .09, y = f * FH - .34 - (duct ? .2 : .1), c = duct ? 0x9aa8a4 : pickR(r, [0xc2552d, 0x1f6f6b, 0xd9a13a, 0xb8a48a]), z = s * v * M, one = (a, b) => box(a, y - (duct ? .18 : .09), z - w, b, y + (duct ? .18 : .09), z + w, c, 11), free = []; for (let u = U0 + .5; u < U1 - .5; u++) free.push(!giantAt(f - 1, u + .5, s * v) && !clash(tryOn(() => one(u * M, (u + 1) * M)), .01));
    for (const [ok, a, b] of runsOf(free)) if (ok && b - a > 3) piece(duct ? 'air duct' : 'pipe', () => { const x0 = (U0 + .5 + a) * M, x1 = (U0 + .5 + b) * M; one(x0, x1); for (let x = x0 + .3; x < x1; x += 2 * M) box(x - .04, y - (duct ? .22 : .13), z - w - .04, x + .04, f * FH - .3, z + w + .04, 0x2f3a38, 11); });
  }
}
/** The panes of hull and lid. */
function giantGlass() {
  const { X, Z, lid } = GIANT, y = lid * FH + .1; G = GLASS; R = 0; const see = 0xdff0ff;
  for (let r = 0; r < 4; r++) at(PLAT[GIANT.p].cx, 0, 0, r, () => { const h = r & 1 ? X : Z, x0 = -(r & 1 ? Z : X); hullBays(r).forEach((L, f) => { for (const [k, a, b] of runsOf(L)) if (k === 'glass') sheet([[x0 + a * M, f * FH + .5, h], [x0 + b * M, f * FH + .5, h], [x0 + b * M, f * FH + FH, h], [x0 + a * M, f * FH + FH, h]], see, 40, 1); else if (k === 'port') for (let i = a; i < b; i++) { const q = x0 + (i + .5) * M; sheet([[q - .8, f * FH + 1.2, h], [q + .8, f * FH + 1.2, h], [q + .8, f * FH + 2.8, h], [q - .8, f * FH + 2.8, h]], see, 40, 1); } }); });
  for (const [k, u0, v0, u1, v1] of lidPlates()) if (k) sheet([[u0 * M, y, v0 * M], [u0 * M, y, v1 * M], [u1 * M, y, v1 * M], [u1 * M, y, v0 * M]], see, 40, 1);
}
/** Steel portals over the platforms in place of the roof other stations have. */
function giantStation(P) {
  const y = 12, st = 0x2f4a4a; for (let i = 0; i < 11; i++) { const x = 21.07 + i * 5.7; for (const s of [-1, 1]) { box(x - .2, y, s * 12.03 - .22, x + .2, y + 8, s * 12.03 + .22, st, 11, 1); beam3(x, y + 6.2, s * 11.9, y + 8.1, s * 9.6, .22, P.acc[2]); } box(x - .2, y + 8, -12.25, x + .2, y + 8.5, 12.25, st, 11); }
  for (const s of [-1, 1]) { for (const z of [3.9, 6.2, 6.5]) box(21.07, y + 8.2, s * z - .06, 78.07, y + 8.4, s * z + .06, st, 11); for (let i = 0; i < 10; i++) box(22 + i * 5.7, y + 7.85, s * 8 - .15, 26 + i * 5.7, y + 7.98, s * 8 + .15, 0xffe0b0, 14); }
}
