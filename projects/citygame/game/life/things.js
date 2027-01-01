// Things that last. A coat is worn at home, goes to the tailor, somebody else's mended coat comes back for it, and the worn
// one is on the shelf again by the time the next customer needs it. Books and kites go round the same way, only that they
// are lent. Café plates go from the clean stack to a table, to the tray, through the sink and back. As many of each at
// midnight as the midnight before.
/** Per trade: [things, one of them, lent?, colour ready, colour worn, width, height, depth, what is done to it]. */
const THING = {
  Cobbler: ['pairs of shoes', 'pair of shoes', 0, 0x9a4a2a, 0x6b625a, .22, .1, .27, 'resoled'], Tailor: ['jackets', 'jacket', 0, 0x2f6f8f, 0x77787a, .3, .08, .34, 'mended'], Suits: ['suits', 'suit', 0, 0x2a3350, 0x6c6e78, .3, .08, .38, 'pressed'],
  Hats: ['hats', 'hat', 0, 0xb8452f, 0x857a70, .26, .13, .26, 'brushed'], 'Lab coats': ['lab coats', 'lab coat', 0, 0xf7f7f2, 0xb9b39c, .3, .07, .36, 'washed'], Keys: ['locks', 'lock', 0, 0xe0b04c, 0x6f6a5c, .12, .15, .07, 'cleaned'],
  Clocks: ['clocks', 'clock', 0, 0xe8c060, 0x7d7566, .17, .2, .1, 'set'], Optics: ['pairs of glasses', 'pair of glasses', 0, 0x2f7f7c, 0x70757a, .17, .06, .08, 'polished'], Lenses: ['lenses', 'lens', 0, 0x8fc7d8, 0x7a8285, .12, .12, .12, 'polished'],
  Repairs: ['heaters', 'heater', 0, 0xe07a50, 0x7b6f69, .3, .26, .14, 'repaired'], Drones: ['drones', 'drone', 0, 0xf0c84a, 0x77736a, .34, .09, .34, 'repaired'], Radio: ['radios', 'radio', 0, 0xc0653a, 0x6e645c, .26, .17, .1, 'tuned'],
  Scooters: ['scooter wheels', 'scooter wheel', 0, 0x3fa39a, 0x5f6664, .08, .24, .24, 'oiled'], Oxygen: ['air bottles', 'air bottle', 0, 0x4a90c0, 0x8a9298, .13, .36, .13, 'refilled'], Baskets: ['baskets', 'basket', 0, 0xd9b877, 0x9a7c4c, .3, .2, .22, 'woven again'], Candles: ['candles', 'candle', 0, 0xfff0c8, 0xb8a888, .08, .2, .08, 'poured again'], Seeds: ['jars of seeds', 'jar of seeds', 0, 0x7aa840, 0x9b9484, .11, .15, .11, 'filled again'],
  Books: ['books', 'book', 1, 0x3c6fa8, 0x3c6fa8, .16, .05, .23, 'put back in order'], Records: ['records', 'record', 1, 0x7a3f78, 0x7a3f78, .31, .03, .31, 'put back in order'], Prints: ['prints', 'print', 1, 0xd9a441, 0xd9a441, .3, .03, .4, 'put back in order'], Kites: ['kites', 'kite', 1, 0xff6a4d, 0xff6a4d, .4, .03, .4, 'untangled'], Chess: ['chess sets', 'chess set', 1, 0x5b3f2c, 0x5b3f2c, .34, .07, .34, 'counted'],
};
/** The next moment from t on when somebody stands behind the counter. */
const staffed = (o, t) => { for (let k = 0; k < 144; k++) if (isOpen(o, t + k * 20) && isOpen(o, t + k * 20 + 4)) return t + k * 20; return t; };
function durables(homeward) {
  const hands = c => { c.g ??= acct('d', 'hands', 'in hand'); c.b ??= acct('w', 'hands', 'worn in hand'); }, D = game.durable = { swaps: 0, none: 0, plates: 0 };
  for (const o of OUTS) { if (o.cafe) { o.pc = acct('p', 'plates', 'clean plates'); o.pd = acct('p', 'plates', 'plates to wash'); } else if (THING[o.shop]) { o.g = acct('d', 'ready', 'shelf of things'); o.b = acct('w', 'bench', 'bench'); o.th = THING[o.shop]; o.last = 0; o.calls2 = []; } }
  for (const c of PEOPLE) for (const q of c.segs) if (!q.a && q.ev && q.ev.k === 'shop' && q.ev.o.th) q.ev.o.calls2.push([q.t0 + Math.min(4, (q.t1 - q.t0) / 2), c, q]);
  for (const o of OUTS) if (o.th) for (const [t, c, q] of o.calls2.sort((a, b) => mod(a[0]) - mod(b[0]))) {
    const a = homeward(c, q.t0, -1), z = homeward(c, q.t1, 1); if (a === null || z === null) { D.none++; continue; } hands(c); c.hg ??= acct('d', 'home', 'at home'); c.hb ??= acct('w', 'home', 'worn at home'); D.swaps++; q.ev.t = t; q.ev.th = o.th;
    const t8 = t - 1.4, t9 = t + 1.4; handOver(a, c.hb, c.b, 1); handOver(t8, c.b, o.b, 1); deal(o, t8, c, 'worn', 1, o.th, q.s); handOver(t9, o.g, c.g, 1); deal(o, t9, c, 'item', 0, o.th, q.s); handOver(z, c.g, c.hg, 1);
    let use = null; for (const s of c.segs) if (!s.a && s.t0 >= z && isHome(c, s.s) && s.act !== 'asleep') { use = (s.t0 + s.t1) / 2; break; } handOver(use ?? z + 1, c.hg, c.hb, 1); // used until it needs doing again
    let m = staffed(o, Math.max(mod(t) + 70, o.last + 45)); if (m > mod(t) + DAYS - 20) m = mod(t) + 5; o.last = m; handOver(m, o.b, o.g, 1); if (!o.th[2]) (o.mends ??= []).push(m); for (const s of c.segs) if (s.a && s.t0 >= a - .01 && s.t1 <= z + .01 && !s.hold) s.hold = 'thing';
  }
  for (const c of PEOPLE) for (const q of c.segs) if (!q.a && q.ev && q.ev.k === 'meal' && q.ev.o.pc) { const o = q.ev.o; c.pl ??= acct('p', 'plates', 'plate in use'); const z = q.ev.back ? q.ev.back.t0 + 2 : q.t1 - 1; handOver(q.ev.t, o.pc, c.pl, 1); handOver(z, c.pl, o.pd, 1); handOver(staffed(o, z + 24), o.pd, o.pc, 1); D.plates++; }
}
/** What somebody has with them from a shop, in words. */
function carriedThing(c) { const g = c.g ? level(c.g, c.T) : 0, b = c.b ? level(c.b, c.T) : 0; if (!g && !b) return null; let v = null, bd = 1e9; for (const q of c.segs) if (!q.a && q.ev?.th) { const d = g ? c.T - q.ev.t : q.ev.t - c.T; if (d >= 0 && d < bd) { bd = d; v = q; } } return v ? { th: v.ev.th, g: g > 0 } : null; }
const thingWords = r => { const n = r.th[1], an = /^[aeiou]/.test(n) ? 'an ' : 'a '; return r.th[2] ? an + n : r.g ? an + n : 'a worn ' + n; };
const thingAt = (x, y, z, a, th, ok, room, s = 1) => { brick(x, y, z, a, th[5] * s, th[6] * s, th[7] * s, ok ? th[3] : th[4], ok ? 0 : 17, room); if (th[2] || th[6] < .12) brick(x, y + th[6] * s, z, a, th[5] * s * .7, .008, th[7] * s * .7, ok ? 0xf7f3ea : 0x8a857c, 0, room); };
