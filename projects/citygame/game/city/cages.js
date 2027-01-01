// Outdoor lifts: a glass shaft in the place of a stair tower, between a street or a deck and the deck above it. To the timetable
// of the lifts (game/days/lifts.js), to everybody who rides and to the player each is a tower with two floors: it has the frame
// of one, with the doors where a tower has them, and only the walls are missing.
const CAGES = [];
/** The lift that stands in the place of this stair tower, if one does: every second way down from a deck is one, in Lantern the busier of the two, and so is the only one. */
const cageOf = s => { if (!CAGES.done) { CAGES.done = 1; for (const u of UPS) u.wells.forEach((q, i) => { if (i % 2 === (u.p ? 1 : 0) || u.wells.length < 2) CAGES.push(newCage(q, u)); }); } return s.cage || null; };
function newCage(s, u) {
  const [x, z] = toW(s.F, -2.8, -2.3), lo = Math.round(s.y0 / FH), hi = Math.round(s.y1 / FH), t = towerAt(s.p, s.x, s.z), acc = pickR(rng(s.x * 7 + s.z | 0), PLAT[s.p].acc);
  const b = s.cage = { cage: 1, id: 1000 + CAGES.length, p: s.p, s, u, name: u.name + ' lift', F: mkFrame(x, z, s.F.a), a: s.F.a, x: s.x, z: s.z, rad: 4, g: lo, lo, hi, dist: t.dist, no: t.no, acc, rooms: {}, doors: {}, hat: 'none', dx: 0, ride: null, stops: null }; b.cars = [b];
  b.live = { b, f: lo, y: lo * FH, rooms: [], col: [], spots: [], doors: [lo, hi].map(f => { const [X, Z] = toW(b.F, 2.8, 1.1); return { x: X, y: f * FH, z: Z, a: b.a, w: 1.3, h: 2.25, open: 0, room: 0, c: 0xdfe5e8, m: 11, lift: b, f }; }) };
  return b;
}
/** The floors a lift stops at, from the top. */
const landings = b => b.cage ? [b.hi, b.lo] : Array.from({ length: b.hi - b.lo + 1 }, (_, i) => b.hi - i);
/** What is at a landing of an outdoor lift. */
const landingName = (b, f) => f === b.hi ? b.u.name : b.s.base ? b.s.base.name : 'Street';
const CX9 = 1.22, CZ0 = -1.2, CZ1 = 1.7; // the shaft, in the frame of the stair tower: half its width, its front and its back
/** Everything of it that is not glass. */
function cageTower(...a) { piece('outdoor lift', () => cageTower2(...a)); }
function cageTower2(b) {
  const s = b.s, H = s.y1 - s.y0, L = !s.p, st = L ? 0x3a4a52 : s.p === GIANT.p ? 0x3f5a57 : 0xf4f6f6, T9 = H + 2.75, deckC = L ? 0xb08a68 : 0xb9bfc2; at(s.x, s.y0, s.z, s.F.a / HPI, () => {
    R = 0; for (const x of [-CX9, CX9]) for (const z of [CZ0, CZ1]) for (const [y0, y1] of [[0, H - .152], [H - .148, T9]]) box(x - .06, y0, z - .06, x + .06, y1, z + .06, st, 11, 1); // bolted together at the deck
    // rings that hold the panes; none where a door is
    for (let y = 2.6; y < T9 - .5; y += 2) { if (Math.abs(y - H) < .7) continue; box(-CX9, y, CZ1 - .05, CX9, y + .08, CZ1 + .05, st, 11); for (const x of [-CX9, CX9]) box(x - .05, y, CZ0, x + .05, y + .08, CZ1, st, 11); if (y < H - .4) box(-CX9, y, CZ0 - .05, CX9, y + .08, CZ0 + .05, st, 11); }
    for (const x of [-CX9, CX9]) solid(x - .05, 0, CZ0, x + .05, T9, CZ1); solid(-CX9, 0, CZ1 - .05, CX9, T9, CZ1 + .05); solid(-CX9, 2.3, CZ0 - .05, CX9, H - .3, CZ0 + .05);
    // the front of both landings: doors between two metal cheeks, a lintel with the name of where it goes
    for (const y of [0, H]) { box(.74, y + 1.08, -1.286, 1.22, y + 1.76, CZ0 - .05, 0x14181c, 11); for (const x of [-1, 1]) box(Math.min(x * .65, x * CX9), y, CZ0 - .05, Math.max(x * .65, x * CX9), y + 2.25, CZ0 + .05, b.acc, 11, 1); box(-CX9 - .06, y + 2.25, CZ0 - .07, CX9 + .06, y + 2.75, CZ0 + .07, b.acc, 11, 1); box(-.65, y ? y - .03 : 0, y ? -1.5 : CZ0 - .07, .65, y + .012, CZ0 + .1, 0x8d979d, 11); const o = { bg: '#14181c', em: 1.2 }; at(0, y + 2.5, CZ0 - .08, 2, () => sign((y ? arrowChar(4) : arrowChar(0)) + ' ' + landingName(b, y ? b.lo : b.hi), 0, 0, 0, .3, o)); box(-.5, y + 2.2, CZ0 - .3, .5, y + 2.24, CZ0 - .07, L ? 0xffd9a0 : 0xeaf4ff, 14); }
    box(-CX9 - .1, T9, CZ0 - .1, CX9 + .1, T9 + .14, CZ1 + .1, b.acc, 11, 1); box(-.4, T9 + .14, .1, .4, T9 + .5, .9, st, 11, 1);
    // counterweight and rails at the back, and the deck closed again around it
    for (const x of [-.7, .7]) box(x - .03, 0, CZ1 - .11, x + .03, T9, CZ1 - .06, 0x8d979d, 11); const e = CX9 + .07; for (const q of [[-1.8, -1.5, -e, 3.02], [e, -1.5, 1.8, 3.02], [-e, CZ1 + .07, e, 3.02], [-e, -1.5, -.65, CZ0 - .07], [.65, -1.5, e, CZ0 - .07]]) box(q[0], H - .03, q[1], q[2], H + .03, q[3], deckC, 2, 1);
    at(0, H, 2.35, 0, () => { box(-1.2, .006, -.3, 1.2, .5, .3, L ? 0x8a5a38 : 0xe9edee, L ? 3 : 0, 1); box(-1.12, .46, -.22, 1.12, .52, .22, 0x4a6a32, 13); for (let i = 0; i < 9; i++) blob(-1 + i * .25, .66 + (i * 7 % 4) * .05, (i % 3 - 1) * .1, .2, LEAF[i % LEAF.length], 7); });
  }); LIGHTS[s.p].push([...toW(s.F, 0, -2.4), 6, PLAT[s.p].glow, s.y0 + 2.2]);
}
/** The panes on three sides, and in front between the landings. */
function cagePanes(b) {
  const s = b.s, H = s.y1 - s.y0, T9 = H + 2.75, g = G; G = GLASS; at(s.x, s.y0, s.z, s.F.a / HPI, () => { for (const x of [-CX9, CX9]) box(x, .05, CZ0 + .06, x + .012, T9, CZ1 - .06, 0xdff0ff, 40, 0, 1); box(-CX9 + .06, .05, CZ1, CX9 - .06, T9, CZ1 + .012, 0xdff0ff, 40, 0, 16); box(-CX9 + .06, 2.75, CZ0, CX9 - .06, H - .3, CZ0 + .012, 0xdff0ff, 40, 0, 16); }); G = g;
}
/** Its car: open to all sides above the waist. The origin is the middle of the floor, as in the cars inside. */
function cageCar(r) { R = r; const st = 0xf4f6f6; box(-1.1, -.08, -1.3, 1.1, .05, 1.25, 0x8a5a38, 3); box(-1.13, 2.45, -1.33, 1.13, 2.55, 1.28, st, 11); box(-.6, 2.42, -.6, .6, 2.45, .6, 0xfff2dc, 6); for (const x of [-1, 1]) { for (const z of [-1.24, 1.2]) box(x * 1.08 - .03, .05, z - .03, x * 1.08 + .03, 2.45, z + .03, st, 11); box(x * 1.08 - .012, .05, -1.21, x * 1.08 + .012, .95, 1.17, 0xb9c6ca, 11); box(x * 1.08 - .03, .95, -1.21, x * 1.08 + .03, 1.01, 1.17, 0xe0b04c, 11); } box(-1.05, .05, 1.19, 1.05, .95, 1.214, 0xb9c6ca, 11); box(-1.05, .95, 1.17, 1.05, 1.01, 1.23, 0xe0b04c, 11); box(-1.11, .7, -1.14, -1.074, 2.14, .3, 0x3a4048, 11); }
/** The outdoor lift whose doors or car somebody at this spot is near to. */
const cageAt = (x, y, z) => { for (const b of CAGES) if (Math.abs(x - b.x) + Math.abs(z - b.z) < 9 && y > b.lo * FH - 1 && y < b.hi * FH + 2) { const [u, v] = toL(b.F, x, z); if (Math.abs(u - 2.8) < 2.4 && v > -2.2 && v < 4.2) return b; } return null; };
