// The mills behind the lanes of Warren, where worn things become new without the furnace: cloth goes through the rag room, the spinning
// room and the weaving room, glass is melted and ground, old paper is stirred to pulp and rolled. Whoever keeps a room carries what is
// ready to the next. Also what is used up in small doses all day and comes round again: paper and water.
const MILLS = { cloth: { kinds: ['rags', 'spin', 'weave'], what: ['cloth', 'felt', 'cane'], rooms: [] }, glass: { kinds: ['kiln', 'grind'], what: ['jars', 'glass'], rooms: [] }, paper: { kinds: ['pulp', 'paper'], what: ['paper', 'paper'], rooms: [] } };
/** What is made anew here; everything else goes back into the furnace. */
const MADE_IN = { cloth: 'cloth', felt: 'cloth', cane: 'cloth', glass: 'glass', jars: 'glass' }, millOf = o => MADE_IN[SPARES[o.shop]] || 'oven';
function openMills() { for (const m of Object.values(MILLS)) m.rooms = m.kinds.map(k => BACKS.find(n => n.kind === k)).filter(Boolean).map(n => ({ n, trips: [] })); }
/** A shift at one machine. Every few minutes a crate goes to the next room, if there is one. */
function millShift(c, until, now, go, stay) {
  const s = c.job.s, m = MILLS[s.back.chain], i = m.rooms.findIndex(q => q.n === s.back), next = m.rooms[i + 1], to = next?.n.slots.find(q => q.brings && q.n >= 0), S = c.segs; if (S[S.length - 1].s !== s && !go(s, 5, 'at work')) return stay(until - now(), 'at work'); c.craft = m.what[i];
  while (to && until - now() > 150) { stay(70 + c.r() * 60, 'at work'); const far = between(s, to) / WALK * 2.6 + 30; if (until - now() < far) break; const i0 = S.length; if (!go(to, 6, 'at work')) continue; const w = S.slice(i0).find(q => q.a); if (w) w.hold = 'crate'; m.rooms[i].trips.push([w ? w.t0 : now() - 6, S[S.length - 1].t0 + 1.5]); let ok = false; for (let k = 0; k < 20 && !ok; k++) if (!(ok = go(s, 5, 'at work'))) stay(4, 'at work'); if (!ok) break; } if (until > now()) stay(until - now(), 'at work');
}
/** n parts a day through all rooms of a mill; gives where they go in and where they come out. */
function milled(kind, cls, m, n) {
  m.n = n; for (const q of m.rooms) q.has = acct(kind, cls, q.n.name); const way = acct(kind, cls, 'on the way'); m.rooms.forEach((q, i) => { const z = m.rooms[i + 1]; if (!z) return; const L = q.trips.length ? q.trips : [[3 * HOUR, 3 * HOUR + 60]]; L.forEach(([a, b], j) => { const k = Math.floor(n * (j + 1) / L.length) - Math.floor(n * j / L.length); handOver(a, q.has, way, k); handOver(b, way, z.has, k); }); }); return [m.rooms[0].has, m.rooms[m.rooms.length - 1].has];
}
const LITRES = { wc: 6, wash: 2, cook: 3, laundry: 45, shower: 35, brew: 1, water: 5, drink: 1, farm: 6, swim: 12 };
/** Every tap, sheet and letter of the day, at the moment somebody uses it. */
function smallThings() {
  const p = n => acct('sheet', n, n), w = n => acct('water', n, n), tank = w('tank'), used = w('used'), clean = w('clean'), shelf = p('shelf'), desk = p('desk'), box = p('postbox'), lob = p('letterbox'), old = p('oldpaper'), W9 = [], mail = []; let sheets = 0, letters = 0, taps = 0; const visit = [];
  for (const c of PEOPLE) for (const q of c.segs) if (!q.a) { const l = LITRES[q.s.k]; if (l) { handOver(q.t0 + 2, tank, used, l); taps += l; } if (q.s.k === 'copy') visit.push([q.t0 + 3, 'copy']); else if (q.s.k === 'post') visit.push([q.t0 + 2.4, 'post']); else if (q.s.k === 'mail') mail.push(q.t0 + 4); }
  for (const [t, k] of visit) if (k === 'copy') { sheets += 4; handOver(t, shelf, desk, 4); handOver(t + 2 * HOUR, desk, old, 4); } else { letters++; handOver(t, shelf, box, 1); } mail.sort((a, b) => a - b); const M9 = mail.length ? mail : [9 * HOUR]; M9.forEach((t, j) => { const k = Math.floor(letters * (j + 1) / M9.length) - Math.floor(letters * j / M9.length); handOver(t, box, lob, k); handOver(t + 9 * HOUR, lob, old, k); });
  if (MILLS.paper.rooms.length) { const n = sheets + letters, [a, b] = milled('sheet', 'mill', MILLS.paper, n); handOver(2.6 * HOUR, old, a, n); handOver(2.6 * HOUR, b, shelf, n); } else handOver(2.6 * HOUR, old, shelf, sheets + letters);
  for (let k = 0; k < 48; k++) { const n = Math.floor(taps * (k + 1) / 48) - Math.floor(taps * k / 48); handOver(k * 60 + 30, used, clean, n); handOver(k * 60 + 58, clean, tank, n); } rainWater(tank, used, clean, w); settle(tank, 20000); for (const a of ACCTS) if (a.kind === 'sheet' || a.kind === 'water' && a !== tank) settle(a, a === shelf ? 200 : 0); game.small = { taps, sheets, letters }; inClasses(a => a.kind === 'sheet' || a.kind === 'water'); waterDay();
}
/** What it rains comes out of the tanks: a litre and a bit for every square metre under the open sky. Most of it runs off the streets into the
 *  drains, the rest dries off or goes through the leaves of the gardens, hangs in the air, and is caught again where the air is cooled. */
