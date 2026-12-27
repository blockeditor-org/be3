// How full the tanks on the roofs are. Whoever turns on a tap takes water out of the tank of the tower they are in; the pumps fill them
// all again between ten in the evening and five in the morning, when few people want any. In litres, by half hours.
const PUMPS = { from: 44, n: 14 }, FULL9 = 10; // half hours after midnight; the day of a tank begins at five, when it is full
const tanks9 = () => [...B, ...SITES].filter(b => b.tank); // those on the roofs, and those of the bath and the glasshouse
function waterDay() {
  for (const b of tanks9()) b.tank.use = new Array(48).fill(0);
  for (const c of PEOPLE) for (const q of c.segs) { const l = !q.a && LITRES[q.s.k], K = l && (q.s.pl.b || q.s.pl.site)?.tank; if (K) K.use[Math.floor(mod(q.t0 + 2) / 60) % 48] += l; }
  for (const b of tanks9()) { const K = b.tank, all = K.all = K.use.reduce((s, v) => s + v, 0), v = K.v = new Array(48); const pump = Math.max(all * 1.4 / PUMPS.n, ...K.use.filter((_, k) => (k - PUMPS.from + 48) % 48 < PUMPS.n)); let now = 0, low = 0; /* a float shuts the valve when it is full */ for (let i = 0; i < 48; i++) { const k = (FULL9 + i) % 48, on = (k - PUMPS.from + 48) % 48 < PUMPS.n; v[k] = now; low = Math.min(low, now); now = Math.min(0, now + (on ? pump : 0) - K.use[k]); } K.cap = Math.max(200, Math.ceil(-low * 1.2 / 100) * 100); v.forEach((q, k) => { v[k] = Math.round(K.cap + q); }); }
}
/** Litres in the tank of a tower now. */
const tankNow = (b, t = clk) => { const h = mod(t) / 60, k = Math.floor(h) % 48; return lerp(b.tank.v[k], b.tank.v[(k + 1) % 48], h - Math.floor(h)); };
const pumping = (t = clk) => (Math.floor(mod(t) / 60) - PUMPS.from + 48) % 48 < PUMPS.n;
