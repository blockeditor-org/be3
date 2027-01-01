// Water one can follow. Blue is fresh, green has been used. The waterworks below the deck pumps it up into a tank on the roof of a
// tower at night; from there it runs down a blue pipe in the corner of the stairs, past a valve on every floor, to the taps, and
// comes back in the green pipe beside it. A board on every tank shows how much is left (days/water.js works it out).
const PIPES = { blue: 0x2f74c0, green: 0x5f8f5a, brass: 0xd9a13a }, FOLLOW = { bg: '#1f5f9a' };
/** What is written along the way. All of it has to be in the sign texture, so it is said here and nowhere else. */
const WATERWORDS = { tank: 'Water for this house', down: 'Fresh, from the roof', back: 'Used, to the waterworks', tap: 'Drinking water' };
/** The stops along the way of the water, each with a white number on blue enamel; the last leads to the first but one. */
const WATERSTOPS = ['Ice', 'Waterworks', 'Roof tank', 'House pipes', 'Laundry', 'Reed beds'];
const waterStop = (n, x, y, z) => { const t = WATERSTOPS[n - 1], next = n === 6 ? 2 : n + 1; sign('Water ' + n, x, y + .13, z, .13, FOLLOW); sign(t, x, y, z, .11, { bg: '#f7f3ea', fg: '#1f5f9a' }); sign('next: ' + WATERSTOPS[next - 1], x, y - .11, z, .07, FOLLOW); };
/** Can the tower carry a tank, and where: [x, y, z, radius, height, on legs?]. */
function tankSpot(b) {
  if (b.p === GIANT.p || b.hat === 'hull' || DIST[b.p].some(d => d.mark?.id === b.id)) return null; if (b.poly) return attic(b) || ['needle', 'dish', 'wing'].includes(b.hat) ? null : [-CW + 1.55, 3.2, 2.5, 1.3, 1.9, 0]; const E = ext(b, b.hi - 1), W = E[2] - E[0], D = E[3] - E[1];
  if (attic(b)) { if (['spire', 'dome', 'cone'].includes(b.hat) || D > 26) return null; const rx = b.hat === 'gable' ? W / 2 : W / 2 - D / 2; return rx < 1.7 ? null : [-Math.min(2.2, rx - 1.2), 1 + D / 2 * (D < 14 ? 1.02 : .78) + .75, 0, 1.05, 1.7, 1]; }
  return ['needle', 'dish', 'wing'].includes(b.hat) ? null : [-CW + 1.55, 3.2, 2.5, 1.3, 1.9, 0];
}
/** The tank itself, in the frame of the roof. Its level is drawn by life/water.js. */
function roofTank(b) {
  const q = tankSpot(b); if (!q) return false; const [x, y, z, r, h, legs] = q, c = legs ? 0x9a6b42 : 0xf4f6f6, B9 = B[b.id]; B9.tank = { x, y, z, r, h, legs }; R = 0; piece('roof tank', () => {
    if (legs) { const D = ext(b, b.hi - 1), hz = (D[3] - D[1]) / 2, sl = hz * 2 < 14 ? 1.02 : .78, Y = v => 1 + (hz - Math.abs(v)) * sl - .1; for (const s of [-1, 1]) for (const v of [-1, 1]) beam([x + s * .8, Y(.95), z + v * .95], [x + s * .7, y, z + v * .7], .13, .13, 0x5b3f2c, 3); for (const v of [-1, 1]) beam([x - .78, Y(.95) + .35, z + v * .9], [x + .72, y - .1, z + v * .72], .07, .07, 0x5b3f2c, 3); }
    else for (const s of [-1, 1]) box(x - r * .8, y, z + s * .55 - .09, x + r * .8, y + .22, z + s * .55 + .09, 0x4a565c, 11); const y0 = y + (legs ? 0 : .22); if (legs) box(x - r * .92, y0 - .1, z - r * .92, x + r * .92, y0, z + r * .92, 0x5b3f2c, 3); cyl(x, y0, z, r, r, h, c, legs ? 3 : 11, 20, 1); for (const k of legs ? [.14, .5, .86] : [.1, .9]) cyl(x, y0 + h * k - .04, z, r + .025, r + .025, .08, legs ? 0x3a3f44 : PIPES.blue, 11, 20); cyl(x, y0 + h, z, r + .1, legs ? .06 : r * .6, legs ? .75 : .28, legs ? 0x7a4a34 : PIPES.blue, legs ? 16 : 11, 20);
    // the board with the scale, on the side of the sun and on the other
    for (const s of [-1, 1]) at(x, y0, z, s > 0 ? 0 : 2, () => { box(-.2, .1, r - .02, .2, h - .1, r + .06, 0xf7f3ea, 0); for (let i = 0; i <= 10; i++) box(-.16, .16 + i * (h - .36) / 10, r + .06, i % 5 ? -.02 : .08, .185 + i * (h - .36) / 10, r + .066, 0x23282e, 0, 0, 32); if (s < 0 || legs) 0; });
    if (!legs) { beam([-CW + .12, 3.1, 3.97], [-CW + .12, y0 + .3, 3.97], .1, .1, PIPES.blue, 11); beam([-CW + .12, y0 + .3, 4], [x - .3, y0 + .3, z + r - .06], .1, .1, PIPES.blue, 11); }
  }); if (legs) piece('stair pipes', () => { const g = R; R = b.rooms[b.hi] || 0; cyl(x, 3.13, z, .05, .05, y - 3.24, PIPES.blue, 11, 8); beam([x, 3.16, z], [x, 3.16, 1.3], .1, .1, PIPES.blue, 11); R = g; }); B9.tank.y0 = y + (legs ? 0 : .22); return true;
}
/** The two pipes in the corner of the stairs, on one floor. */
function stairPipes(b, f, roof) {
  const x = -CW + .13, z = 3.97, top = roof ? 3 : 3.7; piece('stair pipes', () => { for (const [k, c, w] of [[0, PIPES.blue, .045], [.17, PIPES.green, .055]]) { cyl(x + k, 0, z - (k ? .012 : 0), w, w, top, c, 11, 8); for (const y of [.05, 1.75, 2.9]) box(x + k - w - .02, y, z - w - .03, x + k + w + .02, y + .06, 4.05, 0x8d979d, 11); if (roof && k) blob(x + k, 2.6, z - .01, .09, c, 11); }
    const y = 1.12; box(x - .06, y - .07, z - .07, x + .06, y + .07, z + .05, PIPES.brass, 11); at(x, y, z - .1, 2, () => { for (let i = 0; i < 6; i++) { const a = i * 1.0472, e = a + 1.0472; beam([Math.cos(a) * .085, Math.sin(a) * .085, .05], [Math.cos(e) * .085, Math.sin(e) * .085, .05], .018, .018, 0xc2402a, 11); } beam([0, 0, 0], [0, 0, .06], .025, .025, PIPES.brass, 11); beam([-.08, 0, .05], [.08, 0, .05], .014, .014, 0xc2402a, 11); });
  }); if (f === b.g) at(x + 1.5, 1.6, 4.046, 2, () => waterStop(4, 0, 0, 0)); if (f === b.g || roof) { at(x + .5, 1.52, 4.046, 2, () => { sign(WATERWORDS.down, 0, .07, 0, .1, FOLLOW); sign(WATERWORDS.back, 0, -.07, 0, .1, { bg: '#4a7a48' }); }); }
}
/** The pipes of a basin, down from the ceiling and back into the floor. */
const basinPipes = (x, y0, y1, z, z1) => { box(x - .014, y0, z - .014, x + .014, y1, z + .014, PIPES.blue, 11, 0, 51); box(x - .014, y1 - .028, z1, x + .014, y1, z - .014, PIPES.blue, 11, 0, 55); box(x + .035, .0, z - .018, x + .071, y0 - .1, z + .018, PIPES.green, 11, 0, 51); };
/** A tap in the street: a blue post with a bowl. */
I.tap = named('drinking tap', () => { cyl(0, 0, 0, .13, .1, .74, PIPES.blue, 11, 12); cyl(0, .74, 0, .1, .24, .1, 0xdfe5e8, 11, 14); cyl(0, .84, 0, .24, .24, .02, 0xdfe5e8, 11, 14); cyl(0, .861, 0, .18, .18, .004, 0x3fb3bd, 12, 12); box(-.03, .84, -.2, .03, 1.16, -.14, PIPES.blue, 11); box(-.02, 1.1, -.14, .02, 1.14, .02, PIPES.brass, 11); box(-.02, 1.05, -.02, .02, 1.1, .02, PIPES.brass, 11); solid(-.22, 0, -.22, .22, 1.1, .22); box(-.2, .001, .3, .2, .006, .55, 0x5b6b76, 11, 0, 4); at(0, .42, 0, 0, () => sign(WATERWORDS.tap, 0, 0, .125, .085, FOLLOW)); usedAt(0, .62, 'drink'); });
/** Boards of the waterworks: where they hang, in the frame of each service level (city/under.js). */
const WETBOARDS = { 0: { u: 43.4, z: .93, r: 2, w: 1.9, h: 1.15 }, 1: { u: 54.08, z: -2.7, r: 1, w: 1.8, h: 1.1 } };