const SHOWER = 14400; function rainWater(tank, used, clean, w) {
  const ground = w('ground'), damp = w('damp'); for (const W of WEATHER) for (const [a, b] of W?.rain || []) { const n = SHOWER / 10, l = (b - a) * HOUR; for (let i = 0; i < 10; i++) { const t = a * HOUR + (i + .5) * l / 10; handOver(t, tank, ground, n); handOver(t + 34, ground, used, n * .7); handOver(t + 60, used, clean, n * .7); handOver(t + 110, clean, tank, n * .7); handOver(t + 90 + i * 16, ground, damp, n * .3); handOver(t + 420 + i * 40, damp, clean, n * .3); handOver(t + 480 + i * 40, clean, tank, n * .3); } }
}
const PAPER9 = [['shelf', 'Blank, by the copiers'], ['desk', 'On desks'], ['postbox', 'In post boxes'], ['letterbox', 'In letterboxes'], ['oldpaper', 'Read, thrown away'], ['mill', 'In the paper mill']], WATER9 = [['tank', 'Clean, in the tanks'], ['used', 'Down the drain today'], ['clean', 'In the filters'], ['ground', 'Rained on streets and beds'], ['damp', 'As damp in the air']];
/** The third page of the books. */
function drawBooks3(d) {
  const a = bookRows(PAPER9), b = bookRows(WATER9); d.draw('3' + clockText().slice(0, 4) + a.map(r => r[1]) + b.map(r => r[1]), (x, w, h) => { x.fillStyle = PAPER; x.fillRect(0, 0, w, h); x.fillStyle = INK; font(x, 700, 76); x.fillText("The city's books", 50, 100); const list = (R, x0, x1, title) => { x.fillStyle = TEAL; font(x, 600, 46); x.textAlign = 'left'; x.fillText(title, x0, 185); R.forEach((r, i) => { const y = 260 + i * 70, l = i === R.length - 1; if (l) { x.fillStyle = INK; x.fillRect(x0, y - 46, x1 - x0, 4); } x.fillStyle = INK; font(x, l ? 700 : 500, 42); x.textAlign = 'left'; x.fillText(r[0], x0, y); font(x, 700, 46); x.textAlign = 'right'; x.fillText(r[1].toLocaleString('en'), x1, y); }); x.textAlign = 'left'; }; list(a, 50, 800, 'Sheets of paper'); list(b, 880, 1550, 'Litres of water'); x.fillStyle = TEAL; font(x, 500, 34); x.fillText('Every glass has been drunk before, and rained.', 880, 740); });
}
