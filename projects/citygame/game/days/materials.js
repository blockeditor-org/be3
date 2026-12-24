// Where things are made of: a rock moored beside the city. Pods bring what it holds, melted down, to the dock under Warren; the night
// train takes it to the stores; storekeepers carry it to the workshops, where every repair uses a new part and leaves a worn one. The
// worn ones go back the same way into the furnace. A ship takes what the city has no use for. Counted in parts, a crate at a time. Cloth and glass take a
// shorter way round: they are made again in the mills (days/mills.js).
const SPARES = { Cobbler: 'soles', Tailor: 'cloth', Suits: 'cloth', Hats: 'felt', 'Lab coats': 'cloth', Keys: 'metal parts', Clocks: 'metal parts', Optics: 'glass', Lenses: 'glass', Repairs: 'metal parts', Drones: 'metal parts', Radio: 'metal parts', Scooters: 'metal parts', Oxygen: 'metal parts', Baskets: 'cane', Candles: 'wax', Seeds: 'jars' };
const LOOKS9 = { soles: 0x6b4a34, cloth: 0x2f6f8f, felt: 0xb8452f, 'metal parts': 0xaab4b8, glass: 0x9fd3df, cane: 0xd9b877, wax: 0xf3e3b4, jars: 0x7fb0a0, paper: 0xf6f1e2 };
const PODS = { n: 24, dock: 2, trip: 95, extra: 4 }, SHIP = { comes: 9, goes: 17 }, HAULS = []; // one pod an hour; a trip takes so many seconds; that much more ore a pod than the city needs
/** One round of a storekeeper: a crate to a workshop and the worn parts back. Shops that were seldom called at come first. */
function haulParts(c, t, cur, go, stay, until) {
  let best = null, bw = 0; for (const o of OUTS) { if (!SPARES[o.shop] || !o.crew.length || o.buy.n < 0 || o.pl.p !== cur.pl.p || (o.hauls || 0) > 1) continue; const d = between(cur, o.buy), w = 1 / (120 + d) / (1 + (o.hauls || 0) * 6); if (d > 520 || t() + d / WALK * 2.6 + 40 > until || w <= bw || !isOpen(o, t() + d / WALK + 6) || !free(o.buy, t() + d / WALK - 14, t() + d / WALK + 24)) continue; bw = w; best = o; }
  if (!best || !isOpen(best, t() + 8)) return false; const S = c.segs, i0 = S.length; if (!go(best.buy, 7, 'delivering')) return false; const seg = S[S.length - 1]; let ok = false; for (let i = 0; i < 40 && !ok; i++) if (!(ok = go(c.job.s, 9, 'at work'))) stay(4, S[S.length - 1].act); if (!ok) return true;
  best.hauls = (best.hauls || 0) + 1; for (let i = i0; i < S.length; i++) if (S[i].a) S[i].hold = 'crate'; HAULS.push({ c, o: best, store: c.job.s.pl, seg, out: S[i0], end: S[S.length - 1], n: 0 }); return true;
}
/** Books every part of the day. */
function supplies() {
  const r = (cls, name) => acct('r', cls, name), M9 = game.matter = { rock: r('rock', 'the rock'), oven: r('oven', 'furnace'), dock: r('dock', 'dock'), worn: r('wornout', 'worn parts at the dock'), ship: r('ship', 'cargo ship'), used: 0 };
  const stores = PLACES.filter(p => p.type === 'p:store' && p.b); for (const s of stores) { s.parts = r('stores', 'store'); s.worn = r('wornout', 'worn parts'); s.need = {}; } const M8 = { oven: 0, cloth: 0, glass: 0 }, wants = (s, o, n) => { const k = millOf(o); s.need[k] = (s.need[k] || 0) + n; M8[k] += n; }, near = p => stores.filter(s => s.b.p === p);
  for (const h of HAULS) h.c.parts ??= r('carried', 'crate'), h.c.worn ??= r('wornout', 'crate of worn parts');
  for (const o of OUTS) if (o.mends) { o.parts = r('shops9', 'workshop'); o.worn = r('wornout', 'worn parts'); const N = o.mends.length, L = HAULS.filter(h => h.o === o && h.end && isOpen(o, h.seg.t0 + 3)); for (const t of o.mends) handOver(t, o.parts, o.worn, 1); M9.used += N;
    L.forEach((h, i) => { const n = h.n = Math.floor(N * (i + 1) / L.length) - Math.floor(N * i / L.length), s = h.store, t = h.seg.t0 + 3; wants(s, o, n); handOver(h.out.t0 - 2, s.parts, h.c.parts, n); handOver(t, h.c.parts, o.parts, n); handOver(t, o.worn, h.c.worn, n); handOver(h.end.t0 + 2, h.c.worn, s.worn, n); if (n) deal(o, t, h.c, 'box', 1, 0, h.seg.s); });
    if (!L.length) { const s = near(o.pl.p)[o.id % Math.max(1, near(o.pl.p).length)] || stores[0]; wants(s, o, N); handOver(3.2 * HOUR, s.parts, o.parts, N); handOver(3.2 * HOUR, o.worn, s.worn, N); } }
  const ends = { oven: [M9.worn, M9.dock] }; for (const k of ['cloth', 'glass']) ends[k] = MILLS[k].rooms.length ? milled('r', 'mills', MILLS[k], M8[k]) : ends.oven; M9.milled = M8;
  for (const s of stores) for (const [k, n] of Object.entries(s.need)) { handOver(2.5 * HOUR, ends[k][1], s.parts, n); handOver(2.5 * HOUR, s.worn, ends[k][0], n); }
  for (let i = 0; i < PODS.n; i++) { const t = (i + .5) * DAYS / PODS.n, n = Math.floor(M8.oven * (i + 1) / PODS.n) - Math.floor(M8.oven * i / PODS.n); handOver(t, M9.worn, M9.oven, n); handOver(t, M9.oven, M9.dock, n + PODS.extra); handOver(t - 20, M9.rock, M9.oven, PODS.extra); } handOver((SHIP.goes - .3) * HOUR, M9.dock, M9.ship, PODS.n * PODS.extra);
}
const haulOf = c => HAULS.find(h => h.c === c && c.T >= h.out.t0 - 1 && c.T <= h.end.t0);
/** What a storekeeper says about the crate in their arms. */
function haulTalk(c) { const h = haulOf(c); if (!h || !h.n) return null; const what = SPARES[h.o.shop], mill = { cloth: ['The weaving room on Warren made them yesterday.', 'Tonight they go to the rag room.'], glass: ['They were blown and ground on Warren yesterday.', 'Tonight they are melted again.'] }[millOf(h.o)] || ['They came off the rock and through the furnace last night.', 'Tonight they go back into the furnace.']; return c.T < h.seg.t0 + 3 ? `${h.n} × ${what} for ${stallName(h.o)}. ${mill[0]}` : `Worn ${what} from ${stallName(h.o)}. ${mill[1]}`; }
/** A crate of parts: rows of whatever it is, dull when worn. */
function partsCrate(x, y, z, a, n, what, worn, room, s = 1) { crateAt(x, y, z, a, 0, 0, room, s); const c = Math.cos(a), q = Math.sin(a), col = worn ? mixCol(LOOKS9[what], 0x5a524a, .65) : LOOKS9[what]; for (let i = 0; i < Math.min(8, n); i++) { const u = (-.16 + i % 4 * .107) * s, v = (-.075 + (i >> 2) * .15) * s; brick(x + u * c + v * q, y + .19 * s, z - u * q + v * c, a, .085 * s, (.06 + (i * 7 % 3) * .015) * s, .13 * s, col, what === 'metal parts' || what === 'glass' ? 11 : 0, room); } }
/** Between two and four at night the trains carry crates instead of passengers' feet: full ones to the stores, worn parts back to the dock. */
function nightFreight(cx, cz) {
  const h = mod(clk) / HOUR; if (h < 1.9 || h > 4.2) return; const T9 = Object.keys(LOOKS9); for (const t of trains) { if (Math.hypot(t.x - cx, t.z - cz) > 70) continue; const g = t.k ? -1 : 1, room = game.litRoom || 0; for (let i = 0; i < 14; i++) { const x = -19.5 + i * 3; if (T_DOORS.some(d => Math.abs(d - x) < 1.1)) continue; for (let j = 0; j < 1 + (i * 5 + t.k) % 3; j++) partsCrate(t.x + x * g, 12 + j * .22, t.z, Math.PI / 2 + (i * 7 % 5 - 2) * .04, 8, T9[(i + j * 3) % T9.length], h > 3, room, 1); } }
}
