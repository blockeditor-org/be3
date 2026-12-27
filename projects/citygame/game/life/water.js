// What of the water moves by itself: the marks on the roof tanks, and what springs from the fountains.
function waterStep(cx, cz) {
  for (const b of B) { const K = b.tank; if (!K?.v || Math.abs(b.x - cx) > 130 || Math.hypot(b.x - cx, b.z - cz) > 130) continue; const u = tankNow(b) / K.cap, y = b.hi * FH + K.y0 + .16 + u * (K.h - .36); for (const s of [-1, 1]) { const [x, z] = toW(b.F, K.x + .04, K.z + s * (K.r + .09)); brick(x, y - .05, z, b.a, .34, .1, .05, 0xd9472f, 0, 0); } }
}
Object.assign(MACHINES, {
  /** The wash going round behind the glass of a big drum. */
  tumble: (H, t, k, m, r) => { for (let i = 0; i < 6; i++) { const u = t * 2.6 + m.c * 2 + i * 1.047, d = .19 + (i & 1) * .07, O = turnedIn(H, 0, 0, 0, k > .02 ? u : i * .5 - 3.2); pbox(O, d, -.06, 0, .15, .12, .012, WASHED[i & 3], 4, r); } },
  /** Four arcs of drops from the top of a fountain into its basin. */
  jet: (H, t, k, m, r) => { for (let i = 0; i < 20; i++) { const a = (i & 3) * HPI + .785, u = (t * .9 + i * .1618) % 1, d = u * .95; pball(H, Math.cos(a) * d, .1 + u * 1.1 - u * u * 2.15, Math.sin(a) * d, .02 + (i % 3) * .006, i & 1 ? 0xd4eef8 : 0xf8fdff, r); } },
});
/** Folding a sheet on a table: smooth it, one half over the other, and on to the pile. */
CHORE.fold = (c, t, b) => { const u = beat(t, 6), y = b.y + .05, k = between01(u, .3, .5) * (1 - between01(u, .7, .8)), e = u < .3 ? swing9(t, 5, .1) : 0; pair9(c, e, b.d + .16 + k * .1, y + Math.sin(k * Math.PI) * .22 + .02, lerp(.24, .12, k), u < .85 ? 'rag' : null); watch(c, e, .5, y); };
HUMS.tumble = [130, .6, .16, .4]; HUMS.jet = [2400, .5, .035, .4];
