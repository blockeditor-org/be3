// Doors that not everybody may open. Homes and workplaces have a lock with a small lamp beside it: red from outside, green while
// it is open. From inside they open by themselves. The player has no key but is let through all the same, by hand.
let atDoor = null; // the locked door in front of the player
/** The lock on a door right now, or null. Shops lock up when nobody is behind the counter. */
function lockNow(h, d) {
  if (d.lock) return d.lock; if (!d.till) { if (d.till === undefined) { const g = h.house, pl = g?.pl; d.till = d.shop !== undefined ? OUTS.find(o => o.staff.pl.b?.id === h.b.id && o.staff.pl.f === h.f && o.staff.u === d.shop) || null : g && g.shop && !d.lift && pl && OUTS.find(o => o.pl === pl) || null; } if (!d.till) return null; }
  if (!(d.look > game.time)) { d.look = game.time + 1.5; d.shut = !isOpen(d.till, clk); } return d.shut ? d.shutLock ??= { who: d.till.shop, level: 'closed', side: -1 } : null;
}
/** A shutter over a counter is up while somebody keeps the shop. */
const rolledUp = d => { if (!(d.look > game.time)) { d.look = game.time + 1.5; d.up = !!d.staff.o && isOpen(d.staff.o, clk); } return d.up; };
/** Which way the player stands to a door: true on the inside. */
const within = (d, k) => ((P.x - d.x) * Math.sin(d.a) + (P.z - d.z) * Math.cos(d.a)) * k.side > 0;
/** Should this door be open for the player? */
function opensFor(h, d, q, dt) {
  const k = lockNow(h, d); d.lk = k; if (!k || k.own) return q < 2.5; if (d.held > 0) d.held -= dt; if (within(d, k)) return q < 2.5; if (q < 1.15 && d.open > .5) d.held = Math.max(d.held || 0, .6);
  if (q < 2.6 && !(d.held > 0)) { const f = ((d.x - P.x) * -Math.sin(P.yaw) + (d.z - P.z) * -Math.cos(P.yaw)) / (Math.hypot(d.x - P.x, d.z - P.z) || 1); if (f > .72 && (!atDoor || q < atDoor.q)) atDoor = { d, k, q }; } return d.held > 0;
}
function openDoor() { if (!atDoor || bench) return false; atDoor.d.held = 4.5; { const { d, k } = atDoor, o = k.at ?? d.w / 2 + .28; pokeAt(d.x + Math.cos(d.a) * o, d.y + 1.14, d.z - Math.sin(d.a) * o); } sound.tone(740, .07, .1); sound.tone(990, .1, .1, .09); return true; }
/** The reader beside a locked door: a dark plate with a lamp. */
function reader(d, put) { const k = d.lk, s = Math.sin(d.a), c = Math.cos(d.a), o = k.at ?? d.w / 2 + .28, n = -k.side * (k.off ?? .075), x = d.x + c * o + s * n, z = d.z - s * o + c * n, on = d.open > .05; put(x, d.y + 1.02, z, d.a, .13, .24, .04, 0x23282e, 11, d.room); const m = -k.side * .024; put(x + s * m, d.y + 1.17, z + c * m, d.a, .07, .05, .012, on ? 0x5fe08a : k.own ? 0x5fe08a : 0xff4a3a, 14, d.room); }
const DOORS = 2400; // most door leaves and lamps drawn at once
