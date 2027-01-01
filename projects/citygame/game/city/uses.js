// What every floor is for. Shops, cafés and halls go where most people pass by; homes and workplaces go where nobody does.
// FLOW (flow.js) holds how many people pass every tower door and every house on a normal day, counted beforehand.
const flowAt = (b, f) => (typeof FLOW !== 'undefined' && FLOW.f[b.id * 64 + f + 16]) || 0, flowOf = h => (typeof FLOW !== 'undefined' && FLOW.h[h.id2]) || 0;
const NEED = [{ cafe: 24, market: 6, gym: 7, library: 5, arcade: 4, pool: 2, gallery: 3, garden: 3, cinema: 2 }, { cafe: 24, market: 6, gym: 8, library: 4, arcade: 4, pool: 2, gallery: 3, garden: 3, cinema: 2 }, { cafe: 14, market: 5, gym: 4, library: 3, arcade: 4, pool: 1, gallery: 2, garden: 2, cinema: 1 }];
const WORK = [{ school: 9, office: 26, studio: 18, clinic: 6, lab: 12, store: 5 }, { office: 36, lab: 24, school: 7, clinic: 6, studio: 10, store: 5 }, { studio: 14, office: 14, school: 5, clinic: 3, lab: 4, store: 8 }], GROW = [38, 42, 22];
/** Who may walk in: everybody ('open'), people who live in the tower ('home'), or people who work there ('staff'). */
const LEVEL = { flat: 'home', shared: 'home', hotel: 'home', attic: 'home', roof: 'home', office: 'staff', lab: 'staff', farm: 'staff', works: 'staff', studio: 'staff', store: 'staff', clinic: 'open', shops: 'open', school: 'staff' };
const levelOf = (b, f) => { const t = floorType(b, f); return f === b.hi && b.roofDeck || isSky(b, f) ? 'open' : LEVEL[t[1] || t[0]] || 'open'; };
/** Skybridges land here, or decks lie at doors other than those at the ends of the corridor: the floor is public right through, whatever is behind the doors along it. */
const isSky = (b, f) => f !== b.g && !!b.doors[f] && (b.doors[f].some(d => d.sky) || !!PRIVATE[b.prog?.[f]] && b.doors[f].some(d => d.deck && (b.poly || intoRooms(b, f, d))));
/** A public floor whose doors open into the middle of the rooms, so it has to be one open space. */
const isHall = (b, f) => isSky(b, f) && b.doors[f].some(d => !d.sky && !d.join || !b.poly && intoRooms(b, f, d));
/** Who may go to a place on a floor: behind a room's own door other rules hold than in the corridor. */
const levelAt = (b, f, u) => { if (u < 0 || !isSky(b, f)) return levelOf(b, f); const t = floorType(b, f); return t[0] === 'priv' ? LEVEL[t[1]] || 'open' : 'open'; };
const isNet = (b, f) => f === b.g && !b.sealed || (b.doors[f] || []).some(d => d.deck || d.sky);
function planUses() {
  for (const p of PS) {
    const T = B.filter(b => b.p === p), net = [], up = []; for (const b of T) { b.prog = {}; for (let f = b.lo; f < b.hi; f++) (isNet(b, f) ? net : up).push({ b, f, v: flowAt(b, f) }); }
    const set = (q, t) => { q.b.prog[q.f] = t; q.t = t; }; for (const q of net) if (q.b.shops?.includes(q.f)) set(q, 'shops'); else if (q.f === q.b.entry) set(q, 'lobby'); for (const q of up) if (q.b.sealed && q.f === q.b.g) set(q, 'works');
    // where the crowds are: one of each in turn, always the busiest door that is not next to one of the same kind
    const left = { ...NEED[p] }, put = []; for (let go = true; go;) { go = false; for (const t in left) for (let k = Math.ceil(left[t] / 4); k > 0 && left[t] > 0; k--) { let best = null, bv = 0; for (const q of net) { if (q.t || ['pool', 'cinema', 'garden', 'cafe', 'market'].includes(t) && q.b.poly && q.b.poly.R(q.f) < 9.6 || t === 'cinema' && (!q.b.poly && oneSided(ext(q.b, q.f)) || openings(q.b, q.f).some(d => d.z < -.4)) || t === 'pool' && !q.b.poly && ext(q.b, q.f)[3] - ext(q.b, q.f)[1] < M * 6) continue; let d = 60; for (const o of put) if (o.t === t) d = Math.min(d, Math.hypot(o.b.x - q.b.x, o.b.z - q.b.z) + Math.abs(o.f - q.f) * 7); const v = (3 + Math.sqrt(q.v)) * Math.min(1, d / 45) * (['gym', 'pool', 'gallery', 'garden', 'library'].includes(t) ? 1 / (1 + q.v / 400) : 1) * (1 + hsh(q.b.id, q.f, 21) * .1); if (v > bv) { bv = v; best = q; } } if (!best) break; set(best, t); put.push(best); left[t]--; go = true; } }
    for (const u of UPS) if (u.p === p) { const Q = net.filter(q => q.f === u.f && (q.b.doors[u.f] || []).some(d => d.to === u.name)); if (Q.length && !Q.some(q => q.t)) set(Q.find(q => !q.b.poly) || Q[0], u.under ? 'garden' : 'gallery'); }
    for (const q of net) if (!q.t && q.f === q.b.g) set(q, 'lobby'); { const T2 = ['gallery', 'arcade', 'library', 'garden', 'gym', 'cafe'], n = {}; for (const q of put) n[q.t] = (n[q.t] || 0) + 1;
      const bare = q => { if (!q.b.poly || !isSky(q.b, q.f)) return false; q.b.prog[q.f] = 'flat'; const n = units(q.b, q.f).length; delete q.b.prog[q.f]; return n < 2; }; // doors on every side leave no room for rooms
      for (const q of net.filter(q => !q.t && (isHall(q.b, q.f) || bare(q))).sort((a, b) => b.v - a.v)) { let best = null; for (const t of T2) { if (t === 'garden' && q.b.poly && q.b.poly.R(q.f) < 9.6 || t === 'cafe' && (n.cafe || 0) >= NEED[p].cafe + 6) continue; let d = 60; for (const o of put) if (o.t === t) d = Math.min(d, Math.hypot(o.b.x - q.b.x, o.b.z - q.b.z) + Math.abs(o.f - q.f) * 7); const v = (d + 8) / (3 + (n[t] || 0) * ({ gallery: 3, garden: 3, cafe: .4 }[t] || 1)) * (1 + hsh(q.b.id, q.f, 5) * .1); if (!best || v > best[0]) best = [v, t]; } set(q, best[1]); put.push(q); n[best[1]] = (n[best[1]] || 0) + 1; } }
    for (const q of net) if (!q.t) up.push({ ...q, net: 1 });
    // workplaces fill the lower floors, one tower after the other, so that a tower has a trade of its own
    const free2 = () => up.filter(q => !q.t); for (const b of T) { const n = b.hi - b.g, mine = up.filter(q => q.b === b && !q.net && !isSky(b, q.f)); if (b.lo < b.g) for (const q of mine) if (q.f === b.g - 1) set(q, 'works'); if (n > 11) { const q = mine.find(q => q.f === b.g + Math.round(n * .55)); if (q && !q.t) set(q, 'works'); } if (n > 24) { const q = mine.find(q => q.f === b.hi - 2); if (q && !q.t) set(q, 'works'); } }
    const order = [...T].sort((a, b) => hsh(a.id, 3, p) - hsh(b.id, 3, p)), todo = { ...WORK[p] }, names = Object.keys(todo); let at2 = 0; for (const b of order) { const mine = free2().filter(q => q.b === b && q.f < b.g + (b.hi - b.g) * .4).sort((a, c) => a.f - c.f); if (mine.length < 2) continue; let t = null; for (let i = 0; i < names.length; i++) { const c = names[(at2 + i) % names.length]; if (todo[c] > 0 && !(b.poly && c === 'store')) { t = c; at2 += i + 1; break; } } if (!t) break; for (const q of mine) if (todo[t] > 0) { set(q, t); todo[t]--; } }
    // farms: below the deck, then right under the roofs, where nobody has to be woken by the night shift
    let g = GROW[p]; for (const q of free2().filter(q => !isSky(q.b, q.f)).sort((a, c) => (a.f < a.b.g ? 0 : 1) - (c.f < c.b.g ? 0 : 1) || (a.net ? 0 : 1) - (c.net ? 0 : 1) || (a.b.hi - a.f) - (c.b.hi - c.f) || hsh(a.b.id, 7, a.f) - hsh(c.b.id, 7, c.f))) { if (!g) break; set(q, 'farm'); g--; }
    for (const q of free2()) set(q, hsh(q.b.id, 11, q.f >> 2) < .16 ? 'hotel' : 'flat');
    // a floor with doors to a deck or a terrace is no place for one front door after the other: people share it
    for (const { b, f } of up) if (['flat', 'hotel'].includes(b.prog[f]) && (b.doors[f] || []).some(d => !d.sky && (b.poly || intoRooms(b, f, d)))) b.prog[f] = 'shared';
  }
}
/** The trade of one shop on a floor of shops. */
const tradeAt = (b, f, u) => b.trade?.[f * 8 + u];
/** Trades go to the houses most people walk past; the other houses are homes. */
function planShops() {
  { let n = 0; for (const b of B) for (const f of b.shops || []) if (b.prog[f] === 'shops') units(b, f).forEach((u, i) => { (b.trade ??= {})[f * 8 + i] = TRADES[b.p][n++ * 7 % 16]; }); }
  HOUSES.forEach((h, i) => h.id2 = i); for (const p of PS) { const r = rng(31 + p), H = HOUSES.filter(h => h.p === p && !(h.host && !h.up)), n = Math.min(H.length * .55, 58) | 0, L = H.map(h => [Math.sqrt(flowOf(h)) + r() * 2 + (h.up ? 2 : 0), h]).sort((a, b) => b[0] - a[0]); for (const h of H) h.shop = null; const T = TRADES[p], food = T.filter(t => WARES[t]), other = T.filter(t => !WARES[t]), done = []; L.slice(0, n).forEach(([, h], i) => { const from = i % 5 < 2 ? food : other; let best = null; for (const t of from) { let d = 90; for (const o of done) if (o.shop === t) d = Math.min(d, Math.hypot(o.x - h.x, o.z - h.z) + Math.abs(o.y - h.y)); const v = d + r() * 20; if (!best || v > best[0]) best = [v, t]; } h.shop = best[1]; done.push(h); }); }
}
/** What the sign on a locked door says. */
const LOCKED = { home: 'Residents', staff: 'Staff only', closed: 'Closed' };
