// How a floor of rooms is divided. A corridor runs past the lift from one end of the floor to the other; across it, and to both
// sides of the lift and the stairs, lie the rooms, right up to the windows. A door to a street or a deck that is not at an end of
// the corridor gets a passage to it, so that nobody walks through a home. What lies behind the lift belongs to the rooms beside it.
// Partitions meet the outer wall where it is solid: between two window bays, or at a corner of a round tower.
//   unit   { r, xa, xb, x0, x1, z0, z1, dx, n, i0, i1, mx0, letter, ends, back, outs, col, share }
//          r is the side (0 behind the lift, 2 across the corridor), x runs along the corridor and z from it to the windows. xa..xb is
//          from wall to wall, x0..x1 and z0..z1 the largest upright rectangle in it; dx is where the door is.
//   back   the room behind the lift: { x0, x1, z0, z1, at, c, s }, its door at height c of the wall x = at, s the side it lies on
//   outs   doors to a terrace or a balcony, along x        col   { s, w }: bath and bedroom on side s, up to x = w
//   share  how a shared home is divided, see shareOut()
const LETTERS = 'ABCDEFGHIJKLMN', Z9 = 1.15, BACK0 = 4.15, PLANS = new Map();
/** How wide one tenant's rooms are, in metres, by what they are for. */
const WIDE = { flat: 8.6, hotel: 5.8, office: 11, lab: 11, studio: 8.2, clinic: 11, school: 9, store: 8, shops: 8.2, shared: 99 };
const units = (b, f) => planOf(b, f).units;
/** Outline of a floor as one side sees it, how deep it is at x, and where a partition may meet the outer wall. */
function sideOf(b, f, r) {
  const s = r ? -1 : 1, A = pts(b, f, -.3).map(p => [s * p[0], s * p[1]]);
  if (!b.poly) { const S = side(ext(b, f), r), n = Math.round((S.x1 - S.x0) / M); return { A, lo: S.x0, hi: S.x1, deep: () => S.h - .3, cuts: Array.from({ length: n + 1 }, (_, i) => S.x0 + i * M) }; }
  const deep = x => { let z = -99; for (let i = 0; i < A.length; i++) { const p = A[i], q = A[(i + 1) % A.length]; if (p[0] > x !== q[0] > x) z = Math.max(z, p[1] + (q[1] - p[1]) * (x - p[0]) / (q[0] - p[0])); } return z; }, cuts = [];
  for (const w of walls(b, f)) { const c = cos9(w.a), n = sin9(w.a), h = w.h - .3, k = h / w.h; for (let i = 0; i < w.n; i++) { const u = (w.x0 + (w.x1 - w.x0) * i / w.n) * (i ? 1 : k), x = s * (u * c + h * n), z = s * (h * c - u * n); if (z > Z9 + 1) cuts.push(x); } }
  const ok = x => deep(x) > Z9 + 2.5 && sdPoly(A, x, Z9) < 0; let lo = 0, hi = 0; while (ok(hi + .05)) hi += .05; while (ok(lo - .05)) lo -= .05; return { A, lo, hi, deep, cuts: cuts.sort((p, q) => p - q) };
}
/** The part of an outline between two walls and beyond a third. */
const clipTo = (A, xa, xb, z0) => { let Q = A; for (const [n, q, k] of [[0, xa, 1], [0, xb, -1], [1, z0, 1]]) Q = Q.flatMap((a, i) => { const b = Q[(i + 1) % Q.length], da = (a[n] - q) * k, db = (b[n] - q) * k, o = da >= 0 ? [a] : []; if (da >= 0 !== db >= 0) { const t = da / (da - db); o.push([lerp(a[0], b[0], t), lerp(a[1], b[1], t)]); } return o; }); return Q; };
const nearCut = (L, x) => L.reduce((m, c) => Math.abs(c - x) < Math.abs(m - x) ? c : m, 1e9);
/** { units, ways, lines }: the rooms, the passages between them and the walls that part them. */
/** From x along the line at z to just behind the outer wall. */
const outTo = (A, x, z, s) => { while (sdPoly(A, x + s * .05, z) < .1) x += s * .05; return x; };
/** How far right the rooms behind the lifts go: past a second shaft only where the outer wall leaves room there. */
const backEnd = S => S.deep(CR) - BACK0 < 1.9 ? CW : CR;
/** Is there anything but a sliver between the core of a round tower and its outer wall on the right? */
const noWing = S => CR > CW && S.hi - CR < 1.3;
function planOf(b, f) { const was = coreOf; setCore(b); const o = planned(b, f); setCore(was); return o; }
function planned(b, f) {
  const t = b.prog?.[f] || (f === b.g ? 'lobby' : 'flat'), key = b.id * 64 + f + 16, D = openings(b, f), sig = t + D.map(d => d.x.toFixed(1) + d.z.toFixed(1) + (d.to === 'Terrace')).join(); const old = PLANS.get(key); if (old && old.sig === sig) return old;
  const o = { sig, units: [], ways: [], lines: [], back: null }, E = ext(b, f), h = hsh(b.id, f >> 1, 3), giant = isGiant(b); PLANS.set(key, o);
  for (const r of !b.poly && oneSided(E) ? [0] : [2, 0]) {
    const s = r ? -1 : 1, S9 = sideOf(b, f, r), { A, lo, hi, deep, cuts } = S9, pub = [], outs = [], BR = r ? 0 : backEnd(S9), thin = !r && noWing(S9); let hole = null; // hole: a public door behind the lift
    const under = x => cuts.reduce((m, c) => c <= x + .15 && c > m ? c : m, lo), over = x => cuts.reduce((m, c) => c >= x - .15 && c < m ? c : m, hi);
    for (const d of D) {
      const X = s * d.x, Z = s * d.z, u = Math.abs(cos9(d.a)), v = Math.abs(sin9(d.a)), ahead = u > .5; if (Z < 0 || Z + .95 * v < 1.12) continue;
      if (d.to === 'Terrace' && ahead) { outs.push(X); continue; } if (!r && ahead && X > -CW - .3 && X < CR + .3) { hole = X; continue; }
      const p = ahead ? [under(X - .95 * u), over(X + .95 * u)] : X > 0 ? [under(X - 1.75), hi] : [lo, over(X + 1.75)]; if (p[1] - p[0] < 1.7) X > 0 ? p[0] = under(p[1] - 1.7) : p[1] = over(p[0] + 1.7); pub.push(p);
    }
    const spans = r ? [[lo, hi]] : thin ? [[lo, -CW]] : [[lo, -CW], [CR, hi]]; let way = null;
    if (hole !== null) { // round the lift, on the side that has a passage anyway, or else on the narrower one
      const has = q => pub.some(p => q > 0 ? p[0] < CR + .2 && p[1] > CR : p[1] > -CW - .2 && p[0] < -CW), w = q => q > 0 ? hi - CR : -CW - lo, ok = [1, -1].filter(q => w(q) > 1.5 && (q < 0 || BR === CR)), side9 = hole > CR - 1 ? 1 : hole < 1 - CW ? -1 : 0, q = ok.find(e => e === side9) ?? ok.find(has) ?? ok.sort((a, c) => w(a) - w(c))[0] ?? 1; if (!has(q)) pub.push(q > 0 ? [CR, over(Math.max(CR + 1.55, hole + .95))] : [under(Math.min(-CW - 1.55, hole - .95)), -CW]); way = q > 0 ? [Math.max(-CW, under(hole - 1)), CR] : [-CW, Math.min(CR, over(hole + 1))]; if (q < 0 && way[1] > BR - .6) way[1] = Math.max(way[1], BR); o.ways.push({ r, x0: way[0], x1: way[1], z0: BACK0, z1: deep((way[0] + way[1]) / 2) });
    }
    const mine = [];
    for (const [a, c] of spans) {
      if (c - a < .3) continue; let L = pub.map(p => [Math.max(a, p[0]), Math.min(c, p[1])]).filter(p => p[1] - p[0] > .1).sort((p, q) => p[0] - q[0]), free = []; let x = a; for (const p of L) { if (p[0] > x) free.push([x, p[0]]); x = Math.max(x, p[1]); } if (c > x) free.push([x, c]);
      const least = t === 'shops' ? 2.6 : 2.4; for (const q of free) if (q[1] - q[0] < least && (b.poly || L.length)) L.push(q); free = free.filter(q => !L.includes(q)); L.sort((p, q) => p[0] - q[0]); L = L.reduce((m, p) => { const e = m[m.length - 1]; e && p[0] < e[1] + .01 ? e[1] = Math.max(e[1], p[1]) : m.push([...p]); return m; }, []);
      for (const p of L) o.ways.push({ r, x0: p[0], x1: p[1], z0: 1.05, z1: deep((p[0] + p[1]) / 2), lo: p[0] === lo, hi: p[1] === hi });
      for (const [p, q] of free) { // one tenant beside the other
        const n = Math.round((q - p) / M), C = cuts.filter(v => v > p + 2.4 && v < q - 2.4), at9 = []; let S = null; if (!b.poly && t !== 'shared' && t !== 'hotel' && r && p === lo && q === hi) S = FLATS[n] || (n > 6 ? h < .5 ? [3, 4] : [4, 3] : null); if (S && S.reduce((m, v) => m + v, 0) === n) { let v = p; for (const k of S.slice(0, -1)) at9.push(v += k * M); } else { const k = Math.max(1, Math.round((q - p) / WIDE[t] || 1)); for (let i = 1; i < k; i++) { const v = nearCut(C, lerp(p, q, i / k)); if (v < 1e8 && !at9.some(e => Math.abs(e - v) < 2.4)) at9.push(v); } }
        const B9 = [p, ...at9.sort((a, b) => a - b), q]; for (let i = 0; i + 1 < B9.length; i++) mine.push(unit(B9[i], B9[i + 1]));
      }
    }
    function unit(xa, xb) {
      const ends = [xa === lo, xb === hi], u = { r, xa, xb, ends, outs: outs.filter(x => x > xa && x < xb), deep, A, cuts: cuts.filter(c => c > xa + .2 && c < xb - .2), z0: Z9, i0: Math.round((xa - lo) / M), i1: Math.round((xb - lo) / M), mx0: xa, letter: LETTERS[o.units.length], giant };
      if (b.poly) { u.poly = 1; u.x0 = ends[0] ? xa : xa + .05; u.x1 = ends[1] ? xb : xb - .05; let best = 0; const a0 = u.x0, b0 = u.x1; for (let i = 0; i < 8; i++) for (let k = 0; k < 8; k++) { const p = ends[0] ? a0 + i * .35 : a0, q = ends[1] ? b0 - k * .35 : b0, z = Math.min(deep(p), deep(q)), v = (q - p) * (z - Z9); if (q - p > 2.6 && v > best) { best = v; u.x0 = p; u.x1 = q; u.z1 = z; } } u.z1 ??= Math.min(deep(a0), deep(b0)); u.n = Math.max(1, Math.round((xb - xa) / M)); }
      else { u.x0 = ends[0] ? xa + .3 : xa + .05; u.x1 = ends[1] ? xb - .3 : xb - .05; u.z1 = deep(); u.n = u.i1 - u.i0; }
      o.units.push(u); return u;
    }
    if (!r) { // behind the lift
      const BE = way ? Math.max(BR, way[1]) : BR, z1 = Math.min(deep(-CW), deep(BE), deep(0)), rest = way ? way[1] === CR ? [-CW, way[0]] : [way[1], BE] : [-CW, BE], left = mine.find(u => u.xb === -CW), right = BE === CR && mine.find(u => u.xa === CR), give = (u, a, c, sd) => { if (c - a < .6 || z1 - BACK0 < .5) return; const e = b.poly ? 0 : .25; u.back = { x0: Math.max(a, lo + e) + .05, x1: Math.min(c, hi - e) - .05, xa: a, xb: c, z0: BACK0, z1, at: sd * -CW, s: sd, c: clamp(BACK0 + .75, BACK0 + .55, z1 - .55), outs: outs.filter(x => x > a && x < c) }; };
      if (rest[1] - rest[0] > .6) { const both = !way && left && right, C = cuts.filter(c => Math.abs(c) < 2.2), m = both && z1 - BACK0 > 1.9 && t !== 'shops' ? C.length ? C[h * C.length | 0] : 0 : null; if (m !== null) { give(left, -CW, m, 1); give(right, m, CR, -1); o.lines.push({ r, x: m, z0: BACK0 }); } else { const u = way ? way[1] === CR ? left : right : right || left, sd = u === left ? 1 : -1; if (u) give(u, rest[0], rest[1], sd); else o.ways.push({ r, x0: rest[0], x1: rest[1], z0: BACK0, z1 }); if (way && u) o.lines.push({ r, x: way[1] === CR ? way[0] : way[1], z0: BACK0 }); } }
      if (BE !== CR) o.lines.push({ r, x: BE, z0: BACK0 }); for (const q of thin ? [-1] : [-1, 1]) { const u = q < 0 ? left : right, open = o.ways.some(w => !w.r && w.z0 === BACK0 && (q < 0 ? w.x0 === -CW : w.x1 === CR)) && !u; if (!open) o.lines.push({ r, x: q < 0 ? -CW : CR, z0: BACK0, hole: u?.back?.c }); }
    }
    for (const x of new Set(mine.flatMap(u => [u.xa, u.xb]))) if (Math.abs(x - lo) > .01 && Math.abs(x - hi) > .01 && (r || Math.abs(x + CW) > .01 && Math.abs(x - CR) > .01)) o.lines.push({ r, x, z0: 1.1 });
    for (const u of mine) doorOf(b, f, t, u);
  }
  return o;
}
/** Where the door of a tenant is, and on which side of it the bath and the bedroom lie. */
function doorOf(b, f, t, u) {
  const w = u.x1 - u.x0, k = hsh(b.id, f, u.r, Math.round(u.xa * 8)), home = ['flat', 'hotel', 'shared'].includes(t); u.k = k; u.dx = w < 3.2 ? (u.x0 + u.x1) / 2 : u.x0 + 3.3 < u.x1 - .6 ? u.x0 + 3.3 : u.x1 - .7;
  if (!home) { u.side = SIDE9[t] && sideRooms(u, ...SIDE9[t]); if (u.side) { const x = u.side.s < 0 ? u.x0 + u.side.w : u.x1 - u.side.w; if ((u.dx - x) * -u.side.s < .8) u.dx = x - u.side.s * .8; } return; } if (t === 'shared' && shareOut(u, k)) return;
  // the bath stands against the lift, or on the side away from the end of a round tower, or on either
  const core = !u.r && (u.xb === -CW ? 1 : u.xa === CR ? -1 : 0), s = (u.back && w > 7.6 ? -core : core) || (u.poly && u.ends[0] !== u.ends[1] ? u.ends[0] ? 1 : -1 : k < .5 ? -1 : 1), edge = s < 0 ? u.x0 : u.x1, far = s < 0 ? u.x1 : u.x0, room = Math.abs(far - edge);
  const C = u.cuts.filter(c => Math.abs(c - edge) > 2.2 && Math.abs(c - edge) < 3.7 && Math.abs(far - c) > 2.3 && !u.outs.some(x => Math.abs(x - c) < 1.1)), c = room > 4.9 ? nearCut(C, edge - s * 2.7) : 1e9;
  u.col = c < 1e8 ? { s, w: c, bed: !u.back || w > 7.6 } : { s, w: edge - s * (room < 3.2 ? Math.min(1.47, room - 1.14) : Math.min(2.1, room - 1.3)), bed: 0 }; u.dx = clamp(u.col.w - s * .72, u.x0 + .58, u.x1 - .58);
}
/** A shared home: at one end the kitchen and the living room, where the front door is; from there a corridor along the inner wall
 * with a bedroom for everybody towards the windows, and a wash room and a laundry between them where there are many. */
