// What opens under the player's hand: wardrobes, fridges, cupboards, drawers and lockers, curtains that dim the room they hang in, light
// switches, radios, and books that have a page to read. The things that open are the same ones people open during their day
// (`moving()` in city/rooms.js, life/stores.js); `lent` keeps one open for a while for whoever pressed it.
/** Where a hand takes hold, in the frame of the thing, how close the view must pass, and what is said. */
const OPENS = { wardrobe: [0, 1.2, .3, .5, 'the wardrobe'], fridge: [0, 1.3, .02, .3, 'the fridge'], cupboard: [0, .45, .42, .4, 'the cupboard'], drawer: [0, .36, .37, .2, 'the drawer'], locker: [0, 1.1, .4, .5, 'a locker'], curtains: [0, 0, -.05, .6, 'the curtains'] };
const isAjar = m => m.k === 'curtains' ? !isShut(m) : m.lent > game.time;
/** Something in front of the player that opens. */
function openAhead(E) {
  let best = null, bd = 1; for (const c of nearRooms()) { const L = c.spots.movers, pl = c.pl || c.house?.pl; if (!L) continue; for (let i = 0; i < L.length; i++) { const q = L[i], o = OPENS[q.k]; if (!o || Math.abs(q.x - P.x) > 3 || Math.abs(q.z - P.z) > 3 || Math.abs(q.y - P.y) > 3) continue; const s = Math.sin(q.yaw), n = Math.cos(q.yaw), low = q.k === 'fridge' && q.c.h < 1, w = reachOf(E, q.x + o[0] * n + o[2] * s, q.y + (low ? .5 : o[1]), q.z - o[0] * s + o[2] * n, 2.2, o[3]); if (w === null || w >= bd) continue; const f = q.k === 'curtains' ? -1 : 1; if (((P.x - q.x) * s + (P.z - q.z) * n) * f < 0) continue; bd = w; best = { m: pl?.slots.movers?.[i] || q, at: [q.x + o[2] * s, q.y + o[1], q.z + o[2] * n], what: o[4] }; } }
  if (!best) return null; const d = [best.at[0] - E[0], best.at[1] - E[1], best.at[2] - E[2]], l = Math.hypot(...d), h = castRay(new THREE.Vector3(E[0], E[1], E[2]), new THREE.Vector3(...d.map(v => v / l)), l); if (h && h.t < l - .55) return null;
  return { do: 'use', opens: best.m, at: best.at, say: `${isAjar(best.m) ? best.m.k === 'curtains' ? 'draw' : 'close' : 'open'} ${best.what}` };
}
function openIt({ opens: m, at }) {
  if (m.k === 'curtains') { m.shut = !isShut(m); sound.burst(2600, .35, .12); } else { const o = isAjar(m); if (m.k === 'locker' && !o) m.no ??= Math.floor(hsh(m.x * 4 | 0, m.z * 4 | 0) * m.c.n); m.lent = o ? 0 : game.time + 14; sound.burst(o ? 500 : 900, .12, .16); } pokeAt(...at);
}
/** Drawn curtains keep the daylight out of the room, by as much of its glass as they cover. */
function drapes() {
  for (const c of nearRooms()) { const L = c.spots.movers; if (!L) continue; const A = c.drapes ??= L.map((q, i) => [q, i]).filter(([q]) => q.k === 'curtains'); if (!A.length) continue; const pl = c.pl || c.house?.pl; let key = 0; for (const [q, i] of A) { const m = pl?.slots.movers?.[i] || q; if ((m.speed ?? 0) > .5) key |= 1 << (i & 30); } if (key === c.drawn9) continue; c.drawn9 = key;
    const W = new Map(); for (const [q, i] of A) { const m = pl?.slots.movers?.[i] || q, id = q.room; if (!id) continue; const e = W.get(id) || [0, 0], g = q.c.w * q.c.h; e[0] += g; if ((m.speed ?? 0) > .5) e[1] += g; W.set(id, e); }
    c.glass9 ??= new Map(); for (const [id, [all, shut]] of W) { const o = id * OPENN; if (!c.glass9.has(id)) c.glass9.set(id, [7, 15, 23].map(k => openData[o + k])); c.glass9.get(id).forEach((v, k) => { openData[o + 7 + k * 8] = v * (1 - .86 * shut / all); }); openRow(id); } }
}
/** The light of the room the player is in, on or off until they leave the storey. */
function flick() { const id = disp.room || 0; for (const c of nearRooms()) if (id && c.rooms?.includes(id)) { (c.hand9 ??= new Map()).set(id, roomData[id * 12 + 11] > .5 ? 0 : 1); return true; } return false; }
// ---------- what the books say
const BOOKS = [
  ['Soup for forty', 'Begin the evening before. Beans want a night of water, and so does the cook. Fry the onions until the neighbours come to ask, then add whatever the market could not sell: a bent carrot is still a carrot. Never salt before the beans are soft. Keep one ladle back in the pot for tomorrow. It is not thrift, it is how tomorrow’s soup learns what soup is.'],
  ['The lift keeper’s handbook', 'A lift that stops is not broken. It is waiting for somebody to find out what it is afraid of. Look at the doors first; it is nearly always the doors. Clean the sill with a brush, not with your sleeve. Then ride it to the top and back with your eyes shut. You will hear a dry roller long before you see one.'],
  ['Moss and other neighbours', 'It takes a pinch of moss two years to cross a paving stone, and it has never once turned back. Where the lamps are warm it grows on the side away from them. Children who are told not to walk on it will walk on it. This does it no harm at all; that is how it travels.'],
  ['Letters I did not send', 'You can see our window from the rail by the station, third light from the left, the yellow one. I have stood there twice now. The first time it was on. The second time it went on while I was looking, and I thought: somebody has come home. Then I remembered who lives there, and went up.'],
  ['How the train is kept', 'She is washed at night, walked through by one person with a lamp, and forgiven whatever she did that day. Seats are mended the same evening, because a torn seat invites a second tear. Umbrellas go to the shelf by the stairs. Nobody has yet explained the umbrellas.'],
  ['A short history of chairs', 'In the first years there were four hundred people and ninety chairs, and one learned a good deal about one’s friends. Later there were enough. It is remarkable how little anybody missed the queue, and how often they still speak of who used to give up their place.'],
  ['Growing under lamps', 'Lettuce does not know that it lives on a shelf. Keep the light on for sixteen hours, the water moving, and your thumbs out of the roots. When the lower leaves turn yellow it is hungry; when the upper ones do, you are too generous. Sing if you like. It has been measured, and it helps the grower.'],
  ['The Warren, lane by lane', 'Every lane goes somewhere, though not always where it says. If you are lost, stand still and listen: the pumps are below you, the kitchens are where the talking is, and a draught always comes from a door. Ask an old person for directions only when you have the afternoon.'],
  ['Mending cloth', 'Match the thread to the shade, not to the light. A patch should be cut round, for corners lift. If the hole is in the knee, the other knee is next; do both and call it a fashion. There is a coat in our street that has been three coats, and nobody can say which of them it is.'],
  ['Rules for the baths', 'Wash before you go in. Do not discuss work. The old men in the corner were here first and will be here last. Whoever falls asleep is woken gently by whoever notices. What is said in the steam is not repeated in the changing room, except if it is about the soup.'],
  ['Night on the deck', 'People think it is dark out there. It is not dark; it is only that nothing is in the way. After an hour the eye gives up looking for an edge, and that is when the other platform seems nearest, with all its kitchens lit. I have waved. One does. Somebody waved back once, or shook out a cloth.'],
  ['The clockmaker’s almanac', 'All clocks here are set by the bell, and the bell is set by Marta, and Marta says she goes by the bakery. The baker has been asked. He gets up when he hears the pipes. So the day begins with the pipes, and nobody has had to wind it yet.'],
];
const page9 = q => BOOKS[(q.n9 + (q.page || 0)) % BOOKS.length];
/** The book in the player's hands: an opened page. */
function showPage(q) {
  const D = disp.book9 ??= (() => { const d = new Display(620, 800, .95); d.m = d.mesh(.31, .4); d.m.frustumCulled = false; scene.add(d.m); return d; })(); D.m.visible = !!q; if (!q) return; const [t, s] = page9(q); D.m.position.set(...camAt(0, -.05, .52)); D.m.quaternion.copy(camera.quaternion);
  D.draw(t, (x, w, h) => { x.fillStyle = PAPER; x.fillRect(0, 0, w, h); x.fillStyle = INK; font(x, 700, 38); x.fillText(t, 52, 92); x.fillRect(52, 116, w - 104, 3); font(x, 400, 31); let l = '', y = 172; for (const v of s.split(' ')) { if (x.measureText(l + ' ' + v).width > w - 104) { x.fillText(l, 52, y); y += 43; l = v; } else l += (l ? ' ' : '') + v; } x.fillText(l, 52, y); font(x, 400, 24); x.fillText(String(12 + BOOKS.indexOf(page9(q)) * 7), w / 2 - 12, h - 36); });
}
// ---------- what is on the radio: a waltz, something slow at night, and a march of the brass band
const STATIONS = [[.2, [262, 392, 330, 392, 330, 392, 294, 440, 349, 440, 349, 440, 247, 392, 294, 392, 330, 392]], [.42, [220, 262, 330, 294, 262, 220, 196, 220, 247, 262, 247, 196]], [.16, [349, 349, 440, 523, 440, 349, 392, 0, 392, 466, 392, 330, 349, 0, 262, 0]]];
function radioOn(q) { const S = STATIONS[(q.page || 0) % STATIONS.length], i = q.beat9 = (q.beat9 ?? -1) + 1, f = S[1][i % S[1].length], d = Math.hypot(q.at[0] - P.x, q.at[2] - P.z); if (f) { sound.tone(f, S[0] * 1.7, .05 * (1 - d / 9)); if (i % 3 === 0) sound.tone(f / 2, S[0] * 2.5, .035 * (1 - d / 9)); } return S[0]; }
Object.assign(FIXTURES, {
  bookshelf: { say: 'open a book', len: 60, near: 1.8, book: 1, read: q => page9(q)[1], again: q => { q.page = (q.page || 0) + 1; q.t = 0; sound.burst(3200, .12, .1); }, more: 'turn the page' },
  radio: { say: 'turn the radio on', len: 150, power: 1, play: radioOn, again: q => { q.page = (q.page || 0) + 1; q.beat9 = -1; if (q.page >= STATIONS.length) q.t = 1e9; sound.burst(1500, .2, .1); }, more: q => (q.page || 0) + 1 >= STATIONS.length ? 'turn the radio off' : 'try another station' },
  'light switch': { say: 'press the light switch', len: .3, power: 1, start: flick }, 'floor lamp': { say: 'press the switch of the lamp', len: .3, power: 1, start: flick },
});
