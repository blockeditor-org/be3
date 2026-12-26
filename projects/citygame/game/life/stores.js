// What is kept in things, drawn while somebody looks: the coats and shoes of those who are at home, and doors, drawers and curtains
// that open under a hand. days/stores.js says when.
const STORED = { hall: 'coat', pegs: 'peg', locker: 'locker', cabin: 'change', cupboard: 'plates', drawer: 'drawer' };
/** How far through a stop somebody is: seconds since the coat was on. */
const stopTime = (c, s) => { const q = c.segs[c.i]; if (!q || q.a || q.s !== s) return null; const t = c.T - q.t0; return q.dir > 0 ? t : q.t1 - q.t0 - t; };
const userOf = m => { const s = m.op, c = s?.by; return c && (s.occ ?? -9) >= crowdNow.tick - 1 && c.segs[c.i].s === s ? c : null; };
const SOCKS = [0xe8e2d4, 0x4a5560, 0x8a4a44, 0x5f7a6a];
/** What garb on somebody's peg: a coat, a hat or a bag, each as its colour. */
const garb = c => { if (c.hung) return c.hung; const o = outfit(c, false), n = outfit(c, false, true), has = k => o.W.includes(k) && !n.W.includes(k); return c.hung = { coat: has('jacket') ? o.over : 0, tails: has('tails'), scarf: has('scarf') ? o.accent : 0, hat: ['beanie', 'visor', 'sunhat', 'helmet', 'toque'].some(has) ? o.accent : 0, bag: has('pack') || has('satchel') ? o.accent : 0, shoe: o.shoe, h: tall(c) }; };
/** A coat hanging by its collar at the top of a frame. */
function coatOn(H, x, y, z, g, r, w = 1) {
  if (g.coat) { const l = (g.tails ? .78 : .58) * g.h; pbox(H, x, y - l, z, .24 * w, l * .72, .075, g.coat, 4, r); pbox(H, x, y - l * .3, z, .18 * w, l * .3, .07, g.coat, 4, r); for (const s of [-1, 1]) pbox(H, x + s * .115 * w, y - l * .86, z + .012, .06 * w, l * .74, .065, g.coat, 4, r); pbox(H, x, y - l * .97, z + .038, .008, l * .85, .004, 0x2a2622, 0, r); }
  if (g.scarf) pbox(H, x - .04 * w, y - .46, z + .05, .05 * w, .46, .025, g.scarf, 4, r); if (g.bag) { const u = g.coat ? .05 : 0; pbox(H, x + u, y - .5, z + .07, .2 * w, .24, .09, g.bag, 4, r); pbox(H, x + u, y - .28, z + .07, .02, .28, .012, g.bag, 4, r); } if (g.hat) { pbox(H, x, y - .02, z + .045, .15 * w, .09, .13, g.hat, 4, r); pbox(H, x, y - .035, z + .075, .16 * w, .018, .17, g.hat, 4, r); }
}
const shoePair = (H, x, y, z, g, r) => { for (const s of [-1, 1]) { pbox(H, x + s * .045, y, z, .068, .05, .235 * g.h, g.shoe, 0, r); pbox(H, x + s * .045, y + .05, z - .05 * g.h, .064, .035, .12 * g.h, g.shoe, 0, r); } };
/** Everybody's own peg and place on the rack. */
function pegsFor(H, m, r, L, w, y, low, slotOf) {
  const n = L.length, d = Math.min(.3, w / Math.max(1, n)); for (let i = 0; i < n; i++) { const c = L[i]; if (!c) continue; segNow(c); const u = m.op ? stopTime(c, m.op) : null, off = offNow(c), here = off && off[2] === slotOf, g = garb(c), x = (i - (n - 1) / 2) * d; if (u === null ? here : u > 2.4) coatOn(H, x, y, .075, g, r, Math.min(1, d / .27)); if (low !== null && (u === null ? here : u > 5)) shoePair(H, x, low, .19, g, r); }
}
/** The door of a locker or a cupboard, turned open by a about its left edge. */
const doorTurn = (H, x, y, z, w, h, k, c, mat, r) => { const cs = Math.cos(k * 1.7), sn = Math.sin(k * 1.7), O = TURNED; for (let i = 0; i < 3; i++) { const X = H[3 + i], Y = H[6 + i], Z = H[9 + i]; O[i] = H[i] + X * x + Y * y + Z * z; O[3 + i] = X * cs + Z * sn; O[6 + i] = Y; O[9 + i] = Z * cs - X * sn; } pbox(O, w / 2, 0, .012, w, h, .022, c, mat, r); };
Object.assign(MACHINES, {
  hall: (H, t, k, m, r) => { m.folk ??= PEOPLE.filter(c => m.op && c.bed.pl === m.op.pl && c.bed.u === m.op.u); pegsFor(H, m, r, m.folk, m.c, 1.62, m.low ?? .02, 1); },
  pegs: (H, t, k, m, r) => { const n = Math.round(m.c / .3); if (!m.folk) { const s = m.op, all = s ? PEOPLE.filter(c => c.segs.some(q => !q.a && q.s === s)) : []; m.folk = Array.from({ length: n }, (_, i) => all[i]); } pegsFor(H, m, r, m.folk, m.c, 1.17, null, 2); },
  locker: (H, t, k, m, r) => { const c = userOf(m); if (c) m.no = c.id % m.c.n; if (k < .02 || m.no === undefined) return; const { n, p, h, d, col } = m.c, x = (m.no - n / 2) * p + .012; pbox(H, x + p / 2, .12, d + .003, p - .03, h - .14, .006, 0x1c2024, 0, r); pbox(H, x + p / 2, h * .62, d + .008, p - .05, .02, .008, 0x6b7478, 11, r); const g = c && garb(c); if (g && (stopTime(c, m.op) ?? 0) > 3) { pbox(H, x + p / 2, h * .3, d + .01, p * .5, h * .28, .012, g.coat || g.bag || 0x5b6a78, 4, r); pbox(H, x + p / 2, .13, d + .01, p * .6, .09, .014, g.shoe, 0, r); } doorTurn(H, x, .1, d + .004, p - .02, h - .1, k, col, 11, r); },
  cabin: (H, t, k, m, r) => { const w = .92, n = 8, open = .22 + .78 * k; for (let i = 0; i < n; i++) pbox(H, -w / 2 + (i + .5) / n * w * open, .12, 1.07 + (i & 1) * .02, w / n * open * 1.15, 1.8, .012, m.c, 4, r); },
  cupboard: (H, t, k, m, r) => { if (k < .02) return; const w = m.c / 3 - .02, x = -m.c / 2 + m.c / 3 + .01; pbox(H, x + w / 2, .16, .403, w, .58, .006, 0x1c1812, 0, r); for (let i = 0; i < 5; i++) pbox(H, x + w * .35, .2 + i * .022, .409, .2, .016, .008, 0xf4efe4, 0, r); for (let i = 0; i < 3; i++) pbox(H, x + w * (.25 + i * .25), .48, .409, .06, .08, .008, MUGS[i], 0, r); doorTurn(H, x, .15, .404, w, .59, k, 0x8a5a38, 3, r); },
  drawer: (H, t, k, m, r) => { const z = .36 + k * .2; pbox(H, 0, .3, z - .09, .34, .15, .2, 0x3a2a20, 3, r); pbox(H, 0, .29, z + .012, .37, .17, .02, 0xb98a58, 3, r); pbox(H, 0, .37, z + .03, .08, .015, .015, 0xd8c9a0, 11, r); if (k > .3) pbox(H, 0, .44, z - .08, .2, .02, .12, COVERS[1], 0, r); },
});
Object.assign(HOLD, {
  coat: (H, r, c) => coatOn(H, 0, .02, 0, garb(c), r), shoes: (H, r, c) => shoePair(H, 0, -.05, 0, garb(c), r), stack: (H, r) => { for (let i = 0; i < 4; i++) pbox(H, 0, i * .018, 0, .23, .013, .23, 0xf4efe4, 0, r); },
});
const wayTime = c => { const q = c.segs[c.i], t = c.T - q.t0; return q.dir < 0 ? q.t1 - q.t0 - t : t; };
Object.assign(ERRAND, {
  coat: c => { const u = wayTime(c), g = garb(c), any = g.coat || g.hat || g.bag, h = tall(c); if (u < 2.8) { const k = between01(u, .3, 2.2); pair9(c, 0, lerp(.24, .52, k), lerp(1.12 * h, Math.min(1.55, 1.24 * h), k), .1, any && u > .3 && u < 2.4 ? 'coat' : null); lay(c, 'shoes', 0, .3, .05); watch(c, 0, .6, 1.4); } else { const k = between01(u, 3.3, 4.8); pair9(c, 0, lerp(.3, .5, k), lerp(.12, .16, k), .08, u > 3.3 && u < 5 ? 'shoes' : null); if (u <= 3.3) lay(c, 'shoes', 0, .3, .05); watch(c, 0, .5, .1); } },
  peg: c => { const u = wayTime(c), g = garb(c), h = tall(c), k = between01(u, .3, 2.2); pair9(c, 0, lerp(.24, .5, k), lerp(1 * h, 1.14, k), .1, (g.coat || g.hat || g.bag) && u > .3 && u < 2.4 ? 'coat' : null); watch(c, 0, .6, 1.1); },
  locker: c => { const u = wayTime(c), g = garb(c), h = tall(c), k = between01(u, 1, 2.8); if (u < 4) pair9(c, 0, lerp(.24, .6, k), lerp(h, 1.16 * h, k), .1, g.coat && u > .8 && u < 3 ? 'coat' : null); else handTo(c, 0, -.14, lerp(.6, .5, between01(u, 4.4, 5.6)), 1.05); watch(c, 0, .7, 1.1); },
  change: (c, t) => { const h = tall(c), u = beat(t, 4.5), k = Math.sin(u * Math.PI); if (t < 4.5) { pair9(c, 0, .34, lerp(.75, 1.15, k) * h, .15, 'shirt', { still: 1 }); } else { pair9(c, 0, .3, lerp(.25, .62, k) * h, .13, 'rag'); watch(c, 0, .4, .3); } },
  plates: (c, t) => { const k = between01(t, .5, 1.6) * (1 - between01(t, 3, 4.4)); pair9(c, .02, lerp(.24, .4, k), lerp(.95, .42, k), .1, t > 2.2 ? 'stack' : null); watch(c, 0, .5, .5); }, drawer: (c, t) => { const k = between01(t, .3, 1.2) * (1 - between01(t, 2.6, 3.6)); hold9(c, 0, lerp(-.18, 0, k), lerp(.22, .42, k), lerp(.9, .56, k), t < 1.9 ? 'shut' : null); watch(c, 0, .5, .5); },
  browse: (c, t) => { const h = tall(c), u = beat(t, 3.6), k = between01(u, .1, .4) * (1 - between01(u, .75, .95)), x = (Math.floor(t / 3.6) % 3 - 1) * .2; if (k > .02) pair9(c, x * (1 - k), lerp(.5, .32, k), lerp(1.25, 1.12, k) * h, .12, u > .2 && u < .85 ? 'shirt' : null); else handTo(c, 0, x, .5, 1.3); watch(c, x, .5, 1.1); }, crates: (c, t) => { const u = beat(t, 4), k = between01(u, .25, .5) * (1 - between01(u, .75, .95)), x = (Math.floor(t / 4) & 1 ? .16 : -.16); hold9(c, 0, lerp(x, 0, k), lerp(.46, .34, k), lerp(.62, 1.15 * tall(c), k), u > .2 && u < .86 ? 'fruit' : null); watch(c, x, .5, lerp(.5, 1.1, k)); },
});
