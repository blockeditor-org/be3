// What takes up room, and does this still fit? Every box, beam and ball that is drawn is noted as an upright turned box in world
// space. Whatever is put up last (plants, pictures, awnings, signs, street furniture) is first tried on: drawn into nothing, and
// compared with what is there. If it meets something it moves along, or stays away.
class Space {
  constructor() { this.m = new Map(); this.d = new Float32Array(9 * 512); this.n = 0; this.stamp = new Uint32Array(512); this.t = 0; }
  cells(q, fn) { const r = Math.abs(q[3] * q[6]) + Math.abs(q[5] * q[7]), s = Math.abs(q[3] * q[7]) + Math.abs(q[5] * q[6]), x1 = Math.floor((q[0] + r) / 2), y1 = Math.floor((q[1] + q[4]) / 2), z1 = Math.floor((q[2] + s) / 2); for (let x = Math.floor((q[0] - r) / 2); x <= x1; x++) for (let y = Math.floor((q[1] - q[4]) / 2); y <= y1; y++) for (let z = Math.floor((q[2] - s) / 2); z <= z1; z++) if (fn((x + 512) * 1048576 + (y + 512) * 1024 + z + 512)) return true; return false; }
  add(q) { const i = this.n++; if (i * 9 >= this.d.length) { const o = this.d, p = this.stamp; this.d = new Float32Array(o.length * 2); this.d.set(o); this.stamp = new Uint32Array(p.length * 2); this.stamp.set(p); } this.d.set(q, i * 9); this.cells(q, k => { const a = this.m.get(k); if (a) a.push(i); else this.m.set(k, [i]); }); }
  /** Does this box go deeper than eps into anything? kind limits the search: 1 = only things of kind 1 (outer walls), -1 = everything but those, -2 = everything but panes of glass (kind 2). */
  hit(q, eps = .04, kind = 0) { const D = this.d, t = ++this.t; return this.cells(q, k => { const a = this.m.get(k); if (a) for (const i of a) { if (this.stamp[i] === t) continue; this.stamp[i] = t; const o = i * 9; if (kind === -2 ? D[o + 8] === 2 : kind && (D[o + 8] === 1) !== (kind === 1)) continue; if (q[4] + D[o + 4] - Math.abs(q[1] - D[o + 1]) > eps && meetFlat(q, D, o) > eps) return true; } return false; }); }
}
/** How deep two turned rectangles overlap, seen from above. */
function meetFlat(q, D, o) {
  const dx = D[o] - q[0], dz = D[o + 2] - q[2], c = q[6] * D[o + 6] + q[7] * D[o + 7], s = q[7] * D[o + 6] - q[6] * D[o + 7], C = Math.abs(c), Z = Math.abs(s), a = q[3], b = q[5], e = D[o + 3], f = D[o + 5];
  return Math.min(a + e * C + f * Z - Math.abs(dx * q[6] - dz * q[7]), b + e * Z + f * C - Math.abs(dx * q[7] + dz * q[6]), e + a * C + b * Z - Math.abs(dx * D[o + 6] - dz * D[o + 7]), f + a * Z + b * C - Math.abs(dx * D[o + 7] + dz * D[o + 6]));
}
let SP = null, TRYING = 0; const OUT = new Space();
/** Note a box given in the current drawing space. */
function noteBox(x0, y0, z0, x1, y1, z1, kind = 0) {
  if (!SP) return; const mx = (x0 + x1) / 2, mz = (z0 + z1) / 2, u = wx(mx, mz), v = wz(mx, mz), q = [FR.x + u * FR.c + v * FR.s, T.y + (y0 + y1) / 2, FR.z - u * FR.s + v * FR.c, (x1 - x0) / 2, (y1 - y0) / 2, (z1 - z0) / 2, FR.c * T.c - FR.s * T.s, FR.s * T.c + FR.c * T.s, kind || (!TRYING && G && G === GLASS ? 2 : 0)]; for (const s of SP) s.add(q);
}
/** Note a slanting piece as a row of short boxes along its longest side. P is in box-corner order. */
function noteHex(P) {
  if (!SP) return; let bit = 1, L = 0; for (const b of [1, 2, 4]) { const l = Math.hypot(P[b][0] - P[0][0], P[b][1] - P[0][1], P[b][2] - P[0][2]); if (l > L) { L = l; bit = b; } } const d = [0, 1, 2].map(k => Math.abs(P[bit][k] - P[0][k])).sort((a, b) => b - a), n = d[1] < .1 ? 1 : Math.min(12, Math.ceil(L / .7)), E = [0, 1, 2, 3, 4, 5, 6, 7].filter(k => !(k & bit));
  for (let i = 0; i < n; i++) { const lo = [1e9, 1e9, 1e9], hi = [-1e9, -1e9, -1e9]; for (const t of [i / n, (i + 1) / n]) for (const e of E) for (let k = 0; k < 3; k++) { const v = P[e][k] + (P[e | bit][k] - P[e][k]) * t; if (v < lo[k]) lo[k] = v; if (v > hi[k]) hi[k] = v; } noteBox(...lo, ...hi); }
}
/** A sloping sheet of three or four corners, t thick, as a patchwork. */
function noteSheet(P, t) { if (!SP) return; const Q = P.length > 3 ? P : [...P, P[2]], at4 = (u, v) => [0, 1, 2].map(k => (Q[0][k] * (1 - u) + Q[1][k] * u) * (1 - v) + (Q[3][k] * (1 - u) + Q[2][k] * u) * v), n = 8, m = 6; for (let i = 0; i < m; i++) for (let j = 0; j < n; j++) { const c = [at4(i / m, j / n), at4((i + 1) / m, j / n), at4(i / m, (j + 1) / n), at4((i + 1) / m, (j + 1) / n)], f = k => [Math.min(...c.map(p => p[k])), Math.max(...c.map(p => p[k]))], [x0, x1] = f(0), [y0, y1] = f(1), [z0, z1] = f(2); noteBox(x0, y0 - t, z0, x1, y1, z1); } }
/** Try something on: what boxes would it consist of? Leaves no trace. */
function tryOn(fn) {
  const o = [G, GLASS, DETAIL, C, SPOTS, S, SP, RN, T], n = COVER.length, st = RN.get(), q = []; TRYING++; G = GLASS = DETAIL = DRY; C = []; SPOTS = SPOTS && []; S = signSink(); SP = [{ add: b => q.push(b) }]; fn(); TRYING--; [G, GLASS, DETAIL, C, SPOTS, S, SP, RN, T] = o; COVER.length = n; RN.set(st); return q;
}
/** Outdoors: is any of this in the way of a wall, a roof, a bridge, a deck or the ground? */
function clash(Q, eps = .05) {
  for (const q of Q) { if (OUT.hit(q, eps)) return true; const p = platAt(q[0]), y0 = q[1] - q[4], y1 = q[1] + q[4]; for (const u of UPS) if (u.p === p && y1 > u.h - .3 + eps && y0 < u.h - eps && inUp(u, q[0], q[2])) return true; if (y0 < 8.1) { const g = deckH(q[0], q[2]); if (g !== null && y0 < g - eps && y1 > g - 3.9 && ground0(q[0], q[2])) return true; } } return false;
}
/** Is there something here, in the current drawing space, for a bracket to hold on to? */
const holds9 = (...b) => tryOn(() => noteBox(...b)).some(q => OUT.hit(q, .01, -2));
/** Where a bracket at the current frame reaches a wall of a tower from x = t0: [height, length]. Tries these heights in turn; glass holds nothing. */
const reach9 = (p, ys, t0, t1) => { const [x0, z0] = toW(FR, wx(t0, 0), wz(t0, 0)), by = (q, r) => q.p === p && Math.hypot(q.x - x0, q.z - z0) < r + t1, towers = B.filter(b => by(b, b.rad)), houses = HOUSES.filter(h => by(h, 13)); for (const y of ys) for (let t = t0, d; t < t1; t += Math.max(1, Math.floor(d / .02)) * .02) { /* no wall is nearer than d */ d = wallGap(p, ...toW(FR, wx(t, 0), wz(t, 0)), T.y + y, towers, houses); if (d >= 0) continue; for (let k = 0; k < 9; k++) if (wallGap(p, ...toW(FR, wx(t - .002, 0), wz(t - .002, 0)), T.y + y, towers, houses) < 0) t -= .002; else break; if (holds9(t + .015, y - .012, -.012, t + .06, y + .012, .012)) return [y, t]; break; } return null; };
const ground0 = (x, z) => !B.some(b => Math.abs(b.x - x) + Math.abs(b.z - z) < 30 && inPoly(b.fp, x, z));
const ifFree = (fn, eps) => { const Q = tryOn(fn); if (!Q.length || clash(Q, eps)) return false; fn(); return true; };
// ---------- things that wait until the walls, roofs and bridges stand
let WAIT = null;
/** Each entry is a list of versions of the same thing, best first; the first that fits is built. */
function later(...fns) { if (!WAIT) { for (const f of fns) if (ifFree(f, .035)) return; return; } const [x, z] = toW(FR, T.x, T.z), c = FR.c * T.c - FR.s * T.s, s = FR.s * T.c + FR.c * T.s; WAIT.push([{ r: T.r + FR.a / HPI, c, s, x, y: T.y, z }, fns, TAG]); }
/** Build what waited, in one mesh per sector of a platform. Returns [mesh, x, z] for each. */
function lateOnes(p, make) {
  const sec = t => (Math.atan2(t.x - PLAT[p].cx, t.z) / Math.PI * 3 + 6 | 0) % 6 + (Math.hypot(t.x - PLAT[p].cx, t.z) > 48 ? 6 : 0), L = WAIT; WAIT = null; game.lateN ??= PLAT.map(() => 0); for (let k = 0; k < 12; k++) { DETAIL.reset(); G = DETAIL; let x = 0, z = 0, n = 0; L.forEach(([t, fns], i) => { if (platAt(t.x) !== p || sec(t) !== k) return; FR = F_WORLD; T = t; R = 0; RN = rng(7 + i * 31); const ok = fns.some(f => ifFree(f, .035)); game.lateN[ok ? 0 : 1]++; x += t.x; z += t.z; n++; }); T = { r: 0, c: 1, s: 0, x: 0, y: 0, z: 0 }; if (n) make(x / n, z / n); } WAIT = L;
}
// ---------- indoors: loose furniture is set down when a room is otherwise done
let SOFTQ = null, RBS = null; const SLIDE = { books: 1, tv: 0, art: 6, shelf: 1, wardrobe: 0 }, LOOSE = { model: 2, planter: 2, crate: 3, lamp: 4, plant: 5 }, RINGS = [[0, 0], ...[.25, .5, .8, 1.15].flatMap(r => Array.from({ length: 8 }, (_, i) => [Math.sin(i * HPI / 2) * r, Math.cos(i * HPI / 2) * r]))], SHIFTS = [0, .2, -.2, .4, -.4, .65, -.65, .9, -.9, 1.2, -1.2, 1.6, -1.6, 2, -2];
function softly2(k, fn) { return (...a) => { if (!SOFTQ || TAG || TRYING) return fn(...a); SOFTQ.push([SLIDE[k] ?? LOOSE[k] ?? 7, k, fn, a, T, R, UN, RN() * 1e9 | 0]); }; }
/** Set down everything that waited for this room, where there is space for it. */
function setDown(space, ok = null) {
  const Q = SOFTQ, keep = [T, R, UN, RN]; SOFTQ = null; Q.sort((a, b) => a[0] - b[0]); const sp = SP, dn = CH ? CH.doors : [], sl = SPOTS || [], inRoom = q => { const [x, z] = toL(FR, q[0], q[2]); return !RBS.length || RBS.some(b => x > b[0] - .12 && x < b[3] + .12 && z > b[2] - .12 && z < b[5] + .12 && q[1] > b[1] - .3 && q[1] < b[4] + .3); }, home = (x, z, y) => { let best = null, v = 1e9; for (const b of RBS) if (x > b[0] && x < b[3] && z > b[2] && z < b[5] && y > b[1] - .3 && y < b[4]) { const a = (b[3] - b[0]) * (b[5] - b[2]); if (a < v) { v = a; best = b; } } return best; };
  for (const [, k, fn, a, t, r, un, seed] of Q) {
    T = t; R = r; UN = un; RN = rng(seed); if (k === 'rug') { const [x, z, w, d, c] = a; let q = [x - w / 2, z - d / 2, x + w / 2, z + d / 2]; const bad = q => q[2] - q[0] > .1 && q[3] - q[1] > .1 && tryOn(() => box(q[0], 2.6, q[1], q[2], 2.7, q[3], 0)).some(b => space.hit(b, .02)); for (let n = 0; n < 14 && bad(q); n++) { let best = null; for (let i = 0; i < 4; i++) for (const s of [.15, .3, .6, .9]) { const o = [...q]; o[i] += i < 2 ? s : -s; if (!bad(o) && (!best || s < best[0])) best = [s, o]; } if (best) q = best[1]; else q = [q[0] + .1, q[1] + .1, q[2] - .1, q[3] - .1]; } if (q[2] - q[0] > .7 && q[3] - q[1] > .7) fn((q[0] + q[2]) / 2, (q[1] + q[3]) / 2, q[2] - q[0], q[3] - q[1], c); continue; }
    const [x, z] = a, H = home(wx(x, z), wz(x, z), T.y + .5), slide = k in SLIDE, u = slide ? (a[2] || 0) * HPI : 0, tries = slide ? SHIFTS.map(s => [Math.cos(u) * s, -Math.sin(u) * s]) : RINGS;
    for (const [dx, dz] of tries) {
      let X = x + dx, Z = z + dz; const go = () => fn(X, Z, ...a.slice(2)); if (k === 'art') { const n = [Math.sin(u), Math.cos(u)]; let d = -.04, w = 0; for (; d < .34; d += .02) { const b = tryOn(() => fn(X - n[0] * d, Z - n[1] * d, ...a.slice(2)))[0]; if (space.hit(b, .012, -1)) { w = 1; break; } if (space.hit(b, .02, 1)) break; } if (!w || d < -.03) continue; d -= .008; X -= n[0] * d; Z -= n[1] * d; }
      const q = tryOn(go); if (q.some(b => space.hit(b, k === 'art' ? .03 : .015)) || ok && !q.every(ok)) continue; const [cx, cz] = toL(FR, ...((b => [b[0], b[2]])(q[0]))); if (H && !(cx > H[0] - .12 && cx < H[3] + .12 && cz > H[2] - .12 && cz < H[5] + .12) || !q.every(inRoom)) continue;
      if (q[0][1] - q[0][4] < T.y + 1 && (dn.some(d => !d.lift ? Math.abs(d.y - T.y) < 1 && q.some(b => Math.hypot(b[0] - d.x, b[2] - d.z) < .8 + Math.min(b[3], b[5])) : Math.abs(d.y - T.y) < 1 && Math.hypot(q[0][0] - d.x, q[0][2] - d.z) < 1.5) || sl.some(s => s.pose !== 2 && Math.abs(s.y - T.y) < .6 && q.some(b => b[1] - b[4] < s.y + 1.5 && Math.hypot(b[0] - s.x, b[2] - s.z) < .26 + Math.min(b[3], b[5]))))) continue;
      go(); break;
    }
  }
  [T, R, UN, RN] = keep; SP = sp;
}
/** After walls, decks, houses and bridges: roof the alleys where a roof fits, then put up everything that waited. */
function finishOutside(p, passes, make) { if (WAIT) { G = passes; R = 0; for (const c of PASS) if (c.p === p) for (const q of fitPass(c)) drawPass(q); for (const u of UPS) if (u.p === p) for (const s of u.wells) if (cageOf(s)) cagePanes(s.cage); buildSites(p, make); lateOnes(p, make); if (p === GIANT.p) { giantPipes(passes); } } }
/** Pull an alley roof in from whatever sticks out of the walls beside it, and leave out the stretches where that is not enough. */
function fitPass(c) {
  const n = c.S.length, F0 = FR, T0 = T; FR = F_WORLD; const arc = !(c.kind === 'timber' || c.kind === 'pipes'), free = (s, l, r) => { const w = s.l + s.r, rise = arc ? Math.min(1.35, w * .3) : .06, k = -l, m = r, V = t => { const q = lerp(k, m, t); return [s.x + c.uz * q, 4.15 + Math.sin(t * Math.PI) * rise, s.z - c.ux * q]; }; T = { r: 0, c: 1, s: 0, x: 0, y: c.y, z: 0 }; const Q = tryOn(() => { for (let i = 0; i < 6; i++) { const a = V(i / 6), b = V((i + 1) / 6); beam([a[0], a[1], a[2]], [b[0], b[1], b[2]], .7, .3, 0); } }); return Q; };
  const E = c.S.map(s => { let l = s.l, r = s.r; for (let k = 0; k < 24; k++) { const Q = free(s, l, r), L = clash(Q.slice(0, 2), .04), R2 = clash(Q.slice(4), .04), M = clash(Q.slice(2, 4), .04); if (!L && !R2 && !M) return [l, r]; if (M || l + r < 1.6) return null; if (L) l -= .08; if (R2) r -= .08; if (s.l - l > 1 || s.r - r > 1) return null; } return null; });
  FR = F0; T = T0; const out = []; let a = -1; const near = (i, k, lo, hi) => { let m = 1e9; for (let j = Math.max(lo, i - 1); j <= Math.min(hi, i + 1); j++) m = Math.min(m, E[j][k]); return m; };
  for (let i = 0; i <= n; i++) if (i < n && E[i]) { if (a < 0) a = i; } else if (a >= 0) { if (i - a >= 4) out.push({ ...c, S: c.S.slice(a, i).map((s, j) => ({ ...s, l: near(a + j, 0, a, i - 1), r: near(a + j, 1, a, i - 1) })) }); a = -1; }
  (game.passes ??= []).push([c.name, n, out.map(o => o.S.length)]); return out;
}
