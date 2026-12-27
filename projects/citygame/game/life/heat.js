// What moves in the Kettle beside its people: bubbles round the coil, the wheels of the pumps, the hands of the dials, and the wet
// footprints of whoever has just climbed out of the pool, which are dry again after a minute (city/heat.js, city/bath.js).
const WETFEET = { L: null, life: 62 };
/** Everybody's ways out of the water, once a day is planned: person, segment. */
const wetWays = () => WETFEET.L ??= PEOPLE.flatMap(c => c.segs.filter((q, i) => q.a && !q.tr && c.segs[i - 1]?.s?.k === 'swim' && q.a.pl.site === HEAT9.site).map(q => [c, q]));
/** The prints, drawn anew five times a second. */
function wetSteps() {
  const s = HEAT9.site; if (!s || Math.hypot(camera.position.x - HEAT9.pool[0], camera.position.z - HEAT9.pool[2]) > 26 || camera.position.y < 3 || camera.position.y > 16) return;
  for (const [c, q] of wetWays()) {
    const since = mod(clk - q.t0); if (since > WETFEET.life + 30) continue; const l = legs(c, q).find(l => l.k === 'out'); if (!l) continue; const L = l.c[l.c.length - 1], step = .34 + .2 * (c.age < 12 ? 0 : 1), gone = clamp((since - (l.t0 - q.t0)) / (l.t1 - l.t0), 0, 1) * L; let i = 1;
    for (let n = 1; n < 34 && n * step < gone; n++) { const v = n * step; while (i < l.c.length - 1 && l.c[i] < v) i++; const a = l.P[i - 1], b = l.P[i], k = (v - l.c[i - 1]) / (l.c[i] - l.c[i - 1] || 1), y = lerp(a[1], b[1], k); if (y < 3.99 || Math.abs(b[1] - a[1]) > .02) continue; /* on level tiles only */ const age = (gone - v) / L * (l.t1 - l.t0) + Math.max(0, since - (l.t1 - q.t0)), dry = 1 - age / WETFEET.life - n * .022; if (dry <= .05) continue;
      const yaw = Math.atan2(b[0] - a[0], b[2] - a[2]), side = n & 1 ? .085 : -.085, x = lerp(a[0], b[0], k) + Math.cos(yaw) * side, z = lerp(a[2], b[2], k) - Math.sin(yaw) * side, w = Math.sqrt(dry), sn = Math.sin(yaw), cs = Math.cos(yaw); putGood(goodBalls, x + sn * .065, y + .004, z + cs * .065, yaw, .046 * w, .003, .062 * w, 0x85754f, 0, HEAT9.hall); putGood(goodBalls, x - sn * .075, y + .004, z - cs * .075, yaw, .034 * w, .003, .04 * w, 0x85754f, 0, HEAT9.hall); if (dry > .4) putGood(goodBalls, x + sn * .145, y + .004, z + cs * .145, yaw, .034, .003, .016, 0x85754f, 0, HEAT9.hall); }
  }
}
/** Every picture, for whoever stands at the window of the machine room or in it. */
function heatStep(cx, cy, cz) {
  const s = HEAT9.site; if (!s) return; const [X, Z] = toW(s.F, ...HEAT9.at); if (cy < 2.5 || cy > 8 || (X - cx) ** 2 + (Z - cz) ** 2 > 200) return; const t = game.time, R9 = HEAT9.room;
  for (let i = 0; i < 16; i++) { const k = beat(t * (1 + (i % 5) * .13) + i * 1.37, 3.1), a = i * 2.4 + Math.sin(t * 1.3 + i) * .3, r = .2 + (i * 7 % 5) * .09; ball(X + Math.sin(a) * r, HEAT9.y0 + .45 + k * 2.5, Z + Math.cos(a) * r, .012 + .024 * k * (.5 + hash1(i)), 0xffd9b0, R9); }
  if (s.tank?.v) { const [u, y9, v] = HEAT9.scale, [x, z] = toW(s.F, u, v); brick(x, y9 - .02 + tankNow(s) / s.tank.cap * 1.7, z, s.F.a + HPI, .14, .05, .03, 0xd9472f, 0, R9); }
  HEAT9.wheels.forEach(([u, y, v], j) => { const [x, z] = toW(s.F, u, v), H = flat(x, y, z, s.F.a), w = j ? t * .7 : t * 5.2; for (let i = 0; i < 4; i++) { const a = w + i * HPI; for (const [q, l] of [[.12, .1], [.22, .1]]) pbox(H, Math.cos(a) * q, Math.sin(a) * q - .025, 0, Math.abs(Math.cos(a)) * l + .035, .05, .05, 0xb8452f, 11, R9); } for (let i = 0; i < 10; i++) { const a = w + i * .628; pbox(H, Math.cos(a) * .28, Math.sin(a) * .28 - .035, 0, .1, .07, .06, i ? 0xb8452f : 0xe0b04c, 11, R9); } });
  const use = POWER.use ? clamp(powerAt().use / 9000, 0, 1) : .5; HEAT9.dials.forEach(([x, y, z, a, r], i) => { const v = [-1.2 + use * 2.4, .4 + Math.sin(t * .11) * .1, -.9 + use * .5, Math.sin(t * .6) * .12 + .8, Math.sin(t * 1.7) * .05 - .3][i], c = Math.cos(a), n = Math.sin(a); for (let k = 0; k < 4; k++) { const e = r * (.1 + k * .2), u = Math.sin(v) * e; brick(x + u * c, y + Math.cos(v) * e - .01, z - u * n, a, .02, .02, .006, 0x23282e, 0, R9); } });
}