const PASS9 = 1.2;
function shareOut(u, k) {
  const zc = Z9 + PASS9 + .05; let lo = u.xa, hi = u.xb; if (u.poly) { while (u.deep(lo + .02) < zc + 2.3) lo += .05; while (u.deep(hi - .02) < zc + 2.3) hi -= .05; } const W = hi - lo; if (W < 9.6 || u.z1 - Z9 < 3.4 && !u.poly) return false;
  const s = u.ends[0] === u.ends[1] ? k < .5 ? -1 : 1 : u.ends[0] ? 1 : -1, C = u.cuts.filter(c => c > lo + 2 && c < hi - 2 && !u.outs.some(x => Math.abs(x - c) < 1.1)), end = s > 0 ? hi : lo, c = nearCut(C, end - s * clamp(W * .4, 5, 7.6)); if (c > 1e8) return false;
  const far = s > 0 ? lo : hi, stops = C.filter(x => (x - c) * s < -.1).sort((p, q) => (q - p) * s), rooms = []; let from = c; for (const x of [...stops, far]) if (Math.abs(x - from) > 2.5 && (x === far || Math.abs(far - x) > 2.5)) { rooms.push([from, x].sort((p, q) => p - q)); from = x; }
  if (rooms.length < 2) return false; const wash = rooms.length > 3 ? rooms.shift() : null; for (const q of rooms) { if (q[0] === lo) q[0] = u.xa; if (q[1] === hi) q[1] = u.xb; }
  u.share = { s, c, rooms, wash }; u.dx = c + s * .75; return true;
}
/** The corridor of a guest house: the keys on their wall across from the lift, and on most mornings the trolley with fresh linen before a room. */
function hotelHall(b, f, o) {
  RN = rng(b.seed * 3 + f * 61 + 5); const L = []; for (const u of o.units) if (u.r === 2) { const lo = u.xa + .15, hi = u.xb - .15, out = [u.dx - .85, u.dx + .85], sg = u.sg > 0 ? [out[0], u.dx + 1.5] : [u.dx - 1.5, out[1]]; if (sg[0] - lo > .9) L.push([lo, sg[0], u]); if (hi - sg[1] > .9) L.push([sg[1], hi, u]); }
  const put = (w, eps, fn) => { for (const q of [...L].sort((p, q) => Math.abs(p[0] + p[1]) - Math.abs(q[0] + q[1]))) { const c = clamp(0, q[0] + w / 2, q[1] - w / 2); if (q[1] - q[0] < w) continue; const go = () => at(0, 0, 0, 2, () => fn(c)); if (tryOn(go).some(e => SP[0].hit(e, eps))) continue; go(); L.splice(L.indexOf(q), 1); return; } };
  put(1.2, .015, x => F.keyWall(x, 1.044, 2, 1.1)); if (hsh(b.id, f, 67) < .6) { put(1.3, .05, x => F.trolley(x, 1.035, 2)); }
}
/** A floor of rooms: the corridor and the passages from it, the walls, and every tenant's rooms with a lock on the door. */
function* roomsFloor(b, f, ty, low) {
  const t = ty[1], o = planOf(b, f), E = ext(b, f), [, , paint, fc, fm, li] = PRIVATE[t], wall = paint[(b.id + f) % paint.length], shops = t === 'shops', A = pts(b, f, -.3), top = 3.55, hallC = shops ? 0xb59a7c : b.p ? 0x7f8f92 : 0x9c5a48, hallM = shops ? 19 : 4, glow9 = shops ? 0xffd6a0 : 0xffe9cf;
  if (b.poly) { const big = Math.max(...A.map(p => Math.hypot(...p))); R = newRoom(-big, 0, -big, big, top, big, glow9, .9); polySlab(A, 0, .012, hallC, hallM, low ? [] : [HOLE], 1); polySlab(A, top + .02, 3.7, 0xf4f1ea, 21, [HOLE], 2); polySolid(A, top, 3.7, [HX0, HZ0, HX1, HZ1]); for (let x = -6; x <= 6; x += 3) box(x - .35, top - .02, -.38, x + .35, top, .32, li, 6, 0, 59); }
  else { const ax = E[0] + .3, hx = E[2] - .3, z0 = oneSided(E) ? E[1] + .3 : -1.05; finish(ax, z0, hx, 1.05, hallC, hallM, glow9, .85); if (shops) for (let x = ax + 1.2; x < hx - .3; x += 2.4) { box(x - .09, 3.18, z0, x + .09, 3.5, 1.05, 0x5b3f2c, 3); bx(x, 2.86, -.02, .2, .3, .2, 0xffc98a, 6); } }
  const hall = R, edge = outTo;
  for (const r of [2, 0]) yield* atBits(0, 0, 0, r, function* () {
    const mine = o.units.filter(u => u.r === r), S = sideOf(b, f, r);
    for (const w of o.ways) if (w.r === r) { if (b.poly) { for (let z = w.z0 + 1.6; z < w.z1 - .5; z += 3) { const x = (w.x0 + w.x1) / 2; box(x - .35, top - .02, z - .35, x + .35, top, z + .35, li, 6, 0, 59); } } else { const E9 = side(E, r); finish(w.x0 === E9.x0 ? w.x0 + .3 : w.x0, w.z0 === BACK0 ? BACK0 : 1.05, w.x1 === E9.x1 ? w.x1 - .3 : w.x1, w.z1, hallC, hallM, glow9, .85); } R = hall; }
    for (const l of o.lines) if (l.r === r) partZ(l.z0, S.deep(l.x) + (b.poly ? .08 : 0), l.x, l.hole ? [{ c: l.hole, w: 1 }] : [], wall);
    yield; for (const u of mine) {
      const ui = o.units.indexOf(u); UN = ui; Object.assign(u, { wall, fc, fm, li, hall, back0: 0 }); u.bare = vacant(b, f, ui); RN = rng(b.seed + f * 977 + ui * 131 + 1); R = hall; const halls = finishAs(CH.look); u.sg = u.dx + 1.25 < u.x1 ? .85 : -.85; if (!('balcony' in u)) u.balcony = hasBalcony(b, f) && u.n > 1 && roomOut(b, f, u) && !openings(b, f).some(q => q.r === u.r && q.i === u.i1 - 1) ? side(E, r).x0 + (u.i1 - .5) * M : undefined;
      const xa = b.poly && u.ends[0] ? edge(S.A, u.x0, 1.1, -1) : u.ends[0] ? u.x0 : u.xa - (r || u.xa !== CR ? .05 : -.05), xb = b.poly && u.ends[1] ? edge(S.A, u.x1, 1.1, 1) : u.ends[1] ? u.x1 : u.xb + (r || u.xb !== -CW ? .05 : -.05);
      if (shops) { u.trade = tradeAt(b, f, ui); shopFront(b, f, u, ui); } else { partX(xa, xb, 1.1, [{ c: u.dx, w: 1 }], wall); lockLast(b, f, ui, u.sg); at(u.dx + u.sg, 1.6, 1.04, 2, () => { sign(typeof HOME !== 'undefined' && HOME && isHomeUnit(b, f, ui) ? HOME.sign : flo(f, b) + u.letter, 0, 0, 0, .2, { bg: '#0d5456' }); if (u.bare) sign('To let', 0, .24, 0, .2, TO_LET); }); }
      NEST = 0; finishAs(lookOf(t, b.id, f, ui)); roomIn(u, b.poly && u.ends[0] ? -99 : u.x0, u.z0, b.poly && u.ends[1] ? 99 : u.x1, u.z1, fc, fm, li, .95, true); yield; NEST = 1; { const main9 = R; furnish(t, u); R = main9; for (const q of u.lampAt || []) lampOver(q.x, q.z); } finishAs(halls); NEST = 0; UN = -1; R = hall; yield;
    }
  });
  if (t === 'hotel' && !b.poly) { R = hall; hotelHall(b, f, o); }
  if (!b.poly) for (const s of [-1, 1]) if (!(b.doors[f] || []).some(d => d.ang * s > 1)) F.plant(s > 0 ? E[2] - .7 : E[0] + .7, .6, 1.2);
}
